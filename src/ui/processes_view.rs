use crate::core::models::{ActiveConnection, AppSnapshot, ConnDirection, ExposureKind, UiCommand};
use crate::guardian::ports_db::RiskLevel;
use crate::ui::theme::Palette;
use crate::ui::widgets::{badge_pill, risk_color, truncate_chars};
use eframe::egui::{self, Margin, RichText, Stroke};
use egui_extras::{Column, TableBuilder};
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnFilter {
    All,
    InternetRemote,
    ListeningLocal,
    InboundOnly,
    NewOnly,
}

pub struct ProcessesViewState {
    pub search_query: String,
    pub conn_filter: ConnFilter,
    pub group_processes: bool,
    pub hide_closed_conns: bool,
    pub expanded_groups: HashSet<String>,
}

impl ProcessesViewState {
    pub fn new(group_processes: bool, hide_closed_conns: bool) -> Self {
        Self {
            search_query: String::new(),
            conn_filter: ConnFilter::All,
            group_processes,
            hide_closed_conns,
            expanded_groups: HashSet::new(),
        }
    }
}

pub fn draw_processes_tab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    state: &mut ProcessesViewState,
    p: &Palette,
    send_cmd: &impl Fn(UiCommand),
) {
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.search_query)
                .hint_text("Filtrar por proceso, PID, IP, dominio o servicio...")
                .desired_width(250.0),
        );
        ui.add_space(4.0);
        for (filter, lbl) in [
            (ConnFilter::All, "Todas"),
            (ConnFilter::InternetRemote, "Conectadas a Internet"),
            (ConnFilter::ListeningLocal, "Puertos Abiertos"),
            (ConnFilter::InboundOnly, "Entrantes"),
            (ConnFilter::NewOnly, "Nuevos"),
        ] {
            if ui.selectable_label(state.conn_filter == filter, lbl).clicked() {
                state.conn_filter = filter;
            }
        }
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut state.group_processes, "Agrupar por nombre de proceso")
            .changed()
        {
            send_cmd(UiCommand::SaveSetting {
                key: "group_processes".to_string(),
                value: state.group_processes.to_string(),
            });
        }
        ui.add_space(10.0);
        if ui
            .checkbox(
                &mut state.hide_closed_conns,
                "Ocultar conexiones cerradas (TIME_WAIT / CLOSE_WAIT)",
            )
            .changed()
        {
            send_cmd(UiCommand::SaveSetting {
                key: "hide_closed_conns".to_string(),
                value: state.hide_closed_conns.to_string(),
            });
        }
    });

    ui.add_space(6.0);

    let query = state.search_query.trim().to_lowercase();
    let filtered: Vec<&ActiveConnection> = snap
        .connections
        .iter()
        .filter(|c| !state.hide_closed_conns || !c.is_closed_state())
        .filter(|c| match state.conn_filter {
            ConnFilter::All => true,
            ConnFilter::InternetRemote => {
                c.direction == ConnDirection::Outbound
                    || (c.direction == ConnDirection::Inbound && c.is_remote_public())
            }
            ConnFilter::ListeningLocal => c.direction == ConnDirection::Listening,
            ConnFilter::InboundOnly => c.direction == ConnDirection::Inbound,
            ConnFilter::NewOnly => c.is_new_process,
        })
        .filter(|c| {
            if query.is_empty() {
                return true;
            }
            c.process_name.to_lowercase().contains(&query)
                || c.local_addr.contains(&query)
                || c.remote_ip.contains(&query)
                || c.local_port.to_string().contains(&query)
                || c.remote_port.to_string().contains(&query)
                || c.service_name.to_lowercase().contains(&query)
                || c.remote_domain
                    .as_deref()
                    .map(|d| d.to_lowercase().contains(&query))
                    .unwrap_or(false)
                || c.remote_org
                    .as_deref()
                    .map(|o| o.to_lowercase().contains(&query))
                    .unwrap_or(false)
                || c.pid.map(|id| id.to_string().contains(&query)).unwrap_or(false)
        })
        .collect();

    if state.group_processes {
        draw_grouped_processes(ui, &filtered, &mut state.expanded_groups, p, send_cmd);
    } else {
        draw_flat_processes_table(ui, &filtered, p, send_cmd);
    }
}

