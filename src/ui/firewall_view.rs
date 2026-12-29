use crate::core::models::{AppSnapshot, DropLogStatus};
use crate::guardian::ports_db::RiskLevel;
use crate::ui::theme::Palette;
use eframe::egui::{self, Color32, Margin, RichText, Stroke, StrokeKind};

pub fn draw_firewall_tab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    copied_until: &mut Option<f64>,
    p: &Palette,
) {
    let fw = &snap.firewall;

    // 1. Perfiles activos del Firewall
    ui.horizontal_wrapped(|ui| {
        for prof in &fw.profiles {
            let (accent, state_txt) = if prof.enabled {
                (p.accent_green, "ACTIVO")
            } else {
                (p.accent_red, "DESACTIVADO")
            };
            let policy = if prof.default_inbound_block {
                "Entrantes: Bloqueadas por defecto"
            } else {
                "Entrantes: Permitidas"
            };
            egui::Frame::new()
                .fill(p.row_alt)
                .stroke(Stroke::new(1.0, accent.linear_multiply(0.5)))
                .corner_radius(6.0)
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Perfil {}", prof.name)).strong().size(13.0));
                            ui.add_space(6.0);
                            fw_badge(ui, state_txt, accent);
                        });
                        ui.label(RichText::new(policy).size(11.0).color(p.text_secondary));
                    });
                });
        }
    });

    ui.add_space(4.0);
    ui.label(
        RichText::new(format!(
            "{} · {} reglas huérfanas detectadas",
            fw.platform_note, fw.orphan_rule_count
        ))
        .size(11.5)
        .color(p.text_muted),
    );
    ui.add_space(10.0);

    // 2. Dos columnas: Recomendaciones de Firewall (izq) + Intentos Bloqueados pfirewall.log (der)
    ui.columns(2, |cols| {
        // Columna izquierda: Recomendaciones
        cols[0].label(
            RichText::new(format!(
                "Recomendaciones de Firewall ({})",
                fw.recommendations.len()
            ))
            .size(13.5)
            .strong(),
        );
        cols[0].add_space(6.0);

        if fw.recommendations.is_empty() {
            cols[0].label(
                RichText::new("Sin recomendaciones críticas: tu configuración de firewall se ve limpia.")
                    .color(p.accent_green),
            );
        } else {
            let now_t = cols[0].input(|i| i.time);
            egui::ScrollArea::vertical()
                .id_salt("fw_recs_scroll")
                .show(&mut cols[0], |ui| {
                    for rec in &fw.recommendations {
                        let col = match rec.severity {
                            RiskLevel::Critical => p.accent_red,
                            RiskLevel::Warning => p.accent_amber,
                            _ => p.accent_blue,
                        };
                        egui::Frame::new()
                            .fill(p.surface_bg)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(5.0)
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    fw_badge(ui, rec.severity.label(), col);
                                    ui.label(RichText::new(&rec.title).strong().size(12.0));
                                });
                                ui.label(
                                    RichText::new(&rec.explanation)
                                        .size(11.5)
                                        .color(p.text_secondary),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if ui.small_button("Copiar comando").clicked() {
                                        ui.ctx().copy_text(rec.command.clone());
                                        *copied_until = Some(now_t + 2.0);
                                    }
                                    ui.label(
                                        RichText::new(&rec.command)
                                            .monospace()
                                            .size(10.5)
                                            .color(p.text_muted),
                                    );
                                });
                            });
                        ui.add_space(5.0);
                    }
                });
        }

        // Columna derecha: Intentos bloqueados (pfirewall.log / ufw.log)
        cols[1].label(
            RichText::new(format!(
                "Ataques / Escaneos Frenados por el Firewall ({})",
                snap.firewall_drops.len()
            ))
            .size(13.5)
            .strong(),
        );
        cols[1].add_space(6.0);

        match &snap.drop_log_status {
            DropLogStatus::Active { path } => {
                cols[1].label(
                    RichText::new(format!("Leyendo en vivo: {path}"))
                        .size(11.0)
                        .color(p.accent_green),
                );
                cols[1].add_space(4.0);
                if snap.firewall_drops.is_empty() {
                    cols[1].label(
                        RichText::new("Sin paquetes entrantes descartados recientemente.")
                            .color(p.text_muted),
                    );
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt("fw_drops_scroll")
                        .show(&mut cols[1], |ui| {
                            for d in &snap.firewall_drops {
                                egui::Frame::new()
                                    .fill(p.row_alt)
                                    .stroke(Stroke::new(1.0, p.border))
                                    .corner_radius(4.0)
                                    .inner_margin(Margin::same(6))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.horizontal(|ui| {
                                            fw_badge(ui, "DROP", p.accent_red);
                                            ui.label(
                                                RichText::new(format!(
                                                    "{} -> {} :{} ({})",
                                                    d.src_ip, d.protocol, d.dst_port, d.service_name
                                                ))
                                                .monospace()
                                                .size(11.5),
                                            );
                                        });
                                        let extra = d
                                            .remote_info
                                            .as_deref()
                                            .map(|i| format!(" · {i}"))
                                            .unwrap_or_default();
                                        ui.label(
                                            RichText::new(format!("{}{}", d.timestamp, extra))
                                                .size(10.5)
                                                .color(p.text_muted),
                                        );
                                    });
                                ui.add_space(4.0);
                            }
                        });
                }
            }
            DropLogStatus::FileNotFound { path } | DropLogStatus::PermissionDenied { path } => {
                let is_perm = matches!(snap.drop_log_status, DropLogStatus::PermissionDenied { .. });
                let enable_cmd = if cfg!(windows) {
                    "netsh advfirewall set allprofiles logging droppedconnections enable"
                } else {
                    "sudo ufw logging on"
                };
                let now_t = cols[1].input(|i| i.time);
                egui::Frame::new()
                    .fill(p.row_alt)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(6.0)
                    .inner_margin(Margin::same(12))
                    .show(&mut cols[1], |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new(if is_perm {
                                "Permisos insuficientes para leer el log del Firewall"
                            } else {
                                "Registro de paquetes bloqueados desactivado en el sistema"
                            })
                            .strong()
                            .size(12.5),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("Ruta esperada: {path}"))
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(if is_perm {
                                "El archivo existe, pero Windows restringe su lectura. Ejecutá RustNood como Administrador o otorgá permiso de lectura al archivo para ver ataques frenados en vivo."
                            } else {
                                "Windows no guarda los intentos bloqueados por defecto. Para activarlo, ejecutá en una terminal como Administrador:"
                            })
                            .size(11.5)
                            .color(p.text_secondary),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if ui.button("Copiar comando").clicked() {
                                ui.ctx().copy_text(enable_cmd.to_string());
                                *copied_until = Some(now_t + 2.0);
                            }
                            if copied_until.map(|t| now_t < t).unwrap_or(false) {
                                ui.label(RichText::new("Copiado ✓").color(p.accent_green).size(11.5));
                            }
                        });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(enable_cmd)
                                .monospace()
                                .size(11.0)
                                .color(p.accent_blue),
                        );
                    });
            }
        }
    });
}

fn fw_badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    let font = egui::FontId::proportional(10.0);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), color);
    let size = galley.size() + egui::vec2(8.0, 3.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter().rect_filled(rect, 3.0, color.linear_multiply(0.14));
    ui.painter().rect_stroke(
        rect,
        3.0,
        Stroke::new(0.8, color.linear_multiply(0.4)),
        StrokeKind::Inside,
    );
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text, font, color);
}
