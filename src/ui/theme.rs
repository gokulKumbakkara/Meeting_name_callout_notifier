//! Custom visual theme for the application.
//!
//! Provides a polished dark-mode palette and a helper that applies it to an
//! [`egui::Context`].

use egui::{Color32, FontId, Rounding, Stroke, Style, Visuals};

// ─────────────────────────────────────────────────────────────────────────────
// Palette
// ─────────────────────────────────────────────────────────────────────────────

pub struct Palette;

impl Palette {
    // Backgrounds
    pub const BG_DARKEST:  Color32 = Color32::from_rgb(13,  17,  23);   // #0D1117
    pub const BG_DARK:     Color32 = Color32::from_rgb(22,  27,  34);   // #161B22
    pub const BG_PANEL:    Color32 = Color32::from_rgb(30,  36,  46);   // #1E242E
    pub const BG_INPUT:    Color32 = Color32::from_rgb(37,  44,  56);   // #252C38
    pub const BG_HOVER:    Color32 = Color32::from_rgb(48,  56,  70);   // #303846

    // Accent
    pub const ACCENT:      Color32 = Color32::from_rgb(88,  166, 255);  // #58A6FF  (GitHub blue)
    pub const ACCENT_DARK: Color32 = Color32::from_rgb(31,  111, 235);  // #1F6FEB

    // Status colours
    pub const SUCCESS:     Color32 = Color32::from_rgb(63,  185, 80);   // #3FB950
    pub const WARN:        Color32 = Color32::from_rgb(210, 153, 34);   // #D29922
    pub const ERROR:       Color32 = Color32::from_rgb(248, 81,  73);   // #F85149
    pub const INFO:        Color32 = Color32::from_rgb(139, 148, 158);  // #8B949E

    // Text
    pub const TEXT_PRIMARY:   Color32 = Color32::from_rgb(230, 237, 243); // #E6EDF3
    pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(125, 133, 144); // #7D8590
    pub const TEXT_MUTED:     Color32 = Color32::from_rgb(68,  77,  86);  // #444D56

    // Borders
    pub const BORDER:     Color32 = Color32::from_rgb(48,  54,  61);    // #30363D
    pub const BORDER_HL:  Color32 = Color32::from_rgb(88,  166, 255);   // accent
}

// ─────────────────────────────────────────────────────────────────────────────
// apply_theme
// ─────────────────────────────────────────────────────────────────────────────

/// Apply the custom dark theme to an egui context.
pub fn apply_theme(ctx: &egui::Context) {
    let mut style = Style::default();

    // ── Visuals ───────────────────────────────────────────────────────────────
    let mut vis = Visuals::dark();

    vis.override_text_color      = Some(Palette::TEXT_PRIMARY);
    vis.window_fill              = Palette::BG_DARK;
    vis.panel_fill               = Palette::BG_DARK;
    vis.extreme_bg_color         = Palette::BG_DARKEST;
    vis.faint_bg_color           = Palette::BG_PANEL;
    vis.code_bg_color            = Palette::BG_INPUT;

    vis.window_stroke            = Stroke::new(1.0, Palette::BORDER);

    // Widgets
    vis.widgets.noninteractive.bg_fill   = Palette::BG_PANEL;
    vis.widgets.noninteractive.fg_stroke = Stroke::new(1.0, Palette::TEXT_SECONDARY);
    vis.widgets.noninteractive.bg_stroke = Stroke::new(1.0, Palette::BORDER);
    vis.widgets.noninteractive.rounding  = Rounding::same(6.0);

    vis.widgets.inactive.bg_fill         = Palette::BG_INPUT;
    vis.widgets.inactive.fg_stroke       = Stroke::new(1.0, Palette::TEXT_PRIMARY);
    vis.widgets.inactive.bg_stroke       = Stroke::new(1.0, Palette::BORDER);
    vis.widgets.inactive.rounding        = Rounding::same(6.0);

    vis.widgets.hovered.bg_fill          = Palette::BG_HOVER;
    vis.widgets.hovered.fg_stroke        = Stroke::new(1.5, Palette::ACCENT);
    vis.widgets.hovered.bg_stroke        = Stroke::new(1.5, Palette::ACCENT);
    vis.widgets.hovered.rounding         = Rounding::same(6.0);

    vis.widgets.active.bg_fill           = Palette::ACCENT_DARK;
    vis.widgets.active.fg_stroke         = Stroke::new(1.5, Palette::TEXT_PRIMARY);
    vis.widgets.active.bg_stroke         = Stroke::new(1.5, Palette::ACCENT);
    vis.widgets.active.rounding          = Rounding::same(6.0);

    vis.selection.bg_fill                = Palette::ACCENT_DARK.linear_multiply(0.4);
    vis.selection.stroke                 = Stroke::new(1.0, Palette::ACCENT);

    vis.window_rounding                  = Rounding::same(8.0);
    vis.menu_rounding                    = Rounding::same(6.0);

    style.visuals = vis;

    // ── Spacing ───────────────────────────────────────────────────────────────
    style.spacing.item_spacing         = egui::vec2(10.0, 8.0);
    style.spacing.window_margin        = egui::Margin::same(16.0);
    style.spacing.button_padding       = egui::vec2(14.0, 7.0);
    style.spacing.indent               = 18.0;
    style.spacing.scroll.bar_width     = 8.0;

    ctx.set_style(style);

    // ── Typography ────────────────────────────────────────────────────────────
    // Use the built-in proportional fonts; just set sizes via TextStyle.

    use egui::TextStyle::*;
    let mut text_styles = std::collections::BTreeMap::new();
    text_styles.insert(Small,   FontId::proportional(11.0));
    text_styles.insert(Body,    FontId::proportional(14.0));
    text_styles.insert(Button,  FontId::proportional(14.0));
    text_styles.insert(Heading, FontId::proportional(20.0));
    text_styles.insert(Monospace, FontId::monospace(13.0));
    ctx.set_style(egui::Style {
        text_styles,
        ..ctx.style().as_ref().clone()
    });
}
