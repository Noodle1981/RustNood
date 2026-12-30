use crate::core::models::{AppSnapshot, DropLogStatus};
use crate::guardian::firewall_advisor::FirewallRuleInfo;
use crate::guardian::ports_db::RiskLevel;
use crate::ui::theme::Palette;
use crate::ui::widgets::{badge_pill, truncate_chars};
use eframe::egui::{self, Margin, RichText, Stroke};
use egui_extras::{Column, TableBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FwSubTab {
    #[default]
    Rules,
    Recommendations,
    Drops,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FwRuleFilter {
    #[default]
    All,
    Allowed,
    Blocked,
    Inbound,
    Outbound,
}

pub struct FirewallViewState {
    pub sub_tab: FwSubTab,
    pub search: String,
    pub filter: FwRuleFilter,
    pub active_only: bool,
}

impl Default for FirewallViewState {
    fn default() -> Self {
        Self {
            sub_tab: FwSubTab::Rules,
            search: String::new(),
            filter: FwRuleFilter::All,
            active_only: true,
        }
    }
}

pub fn draw_firewall_tab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    state: &mut FirewallViewState,
    copied_until: &mut Option<f64>,
    p: &Palette,
) {
    let fw = &snap.firewall;
    let allowed_cnt = fw.all_rules.iter().filter(|r| r.active && r.is_allow).count();
    let blocked_cnt = fw.all_rules.iter().filter(|r| r.active && !r.is_allow).count();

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
                .inner_margin(Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!("Perfil {}", prof.name))
                                    .strong()
                                    .size(12.5),
                            );
                            ui.add_space(4.0);
                            badge_pill(ui, state_txt, accent, p);
                        });
                        ui.label(RichText::new(policy).size(10.8).color(p.text_secondary));
                    });
                });
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            badge_pill(ui, &format!("✖ {blocked_cnt} denegadas"), p.accent_red, p);
            badge_pill(ui, &format!("✔ {allowed_cnt} permitidas"), p.accent_green, p);
        });
    });

    ui.add_space(10.0);

    // 2. Sub-pestañas separadas con espacio completo
    ui.horizontal(|ui| {
        let rules_lbl = format!("Reglas del Firewall ({})", fw.all_rules.len());
        let recs_lbl = format!("Sugerencias de limpieza ({})", fw.recommendations.len());
        let drops_lbl = format!("Intentos bloqueados ({})", snap.firewall_drops.len());

        for (tab, lbl) in [
            (FwSubTab::Rules, rules_lbl),
            (FwSubTab::Recommendations, recs_lbl),
            (FwSubTab::Drops, drops_lbl),
        ] {
            let selected = state.sub_tab == tab;
            if ui
                .selectable_label(
                    selected,
                    RichText::new(lbl).size(12.5).strong().color(if selected {
                        p.accent_blue
                    } else {
                        p.text_secondary
                    }),
                )
                .clicked()
            {
                state.sub_tab = tab;
            }
            ui.add_space(6.0);
        }
    });

    ui.separator();
    ui.add_space(6.0);

    match state.sub_tab {
        FwSubTab::Rules => draw_rules_subtab(ui, snap, state, p),
        FwSubTab::Recommendations => draw_recommendations_subtab(ui, snap, copied_until, p),
        FwSubTab::Drops => draw_drops_subtab(ui, snap, copied_until, p),
    }
}

