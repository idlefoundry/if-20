//! Stage 2 theme packs through the shipped editor's render path (`PanelRenderer`).
//!
//! Packs are read from `IF20_THEME_DIR` if set, else from the repo's `vst-pack-themes/`.
//! A missing pack is a loud skip, or a failure under `REQUIRE_IF20_STAGE2_PACKS=1`.
//! Every assertion checks the pack that actually loaded (`pack_source`), so a silent
//! fallback to the embedded default cannot pass.
use std::collections::HashMap;
use std::path::PathBuf;

use if20_plugin::arp::ArpParamsValues;
use if20_plugin::editor::{height_for_width_aspect, MAX_LOGICAL_W, MIN_LOGICAL_W};
use if20_plugin::lfo::{LfoReading, LfoRouting, LFOS};
use if20_plugin::output_panel::{ActiveDrawer, OutputUiState};
use if20_plugin::panel::{DrawerRenderInput, HitTarget, LedLevels, PanelRenderer};
use if20_plugin::panel_pack::{PackSource, PanelPack, DEFAULT_THEME_ID, THEME_IDS};
use if20_plugin::params::Ms20Params;
use nih_plug::params::Params;

fn themes_root() -> PathBuf {
    std::env::var_os("IF20_THEME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("vst-pack-themes"))
}

fn require() -> bool {
    std::env::var("REQUIRE_IF20_STAGE2_PACKS").is_ok_and(|v| v == "1")
}

/// Every non-default theme whose pack is present; loud skip (or failure) for the rest.
fn wired_packs() -> Vec<PanelPack> {
    let mut out = Vec::new();
    for id in THEME_IDS.iter().filter(|t| **t != DEFAULT_THEME_ID) {
        let dir = themes_root().join(id);
        match PanelPack::from_directory(id, &dir) {
            Ok(p) => out.push(p),
            Err(e) if require() => panic!("REQUIRE_IF20_STAGE2_PACKS: {id}: {e}"),
            Err(e) => eprintln!("SKIP (loud): Stage 2 pack {id} not available: {e}"),
        }
    }
    out
}

struct Inputs {
    params: Ms20Params,
    lfo_settings: [if20_plugin::lfo::LfoSettings; LFOS],
    lfo_readings: [LfoReading; LFOS],
    lfo_routing: LfoRouting,
    arp_params: ArpParamsValues,
    arp_records: arp_contour::Records,
}

impl Inputs {
    fn new() -> Self {
        let params = Ms20Params::default();
        Self {
            lfo_settings: params.lfo_settings(),
            arp_params: params.arp_values(),
            params,
            lfo_readings: [LfoReading::default(); LFOS],
            lfo_routing: LfoRouting::default(),
            arp_records: arp_contour::Records::default(),
        }
    }

    fn render(&self, r: &mut PanelRenderer, over: &HashMap<String, f32>) -> Vec<[u32; 4]> {
        let din = DrawerRenderInput {
            output: OutputUiState::default(),
            lfo_settings: &self.lfo_settings,
            lfo_readings: &self.lfo_readings,
            lfo_routing: &self.lfo_routing,
            lfo_patch_gen: 1,
            arp_params: &self.arp_params,
            arp_records: &self.arp_records,
            arp_records_gen: 1,
            arp_sequence: arp_contour::Sequence::default(),
        };
        r.render_dirty(
            |id| {
                over.get(id)
                    .copied()
                    .unwrap_or_else(|| self.params.normalized_by_id(id))
            },
            false,
            LedLevels::default(),
            &din,
        )
    }
}

/// Full redraw (every element composited once onto the restored face), so frame diffs show
/// exactly what a control changes, independent of the incremental dirty-rect path.
fn full_render(inp: &Inputs, r: &mut PanelRenderer, over: &HashMap<String, f32>) -> Vec<u8> {
    r.invalidate_all();
    inp.render(r, over);
    r.frame.data().to_vec()
}

fn active_region(r: &PanelRenderer) -> Vec<u8> {
    let w = r.frame.width() as usize;
    r.frame.data()[..w * r.active_h() as usize * 4].to_vec()
}

fn luma_stddev(r: &PanelRenderer) -> f64 {
    let d = active_region(r);
    let n = (d.len() / 4) as f64;
    let (mut s, mut s2) = (0.0, 0.0);
    for px in d.chunks_exact(4) {
        let l = 0.2126 * px[0] as f64 + 0.7152 * px[1] as f64 + 0.0722 * px[2] as f64;
        s += l;
        s2 += l * l;
    }
    (s2 / n - (s / n).powi(2)).sqrt()
}

/// Max alpha on the 1-px border of every cell of every sprite atlas in the pack's manifests.
fn max_cell_border_alpha(pack: &PanelPack) -> Vec<(String, u8)> {
    let mut out = Vec::new();
    for m in [
        "manifest.json",
        "lfo-manifest.json",
        "output-manifest.json",
        "arp-manifest.json",
    ] {
        let v: serde_json::Value = serde_json::from_str(pack.json(m).unwrap()).unwrap();
        let Some(sprites) = v["sprites"].as_object() else {
            continue;
        };
        for (name, s) in sprites {
            let (Some(file), Some(cw), Some(ch)) = (
                s["file"].as_str(),
                s["cell_w"].as_u64(),
                s["cell_h"].as_u64(),
            ) else {
                continue;
            };
            let cols = s["cols"].as_u64().unwrap_or(1).max(1) as u32;
            let frames = s["frames"].as_u64().unwrap_or(cols as u64) as u32;
            let cells = pack
                .atlas(file, cw as u32, ch as u32, cols, frames)
                .unwrap();
            let mut max = 0u8;
            for c in &cells {
                let (w, h) = (c.width(), c.height());
                for y in 0..h {
                    for x in 0..w {
                        if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                            max = max.max(c.pixel(x, y).unwrap().alpha());
                        }
                    }
                }
            }
            out.push((format!("{m}:{name}"), max));
        }
    }
    out
}

