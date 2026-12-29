use crate::agent_bridge::schema::{SecurityEvent, Severity};
use crate::core::models::{
    format_rate_bps, format_uptime, ActiveConnection, AppSnapshot, ConnDirection, ExposureKind,
    SecurityStatus, UiCommand,
};
use crate::guardian::ports_db::RiskLevel;
use crate::ui::charts::{draw_mini_sparkline, draw_taskmgr_chart, nice_scale_max};
use crate::ui::firewall_view::draw_firewall_tab;
use crate::ui::icons::{draw_nav_icon, NavIcon};
use crate::ui::lan_view::{draw_lan_tab, LanViewState};
use crate::ui::theme::{apply_theme, Palette, ThemeMode};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, StrokeKind};
use egui_extras::{Column, TableBuilder};
use std::collections::{BTreeMap, HashSet};
use std::time::Duration;
use tokio::sync::{mpsc, watch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NavTab {
    Processes,
    Performance,
    Lan,
    Firewall,
    Alerts,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PerfCard {
    Network,
    Latency,
    Connections,
    ExposedPorts,
    Alerts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ConnFilter {
    All,
    InternetRemote,
    ListeningLocal,
    InboundOnly,
    NewOnly,
}

#[derive(Clone, Debug)]
pub struct InitialUiPrefs {
    pub dark_theme: bool,
    pub group_processes: bool,
    pub hide_closed_conns: bool,
}

impl Default for InitialUiPrefs {
    fn default() -> Self {
        Self {
            dark_theme: false,
            group_processes: true,
            hide_closed_conns: true,
        }
    }
}

pub struct RustNoodApp {
    rx: watch::Receiver<AppSnapshot>,
    tx: mpsc::Sender<UiCommand>,
    theme_mode: ThemeMode,
    nav_expanded: bool,
    active_tab: NavTab,
    active_perf_card: PerfCard,
    search_query: String,
    conn_filter: ConnFilter,
    group_processes: bool,
    hide_closed_conns: bool,
    expanded_groups: HashSet<String>,
    lan_state: LanViewState,
    selected_event_id: Option<String>,
    exfil_threshold_draft: f64,
    exfil_sustain_draft: u64,
    draft_synced: bool,
    copied_feedback_until: Option<f64>,
}

impl RustNoodApp {
    pub fn new(
        rx: watch::Receiver<AppSnapshot>,
        tx: mpsc::Sender<UiCommand>,
        prefs: InitialUiPrefs,
    ) -> Self {
        Self {
            rx,
            tx,
            theme_mode: if prefs.dark_theme {
                ThemeMode::Dark
            } else {
                ThemeMode::Light
            },
            nav_expanded: false,
            active_tab: NavTab::Performance,
            active_perf_card: PerfCard::Network,
            search_query: String::new(),
            conn_filter: ConnFilter::All,
            group_processes: prefs.group_processes,
            hide_closed_conns: prefs.hide_closed_conns,
            expanded_groups: HashSet::new(),
            lan_state: LanViewState::default(),
            selected_event_id: None,
            exfil_threshold_draft: 2048.0,
            exfil_sustain_draft: 10,
            draft_synced: false,
            copied_feedback_until: None,
        }
    }

    fn send_cmd(&self, cmd: UiCommand) {
        let _ = self.tx.try_send(cmd);
    }

    fn draw_nav_rail(&mut self, ui: &mut egui::Ui, snap: &AppSnapshot, p: &Palette) {
        let rail_w = if self.nav_expanded { 196.0 } else { 48.0 };

        egui::Panel::left("nav_rail")
            .exact_size(rail_w)
            .resizable(false)
            .frame(egui::Frame::new().fill(p.chrome_bg).inner_margin(Margin::symmetric(4, 6)))
            .show(ui, |ui| {
                if self.rail_button(ui, NavIcon::Hamburger, "RustNood", false, p) {
                    self.nav_expanded = !self.nav_expanded;
                }
                ui.add_space(6.0);

                if self.rail_button(
                    ui,
                    NavIcon::Processes,
                    "Procesos y red",
                    self.active_tab == NavTab::Processes,
                    p,
                ) {
                    self.active_tab = NavTab::Processes;
                }
                if self.rail_button(
                    ui,
                    NavIcon::Performance,
                    "Rendimiento",
                    self.active_tab == NavTab::Performance,
                    p,
                ) {
                    self.active_tab = NavTab::Performance;
                }
                let lan_online = snap.lan.devices.iter().filter(|d| d.online).count();
                let lan_label = if lan_online == 0 {
                    "Red Local (LAN)".to_string()
                } else {
                    format!("Red Local ({lan_online})")
                };
                if self.rail_button(
                    ui,
                    NavIcon::Lan,
                    &lan_label,
                    self.active_tab == NavTab::Lan,
                    p,
                ) {
                    self.active_tab = NavTab::Lan;
                }
                let fw_label = if snap.firewall.recommendations.is_empty() {
                    "Firewall".to_string()
                } else {
                    format!("Firewall ({})", snap.firewall.recommendations.len())
                };
                if self.rail_button(
                    ui,
                    NavIcon::Firewall,
                    &fw_label,
                    self.active_tab == NavTab::Firewall,
                    p,
                ) {
                    self.active_tab = NavTab::Firewall;
                }
                let alert_label = if snap.events.is_empty() {
                    "Alertas".to_string()
                } else {
                    format!("Alertas ({})", snap.events.len())
                };
                if self.rail_button(
                    ui,
                    NavIcon::Shield,
                    &alert_label,
                    self.active_tab == NavTab::Alerts,
                    p,
                ) {
                    self.active_tab = NavTab::Alerts;
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.add_space(4.0);
                    if self.rail_button(
                        ui,
                        NavIcon::Settings,
                        "Configuración",
                        self.active_tab == NavTab::Settings,
                        p,
                    ) {
                        self.active_tab = NavTab::Settings;
                    }
                });
            });
    }

    fn rail_button(
        &self,
        ui: &mut egui::Ui,
        icon: NavIcon,
        label: &str,
        selected: bool,
        p: &Palette,
    ) -> bool {
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 38.0), egui::Sense::click());
        let painter = ui.painter();

        if selected {
            painter.rect_filled(rect, 5.0, p.card_selected);
            let pill = egui::Rect::from_min_size(
                egui::pos2(rect.left() + 1.0, rect.center().y - 9.0),
                egui::vec2(3.0, 18.0),
            );
            painter.rect_filled(pill, 2.0, p.accent_blue);
        } else if resp.hovered() {
            painter.rect_filled(rect, 5.0, p.card_hover);
        }

        let icon_color = if selected { p.accent_blue } else { p.text_primary };
        let icon_rect = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 6.0, rect.top() + 5.0),
            egui::vec2(28.0, 28.0),
        );
        draw_nav_icon(painter, icon_rect, icon, icon_color);

        if self.nav_expanded {
            painter.text(
                egui::pos2(icon_rect.right() + 6.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(13.0),
                if selected { p.text_primary } else { p.text_secondary },
            );
        } else {
            resp.clone().on_hover_text(label);
        }

        resp.clicked()
    }

    fn draw_header_bar(&mut self, ui: &mut egui::Ui, snap: &AppSnapshot, p: &Palette) {
        let title = match self.active_tab {
            NavTab::Processes => "Procesos y conexiones",
            NavTab::Performance => "Rendimiento",
            NavTab::Lan => "Red Local (LAN) y Topología",
            NavTab::Firewall => "Auditor de Firewall",
            NavTab::Alerts => "Alertas del Guardián",
            NavTab::Settings => "Configuración",
        };

        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(18.0).strong().color(p.text_primary));
            ui.add_space(12.0);

            let (dot_color, status_text) = match snap.status {
                SecurityStatus::Protected => (p.accent_green, "Protegido"),
                SecurityStatus::Attention => (p.accent_amber, "Atención"),
                SecurityStatus::Alert => (p.accent_red, "Alerta activa"),
            };
            let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().circle_filled(dot_rect.center(), 4.5, dot_color);
            ui.label(RichText::new(status_text).size(12.0).color(dot_color));

            if snap.strict_mode {
                ui.add_space(6.0);
                badge_pill(ui, "100% PASIVO", p.accent_blue, p);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let pause_lbl = if snap.paused { "Reanudar" } else { "Pausar" };
                if ui.button(pause_lbl).clicked() {
                    self.send_cmd(UiCommand::SetPaused(!snap.paused));
                }

                let lat_str = snap
                    .network
                    .latency_ms
                    .map(|ms| format!("{:.0} ms", ms))
                    .unwrap_or_else(|| "—".to_string());
                ui.label(
                    RichText::new(format!(
                        "↓ {}   ↑ {}   Ping {}",
                        format_rate_bps(snap.network.download_bps),
                        format_rate_bps(snap.network.upload_bps),
                        lat_str
                    ))
                    .monospace()
                    .size(11.5)
                    .color(p.text_secondary),
                );
            });
        });
    }

    fn draw_performance_tab(&mut self, ui: &mut egui::Ui, snap: &AppSnapshot, p: &Palette) {
        let rx_max = nice_scale_max(&snap.history.rx_kbps, Some(&snap.history.tx_kbps), 100.0);
        let lat_max = nice_scale_max(&snap.history.latency_ms, None, 100.0);
        let conn_max = nice_scale_max(&snap.history.active_connections, None, 50.0);
        let exp_max = nice_scale_max(&snap.history.exposed_ports, None, 10.0);
        let alert_max = nice_scale_max(&snap.history.alert_count, None, 10.0);

        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(214.0);
                let net_sub = format!(
                    "E: {}  R: {}",
                    format_rate_bps(snap.network.upload_bps),
                    format_rate_bps(snap.network.download_bps)
                );
                if perf_sidebar_card(
                    ui,
                    &snap.network.interface_type,
                    &snap.network.interface_name,
                    &net_sub,
                    &snap.history.rx_kbps,
                    rx_max,
                    p.accent_red,
                    self.active_perf_card == PerfCard::Network,
                    p,
                ) {
                    self.active_perf_card = PerfCard::Network;
                }

                let lat_val = snap
                    .network
                    .latency_ms
                    .map(|ms| format!("{:.1} ms ({})", ms, snap.network.latency_method))
                    .unwrap_or_else(|| "Sin respuesta".to_string());
                if perf_sidebar_card(
                    ui,
                    "Latencia",
                    "Ping / RTT",
                    &lat_val,
                    &snap.history.latency_ms,
                    lat_max,
                    p.accent_blue,
                    self.active_perf_card == PerfCard::Latency,
                    p,
                ) {
                    self.active_perf_card = PerfCard::Latency;
                }

                let conn_sub = format!("{} sockets activos", snap.connections.len());
                if perf_sidebar_card(
                    ui,
                    "Conexiones",
                    "TCP / UDP",
                    &conn_sub,
                    &snap.history.active_connections,
                    conn_max,
                    p.accent_green,
                    self.active_perf_card == PerfCard::Connections,
                    p,
                ) {
                    self.active_perf_card = PerfCard::Connections;
                }

                let exp_sub = format!("{} en 0.0.0.0 / ::", snap.exposed_count);
                if perf_sidebar_card(
                    ui,
                    "Exposición",
                    "Puertos abiertos",
                    &exp_sub,
                    &snap.history.exposed_ports,
                    exp_max,
                    p.accent_amber,
                    self.active_perf_card == PerfCard::ExposedPorts,
                    p,
                ) {
                    self.active_perf_card = PerfCard::ExposedPorts;
                }

                let alert_sub = format!("{} eventos únicos", snap.events.len());
                if perf_sidebar_card(
                    ui,
                    "Guardián",
                    "Alertas deduplicadas",
                    &alert_sub,
                    &snap.history.alert_count,
                    alert_max,
                    p.accent_purple,
                    self.active_perf_card == PerfCard::Alerts,
                    p,
                ) {
                    self.active_perf_card = PerfCard::Alerts;
                }
            });

            ui.add_space(16.0);

            ui.vertical(|ui| {
                let chart_h = (ui.available_height() - 220.0).clamp(165.0, 305.0);

                match self.active_perf_card {
                    PerfCard::Network => {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&snap.network.interface_type)
                                    .size(22.0)
                                    .color(p.text_primary),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(&snap.network.interface_name)
                                        .size(14.0)
                                        .color(p.text_secondary),
                                );
                            });
                        });
                        ui.add_space(4.0);
                        draw_taskmgr_chart(
                            ui,
                            chart_h,
                            "Rendimiento  (sólido: Recepción · punteado: Envío)",
                            &format_rate_bps(rx_max * 1024.0),
                            &snap.history.rx_kbps,
                            Some(&snap.history.tx_kbps),
                            rx_max,
                            p.accent_red,
                            p.accent_blue,
                            p,
                        );
                    }
                    PerfCard::Latency => {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Latencia").size(22.0).color(p.text_primary));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(format!("Método: {}", snap.network.latency_method))
                                        .size(14.0)
                                        .color(p.text_secondary),
                                );
                            });
                        });
                        ui.add_space(4.0);
                        draw_taskmgr_chart(
                            ui,
                            chart_h,
                            "Tiempo de respuesta (RTT)",
                            &format!("{:.0} ms", lat_max),
                            &snap.history.latency_ms,
                            None,
                            lat_max,
                            p.accent_blue,
                            p.accent_blue,
                            p,
                        );
                    }
                    PerfCard::Connections => {
                        ui.label(RichText::new("Conexiones activas").size(22.0).color(p.text_primary));
                        ui.add_space(4.0);
                        draw_taskmgr_chart(
                            ui,
                            chart_h,
                            "Sockets TCP/UDP del equipo",
                            &format!("{:.0}", conn_max),
                            &snap.history.active_connections,
                            None,
                            conn_max,
                            p.accent_green,
                            p.accent_green,
                            p,
                        );
                    }
                    PerfCard::ExposedPorts => {
                        ui.label(RichText::new("Puertos expuestos").size(22.0).color(p.text_primary));
                        ui.add_space(4.0);
                        draw_taskmgr_chart(
                            ui,
                            chart_h,
                            "Servicios escuchando en 0.0.0.0 / ::",
                            &format!("{:.0}", exp_max),
                            &snap.history.exposed_ports,
                            None,
                            exp_max,
                            p.accent_amber,
                            p.accent_amber,
                            p,
                        );
                    }
                    PerfCard::Alerts => {
                        ui.label(RichText::new("Alertas del Guardián").size(22.0).color(p.text_primary));
                        ui.add_space(4.0);
                        draw_taskmgr_chart(
                            ui,
                            chart_h,
                            "Eventos únicos registrados",
                            &format!("{:.0}", alert_max),
                            &snap.history.alert_count,
                            None,
                            alert_max,
                            p.accent_purple,
                            p.accent_purple,
                            p,
                        );
                    }
                }

                ui.add_space(12.0);

                ui.columns(2, |cols| {
                    cols[0].horizontal(|ui| {
                        kpi_block(ui, "Recepción", &format_rate_bps(snap.network.download_bps), p);
                        ui.add_space(18.0);
                        kpi_block(ui, "Envío", &format_rate_bps(snap.network.upload_bps), p);
                    });
                    cols[0].add_space(8.0);
                    cols[0].horizontal(|ui| {
                        let lat_txt = snap
                            .network
                            .latency_ms
                            .map(|m| format!("{:.1} ms", m))
                            .unwrap_or_else(|| "—".to_string());
                        kpi_block(ui, "Latencia", &lat_txt, p);
                        ui.add_space(18.0);
                        kpi_block(ui, "Conexiones", &snap.connections.len().to_string(), p);
                        ui.add_space(18.0);
                        kpi_block(ui, "Expuestos", &snap.exposed_count.to_string(), p);
                    });
                    cols[0].add_space(8.0);
                    kpi_block(&mut cols[0], "Tiempo activo", &format_uptime(snap.network.uptime_secs), p);

                    let dns_text = if snap.network.dns_servers.is_empty() {
                        "—".to_string()
                    } else {
                        snap.network.dns_servers.join(", ")
                    };
                    let isp_text = match (
                        &snap.network.public_isp,
                        &snap.network.public_ip,
                        &snap.network.public_location,
                    ) {
                        (Some(isp), Some(ip), Some(loc)) => format!("{isp} ({ip}) · {loc}"),
                        (Some(isp), Some(ip), None) => format!("{isp} ({ip})"),
                        (Some(isp), None, _) => isp.clone(),
                        _ if snap.strict_mode => "Desactivado (Modo estricto)".to_string(),
                        _ if snap.isp_lookup_in_progress => "Consultando ISP...".to_string(),
                        _ => snap
                            .network
                            .public_isp_error
                            .clone()
                            .unwrap_or_else(|| "Sin consultar".to_string()),
                    };
                    let speed_text = snap
                        .network
                        .link_speed_mbps
                        .map(|m| format!("{m} Mbps"))
                        .unwrap_or_else(|| "—".to_string());

                    egui::Grid::new("net_specs_grid")
                        .num_columns(2)
                        .spacing([18.0, 5.0])
                        .show(&mut cols[1], |ui| {
                            spec_row(ui, "Adaptador:", &snap.network.interface_name, p);
                            spec_row(ui, "Tipo:", &snap.network.interface_type, p);
                            spec_row(ui, "Dirección IPv4:", &snap.network.local_ip, p);
                            spec_row(ui, "Puerta de enlace:", &snap.network.gateway_ip, p);
                            spec_row(ui, "Servidores DNS:", &dns_text, p);
                            spec_row(ui, "Velocidad vínculo:", &speed_text, p);
                            spec_row(ui, "ISP público:", &truncate_chars(&isp_text, 44), p);
                            spec_row(ui, "Lista blanca:", &format!("{} procesos", snap.trusted_count), p);
                        });
                });
            });
        });
    }

    fn draw_processes_tab(&mut self, ui: &mut egui::Ui, snap: &AppSnapshot, p: &Palette) {
        // Barra de búsqueda + filtros rápidos + checkboxes de limpieza y agrupación
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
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
                if ui.selectable_label(self.conn_filter == filter, lbl).clicked() {
                    self.conn_filter = filter;
                }
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut self.group_processes, "Agrupar por nombre de proceso")
                .changed()
            {
                self.send_cmd(UiCommand::SaveSetting {
                    key: "group_processes".to_string(),
                    value: self.group_processes.to_string(),
                });
            }
            ui.add_space(10.0);
            if ui
                .checkbox(
                    &mut self.hide_closed_conns,
                    "Ocultar conexiones cerradas (TIME_WAIT / CLOSE_WAIT)",
                )
                .changed()
            {
                self.send_cmd(UiCommand::SaveSetting {
                    key: "hide_closed_conns".to_string(),
                    value: self.hide_closed_conns.to_string(),
                });
            }
        });

        ui.add_space(6.0);

        let query = self.search_query.trim().to_lowercase();
        let filtered: Vec<&ActiveConnection> = snap
            .connections
            .iter()
            .filter(|c| !self.hide_closed_conns || !c.is_closed_state())
            .filter(|c| match self.conn_filter {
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

        if self.group_processes {
            self.draw_grouped_processes(ui, &filtered, p);
        } else {
            self.draw_flat_processes_table(ui, &filtered, p);
        }
    }

    fn draw_grouped_processes(
        &mut self,
        ui: &mut egui::Ui,
        filtered: &[&ActiveConnection],
        p: &Palette,
    ) {
        let mut groups: BTreeMap<String, Vec<&ActiveConnection>> = BTreeMap::new();
        for &conn in filtered {
            groups
                .entry(conn.process_name.clone())
                .or_default()
                .push(conn);
        }

        // Ordenar grupos: mayor riesgo primero, luego procesos con más conexiones activas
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
                    let is_expanded = self.expanded_groups.contains(&proc_name);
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
                                        self.expanded_groups.remove(&proc_name);
                                    } else {
                                        self.expanded_groups.insert(proc_name.clone());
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
                                    badge_pill(
                                        ui,
                                        &format!("➡ {outbound_cnt} sal."),
                                        p.accent_blue,
                                        p,
                                    );
                                }
                                if inbound_cnt > 0 {
                                    badge_pill(
                                        ui,
                                        &format!("⬅ {inbound_cnt} ent."),
                                        p.accent_red,
                                        p,
                                    );
                                }
                                if listen_cnt > 0 {
                                    badge_pill(
                                        ui,
                                        &format!("{listen_cnt} esc."),
                                        p.text_secondary,
                                        p,
                                    );
                                }

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if any_new || !all_trusted {
                                        if ui.small_button("Confiar").clicked() {
                                            self.send_cmd(UiCommand::TrustProcess {
                                                process_key: sample.process_key(),
                                                process_name: sample.process_name.clone(),
                                                process_path: sample.process_path.clone(),
                                                sha256: sample.process_sha256.clone(),
                                            });
                                        }
                                    } else {
                                        ui.label(RichText::new("✓ Confiable").size(11.0).color(p.accent_green));
                                    }

                                    ui.add_space(6.0);
                                    if any_new {
                                        badge_pill(ui, "NUEVO", p.accent_red, p);
                                    } else {
                                        let risk_col = risk_color(worst_risk, p);
                                        badge_pill(ui, worst_risk.label(), risk_col, p);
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
        &mut self,
        ui: &mut egui::Ui,
        filtered: &[&ActiveConnection],
        p: &Palette,
    ) {
        let text_height = 24.0;
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(150.0).at_least(100.0)) // Proceso
            .column(Column::initial(95.0).at_least(80.0))   // Dirección
            .column(Column::initial(125.0).at_least(90.0))  // Local
            .column(Column::initial(220.0).at_least(130.0)) // Remoto + Dominio
            .column(Column::initial(125.0).at_least(85.0))  // Servicio
            .column(Column::initial(120.0).at_least(85.0))  // Evaluación
            .column(Column::remainder().at_least(70.0))     // Acción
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
                    row.col(|ui| {
                        draw_direction_badge(ui, conn, p);
                    });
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
                    row.col(|ui| {
                        draw_conn_eval_badge(ui, conn, p);
                    });
                    row.col(|ui| {
                        if conn.is_new_process || !conn.is_trusted {
                            if ui.small_button("Confiar").clicked() {
                                self.send_cmd(UiCommand::TrustProcess {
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

    fn draw_alerts_tab(&mut self, ui: &mut egui::Ui, snap: &AppSnapshot, p: &Palette) {
        if self.selected_event_id.is_none() {
            if let Some(first) = snap.events.first() {
                self.selected_event_id = Some(first.event_id.clone());
            }
        }

        let selected_ev: Option<&SecurityEvent> = self
            .selected_event_id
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
                            let is_sel = self.selected_event_id.as_deref() == Some(ev.event_id.as_str());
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
                                self.selected_event_id = Some(ev.event_id.clone());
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
                        self.copied_feedback_until = Some(now_t + 2.0);
                    }
                    if self.copied_feedback_until.map(|t| now_t < t).unwrap_or(false) {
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

    fn draw_settings_tab(&mut self, ui: &mut egui::Ui, snap: &AppSnapshot, p: &Palette) {
        if !self.draft_synced {
            self.exfil_threshold_draft = snap.exfil_threshold_kbps;
            self.exfil_sustain_draft = snap.exfil_sustain_secs;
            self.draft_synced = true;
        }

        ui.vertical(|ui| {
            settings_card(ui, "Apariencia (persistente en SQLite)", p, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Tema de interfaz:");
                    if ui
                        .selectable_label(self.theme_mode == ThemeMode::Light, "Claro (Fluent)")
                        .clicked()
                    {
                        self.theme_mode = ThemeMode::Light;
                        self.send_cmd(UiCommand::SaveSetting {
                            key: "theme".to_string(),
                            value: "light".to_string(),
                        });
                    }
                    if ui
                        .selectable_label(self.theme_mode == ThemeMode::Dark, "Oscuro (Fluent)")
                        .clicked()
                    {
                        self.theme_mode = ThemeMode::Dark;
                        self.send_cmd(UiCommand::SaveSetting {
                            key: "theme".to_string(),
                            value: "dark".to_string(),
                        });
                    }
                });
            });
            ui.add_space(8.0);

            settings_card(ui, "Privacidad y Modo Institucional", p, |ui| {
                let mut strict = snap.strict_mode;
                if ui
                    .checkbox(
                        &mut strict,
                        "Modo Institucional Estricto (100% pasivo: bloquea GeoIP externo, ISP público y escaneo activo /24)",
                    )
                    .changed()
                {
                    self.send_cmd(UiCommand::SetStrictMode(strict));
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let enabled = !snap.strict_mode && !snap.isp_lookup_in_progress;
                    if ui
                        .add_enabled(enabled, egui::Button::new("Consultar ISP público ahora"))
                        .clicked()
                    {
                        self.send_cmd(UiCommand::TriggerIspLookup);
                    }
                    if snap.isp_lookup_in_progress {
                        ui.label(RichText::new("Consultando...").color(p.text_muted));
                    } else if snap.strict_mode {
                        ui.label(
                            RichText::new("Desactivá el modo estricto para habilitar ISP, GeoIP y escaneo /24.")
                                .size(11.5)
                                .color(p.text_muted),
                        );
                    }
                });
            });
            ui.add_space(8.0);

            settings_card(ui, "Detector de Exfiltración", p, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Umbral de subida (KB/s):");
                    ui.add(
                        egui::DragValue::new(&mut self.exfil_threshold_draft)
                            .range(128.0..=102400.0)
                            .speed(64.0),
                    );
                    ui.add_space(12.0);
                    ui.label("Duración sostenida (seg):");
                    ui.add(egui::DragValue::new(&mut self.exfil_sustain_draft).range(3..=120));
                    ui.add_space(12.0);
                    if ui.button("Aplicar").clicked() {
                        self.send_cmd(UiCommand::UpdateExfilConfig {
                            threshold_kbps: self.exfil_threshold_draft,
                            sustain_secs: self.exfil_sustain_draft,
                        });
                    }
                });
            });
            ui.add_space(8.0);

            settings_card(ui, "Base de datos SQLite y Lista Blanca", p, |ui| {
                ui.label(format!("Base de datos SQLite: {}", snap.db_path));
                ui.label(format!("Registro JSONL: {}", snap.event_log_path));
                ui.label(format!("Procesos confiables guardados: {}", snap.trusted_count));
                ui.label(format!("Dispositivos LAN registrados: {}", snap.lan.devices.len()));
                ui.add_space(4.0);
                if ui.button("Reiniciar lista blanca de procesos").clicked() {
                    self.send_cmd(UiCommand::ResetWhitelist);
                }
            });
        });
    }
}

