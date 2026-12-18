//! The audio thread's side: MIDI keys and the CC 64 pedal in, the notes to play out, with no
//! allocation per block.
use super::*;

/// One incoming MIDI event of the block, at its sample offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArpInputEvent {
    pub offset: u32,
    pub kind: ArpInputKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ArpInputKind {
    /// Velocity 0..1 (0 is a note off).
    NoteOn {
        note: u8,
        velocity: f32,
        channel: u8,
    },
    NoteOff {
        note: u8,
        channel: u8,
    },
    /// CC 64: down (value >= 64) or up.
    Sustain(bool),
    /// CC 123 / a panic: everything ends now, the pedal and Hold's latch included.
    AllNotesOff,
}

/// A note for the voices: `(sample_offset, is_note_on, midi_note, velocity)` and its channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArpNoteEvent {
    pub offset: u32,
    pub on: bool,
    pub note: u8,
    /// 0..1: the key's velocity scaled by the velocity contour (0 for an end).
    pub velocity: f32,
    pub channel: u8,
}

/// The host's transport for the block. The kernel runs its own clock from the first key at
/// the tempo (the contour kernel's convention), so only `bpm` is read; `playing` and `beat_pos` are
/// carried for hosts that want to gate on them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArpTransport {
    pub bpm: Option<f64>,
    pub playing: bool,
    pub beat_pos: Option<f64>,
}

impl Default for ArpTransport {
    fn default() -> Self {
        Self {
            bpm: Some(120.0),
            playing: false,
            beat_pos: None,
        }
    }
}

