use super::*;

fn center([x, y, r, b]: [f32; 4]) -> [f32; 2] {
    [(x + r) * 0.5, (y + b) * 0.5]
}

#[test]
fn animated_browser_has_one_save_target_and_no_orphan_footer() {
    let mut p = PanelRenderer::new();
    p.set_user_presets(
        (0..crate::output_panel::MENU_ROWS)
            .map(|i| UserPresetSummary {
                name: format!("Preset {i}"),
                ..Default::default()
            })
            .collect(),
    );
    p.preset_menu_open = true;
    for theme in wave4::THEMES {
        p.set_theme(theme.id);
        for drawer in [
            ActiveDrawer::Panel,
            ActiveDrawer::Output,
            ActiveDrawer::Lfo,
            ActiveDrawer::Arp,
        ] {
            p.active_drawer = drawer;
            let layout = p.preset_menu_layout();
            let hit = |rect| {
                let [x, y] = center(rect);
                p.hit_test(x, y)
            };
            assert_eq!(hit(p.rail_rects().save), Some(HitTarget::PresetSave));
            assert_eq!(
                hit(layout.save_footer_rect()),
                Some(HitTarget::UserPresetItem(layout.rows - 1)),
                "{} {drawer:?}",
                theme.id
            );
            assert_eq!(layout.max_user_scroll(layout.rows), 0);
        }
    }
}
