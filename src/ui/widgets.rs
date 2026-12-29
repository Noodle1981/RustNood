use crate::guardian::ports_db::RiskLevel;
use crate::ui::charts::draw_mini_sparkline;
use crate::ui::theme::Palette;
use eframe::egui::{self, Color32, Margin, RichText, Stroke, StrokeKind};

pub fn risk_color(r: RiskLevel, p: &Palette) -> Color32 {
    match r {
        RiskLevel::Critical => p.accent_red,
        RiskLevel::Warning => p.accent_amber,
        RiskLevel::Info => p.accent_blue,
        RiskLevel::Safe => p.accent_green,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn perf_sidebar_card(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    metric: &str,
    series: &std::collections::VecDeque<f64>,
    max_val: f64,
    accent: Color32,
    selected: bool,
    p: &Palette,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 60.0), egui::Sense::click());

    if selected {
        ui.painter().rect_filled(rect, 4.0, p.card_selected);
    } else if resp.hovered() {
        ui.painter().rect_filled(rect, 4.0, p.card_hover);
    }

    let spark_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 8.0, rect.top() + 9.0),
        egui::vec2(62.0, 42.0),
    );
    let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(spark_rect));
    draw_mini_sparkline(&mut child_ui, spark_rect.size(), series, max_val, accent, p);

    let painter = ui.painter();
    let text_x = spark_rect.right() + 10.0;
    painter.text(
        egui::pos2(text_x, rect.top() + 17.0),
        egui::Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(13.5),
        p.text_primary,
    );
    painter.text(
        egui::pos2(text_x, rect.top() + 33.0),
        egui::Align2::LEFT_CENTER,
        truncate_chars(subtitle, 21),
        egui::FontId::proportional(11.0),
        p.text_secondary,
    );
    painter.text(
        egui::pos2(text_x, rect.top() + 47.0),
        egui::Align2::LEFT_CENTER,
        truncate_chars(metric, 22),
        egui::FontId::proportional(11.0),
        p.text_muted,
    );

    ui.add_space(4.0);
    resp.clicked()
}

pub fn kpi_block(ui: &mut egui::Ui, label: &str, value: &str, p: &Palette) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(11.5).color(p.text_secondary));
        ui.label(RichText::new(value).size(19.0).color(p.text_primary));
    });
}

pub fn spec_row(ui: &mut egui::Ui, key: &str, val: &str, p: &Palette) {
    ui.label(RichText::new(key).size(12.0).color(p.text_secondary));
    ui.label(RichText::new(val).size(12.0).color(p.text_primary));
    ui.end_row();
}

pub fn badge_pill(ui: &mut egui::Ui, text: &str, color: Color32, _p: &Palette) {
    let font = egui::FontId::proportional(10.2);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), color);
    let size = galley.size() + egui::vec2(9.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 3.0, color.linear_multiply(0.14));
    ui.painter().rect_stroke(
        rect,
        3.0,
        Stroke::new(0.8, color.linear_multiply(0.4)),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), egui::Align2::CENTER_CENTER, text, font, color);
}

pub fn settings_card(
    ui: &mut egui::Ui,
    title: &str,
    p: &Palette,
    content: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(p.row_alt)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(6.0)
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).size(13.5).strong().color(p.text_primary));
            ui.add_space(6.0);
            content(ui);
        });
}

pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