impl ArpTransport {
    pub fn tempo(&self) -> f64 {
        self.bpm
            .filter(|b| b.is_finite() && *b > 0.0)
            .unwrap_or(120.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PhysKey {
    used: bool,
    note: u8,
    channel: u8,
    velocity: f32,
    down: bool,
    /// Let go with the pedal down: still held for the arpeggiator (and the voices).
    pedalled: bool,
}

pub(crate) const NO_KEY: PhysKey = PhysKey {
    used: false,
    note: 0,
    channel: 0,
    velocity: 0.0,
    down: false,
    pedalled: false,
};

/// Key events that may wait for one stretch of the kernel (it is run early when they fill).
pub(crate) const QUEUE: usize = 256;
/// Room an `out` keeps for note ends: a start is dropped rather than eat into it.
pub(crate) const OFF_RESERVE: usize = 128;
/// Convenience events queued by [`ArpStage::note_on`] and friends for the next block.
pub(crate) const EXTRA: usize = 128;

pub(crate) const NO_EVENT: KeyEvent = KeyEvent {
    frame: 0,
    on: false,
    key: 0,
    velocity: 0.0,
    channel: 0,
    id: 0,
};

pub(crate) fn key_id(note: u8, channel: u8) -> u128 {
    (1u128 << 16) | (u128::from(channel & 15) << 8) | u128::from(note & 127)
}

/// The arpeggiator on the audio thread. All storage is made in [`ArpStage::new`]; nothing it
/// does per block allocates (so long as `out` has room, see [`ArpStage::process_block`]).
pub struct ArpStage {
    kernel: Arp,
    spare: Option<Box<Records>>,
    records_gen: u64,
    queue: [KeyEvent; QUEUE],
    queued: usize,
    extra: [ArpInputEvent; EXTRA],
    extra_len: usize,
    keys: [PhysKey; MAX_KEYS],
    pedal: bool,
    /// Frames processed (the kernel's frame count).
    frame: i64,
    /// Whether the kernel is driving the notes (ON), else a pass-through.
    active: bool,
    sounding: [[u8; 128]; 16],
    sample_rate: f32,
    watch: Arc<ArpWatch>,
    dropped: u64,
}

impl ArpStage {
    /// Allocates: not for the audio thread.
    pub fn new(sample_rate: f32) -> Self {
        let mut kernel = Arp::new(sample_rate);
        drop(kernel.swap_records(preallocated_records()));
        Self {
            kernel,
            spare: Some(preallocated_records()),
            records_gen: 0,
            queue: [NO_EVENT; QUEUE],
            queued: 0,
            extra: [ArpInputEvent {
                offset: 0,
                kind: ArpInputKind::AllNotesOff,
            }; EXTRA],
            extra_len: 0,
            keys: [NO_KEY; MAX_KEYS],
            pedal: false,
            frame: 0,
            active: false,
            sounding: [[0; 128]; 16],
            sample_rate,
            watch: Arc::new(ArpWatch::default()),
            dropped: 0,
        }
    }

    pub fn watch(&self) -> Arc<ArpWatch> {
        Arc::clone(&self.watch)
    }

    /// The records the kernel plays from.
    pub fn records(&self) -> &Records {
        self.kernel.records()
    }

    /// Live held MIDI keys (even while ARP is OFF so the contour display shows your real notes).
    fn held_sequence(&self) -> Sequence {
        let mut keys = KeySet::default();
        let mut down = KeySet::default();
        for k in &self.keys {
            if k.used && (k.down || k.pedalled) {
                let n = usize::from(k.note);
                if n < 64 {
                    keys.0[0] |= 1u64 << n;
                    if k.down {
                        down.0[0] |= 1u64 << n;
                    }
                } else if n < 128 {
                    keys.0[1] |= 1u64 << (n - 64);
                    if k.down {
                        down.0[1] |= 1u64 << (n - 64);
                    }
                }
            }
        }
        Sequence {
            running: false,
            step: None,
            total: 0,
            keys,
            down,
        }
    }

    /// What the sequence is doing as of the last block.
    pub fn sequence(&self) -> Sequence {
        if self.active {
            self.kernel.sequence()
        } else {
            self.held_sequence()
        }
    }

    /// Notes and keys dropped for lack of room (here and in the kernel).
    pub fn dropped(&self) -> u64 {
        self.dropped.saturating_add(self.kernel.rejected())
    }

    /// Whether any note this stage started is still sounding.
    pub fn any_sounding(&self) -> bool {
        self.sounding.iter().any(|c| c.iter().any(|n| *n > 0))
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        if sample_rate != self.sample_rate && sample_rate > 0.0 {
            self.sample_rate = sample_rate;
            self.kernel.set_sample_rate(sample_rate);
        }
    }

    /// Picks up edited records when the persisted generation has moved. Lock-free (try_lock)
    /// and allocation-free; true when the kernel now plays from new records.
    pub fn sync_records(&mut self, persisted: &PersistedArpRecords) -> bool {
        let gen = persisted.generation();
        if gen == self.records_gen {
            return false;
        }
        let ok = match self.spare.as_mut() {
            Some(spare) => persisted.try_copy_into(spare),
            None => false,
        };
        if ok {
            self.swap_spare();
            self.records_gen = gen;
        }
        ok
    }

    /// Plays from `records` from the next frame on (copied, without allocating while they
    /// fit). The chord held and the notes sounding stay.
    pub fn set_records(&mut self, records: &Records) -> bool {
        let ok = match self.spare.as_mut() {
            Some(spare) => copy_records(spare, records),
            None => false,
        };
        if ok {
            self.swap_spare();
        }
        ok
    }

    fn swap_spare(&mut self) {
        if let Some(next) = self.spare.take() {
            let old = self.kernel.swap_records(next);
            self.spare = Some(old);
        }
    }

    /// Queues a key going down for the next block (`offset` within it).
    pub fn note_on(&mut self, offset: u32, note: u8, velocity: f32, channel: u8) {
        self.push_extra(
            offset,
            ArpInputKind::NoteOn {
                note,
                velocity,
                channel,
            },
        );
    }

    pub fn note_off(&mut self, offset: u32, note: u8, channel: u8) {
        self.push_extra(offset, ArpInputKind::NoteOff { note, channel });
    }

    /// CC 64.
    pub fn sustain_pedal(&mut self, offset: u32, down: bool) {
        self.push_extra(offset, ArpInputKind::Sustain(down));
    }

    pub fn all_notes_off(&mut self, offset: u32) {
        self.push_extra(offset, ArpInputKind::AllNotesOff);
    }

    fn push_extra(&mut self, offset: u32, kind: ArpInputKind) {
        if self.extra_len < EXTRA {
            self.extra[self.extra_len] = ArpInputEvent { offset, kind };
            self.extra_len += 1;
        } else {
            self.dropped = self.dropped.saturating_add(1);
        }
    }

    /// Forgets every key and note without ending them (the caller silences the voices),
    /// e.g. on the plug-in's reset. The kernel's clock goes on.
    pub fn reset(&mut self) {
        self.kernel.reset();
        self.queued = 0;
        self.extra_len = 0;
        self.keys = [NO_KEY; MAX_KEYS];
        self.pedal = false;
        self.sounding = [[0; 128]; 16];
        self.watch.publish(&Sequence::default());
    }

    /// One block of `frames` samples. `input` is the block's MIDI in offset order (merged
    /// with anything queued by [`ArpStage::note_on`] and friends); the notes the voices play
    /// are pushed to `out` in offset order: the arpeggiator's while ON, the keys themselves
    /// (with the CC 64 pedal applied) while it is off. Turning ON off ends every note the
    /// arpeggiator was sounding at offset 0 (the keys still held then sound as played), and
    /// turning it on ends the pass-through notes and hands the held keys to the kernel.
    ///
    /// No allocation: give `out` room beforehand (`Vec::with_capacity(1024)`, cleared each
    /// block). Starts are dropped rather than eat the last 128 places, kept for ends.
    pub fn process_block(
        &mut self,
        sample_rate: f32,
        transport: ArpTransport,
        frames: usize,
        params: &ArpParamsValues,
        input: &[ArpInputEvent],
        out: &mut Vec<ArpNoteEvent>,
    ) {
        self.set_sample_rate(sample_rate);
        let settings = params.to_contour_settings();
        let tempo = transport.tempo();
        let frames_u = frames.min(u32::MAX as usize) as u32;

        // ON changes at the block's start.
        if self.active && !params.on {
            self.kernel.reset();
            self.queued = 0;
            self.release_sounding(0, out);
            for k in 0..MAX_KEYS {
                let key = self.keys[k];
                if key.used && (key.down || key.pedalled) {
                    self.emit(out, 0, true, key.note, key.velocity, key.channel);
                }
            }
            self.active = false;
        } else if !self.active && params.on {
            self.release_sounding(0, out);
            self.active = true;
            for k in 0..MAX_KEYS {
                let key = self.keys[k];
                if key.used && (key.down || key.pedalled) {
                    self.queue_key(0, true, key.note, key.velocity, key.channel);
                }
            }
        }

        let mut seg = 0u32;
        let mut last = 0u32;
        let (mut i, mut j) = (0usize, 0usize);
        let extra_len = self.extra_len;
        loop {
            // Merge the queued convenience events (first at a tie) with the block's input.
            let ev = match (self.extra[..extra_len].get(j), input.get(i)) {
                (Some(a), Some(b)) if a.offset <= b.offset => {
                    j += 1;
                    *a
                }
                (Some(a), None) => {
                    j += 1;
                    *a
                }
                (_, Some(b)) => {
                    i += 1;
                    *b
                }
                (None, None) => break,
            };
            let offset = ev.offset.min(frames_u.saturating_sub(1)).max(last);
            last = offset;
            if self.active && self.queued + MAX_KEYS + 2 > QUEUE {
                self.run_kernel(seg, offset, tempo, &settings, out);
                seg = offset;
            }
            if let ArpInputKind::AllNotesOff = ev.kind {
                if self.active {
                    self.run_kernel(seg, offset, tempo, &settings, out);
                    seg = offset;
                    self.kernel.reset();
                    self.queued = 0;
                }
                self.release_sounding(offset, out);
                self.keys = [NO_KEY; MAX_KEYS];
                self.pedal = false;
                continue;
            }
            self.handle(offset, ev.kind, out);
        }
        self.extra_len = 0;
        if self.active {
            self.run_kernel(seg, frames_u, tempo, &settings, out);
            self.watch.publish(&self.kernel.sequence());
        } else {
            self.watch.publish(&self.held_sequence());
        }
        self.frame += i64::from(frames_u);
    }

    fn run_kernel(
        &mut self,
        from: u32,
        to: u32,
        tempo: f64,
        settings: &Settings,
        out: &mut Vec<ArpNoteEvent>,
    ) {
        if to <= from {
            return;
        }
        let Self {
            kernel,
            queue,
            queued,
            sounding,
            frame,
            dropped,
            ..
        } = self;
        let base = *frame;
        kernel.process(
            base + i64::from(from),
            base + i64::from(to),
            &Constant(tempo),
            &queue[..*queued],
            settings,
            &mut |p: Played| {
                emit_note(
                    out,
                    sounding,
                    dropped,
                    (p.frame - base).max(0) as u32,
                    p.on,
                    p.key,
                    p.velocity,
                    p.channel,
                );
            },
        );
        *queued = 0;
    }

    fn emit(
        &mut self,
        out: &mut Vec<ArpNoteEvent>,
        offset: u32,
        on: bool,
        note: u8,
        velocity: f32,
        channel: u8,
    ) {
        emit_note(
            out,
            &mut self.sounding,
            &mut self.dropped,
            offset,
            on,
            note,
            velocity,
            channel,
        );
    }

    /// Ends every note this stage started.
    fn release_sounding(&mut self, offset: u32, out: &mut Vec<ArpNoteEvent>) {
        for ch in 0..16u8 {
            for n in 0..128u8 {
                while self.sounding[usize::from(ch)][usize::from(n)] > 0 {
                    self.emit(out, offset, false, n, 0.0, ch);
                }
            }
        }
    }

    fn queue_key(&mut self, offset: u32, on: bool, note: u8, velocity: f32, channel: u8) {
        if self.queued < QUEUE {
            self.queue[self.queued] = KeyEvent {
                frame: self.frame + i64::from(offset),
                on,
                key: note & 127,
                velocity: velocity.clamp(0.0, 1.0),
                channel: channel & 15,
                id: key_id(note, channel),
            };
            self.queued += 1;
        } else {
            self.dropped = self.dropped.saturating_add(1);
        }
    }

    fn find_key(&self, note: u8, channel: u8) -> Option<usize> {
        self.keys
            .iter()
            .position(|k| k.used && k.note == note && k.channel == channel)
    }

    fn handle(&mut self, offset: u32, kind: ArpInputKind, out: &mut Vec<ArpNoteEvent>) {
        match kind {
            ArpInputKind::NoteOn {
                note,
                velocity,
                channel,
            } if velocity > 0.0 => {
                let (note, channel) = (note & 127, channel & 15);
                let velocity = velocity.clamp(0.0, 1.0);
                let slot = self
                    .find_key(note, channel)
                    .or_else(|| self.keys.iter().position(|k| !k.used));
                let Some(slot) = slot else {
                    self.dropped = self.dropped.saturating_add(1);
                    return;
                };
                self.keys[slot] = PhysKey {
                    used: true,
                    note,
                    channel,
                    velocity,
                    down: true,
                    pedalled: false,
                };
                if self.active {
                    self.queue_key(offset, true, note, velocity, channel);
                } else {
                    // A key struck again while it sounds (held by the pedal): end it first.
                    while self.sounding[usize::from(channel)][usize::from(note)] > 0 {
                        self.emit(out, offset, false, note, 0.0, channel);
                    }
                    self.emit(out, offset, true, note, velocity, channel);
                }
            }
            ArpInputKind::NoteOn { note, channel, .. }
            | ArpInputKind::NoteOff { note, channel } => {
                let (note, channel) = (note & 127, channel & 15);
                let Some(slot) = self.find_key(note, channel) else {
                    return;
                };
                if self.pedal {
                    self.keys[slot].down = false;
                    self.keys[slot].pedalled = true;
                    return;
                }
                self.keys[slot] = NO_KEY;
                self.key_up(offset, note, channel, out);
            }
            ArpInputKind::Sustain(down) => {
                self.pedal = down;
                if !down {
                    for k in 0..MAX_KEYS {
                        let key = self.keys[k];
                        if key.used && key.pedalled {
                            self.keys[k] = NO_KEY;
                            self.key_up(offset, key.note, key.channel, out);
                        }
                    }
                }
            }
            ArpInputKind::AllNotesOff => {}
        }
    }

    fn key_up(&mut self, offset: u32, note: u8, channel: u8, out: &mut Vec<ArpNoteEvent>) {
        if self.active {
            self.queue_key(offset, false, note, 0.0, channel);
        } else {
            while self.sounding[usize::from(channel)][usize::from(note)] > 0 {
                self.emit(out, offset, false, note, 0.0, channel);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_note(
    out: &mut Vec<ArpNoteEvent>,
    sounding: &mut [[u8; 128]; 16],
    dropped: &mut u64,
    offset: u32,
    on: bool,
    note: u8,
    velocity: f32,
    channel: u8,
) {
    let (ch, n) = (usize::from(channel & 15), usize::from(note & 127));
    if on {
        let room = out.capacity() - out.len();
        if room <= OFF_RESERVE.min(out.capacity() / 2) || sounding[ch][n] == u8::MAX {
            *dropped = dropped.saturating_add(1);
            return;
        }
        sounding[ch][n] += 1;
    } else {
        if sounding[ch][n] == 0 {
            return;
        }
        sounding[ch][n] -= 1;
    }
    out.push(ArpNoteEvent {
        offset,
        on,
        note: note & 127,
        velocity: if on { velocity } else { 0.0 },
        channel: channel & 15,
    });
}
