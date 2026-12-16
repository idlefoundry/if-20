use super::*;
use crate::params::Ms20Params;
use tests::DrawerFixture;
use wave4::hardware::key_rect;

fn mean(p: &PanelRenderer, screen: &mut [u32], width: u32, rect: FaceRect) -> f64 {
    let scale = 3840 / width;
    let h = (p.active_h() + scale / 2) / scale;
    p.blit_dirty_to_u32(&[rect], screen, width, h);
    let [x, y, r, b] = rect.map(|c| c / scale);
    let mut sum = 0u64;
    for row in y..b {
        for &px in &screen[(width * row + x) as usize..(width * row + r) as usize] {
            let [_, red, green, blue] = px.to_be_bytes();
            sum += 2126 * u64::from(red) + 7152 * u64::from(green) + 722 * u64::from(blue);
        }
    }
    sum as f64 / (f64::from((r - x) * (b - y)) * 10000.)
}

#[test]
fn every_held_key_changes_mean_luma_at_half_and_full_size() {
    let params = Ms20Params::default();
    let fx = DrawerFixture::new(&params);
    let mut p = PanelRenderer::new();
    let get = |id: &str| params.normalized_by_id(id);
    let mut screen = Vec::new();
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        p.motion.interval = Some(0.);
        let [x, y, r, b] = wave4::keys_tab(&p.output.manifest.bar);
        assert_eq!(
            p.hit_test((x + r) / 2., (y + b) / 2.),
            Some(HitTarget::TabKeys)
        );
        p.active_drawer = ActiveDrawer::Keys;
        for (i, [x, y, r, b]) in wave4::key_wheels(p.output_y as f32).into_iter().enumerate() {
            assert_eq!(
                p.hit_test((x + r) / 2., (y + b) / 2.),
                Some(HitTarget::Wheel(i))
            );
        }
        screen.resize((3840 * p.active_h()) as usize, 0);
        let mut input = fx.input();
        p.render(get, false, Default::default(), &input);
        let read = |p: &PanelRenderer, buf: &mut [u32], note| {
            [1920, 3840].map(|width| mean(p, buf, width, key_rect(note, p.output_y).0))
        };
        let idle: Vec<_> = (36..=84).map(|n| read(&p, &mut screen, n)).collect();
        let mut minimum = [[255f64; 2]; 2];
        for (note, rest) in (36..=84u8).zip(idle) {
            let (rect, sharp) = key_rect(note, p.output_y);
            let mut held = arp_contour::KeySet::default();
            held.0[usize::from(note / 64)] = 1 << (note % 64);
            input.arp_sequence.down = held;
            input.arp_sequence.keys = held;
            let damage = p.render_dirty(get, false, Default::default(), &input);
            assert!(damage.iter().any(|&d| rects_intersect(d, rect)));
            let pressed = read(&p, &mut screen, note);
            for i in 0..2 {
                let delta = if sharp {
                    pressed[i] - rest[i]
                } else {
                    rest[i] - pressed[i]
                };
                assert!(
                    delta.is_finite() && delta >= if sharp { 25. } else { 45. },
                    "{} note {note} at {} changed by {delta}",
                    theme.id,
                    1920 << i
                );
                let low = &mut minimum[usize::from(sharp)][i];
                *low = low.min(delta);
            }
        }
        println!("{} white {:?} black {:?}", theme.id, minimum[0], minimum[1]);
        let before = read(&p, &mut screen, 84);
        input.arp_sequence.down = Default::default();
        p.render_dirty(get, false, Default::default(), &input);
        let sustain = read(&p, &mut screen, 84);
        assert_ne!(before, sustain);
        input.arp_sequence.keys = Default::default();
        p.render_dirty(get, false, Default::default(), &input);
        assert_ne!(sustain, read(&p, &mut screen, 84));
        p.set_theme("default");
        assert_eq!(p.active_drawer, ActiveDrawer::Output);
    }
}