#[test]
fn embedded_default_pack_is_unchanged_and_complete() {
    let r = PanelRenderer::from_pack(&PanelPack::embedded()).expect("embedded pack");
    assert_eq!(r.pack_source, PackSource::Embedded);
    assert_eq!((r.collapsed_h(), r.expanded_h()), (1361, 2261));
    assert_eq!(
        PanelPack::embedded().aspect_heights().unwrap(),
        (1361.0, 2261.0)
    );
}

#[test]
fn broken_packs_fail_without_panicking() {
    let tmp = std::env::temp_dir().join(format!("if20-broken-pack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    // Empty directory: missing manifest.
    assert!(PanelPack::from_directory("brass-orrery", &tmp).is_err());
    // Manifests from the embedded pack but a corrupt face PNG and a missing atlas.
    let emb = PanelPack::embedded();
    for m in [
        "manifest.json",
        "lfo-manifest.json",
        "output-manifest.json",
        "arp-manifest.json",
    ] {
        std::fs::write(tmp.join(m), emb.bytes(m).unwrap()).unwrap();
    }
    assert!(
        PanelPack::from_directory("brass-orrery", &tmp).is_err(),
        "missing PNGs must fail"
    );
    for f in [
        "face-3d.png",
        "bar-3d.png",
        "output-face-3d.png",
        "lfo-face-3d.png",
        "arp-face-3d.png",
        "knob-large-atlas.png",
        "knob-large-detent-atlas.png",
        "knob-small-atlas.png",
        "slide-switch-atlas.png",
        "trig-button-atlas.png",
        "patch-plugs-atlas.png",
        "illum-btn-atlas.png",
        "illum-btn-sm-atlas.png",
        "illum-btn-xs-atlas.png",
    ] {
        std::fs::write(tmp.join(f), emb.bytes(f).unwrap()).unwrap();
    }
    let ok = PanelPack::from_directory("brass-orrery", &tmp).expect("complete copy loads");
    assert!(PanelRenderer::from_pack(&ok).is_ok());
    std::fs::write(tmp.join("face-3d.png"), b"not a png").unwrap();
    let bad = PanelPack::from_directory("brass-orrery", &tmp).unwrap();
    assert!(
        PanelRenderer::from_pack(&bad).is_err(),
        "corrupt face must be an error"
    );
    std::fs::write(tmp.join("theme.json"), b"{ nope").unwrap();
    assert!(
        PanelPack::from_directory("brass-orrery", &tmp).is_err(),
        "bad theme.json must fail"
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn stage2_packs_render_through_the_editor_path() {
    let packs = wired_packs();
    let inp = Inputs::new();
    let none = HashMap::new();
    let mut default = PanelRenderer::new();
    default.active_drawer = ActiveDrawer::Panel;
    inp.render(&mut default, &none);
    let default_px = active_region(&default);
    for pack in &packs {
        let mut r = PanelRenderer::from_pack(pack).unwrap_or_else(|e| panic!("{}: {e}", pack.id));
        assert!(
            matches!(r.pack_source, PackSource::Directory(_)),
            "{} fell back",
            pack.id
        );
        assert_eq!(r.pack_id, pack.id);
        let (c, e) = pack.aspect_heights().unwrap();
        assert_eq!(
            (r.collapsed_h() as f64, r.expanded_h() as f64),
            (c, e),
            "{}",
            pack.id
        );
        assert_ne!(r.collapsed_h(), 1361, "{} has the default aspect", pack.id);
        for drawer in [
            ActiveDrawer::Panel,
            ActiveDrawer::Output,
            ActiveDrawer::Lfo,
            ActiveDrawer::Arp,
        ] {
            r.active_drawer = drawer;
            let dirty = inp.render(&mut r, &none);
            assert!(!dirty.is_empty(), "{} {drawer:?}: nothing drawn", pack.id);
            assert_eq!(r.frame.width(), 3840);
            let want = if drawer.is_open() { e } else { c };
            assert_eq!(r.active_h() as f64, want, "{} {drawer:?}", pack.id);
            let sd = luma_stddev(&r);
            assert!(
                sd > 8.0,
                "{} {drawer:?}: blank frame (luma sd {sd:.2})",
                pack.id
            );
        }
        r.active_drawer = ActiveDrawer::Panel;
        inp.render(&mut r, &none);
        assert_ne!(
            active_region(&r),
            default_px,
            "{} renders identically to default",
            pack.id
        );
        if let Some(dir) = std::env::var_os("IF20_SAVE_THEME_PREVIEWS") {
            let _ = r
                .frame
                .save_png(PathBuf::from(dir).join(format!("{}.png", pack.id)));
        }
        let seams = max_cell_border_alpha(pack);
        let bad: Vec<_> = seams.iter().filter(|(_, a)| *a > 0).collect();
        eprintln!(
            "{}: {} atlases audited, border-alpha > 0 in {:?}",
            pack.id,
            seams.len(),
            bad
        );
        assert!(
            bad.is_empty(),
            "{}: seam audit (recorded threshold 0) failed: {bad:?}",
            pack.id
        );
    }
    eprintln!("packs rendered: {}", packs.len());
}

#[test]
fn lifecycle_resize_switch_close_reopen() {
    let packs = wired_packs();
    let inp = Inputs::new();
    // A non-default parameter state the editor must carry through every switch.
    let mut state: HashMap<String, f32> = HashMap::new();
    let r0 = PanelRenderer::new();
    for (i, k) in r0.manifest.knobs.iter().enumerate().take(12) {
        state.insert(k.id.clone(), (i as f32 * 0.137) % 1.0);
    }
    let mut cur = r0;
    cur.active_drawer = ActiveDrawer::Lfo;
    cur.preset_idx = 3;
    inp.render(&mut cur, &state);
    let mut checked = 0;
    for pack in packs.iter().chain(std::iter::once(&PanelPack::embedded())) {
        // Switch live.
        let mut next = PanelRenderer::from_pack(pack).unwrap();
        next.carry_editor_state_from(&cur);
        assert_eq!(next.active_drawer, ActiveDrawer::Lfo);
        assert_eq!(next.preset_idx, 3);
        inp.render(&mut next, &state);
        // Resize across sizes and scale factors through the blit path.
        let aspect = (next.collapsed_h() as f64, next.expanded_h() as f64);
        for lw in [MIN_LOGICAL_W, 1480, MAX_LOGICAL_W] {
            for scale in [1.0f64, 1.5, 2.0] {
                let lh = height_for_width_aspect(lw, next.active_drawer.is_open(), aspect);
                let (pw, ph) = ((lw as f64 * scale) as u32, (lh as f64 * scale) as u32);
                let mut buf = vec![0u32; (pw * ph) as usize];
                next.invalidate_all();
                let dirty = inp.render(&mut next, &state);
                let rects = next.blit_dirty_to_u32(&dirty, &mut buf, pw, ph);
                assert!(!rects.is_empty(), "{} {lw}x{lh}@{scale}", pack.id);
                let lit = buf.iter().filter(|&&p| p & 0x00ff_ffff != 0).count();
                assert!(
                    lit * 10 > buf.len() * 9,
                    "{} {pw}x{ph}: blit left gaps",
                    pack.id
                );
                checked += 1;
            }
        }
        let live = active_region(&next);
        // Persist the theme id through nih-plug's persisted-field path, close, reopen.
        let params = Ms20Params::default();
        *params.editor_theme.write().unwrap() = pack.id.clone();
        let saved = params.serialize_fields();
        drop(next);
        let reopened_params = Ms20Params::default();
        reopened_params.deserialize_fields(&saved);
        let id = reopened_params.editor_theme.read().unwrap().clone();
        assert_eq!(id, pack.id, "theme id not persisted");
        let reopen_pack = if id == DEFAULT_THEME_ID {
            PanelPack::embedded()
        } else {
            PanelPack::from_directory(&id, &themes_root().join(&id)).unwrap()
        };
        let mut reopened = PanelRenderer::from_pack(&reopen_pack).unwrap();
        reopened.active_drawer = ActiveDrawer::Lfo;
        reopened.preset_idx = 3;
        inp.render(&mut reopened, &state);
        assert!(
            live == active_region(&reopened),
            "{}: reopened frame differs from live frame",
            pack.id
        );
        cur = reopened;
    }
    // Unknown persisted ids load the default.
    assert_eq!(
        if20_plugin::panel_pack::canonical_theme_id("no-such-theme"),
        DEFAULT_THEME_ID
    );
    eprintln!(
        "lifecycle: {} packs, {checked} size/scale renders",
        packs.len() + 1
    );
}

fn changed_bbox(a: &[u8], b: &[u8], w: usize) -> Option<[usize; 4]> {
    changed_bbox_in(a, b, w, [0, 0, usize::MAX, usize::MAX], false)
}

/// Bbox of changed pixels inside (or, with `outside`, outside) the window `[x0, y0, x1, y1]`.
fn changed_bbox_in(
    a: &[u8],
    b: &[u8],
    w: usize,
    win: [usize; 4],
    outside: bool,
) -> Option<[usize; 4]> {
    let mut bb: Option<[usize; 4]> = None;
    for (i, (pa, pb)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
        let (x, y) = (i % w, i / w);
        let inside = x >= win[0] && x <= win[2] && y >= win[1] && y <= win[3];
        if inside == outside {
            continue;
        }
        if pa.iter().zip(pb).any(|(x, y)| x.abs_diff(*y) > 2) {
            bb = Some(match bb {
                None => [x, y, x, y],
                Some(r) => [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)],
            });
        }
    }
    bb
}

#[test]
fn hit_targets_cover_what_each_control_redraws() {
    let mut packs = vec![PanelPack::embedded()];
    packs.extend(wired_packs());
    let inp = Inputs::new();
    for pack in &packs {
        let mut r = PanelRenderer::from_pack(pack).unwrap();
        r.active_drawer = ActiveDrawer::Output;
        let base_state: HashMap<String, f32> = HashMap::new();
        let w = r.frame.width() as usize;
        let base = full_render(&inp, &mut r, &base_state);
        let (mut checked, mut dead, mut oob, mut misresolved, mut detent_bad) = (0, 0, 0, 0, 0);
        let mut worst_overhang = 0.0f32;
        let mut coupled: Vec<String> = Vec::new();
        let knobs: Vec<(String, String, [f32; 2], f32)> = r
            .manifest
            .knobs
            .iter()
            .map(|k| (k.id.clone(), k.sprite.clone(), k.pos, k.hit_r))
            .collect();
        for (ki, (id, sprite, pos, hit_r)) in knobs.iter().enumerate() {
            checked += 1;
            let cur = inp.params.normalized_by_id(id);
            let alt = if cur > 0.5 { 0.0 } else { 1.0 };
            let mut st = HashMap::new();
            st.insert(id.clone(), alt);
            let frame = full_render(&inp, &mut r, &st);
            // The control's own redraw: changes within 2.5 hit radii of its centre. Changes
            // further away are coupled displays (readouts, mod rings) and are reported apart.
            let reach = hit_r * 2.5;
            let win = [
                (pos[0] - reach).max(0.0) as usize,
                (pos[1] - reach).max(0.0) as usize,
                (pos[0] + reach) as usize,
                (pos[1] + reach) as usize,
            ];
            let bb = changed_bbox_in(&base, &frame, w, win, false);
            if let Some(far) = changed_bbox_in(&base, &frame, w, win, true) {
                coupled.push(format!("{id}->{far:?}"));
            }
            match bb {
                None => dead += 1,
                Some([x0, y0, x1, y1]) => {
                    // The hit rect is the square around the hit circle.
                    let over = [
                        pos[0] - hit_r - x0 as f32,
                        pos[1] - hit_r - y0 as f32,
                        x1 as f32 - (pos[0] + hit_r),
                        y1 as f32 - (pos[1] + hit_r),
                    ]
                    .into_iter()
                    .fold(0.0f32, f32::max);
                    worst_overhang = worst_overhang.max(over);
                    let cx = (x0 + x1) as f32 * 0.5;
                    let cy = (y0 + y1) as f32 * 0.5;
                    if (cx - pos[0]).hypot(cy - pos[1]) > *hit_r {
                        oob += 1;
                        if oob <= 3 {
                            eprintln!(
                                "{}: knob {id} at {pos:?} r {hit_r}: changed bbox {:?}",
                                pack.id,
                                [x0, y0, x1, y1]
                            );
                        }
                    }
                }
            }
            if r.hit_test(pos[0], pos[1]) != Some(HitTarget::Knob(ki)) {
                misresolved += 1;
                eprintln!(
                    "{}: knob {id} centre resolves to {:?}",
                    pack.id,
                    r.hit_test(pos[0], pos[1])
                );
            }
            // Discrete selectors: every detent step redraws, and steps back cleanly.
            if sprite.contains("detent") {
                let n = 4;
                let mut st = HashMap::new();
                st.insert(id.clone(), 0.0);
                let mut prev = full_render(&inp, &mut r, &st);
                for step in 1..n {
                    st.insert(id.clone(), step as f32 / (n - 1) as f32);
                    let cur = full_render(&inp, &mut r, &st);
                    if changed_bbox(&prev, &cur, w).is_none() {
                        detent_bad += 1;
                    }
                    prev = cur;
                }
                if full_render(&inp, &mut r, &base_state) != base {
                    detent_bad += 1;
                }
            }
        }
        let mut sw_checked = 0;
        let mut sw_dead = 0;
        let mut sw_miss = 0;
        let switches: Vec<(String, [f32; 2])> = r
            .manifest
            .switches
            .iter()
            .map(|s| (s.id.clone(), s.pos))
            .collect();
        for (si, (id, pos)) in switches.iter().enumerate() {
            sw_checked += 1;
            let cur = inp.params.normalized_by_id(id);
            let mut st = HashMap::new();
            st.insert(id.clone(), if cur > 0.5 { 0.0 } else { 1.0 });
            if changed_bbox(&base, &full_render(&inp, &mut r, &st), w).is_none() {
                sw_dead += 1;
            }
            if r.hit_test(pos[0], pos[1]) != Some(HitTarget::Switch(si)) {
                sw_miss += 1;
            }
        }
        eprintln!(
            "HIT {}: knobs checked {checked}, dead {dead}, out-of-bounds {oob}, centre misresolved {misresolved}, \
             detent step failures {detent_bad}, worst redraw overhang beyond hit square {worst_overhang:.1} px; \
             switches checked {sw_checked}, dead {sw_dead}, misresolved {sw_miss};              coupled far redraws {} {:?}",
            pack.id,
            coupled.len(),
            coupled
        );
        assert_eq!(
            (dead, oob, misresolved, detent_bad),
            (0, 0, 0, 0),
            "{}",
            pack.id
        );
        assert_eq!((sw_dead, sw_miss), (0, 0), "{}", pack.id);
    }
}

/// Subway Interlocking is NOT wired (its 483-line compositor delta is not ported), but its
/// pack shares the file layout. This proves only that the fallible seam accepts and renders
/// it; it says nothing about visual fidelity. Runs when `SUBWAY_STAGE2_PACK` is set.
#[test]
fn subway_pack_loads_through_the_seam_when_present() {
    let Some(dir) = std::env::var_os("SUBWAY_STAGE2_PACK").map(PathBuf::from) else {
        if std::env::var("REQUIRE_SUBWAY_STAGE2").is_ok_and(|v| v == "1") {
            panic!("REQUIRE_SUBWAY_STAGE2=1 but SUBWAY_STAGE2_PACK is unset");
        }
        eprintln!("SKIP (loud): SUBWAY_STAGE2_PACK unset");
        return;
    };
    let pack = PanelPack::from_directory("subway-interlocking", &dir).expect("subway pack reads");
    let mut r = match PanelRenderer::from_pack(&pack) {
        Ok(r) => r,
        Err(e) => panic!("subway pack does not build through the generic renderer: {e}"),
    };
    let inp = Inputs::new();
    r.active_drawer = ActiveDrawer::Output;
    inp.render(&mut r, &HashMap::new());
    eprintln!(
        "subway (generic renderer, not wired): stack {}x{} / {}, luma sd {:.1}",
        r.frame.width(),
        r.collapsed_h(),
        r.expanded_h(),
        luma_stddev(&r)
    );
    assert!(luma_stddev(&r) > 8.0);
}
