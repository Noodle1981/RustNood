use crate::agent_bridge::schema::{SecurityEvent, Severity};
use crate::core::models::AppSnapshot;
use crate::ui::theme::Palette;
use crate::ui::widgets::badge_pill;
use eframe::egui::{self, Margin, RichText, Stroke};

pub fn draw_alerts_tab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    selected_event_id: &mut Option<String>,
    copied_feedback_until: &mut Option<f64>,
    p: &Palette,
) {
    if selected_event_id.is_none() {
        if let Some(first) = snap.events.first() {
            *selected_event_id = Some(first.event_id.clone());
        }
    }

    let selected_ev: Option<&SecurityEvent> = selected_event_id
        .as_deref()
        .and_then(|id| snap.events.iter().find(|e| e.event_id == id))
        .or_else(|| snap.events.first());

    ui.columns(2, |cols| {
        cols[0].label(
            RichText::new(format!("Eventos de seguridad deduplicados ({})", snap.events.len()))
                .size(13.5)
                .strong(),
        );
        cols[0].add_space(4.0);

        if snap.events.is_empty() {
            cols[0].label(
                RichText::new("Sin alertas por el momento. RustNood sigue vigilando de forma pasiva.")
                    .color(p.text_muted),
            );
        } else {
            egui::ScrollArea::vertical()
                .id_salt("alerts_list")
                .show(&mut cols[0], |ui| {
                    for ev in &snap.events {
                        let is_sel = selected_event_id.as_deref() == Some(ev.event_id.as_str());
                        let sev_color = match ev.severity {
                            Severity::Critical => p.accent_red,
                            Severity::Warning => p.accent_amber,
                            Severity::Info => p.accent_blue,
                        };
                        let bg = if is_sel { p.card_selected } else { p.surface_bg };
                        let frame = egui::Frame::new()
                            .fill(bg)
                            .stroke(Stroke::new(1.0, if is_sel { p.accent_blue } else { p.border }))
                            .corner_radius(4.0)
                            .inner_margin(Margin::same(8));
                        let resp = frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                badge_pill(ui, ev.severity.label(), sev_color, p);
                                ui.label(RichText::new(ev.event_kind.label()).strong().size(12.5));
                                if ev.occurrences > 1 {
                                    badge_pill(ui, &format!("x{}", ev.occurrences), p.text_secondary, p);
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(ev.timestamp.format("%H:%M:%S").to_string())
                                            .monospace()
                                            .size(11.0)
                                            .color(p.text_muted),
                                    );
                                });
                            });
                            ui.label(RichText::new(&ev.reason).size(12.0).color(p.text_primary));
                            if let Some(ref adv) = ev.advice {
                                ui.label(RichText::new(adv).size(11.0).color(p.text_secondary));
                            }
                        });
                        if resp.response.interact(egui::Sense::click()).clicked() {
                            *selected_event_id = Some(ev.event_id.clone());
                        }
                        ui.add_space(4.0);
                    }
                });
        }

        cols[1].label(
            RichText::new("Inspector Agente IA (Contrato agent_bridge)")
                .size(13.5)
                .strong(),
        );
        cols[1].add_space(4.0);

        if let Some(ev) = selected_ev {
            let pretty = serde_json::to_string_pretty(ev).unwrap_or_default();
            let now_t = cols[1].input(|i| i.time);
            cols[1].horizontal(|ui| {
                if ui.button("Copiar JSON").clicked() {
                    ui.ctx().copy_text(pretty.clone());
                    *copied_feedback_until = Some(now_t + 2.0);
                }
                if copied_feedback_until.map(|t| now_t < t).unwrap_or(false) {
                    ui.label(RichText::new("Copiado ✓").color(p.accent_green).size(12.0));
                }
            });
            cols[1].add_space(4.0);
            egui::Frame::new()
                .fill(p.row_alt)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(4.0)
                .inner_margin(Margin::same(8))
                .show(&mut cols[1], |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("json_preview")
                        .max_height(280.0)
                        .show(ui, |ui| {
                            ui.label(RichText::new(pretty).monospace().size(11.2));
                        });
                });
        } else {
            cols[1].label(
                RichText::new("Seleccioná un evento de la izquierda para inspeccionar su JSON.")
                    .color(p.text_muted),
            );
        }
    });
}
