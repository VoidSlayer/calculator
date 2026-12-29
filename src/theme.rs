//! Themes: Dark (default), Vaporwave, AMOLED, Light.

use eframe::egui;
use eframe::egui::{Color32, Style, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Dark,
    Vaporwave,
    Amodal,
    Light,
}

impl Theme {
    pub const ALL: [Theme; 4] = [
        Theme::Dark,
        Theme::Vaporwave,
        Theme::Amodal,
        Theme::Light,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Dark => "Dark",
            Theme::Vaporwave => "Vaporwave",
            Theme::Amodal => "AMOLED",
            Theme::Light => "Light",
        }
    }

    /// Persistence-friendly representation (eframe storage is serde-based).
    pub fn as_u8(self) -> u8 {
        match self {
            Theme::Dark => 0,
            Theme::Vaporwave => 1,
            Theme::Amodal => 2,
            Theme::Light => 3,
        }
    }

    pub fn from_u8(v: u8) -> Theme {
        match v {
            1 => Theme::Vaporwave,
            2 => Theme::Amodal,
            3 => Theme::Light,
            _ => Theme::Dark,
        }
    }
}

/// All colors used by the app, per theme.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub gold: Color32,
    pub input_bg: Color32,
    pub btn: Color32,
    pub plot_bg: Color32,
    pub grid: Color32,
    pub axis: Color32,
    pub label: Color32,
    /// Colors for the three plottable functions, in plot order.
    pub curves: [Color32; 3],
}

impl Theme {
    pub fn palette(self) -> Palette {
        match self {
            Theme::Dark => Palette {
                bg: Color32::from_rgb(22, 24, 30),
                panel: Color32::from_rgb(28, 31, 38),
                text: Color32::from_rgb(228, 230, 236),
                muted: Color32::from_rgb(140, 145, 160),
                accent: Color32::from_rgb(86, 156, 255),
                accent2: Color32::from_rgb(120, 200, 255),
                good: Color32::from_rgb(80, 200, 130),
                bad: Color32::from_rgb(255, 100, 100),
                gold: Color32::from_rgb(240, 190, 90),
                input_bg: Color32::from_rgb(34, 37, 46),
                btn: Color32::from_rgb(40, 44, 54),
                plot_bg: Color32::from_rgb(16, 18, 24),
                grid: Color32::from_rgb(42, 46, 58),
                axis: Color32::from_rgb(96, 102, 124),
                label: Color32::from_rgb(150, 155, 170),
                curves: [
                    Color32::from_rgb(86, 156, 255),
                    Color32::from_rgb(255, 170, 90),
                    Color32::from_rgb(120, 220, 120),
                ],
            },
            Theme::Vaporwave => Palette {
                bg: Color32::from_rgb(28, 12, 48),
                panel: Color32::from_rgb(38, 18, 62),
                text: Color32::from_rgb(255, 240, 255),
                muted: Color32::from_rgb(190, 150, 220),
                accent: Color32::from_rgb(255, 113, 206),
                accent2: Color32::from_rgb(0, 255, 247),
                good: Color32::from_rgb(120, 255, 190),
                bad: Color32::from_rgb(255, 90, 120),
                gold: Color32::from_rgb(255, 215, 120),
                input_bg: Color32::from_rgb(46, 24, 74),
                btn: Color32::from_rgb(58, 30, 92),
                plot_bg: Color32::from_rgb(20, 8, 38),
                grid: Color32::from_rgb(90, 50, 140),
                axis: Color32::from_rgb(160, 110, 200),
                label: Color32::from_rgb(200, 160, 230),
                curves: [
                    Color32::from_rgb(255, 113, 206),
                    Color32::from_rgb(0, 255, 247),
                    Color32::from_rgb(255, 215, 120),
                ],
            },
            Theme::Amodal => Palette {
                bg: Color32::from_rgb(4, 4, 8),
                panel: Color32::from_rgb(10, 10, 16),
                text: Color32::from_rgb(240, 240, 245),
                muted: Color32::from_rgb(120, 120, 135),
                accent: Color32::from_rgb(0, 220, 255),
                accent2: Color32::from_rgb(255, 255, 255),
                good: Color32::from_rgb(0, 255, 140),
                bad: Color32::from_rgb(255, 80, 90),
                gold: Color32::from_rgb(255, 200, 60),
                input_bg: Color32::from_rgb(14, 14, 22),
                btn: Color32::from_rgb(20, 20, 30),
                plot_bg: Color32::from_rgb(2, 2, 4),
                grid: Color32::from_rgb(30, 30, 44),
                axis: Color32::from_rgb(80, 80, 100),
                label: Color32::from_rgb(130, 130, 150),
                curves: [
                    Color32::from_rgb(0, 220, 255),
                    Color32::from_rgb(255, 120, 220),
                    Color32::from_rgb(0, 255, 140),
                ],
            },
            Theme::Light => Palette {
                bg: Color32::from_rgb(244, 246, 250),
                panel: Color32::from_rgb(236, 239, 244),
                text: Color32::from_rgb(30, 34, 42),
                muted: Color32::from_rgb(110, 116, 128),
                accent: Color32::from_rgb(38, 100, 220),
                accent2: Color32::from_rgb(0, 150, 200),
                good: Color32::from_rgb(20, 150, 80),
                bad: Color32::from_rgb(210, 60, 60),
                gold: Color32::from_rgb(180, 130, 20),
                input_bg: Color32::from_rgb(255, 255, 255),
                btn: Color32::from_rgb(226, 230, 238),
                plot_bg: Color32::from_rgb(252, 253, 255),
                grid: Color32::from_rgb(222, 226, 234),
                axis: Color32::from_rgb(150, 156, 168),
                label: Color32::from_rgb(100, 106, 118),
                curves: [
                    Color32::from_rgb(38, 100, 220),
                    Color32::from_rgb(220, 120, 40),
                    Color32::from_rgb(20, 150, 80),
                ],
            },
        }
    }

