//! One decoded source per hardware sheet. Sliced controls keep their own
//! lighting and mutable plug tints. Large face plates stay editor-owned.
use super::*;
use std::sync::OnceLock;

macro_rules! sheet {
    ($name:ident, $bytes:expr) => {
        pub(crate) fn $name() -> &'static Pixmap {
            static IMAGE: OnceLock<Pixmap> = OnceLock::new();
            IMAGE.get_or_init(|| Pixmap::decode_png($bytes).expect(stringify!($name)))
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
