use eframe::egui::{self, Color32, FontId, Stroke, Visuals};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub chrome_bg: Color32,
    pub surface_bg: Color32,
    pub card_selected: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent_blue: Color32,
    pub accent_red: Color32,
    pub accent_green: Color32,
    pub accent_amber: Color32,
    pub accent_purple: Color32,
    pub grid_line: Color32,
    pub row_alt: Color32,
}

impl Palette {
    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            // Paleta Fluent Light fiel al Administrador de tareas de Windows 11
            ThemeMode::Light => Self {
                chrome_bg: Color32::from_rgb(243, 243, 243),
                surface_bg: Color32::from_rgb(255, 255, 255),
                card_selected: Color32::from_rgb(235, 235, 235),
                card_hover: Color32::from_rgb(244, 244, 244),
                border: Color32::from_rgb(229, 229, 229),
                text_primary: Color32::from_rgb(26, 26, 26),
                text_secondary: Color32::from_rgb(95, 95, 95),
                text_muted: Color32::from_rgb(130, 130, 130),
                accent_blue: Color32::from_rgb(0, 103, 192),
                accent_red: Color32::from_rgb(176, 48, 82),
                accent_green: Color32::from_rgb(16, 124, 16),
                accent_amber: Color32::from_rgb(186, 118, 0),
                accent_purple: Color32::from_rgb(122, 74, 178),
                grid_line: Color32::from_rgb(230, 238, 244),
                row_alt: Color32::from_rgb(249, 249, 249),
            },
            ThemeMode::Dark => Self {
                chrome_bg: Color32::from_rgb(32, 32, 32),
                surface_bg: Color32::from_rgb(40, 40, 40),
                card_selected: Color32::from_rgb(56, 56, 56),
                card_hover: Color32::from_rgb(48, 48, 48),
                border: Color32::from_rgb(64, 64, 64),
                text_primary: Color32::from_rgb(242, 242, 242),
                text_secondary: Color32::from_rgb(188, 188, 188),
                text_muted: Color32::from_rgb(142, 142, 142),
                accent_blue: Color32::from_rgb(76, 194, 255),
                accent_red: Color32::from_rgb(240, 96, 128),
                accent_green: Color32::from_rgb(108, 203, 95),
                accent_amber: Color32::from_rgb(242, 182, 50),
                accent_purple: Color32::from_rgb(182, 134, 232),
                grid_line: Color32::from_rgb(54, 62, 70),
                row_alt: Color32::from_rgb(45, 45, 45),
            },
        }
    }
}

pub fn apply_theme(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    let p = Palette::from_mode(mode);
    let mut visuals = match mode {
        ThemeMode::Light => Visuals::light(),
        ThemeMode::Dark => Visuals::dark(),
    };
    visuals.panel_fill = p.chrome_bg;
    visuals.window_fill = p.surface_bg;
    visuals.extreme_bg_color = p.surface_bg;
    visuals.faint_bg_color = p.row_alt;
    visuals.selection.bg_fill = p.accent_blue.linear_multiply(0.18);
    visuals.selection.stroke = Stroke::new(1.0, p.accent_blue);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.inactive.bg_fill = p.surface_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    visuals.widgets.hovered.bg_fill = p.card_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent_blue);
    visuals.widgets.active.bg_fill = p.card_selected;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent_blue);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(13.0));
    style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(12.5));
    style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(11.5));
    style.text_styles.insert(egui::TextStyle::Heading, FontId::proportional(18.0));
    style.text_styles.insert(egui::TextStyle::Monospace, FontId::monospace(12.0));
    ctx.set_global_style(style);

    p
}
