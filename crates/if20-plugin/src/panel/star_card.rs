//! The star card uses the same 3840-wide face coordinates as the knobs and preset rail.
use super::{draw_text_5x7, draw_text_5x7_centered, fill_rrect, FaceRect, PanelRenderer};
use baseview::MouseCursor;
use plugin_kit_update::star::Scene;
use tiny_skia::{Color, Pixmap};

// Include the shadow and the largest scene when restoring the panel underneath.
pub(super) const DAMAGE: FaceRect = [2620, 44, 3808, 364];
const PROMPT: FaceRect = [2624, 48, 3792, 344];
const PRIMARY: FaceRect = [2664, 226, 3344, 310];
const SECONDARY: FaceRect = [3372, 226, 3752, 310];

fn bounds(scene: &Scene) -> Option<FaceRect> {
    match scene {
        Scene::Hidden => None,
        Scene::Prompt { .. } => Some(PROMPT),
        Scene::Starring { .. } => Some([3176, 48, 3792, 184]),
        Scene::Thanks { .. } => Some([2872, 48, 3792, 232]),
    }
}

fn contains([left, top, right, bottom]: FaceRect, [x, y]: [f32; 2]) -> bool {
    (left as f32..right as f32).contains(&x) && (top as f32..bottom as f32).contains(&y)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hit {
    Star,
    Dismiss,
    Card,
}

impl Hit {
    pub(crate) fn cursor(self) -> MouseCursor {
        match self {
            Self::Card => MouseCursor::Default,
            _ => MouseCursor::Hand,
        }
    }
}

impl PanelRenderer {
    pub(crate) fn set_star_scene(&mut self, scene: Scene) {
        if self.star_scene != scene {
            self.star_scene = scene;
            self.star_changed = true;
        }
    }

    pub(crate) fn star_visible(&self) -> bool {
        !matches!(self.star_scene, Scene::Hidden)
    }

    pub(crate) fn star_hit(&self, point: [f32; 2]) -> Option<Hit> {
        if !contains(bounds(&self.star_scene)?, point) {
            return None;
        }
        if matches!(self.star_scene, Scene::Prompt { .. }) {
            if contains(PRIMARY, point) {
                return Some(Hit::Star);
            }
            if contains(SECONDARY, point) {
                return Some(Hit::Dismiss);
            }
        }
        Some(Hit::Card)
    }
}

fn button(frame: &mut Pixmap, rect: FaceRect, text: &str, fill: Color, ink: Color) {
    let [x, y, r, b] = rect.map(|v| v as f32);
    fill_rrect(frame, x, y, r - x, b - y, 12., fill);
    draw_text_5x7_centered(frame, text, (x + r) * 0.5, (y + b) * 0.5, 4.5, ink);
}

// A small star in the panel display's dot matrix.
fn star(frame: &mut Pixmap, x: f32, y: f32, ink: Color) {
    for (i, row) in [
        0x020, 0x020, 0x070, 0x7ff, 0x3fe, 0x1fc, 0x0f8, 0x1dc, 0x108,
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..11 {
            if row & (1 << j) != 0 {
                fill_rrect(frame, x + j as f32 * 6., y + i as f32 * 6., 6., 6., 0., ink);
            }
        }
    }
}

pub(super) fn draw(
    frame: &mut Pixmap,
    scene: &Scene,
    accent: Option<[u8; 3]>,
    finish: Option<super::wave4::Finish>,
) {
    use super::wave4::paint;
    let Some(rect) = bounds(scene) else { return };
    let [x, y, r, b] = rect.map(|v| v as f32);
    let (w, h) = (r - x, b - y);
    let [red, green, blue] = finish.map(|f| f.lamp).or(accent).unwrap_or([255, 188, 84]);
    let ink = Color::from_rgba8(red, green, blue, 255);
    let dark = finish.map_or(Color::from_rgba8(14, 15, 18, 255), |f| paint(f.glass));
    let light = finish.map_or(Color::from_rgba8(240, 237, 226, 255), |f| paint(f.text));
    fill_rrect(
        frame,
        x + 8.,
        y + 12.,
        w,
        h,
        20.,
        Color::from_rgba8(0, 0, 0, 165),
    );
    fill_rrect(
        frame,
        x,
        y,
        w,
        h,
        20.,
        finish.map_or(ink, |f| paint(f.trim)),
    );
    fill_rrect(frame, x + 4., y + 4., w - 8., h - 8., 16., dark);
    star(frame, x + 40., y + 38., ink);
    let (title, body) = match scene {
        Scene::Hidden => return,
        Scene::Prompt {
            title,
            body,
            primary,
            secondary,
        } => {
            button(frame, PRIMARY, primary, ink, dark);
            button(
                frame,
                SECONDARY,
                secondary,
                finish.map_or(Color::from_rgba8(50, 52, 57, 255), |f| f.row(true)),
                light,
            );
            (title.as_str(), *body)
        }
        Scene::Starring { label } => (*label, ""),
        Scene::Thanks { title, body } => (*title, body.as_str()),
    };
    draw_text_5x7(frame, title, x + 136., y + 43., 6., w - 168., ink);
    draw_text_5x7(frame, body, x + 40., y + 112., 4.4, w - 80., light);
}
