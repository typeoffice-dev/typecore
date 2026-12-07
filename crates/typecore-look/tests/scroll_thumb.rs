//! A scroll area's thumb stays drawn at rest in the palette's thumb colour, as wide and as far
//! from the edge as the tokens set (PowerPoint 16.114's 도형 서식 pane, measured).

use egui::Theme;
use typecore_look::palette::Palette;
use typecore_look::style::scroll_style;
use typecore_look::tokens::scroll;

#[test]
fn the_thumb_at_rest_lays_the_ink_over_the_panel_as_the_thumb_colour() {
    for theme in [Theme::Light, Theme::Dark] {
        let p = Palette::of(theme);
        let s = scroll_style(theme);
        assert!(s.floating, "{theme:?}: the thumb floats over the content");
        assert!(
            s.dormant_handle_opacity > 0.0,
            "{theme:?}: the thumb shows at rest"
        );
        assert_eq!(s.bar_width, scroll::WIDTH);
        assert_eq!(s.floating_width, scroll::WIDTH);
        assert_eq!(s.bar_outer_margin, scroll::MARGIN);
        assert!(s.interact_handle_opacity >= s.dormant_handle_opacity);
        let a = s.dormant_handle_opacity;
        for (ink, panel, thumb) in [
            (p.ink.r(), p.panel.r(), p.scroll_thumb.r()),
            (p.ink.g(), p.panel.g(), p.scroll_thumb.g()),
            (p.ink.b(), p.panel.b(), p.scroll_thumb.b()),
        ] {
            let drawn = f32::from(panel) + a * (f32::from(ink) - f32::from(panel));
            assert!(
                (drawn - f32::from(thumb)).abs() <= 1.5,
                "{theme:?}: the thumb is drawn {drawn}, the palette holds {thumb}"
            );
        }
    }
}
