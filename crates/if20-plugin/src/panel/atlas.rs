//! One decoded source per stock sprite sheet, alive only while something holds it.
//!
//! Each sheet sits behind a `Mutex<Weak<_>>`: the editor being built takes a [`Stock`] (every
//! sheet, decoded once even where two drawers slice the same one), slices its frames and drops
//! it, keeping only the plug sheet it re-slices on a theme change. No decoded sheet outlives the
//! last editor, and nothing is decoded per frame.
use super::*;
use std::sync::{Arc, Mutex, PoisonError, Weak};

/// The value in `slot` if anything still holds it, else `make()`'s, kept weakly for the next
/// caller. The lock is held while decoding, so two callers never decode the same value twice.
pub(crate) fn shared<T>(slot: &Mutex<Weak<T>>, make: impl FnOnce() -> T) -> Arc<T> {
    let mut weak = slot.lock().unwrap_or_else(PoisonError::into_inner);
    weak.upgrade().unwrap_or_else(|| {
        let value = Arc::new(make());
        *weak = Arc::downgrade(&value);
        value
    })
}

#[cfg(test)]
thread_local! {
    /// Stock sheets decoded by this thread (each test runs on its own thread).
    pub(crate) static SHEET_DECODES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

macro_rules! sheet {
    ($name:ident, $bytes:expr) => {
        pub(crate) fn $name() -> Arc<Pixmap> {
            static IMAGE: Mutex<Weak<Pixmap>> = Mutex::new(Weak::new());
            shared(&IMAGE, || {
                #[cfg(test)]
                SHEET_DECODES.with(|n| n.set(n.get() + 1));
                Pixmap::decode_png($bytes).expect(stringify!($name))
            })
        }
    };
}
sheet!(large, KNOB_LARGE_PNG);
sheet!(selector, KNOB_DETENT_PNG);
sheet!(small, KNOB_SMALL_PNG);
sheet!(switch, SWITCH_PNG);
sheet!(trigger, TRIG_PNG);
sheet!(plug, PLUGS_PNG);
sheet!(button, crate::output_panel::ILLUM_BTN_PNG);
sheet!(short, crate::output_panel::ILLUM_BTN_SM_PNG);
sheet!(mini, crate::lfo::ILLUM_BTN_XS_PNG);

/// Every stock sheet, held while an editor slices its frames (the drawers' loaders find them
/// through the same weak caches, so none is decoded twice for one editor).
pub(crate) struct Stock {
    pub large: Arc<Pixmap>,
    pub selector: Arc<Pixmap>,
    pub small: Arc<Pixmap>,
    pub switch: Arc<Pixmap>,
    pub trigger: Arc<Pixmap>,
    pub plug: Arc<Pixmap>,
    _drawers: [Arc<Pixmap>; 3],
}

impl Stock {
    pub(crate) fn hold() -> Self {
        Self {
            large: large(),
            selector: selector(),
            small: small(),
            switch: switch(),
            trigger: trigger(),
            plug: plug(),
            _drawers: [button(), short(), mini()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shared_value_lives_exactly_as_long_as_its_holders() {
        static SLOT: Mutex<Weak<Vec<u8>>> = Mutex::new(Weak::new());
        let mut made = 0;
        let a = shared(&SLOT, || {
            made += 1;
            vec![7; 1 << 20]
        });
        let b = shared(&SLOT, || unreachable!("held: no second decode"));
        assert!(Arc::ptr_eq(&a, &b) && Arc::strong_count(&a) == 2);
        let weak = Arc::downgrade(&a);
        drop(a);
        assert!(weak.upgrade().is_some(), "the second holder keeps it");
        drop(b);
        assert!(weak.upgrade().is_none() && SLOT.lock().unwrap().upgrade().is_none());
        drop(shared(&SLOT, || {
            made += 1;
            Vec::new()
        }));
        assert_eq!(made, 2, "decoded again only after the last holder left");
    }

    #[test]
    fn one_editor_decodes_each_stock_sheet_at_most_once() {
        let before = SHEET_DECODES.with(std::cell::Cell::get);
        let editor = PanelRenderer::new();
        // Nine sheets; fewer when another test's editor already holds some of them.
        assert!(SHEET_DECODES.with(std::cell::Cell::get) - before <= 9);
        let built = SHEET_DECODES.with(std::cell::Cell::get);
        drop(editor);
        assert_eq!(SHEET_DECODES.with(std::cell::Cell::get), built);
    }
}