impl eframe::App for RustNoodApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let p = apply_theme(ui.ctx(), self.theme_mode);
        let snap = self.rx.borrow().clone();

        ui.ctx().request_repaint_after(Duration::from_millis(500));

        self.draw_nav_rail(ui, &snap, &p);

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.surface_bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius {
                        nw: 8,
                        ne: 0,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(Margin::symmetric(18, 12)),
            )
            .show(ui, |ui| {
                self.draw_header_bar(ui, &snap, &p);
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(8.0);

                match self.active_tab {
                    NavTab::Performance => self.draw_performance_tab(ui, &snap, &p),
                    NavTab::Processes => self.draw_processes_tab(ui, &snap, &p),
                    NavTab::Lan => {
                        let tx = self.tx.clone();
                        draw_lan_tab(ui, &snap, &mut self.lan_state, &p, &|cmd| {
                            let _ = tx.try_send(cmd);
                        });
                    }
                    NavTab::Firewall => {
                        draw_firewall_tab(ui, &snap, &mut self.copied_feedback_until, &p);
                    }
                    NavTab::Alerts => self.draw_alerts_tab(ui, &snap, &p),
                    NavTab::Settings => self.draw_settings_tab(ui, &snap, &p),
                }
            });
    }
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
    } else if conn.exposure == ExposureKind::ExposedAllInterfaces && conn.risk_level >= RiskLevel::Warning {
        badge_pill(ui, conn.risk_level.label(), risk_color(conn.risk_level, p), p);
    } else if conn.exposure == ExposureKind::LocalOnly {
        badge_pill(ui, "LOCAL", p.accent_green, p);
    } else {
        badge_pill(ui, conn.risk_level.label(), risk_color(conn.risk_level, p), p);
    }
}