fn draw_grouped_processes(
    ui: &mut egui::Ui,
    filtered: &[&ActiveConnection],
    expanded_groups: &mut HashSet<String>,
    p: &Palette,
    send_cmd: &impl Fn(UiCommand),
) {
    let mut groups: BTreeMap<String, Vec<&ActiveConnection>> = BTreeMap::new();
    for &conn in filtered {
        groups
            .entry(conn.process_name.clone())
            .or_default()
            .push(conn);
    }

    let mut ordered: Vec<(String, Vec<&ActiveConnection>)> = groups.into_iter().collect();
    ordered.sort_by(|(na, ca), (nb, cb)| {
        let max_risk = |list: &[&ActiveConnection]| {
            list.iter()
                .map(|c| c.risk_level)
                .max()
                .unwrap_or(RiskLevel::Safe)
        };
        let has_new = |list: &[&ActiveConnection]| list.iter().any(|c| c.is_new_process);
        has_new(cb)
            .cmp(&has_new(ca))
            .then_with(|| max_risk(cb).cmp(&max_risk(ca)))
            .then_with(|| cb.len().cmp(&ca.len()))
            .then_with(|| na.to_lowercase().cmp(&nb.to_lowercase()))
    });

    ui.label(
        RichText::new(format!(
            "{} procesos agrupados · {} conexiones visibles (clic en un proceso para desplegar detalles)",
            ordered.len(),
            filtered.len()
        ))
        .size(11.5)
        .color(p.text_muted),
    );
    ui.add_space(4.0);

    egui::ScrollArea::vertical()
        .id_salt("grouped_processes_scroll")
        .show(ui, |ui| {
            for (proc_name, conns) in ordered {
                let is_expanded = expanded_groups.contains(&proc_name);
                let pids: HashSet<u32> = conns.iter().filter_map(|c| c.pid).collect();
                let outbound_cnt = conns
                    .iter()
                    .filter(|c| c.direction == ConnDirection::Outbound)
                    .count();
                let inbound_cnt = conns
                    .iter()
                    .filter(|c| c.direction == ConnDirection::Inbound)
                    .count();
                let listen_cnt = conns
                    .iter()
                    .filter(|c| c.direction == ConnDirection::Listening)
                    .count();
                let worst_risk = conns
                    .iter()
                    .map(|c| c.risk_level)
                    .max()
                    .unwrap_or(RiskLevel::Safe);
                let any_new = conns.iter().any(|c| c.is_new_process);
                let all_trusted = conns.iter().all(|c| c.is_trusted);
                let sample = conns[0];

                egui::Frame::new()
                    .fill(if is_expanded { p.card_selected } else { p.row_alt })
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(4.0)
                    .inner_margin(Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let arrow = if is_expanded { "▼" } else { "▶" };
                            if ui
                                .selectable_label(
                                    false,
                                    RichText::new(format!("{arrow}  {proc_name}"))
                                        .strong()
                                        .size(12.5)
                                        .color(p.text_primary),
                                )
                                .on_hover_text(
                                    sample
                                        .process_path
                                        .as_deref()
                                        .unwrap_or("Proceso del sistema / sin ruta visible"),
                                )
                                .clicked()
                            {
                                if is_expanded {
                                    expanded_groups.remove(&proc_name);
                                } else {
                                    expanded_groups.insert(proc_name.clone());
                                }
                            }

                            ui.label(
                                RichText::new(format!(
                                    "{} sockets · {} PID(s)",
                                    conns.len(),
                                    pids.len().max(1)
                                ))
                                .size(11.0)
                                .color(p.text_secondary),
                            );

                            if outbound_cnt > 0 {
                                badge_pill(ui, &format!("➡ {outbound_cnt} sal."), p.accent_blue, p);
                            }
                            if inbound_cnt > 0 {
                                badge_pill(ui, &format!("⬅ {inbound_cnt} ent."), p.accent_red, p);
                            }
                            if listen_cnt > 0 {
                                badge_pill(ui, &format!("{listen_cnt} esc."), p.text_secondary, p);
                            }

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if any_new || !all_trusted {
                                    if ui.small_button("Confiar").clicked() {
                                        send_cmd(UiCommand::TrustProcess {
                                            process_key: sample.process_key(),
                                            process_name: sample.process_name.clone(),
                                            process_path: sample.process_path.clone(),
                                            sha256: sample.process_sha256.clone(),
                                        });
                                    }
                                } else {
                                    ui.label(
                                        RichText::new("✓ Confiable")
                                            .size(11.0)
                                            .color(p.accent_green),
                                    );
                                }

                                ui.add_space(6.0);
                                if any_new {
                                    badge_pill(ui, "NUEVO", p.accent_red, p);
                                } else {
                                    badge_pill(ui, worst_risk.label(), risk_color(worst_risk, p), p);
                                }
                            });
                        });

                        if is_expanded {
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(3.0);
                            egui::Grid::new(format!("proc_detail_{proc_name}"))
                                .num_columns(6)
                                .striped(true)
                                .spacing([12.0, 4.0])
                                .show(ui, |ui| {
                                    for hdr in [
                                        "Dirección",
                                        "Proto / Local",
                                        "Destino remoto / Dominio",
                                        "Servicio",
                                        "Estado",
                                        "Evaluación",
                                    ] {
                                        ui.label(
                                            RichText::new(hdr)
                                                .size(11.0)
                                                .strong()
                                                .color(p.text_secondary),
                                        );
                                    }
                                    ui.end_row();

                                    for conn in &conns {
                                        draw_direction_badge(ui, conn, p);
                                        ui.label(
                                            RichText::new(format!(
                                                "{} {}:{}",
                                                conn.protocol, conn.local_addr, conn.local_port
                                            ))
                                            .monospace()
                                            .size(11.0),
                                        );
                                        ui.label(
                                            RichText::new(format_remote_display(conn))
                                                .monospace()
                                                .size(11.0),
                                        )
                                        .on_hover_text(&conn.port_advice);
                                        ui.label(
                                            RichText::new(&conn.service_name)
                                                .size(11.0)
                                                .color(p.text_primary),
                                        );
                                        ui.label(
                                            RichText::new(&conn.state)
                                                .size(10.5)
                                                .color(p.text_muted),
                                        );
                                        draw_conn_eval_badge(ui, conn, p);
                                        ui.end_row();
                                    }
                                });
                        }
                    });
                ui.add_space(3.0);
            }
        });
}