fn draw_rules_subtab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    state: &mut FirewallViewState,
    p: &Palette,
) {
    let fw = &snap.firewall;

    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.search)
                .hint_text("Buscar programa, regla o puerto...")
                .desired_width(230.0),
        );
        ui.add_space(4.0);
        for (flt, lbl) in [
            (FwRuleFilter::All, "Todas"),
            (FwRuleFilter::Allowed, "Permitidas"),
            (FwRuleFilter::Blocked, "Denegadas"),
            (FwRuleFilter::Inbound, "Entrantes"),
            (FwRuleFilter::Outbound, "Salientes"),
        ] {
            if ui.selectable_label(state.filter == flt, lbl).clicked() {
                state.filter = flt;
            }
        }
        ui.add_space(6.0);
        ui.checkbox(&mut state.active_only, "Solo activas");
    });

    let q = state.search.trim().to_lowercase();
    let filtered: Vec<&FirewallRuleInfo> = fw
        .all_rules
        .iter()
        .filter(|r| !state.active_only || r.active)
        .filter(|r| match state.filter {
            FwRuleFilter::All => true,
            FwRuleFilter::Allowed => r.is_allow,
            FwRuleFilter::Blocked => !r.is_allow,
            FwRuleFilter::Inbound => r.is_inbound,
            FwRuleFilter::Outbound => !r.is_inbound,
        })
        .filter(|r| {
            if q.is_empty() {
                return true;
            }
            r.name.to_lowercase().contains(&q)
                || r.app_path
                    .as_deref()
                    .map(|a| a.to_lowercase().contains(&q))
                    .unwrap_or(false)
                || r.local_port
                    .as_deref()
                    .map(|lp| lp.to_lowercase().contains(&q))
                    .unwrap_or(false)
                || r.protocol.to_lowercase().contains(&q)
        })
        .collect();

    ui.add_space(4.0);
    ui.label(
        RichText::new(format!(
            "Mostrando {} de {} reglas ({} huérfanas) · {}",
            filtered.len(),
            fw.all_rules.len(),
            fw.orphan_rule_count,
            fw.platform_note
        ))
        .size(11.0)
        .color(p.text_muted),
    );
    ui.add_space(4.0);

    TableBuilder::new(ui)
        .id_salt("fw_rules_table")
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(95.0).at_least(80.0))
        .column(Column::initial(95.0).at_least(80.0))
        .column(Column::initial(220.0).at_least(130.0))
        .column(Column::initial(160.0).at_least(100.0))
        .column(Column::initial(100.0).at_least(75.0))
        .column(Column::remainder().at_least(70.0))
        .header(24.0, |mut header| {
            for h in [
                "Acción",
                "Dirección",
                "Regla de Firewall",
                "Programa (.exe)",
                "Proto / Puerto",
                "Estado",
            ] {
                header.col(|ui| {
                    ui.label(RichText::new(h).size(11.5).strong().color(p.text_secondary));
                });
            }
        })
        .body(|body| {
            body.rows(24.0, filtered.len(), |mut row| {
                let rule = filtered[row.index()];
                let app_short = rule
                    .app_path
                    .as_deref()
                    .and_then(|s| s.rsplit(['\\', '/']).next())
                    .unwrap_or("Cualquier programa");

                row.col(|ui| {
                    if rule.is_allow {
                        badge_pill(ui, "✔ PERMITIDO", p.accent_green, p);
                    } else {
                        badge_pill(ui, "✖ DENEGADO", p.accent_red, p);
                    }
                });
                row.col(|ui| {
                    if rule.is_inbound {
                        badge_pill(ui, "⬅ ENTRANTE", p.accent_amber, p);
                    } else {
                        badge_pill(ui, "➡ SALIENTE", p.accent_blue, p);
                    }
                });
                row.col(|ui| {
                    ui.label(RichText::new(truncate_chars(&rule.name, 34)).size(11.5))
                        .on_hover_text(&rule.name);
                });
                row.col(|ui| {
                    let lbl = ui.label(
                        RichText::new(truncate_chars(app_short, 24))
                            .monospace()
                            .size(11.0)
                            .color(p.text_secondary),
                    );
                    if let Some(ref full) = rule.app_path {
                        lbl.on_hover_text(full);
                    }
                });
                row.col(|ui| {
                    let port = rule.local_port.as_deref().unwrap_or("*");
                    ui.label(
                        RichText::new(format!("{} {}", rule.protocol, port))
                            .monospace()
                            .size(11.0),
                    );
                });
                row.col(|ui| {
                    if !rule.active {
                        badge_pill(ui, "INACTIVA", p.text_muted, p);
                    } else if rule.is_orphan {
                        badge_pill(ui, "HUÉRFANA", p.accent_amber, p);
                    } else {
                        badge_pill(ui, "ACTIVA", p.accent_blue, p);
                    }
                });
            });
        });
}

fn draw_recommendations_subtab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    copied_until: &mut Option<f64>,
    p: &Palette,
) {
    let fw = &snap.firewall;
    let now_t = ui.input(|i| i.time);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Sugerencias de solo lectura: RustNood nunca modifica tu Firewall automáticamente.")
                .size(11.5)
                .color(p.text_secondary),
        );
        if copied_until.map(|t| now_t < t).unwrap_or(false) {
            ui.label(RichText::new("Comando copiado ✓").color(p.accent_green).size(11.5));
        }
    });
    ui.add_space(6.0);

    if fw.recommendations.is_empty() {
        ui.label(
            RichText::new("Sin sugerencias pendientes: tu configuración de Firewall se ve limpia.")
                .color(p.accent_green),
        );
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("fw_recs_full_scroll")
        .show(ui, |ui| {
            for rec in &fw.recommendations {
                let col = match rec.severity {
                    RiskLevel::Critical => p.accent_red,
                    RiskLevel::Warning => p.accent_amber,
                    _ => p.accent_blue,
                };
                egui::Frame::new()
                    .fill(p.row_alt)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(5.0)
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            badge_pill(ui, rec.severity.label(), col, p);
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
                                    .size(10.8)
                                    .color(p.text_muted),
                            );
                        });
                    });
                ui.add_space(5.0);
            }
        });
}

fn draw_drops_subtab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    copied_until: &mut Option<f64>,
    p: &Palette,
) {
    let now_t = ui.input(|i| i.time);
    match &snap.drop_log_status {
        DropLogStatus::Active { path } => {
            ui.label(
                RichText::new(format!("Leyendo en vivo: {path}"))
                    .size(11.5)
                    .color(p.accent_green),
            );
            ui.add_space(6.0);
            if snap.firewall_drops.is_empty() {
                ui.label(
                    RichText::new("Sin paquetes entrantes descartados recientemente.")
                        .color(p.text_muted),
                );
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("fw_drops_full_scroll")
                    .show(ui, |ui| {
                        for d in &snap.firewall_drops {
                            egui::Frame::new()
                                .fill(p.row_alt)
                                .stroke(Stroke::new(1.0, p.border))
                                .corner_radius(4.0)
                                .inner_margin(Margin::same(6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        badge_pill(ui, "DROP", p.accent_red, p);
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
            egui::Frame::new()
                .fill(p.row_alt)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(6.0)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new(if is_perm {
                            "Permisos insuficientes para leer el log del Firewall"
                        } else {
                            "Registro de paquetes bloqueados desactivado en Windows"
                        })
                        .strong()
                        .size(13.0),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Ruta esperada: {path}"))
                            .monospace()
                            .size(11.0)
                            .color(p.text_muted),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(if is_perm {
                            "El archivo existe pero Windows restringe su lectura. Ejecutá RustNood como Administrador para ver ataques bloqueados en vivo."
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
}