fn format_remote_display(conn: &ActiveConnection) -> String {
    if conn.remote_port == 0 && (conn.remote_ip == "*" || conn.remote_ip == "0.0.0.0" || conn.remote_ip == "::") {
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

fn risk_color(r: RiskLevel, p: &Palette) -> Color32 {
    match r {
        RiskLevel::Critical => p.accent_red,
        RiskLevel::Warning => p.accent_amber,
        RiskLevel::Info => p.accent_blue,
        RiskLevel::Safe => p.accent_green,
    }
}

#[allow(clippy::too_many_arguments)]
fn perf_sidebar_card(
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

fn kpi_block(ui: &mut egui::Ui, label: &str, value: &str, p: &Palette) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(11.5).color(p.text_secondary));
        ui.label(RichText::new(value).size(19.0).color(p.text_primary));
    });
}

fn spec_row(ui: &mut egui::Ui, key: &str, val: &str, p: &Palette) {
    ui.label(RichText::new(key).size(12.0).color(p.text_secondary));
    ui.label(RichText::new(val).size(12.0).color(p.text_primary));
    ui.end_row();
}

fn badge_pill(ui: &mut egui::Ui, text: &str, color: Color32, _p: &Palette) {
    let font = egui::FontId::proportional(10.2);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), color);
    let size = galley.size() + egui::vec2(9.0, 4.0);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 3.0, color.linear_multiply(0.14));
    ui.painter()
        .rect_stroke(rect, 3.0, Stroke::new(0.8, color.linear_multiply(0.4)), StrokeKind::Inside);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        font,
        color,
    );
}

fn settings_card(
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

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