fn draw_flat_processes_table(
    ui: &mut egui::Ui,
    filtered: &[&ActiveConnection],
    p: &Palette,
    send_cmd: &impl Fn(UiCommand),
) {
    let text_height = 24.0;
    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
        .column(Column::initial(150.0).at_least(100.0))
        .column(Column::initial(95.0).at_least(80.0))
        .column(Column::initial(125.0).at_least(90.0))
        .column(Column::initial(220.0).at_least(130.0))
        .column(Column::initial(125.0).at_least(85.0))
        .column(Column::initial(120.0).at_least(85.0))
        .column(Column::remainder().at_least(70.0))
        .header(25.0, |mut header| {
            for title in [
                "Proceso",
                "Dirección",
                "Local",
                "Remoto / Dominio / País",
                "Servicio",
                "Evaluación",
                "Acción",
            ] {
                header.col(|ui| {
                    ui.label(RichText::new(title).size(11.5).strong().color(p.text_secondary));
                });
            }
        })
        .body(|body| {
            body.rows(text_height, filtered.len(), |mut row| {
                let conn = filtered[row.index()];
                let tip = format!(
                    "PID: {:?}\nRuta: {}\nConsejo: {}",
                    conn.pid,
                    conn.process_path.as_deref().unwrap_or("Sin permisos / kernel"),
                    conn.port_advice
                );

                row.col(|ui| {
                    ui.label(RichText::new(&conn.process_name).size(12.0))
                        .on_hover_text(&tip);
                });
                row.col(|ui| draw_direction_badge(ui, conn, p));
                row.col(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} {}:{}",
                            conn.protocol, conn.local_addr, conn.local_port
                        ))
                        .monospace()
                        .size(11.0),
                    );
                });
                row.col(|ui| {
                    ui.label(
                        RichText::new(format_remote_display(conn))
                            .monospace()
                            .size(11.0),
                    );
                });
                row.col(|ui| {
                    ui.label(RichText::new(&conn.service_name).size(11.0));
                });
                row.col(|ui| draw_conn_eval_badge(ui, conn, p));
                row.col(|ui| {
                    if conn.is_new_process || !conn.is_trusted {
                        if ui.small_button("Confiar").clicked() {
                            send_cmd(UiCommand::TrustProcess {
                                process_key: conn.process_key(),
                                process_name: conn.process_name.clone(),
                                process_path: conn.process_path.clone(),
                                sha256: conn.process_sha256.clone(),
                            });
                        }
                    } else {
                        ui.label(RichText::new("✓").color(p.accent_green));
                    }
                });
            });
        });
}