    /// Apply this theme to the egui style.
    pub fn apply(self, style: &mut Style) {
        let p = self.palette();
        let dark = !matches!(self, Theme::Light);
        let mut v = if dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        v.window_fill = p.bg;
        v.panel_fill = p.panel;
        v.extreme_bg_color = p.input_bg;
        v.widgets.noninteractive.bg_fill = p.btn;
        v.widgets.noninteractive.bg_stroke = Default::default();
        v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.text);
        v.widgets.inactive.bg_fill = p.btn;
        v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, p.text);
        v.widgets.inactive.bg_stroke = Default::default();
        v.widgets.hovered.bg_fill = p.btn;
        v.widgets.hovered.weak_bg_fill = p.btn;
        v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, p.text);
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, p.accent);
        v.widgets.active.bg_fill = p.btn;
        v.widgets.active.fg_stroke = egui::Stroke::new(1.0, p.text);
        v.widgets.active.bg_stroke = egui::Stroke::new(1.5, p.accent);
        v.selection.bg_fill = p.accent.gamma_multiply(0.25);
        v.selection.stroke = egui::Stroke::new(1.0, p.accent);
        style.visuals = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(c: Color32) -> f64 {
        let (r, g, b) = (c.r(), c.g(), c.b());
        (0.2126 * r as f64 + 0.7152 * g as f64 + 0.0722 * b as f64) / 255.0
    }

    #[test]
    fn selection_bg_is_dimmed_accent_in_all_themes() {
        for t in Theme::ALL {
            let mut style = Style::default();
            t.apply(&mut style);
            let p = t.palette();
            // Selected tab / text selection uses the dimmed accent, not the full accent.
            assert_eq!(style.visuals.selection.bg_fill, p.accent.gamma_multiply(0.25));
            assert_ne!(style.visuals.selection.bg_fill, p.accent);
            // Accent-colored text (selection.stroke) must stay readable on the dimmed bg.
            assert!(luminance(style.visuals.selection.bg_fill) < luminance(p.accent));
        }
    }

    #[test]
    fn widget_fg_strokes_are_visible_in_all_themes() {
        // fg_stroke draws checkbox boxes, checkmarks, radio dots, slider handles.
        for t in Theme::ALL {
            let mut style = Style::default();
            t.apply(&mut style);
            let w = &style.visuals.widgets;
            assert!(w.noninteractive.fg_stroke.width >= 1.0);
            assert!(w.inactive.fg_stroke.width >= 1.0);
            assert!(w.hovered.fg_stroke.width >= 1.0);
            assert!(w.active.fg_stroke.width >= 1.0);
        }
    }

    #[test]
    fn tab_colors_have_contrast_in_all_themes() {
        // Inactive tab text (p.text on p.panel) and selected tab text
        // (accent on dimmed accent) must be distinguishable from their backgrounds.
        for t in Theme::ALL {
            let p = t.palette();
            assert!(luminance(p.text) != luminance(p.panel));
            let sel_bg = p.accent.gamma_multiply(0.25);
            assert!(luminance(p.accent) != luminance(sel_bg));
        }
    }
}