fn draw_direction_badge(ui: &mut egui::Ui, conn: &ActiveConnection, p: &Palette) {
    let col = match conn.direction {
        ConnDirection::Inbound if conn.is_remote_public() => p.accent_red,
        ConnDirection::Inbound => p.accent_amber,
        ConnDirection::Outbound => p.accent_blue,
        ConnDirection::Listening => p.text_secondary,
        ConnDirection::Loopback => p.accent_green,
    };
    badge_pill(ui, conn.direction.label(), col, p);
}

fn draw_conn_eval_badge(ui: &mut egui::Ui, conn: &ActiveConnection, p: &Palette) {
    if conn.is_new_process {
        badge_pill(ui, "NUEVO", p.accent_red, p);
    } else if conn.firewall_protected {
        badge_pill(ui, "PROTEGIDO FW", p.accent_green, p);
    } else if conn.exposure == ExposureKind::ExposedAllInterfaces
        && conn.risk_level >= RiskLevel::Warning
    {
        badge_pill(ui, conn.risk_level.label(), risk_color(conn.risk_level, p), p);
    } else if conn.exposure == ExposureKind::LocalOnly {
        badge_pill(ui, "LOCAL", p.accent_green, p);
    } else {
        badge_pill(ui, conn.risk_level.label(), risk_color(conn.risk_level, p), p);
    }
}

fn format_remote_display(conn: &ActiveConnection) -> String {
    if conn.remote_port == 0
        && (conn.remote_ip == "*" || conn.remote_ip == "0.0.0.0" || conn.remote_ip == "::")
    {
        return "—".to_string();
    }
    let base = if conn.remote_port > 0 {
        format!("{}:{}", conn.remote_ip, conn.remote_port)
    } else {
        conn.remote_ip.clone()
    };
    let mut extras = Vec::new();
    if let Some(ref dom) = conn.remote_domain {
        extras.push(truncate_chars(dom, 24));
    }
    match (&conn.remote_country, &conn.remote_org) {
        (Some(cc), Some(org)) => extras.push(format!("{cc} - {}", truncate_chars(org, 18))),
        (Some(cc), None) => extras.push(cc.clone()),
        (None, Some(org)) => extras.push(truncate_chars(org, 20)),
        _ => {}
    }
    if extras.is_empty() {
        base
    } else {
        format!("{base} ({})", extras.join(" · "))
    }
}
