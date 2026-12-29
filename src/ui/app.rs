use crate::agent_bridge::schema::{SecurityEvent, Severity};
use crate::core::models::{
    format_rate_bps, format_uptime, AppSnapshot, ExposureKind, SecurityStatus, UiCommand,
};
use crate::ui::charts::{draw_mini_sparkline, draw_taskmgr_chart, nice_scale_max};
use crate::ui::icons::{draw_nav_icon, NavIcon};
use crate::ui::theme::{apply_theme, Palette, ThemeMode};
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, StrokeKind};
use egui_extras::{Column, TableBuilder};
use std::time::Duration;
use tokio::sync::{mpsc, watch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NavTab {
    Processes,
    Performance,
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
    External,
    Exposed,
    NewOnly,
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
    selected_event_id: Option<String>,
    exfil_threshold_draft: f64,
    exfil_sustain_draft: u64,
    draft_synced: bool,
    copied_feedback_until: Option<f64>,
}

impl RustNoodApp {
    pub fn new(rx: watch::Receiver<AppSnapshot>, tx: mpsc::Sender<UiCommand>) -> Self {
        Self {
            rx,
            tx,
            theme_mode: ThemeMode::Light, // Estilo claro por defecto (igual a la captura)
            nav_expanded: false,
            active_tab: NavTab::Performance, // Abre directo en "Rendimiento"
            active_perf_card: PerfCard::Network,
            search_query: String::new(),
            conn_filter: ConnFilter::All,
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
                // Botón hamburguesa superior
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

                // Empujar Configuración al fondo (igual que en Administrador de tareas)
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
            // Píldora vertical azul a la izquierda (Windows 11)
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
            NavTab::Alerts => "Alertas del Guardián",
            NavTab::Settings => "Configuración",
        };

        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(18.0).strong().color(p.text_primary));
            ui.add_space(12.0);

            // Semáforo compacto de estado global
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
                // Botón Pausar/Reanudar monitoreo
                let pause_lbl = if snap.paused { "Reanudar" } else { "Pausar" };
                if ui.button(pause_lbl).clicked() {
                    self.send_cmd(UiCommand::SetPaused(!snap.paused));
                }

                // Métricas rápidas en vivo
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
            // Sub-lista izquierda con tarjetas de mini-sparklines (igual a la captura)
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

                let alert_sub = format!("{} eventos registrados", snap.events.len());
                if perf_sidebar_card(
                    ui,
                    "Guardián",
                    "Alertas de sesión",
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

            // Panel derecho: detalle con gráfico grande de 60s + KPIs + ficha técnica
            ui.vertical(|ui| {
                let chart_h = (ui.available_height() - 210.0).clamp(170.0, 310.0);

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
                            "Eventos acumulados en la sesión",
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

                // Bloque inferior de 2 columnas (KPIs grandes + tabla de propiedades)
                ui.columns(2, |cols| {
                    // Columna izquierda: cifras grandes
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

                    // Columna derecha: tabla alineada de metadatos de red
                    let dns_text = if snap.network.dns_servers.is_empty() {
                        "—".to_string()
                    } else {
                        snap.network.dns_servers.join(", ")
                    };
                    let isp_text = match (&snap.network.public_isp, &snap.network.public_ip) {
                        (Some(isp), Some(ip)) => format!("{isp} ({ip})"),
                        (Some(isp), None) => isp.clone(),
                        _ if snap.strict_mode => "Desactivado (Modo estricto)".to_string(),
                        _ => "Sin consultar".to_string(),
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
                            spec_row(ui, "ISP público:", &isp_text, p);
                            spec_row(ui, "Lista blanca:", &format!("{} procesos", snap.trusted_count), p);
                        });
                });
            });
        });
    }

    fn draw_processes_tab(&mut self, ui: &mut egui::Ui, snap: &AppSnapshot, p: &Palette) {
        // Barra de búsqueda + filtros rápidos
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Filtrar por proceso, PID, IP o puerto...")
                    .desired_width(280.0),
            );
            ui.add_space(6.0);
            for (filter, lbl) in [
                (ConnFilter::All, "Todos"),
                (ConnFilter::External, "Externos"),
                (ConnFilter::Exposed, "Expuestos 0.0.0.0"),
                (ConnFilter::NewOnly, "Nuevos"),
            ] {
                if ui.selectable_label(self.conn_filter == filter, lbl).clicked() {
                    self.conn_filter = filter;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} sockets", snap.connections.len()))
                        .size(12.0)
                        .color(p.text_muted),
                );
            });
        });

        ui.add_space(6.0);

        let query = self.search_query.trim().to_lowercase();
        let filtered: Vec<_> = snap
            .connections
            .iter()
            .filter(|c| match self.conn_filter {
                ConnFilter::All => true,
                ConnFilter::External => c.exposure == ExposureKind::ExternalOutbound,
                ConnFilter::Exposed => c.exposure == ExposureKind::ExposedAllInterfaces,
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
                    || c.pid.map(|id| id.to_string().contains(&query)).unwrap_or(false)
            })
            .collect();

        let text_height = 24.0;
        TableBuilder::new(ui)
            .striped(true)
            .resizable(true)
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::initial(175.0).at_least(110.0)) // Proceso
            .column(Column::initial(58.0).at_least(46.0))   // PID
            .column(Column::initial(48.0).at_least(40.0))   // Proto
            .column(Column::initial(155.0).at_least(100.0)) // Local
            .column(Column::initial(155.0).at_least(100.0)) // Remoto
            .column(Column::initial(95.0).at_least(70.0))   // Estado
            .column(Column::initial(130.0).at_least(90.0))  // Riesgo
            .column(Column::remainder().at_least(75.0))     // Acción
            .header(26.0, |mut header| {
                for title in [
                    "Proceso", "PID", "Proto", "Dirección local", "Dirección remota", "Estado",
                    "Evaluación", "Acción",
                ] {
                    header.col(|ui| {
                        ui.label(RichText::new(title).size(12.0).strong().color(p.text_secondary));
                    });
                }
            })
            .body(|body| {
                body.rows(text_height, filtered.len(), |mut row| {
                    let conn = filtered[row.index()];
                    let tip = format!(
                        "Ruta: {}\nSHA-256: {}",
                        conn.process_path.as_deref().unwrap_or("Sin permisos / kernel"),
                        conn.process_sha256.as_deref().unwrap_or("(lazy al generar alerta)")
                    );

                    row.col(|ui| {
                        ui.label(RichText::new(&conn.process_name).size(12.5))
                            .on_hover_text(&tip);
                    });
                    row.col(|ui| {
                        let pid_s = conn.pid.map(|id| id.to_string()).unwrap_or_else(|| "—".to_string());
                        ui.label(RichText::new(pid_s).monospace().size(11.5).color(p.text_secondary));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&conn.protocol).monospace().size(11.5));
                    });
                    row.col(|ui| {
                        ui.label(
                            RichText::new(format!("{}:{}", conn.local_addr, conn.local_port))
                                .monospace()
                                .size(11.5),
                        );
                    });
                    row.col(|ui| {
                        let rem = if conn.remote_port > 0 {
                            format!("{}:{}", conn.remote_ip, conn.remote_port)
                        } else {
                            conn.remote_ip.clone()
                        };
                        ui.label(RichText::new(rem).monospace().size(11.5));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(&conn.state).size(11.0).color(p.text_muted));
                    });
                    row.col(|ui| {
                        if conn.is_new_process {
                            badge_pill(ui, "NUEVO", p.accent_red, p);
                        } else if conn.exposure == ExposureKind::ExposedAllInterfaces {
                            badge_pill(ui, "0.0.0.0 EXPUESTO", p.accent_amber, p);
                        } else if conn.exposure == ExposureKind::LocalOnly {
                            badge_pill(ui, "LOCAL", p.accent_green, p);
                        } else if conn.is_trusted {
                            badge_pill(ui, "CONFIABLE", p.accent_blue, p);
                        } else {
                            badge_pill(ui, conn.exposure.label(), p.text_secondary, p);
                        }
                    });
                    row.col(|ui| {
                        if conn.is_new_process || !conn.is_trusted {
                            if ui.small_button("Confiar").clicked() {
                                self.send_cmd(UiCommand::TrustProcess(conn.process_key()));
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
            // Feed izquierdo de eventos
            cols[0].label(
                RichText::new(format!("Eventos de seguridad ({})", snap.events.len()))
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
                                ui.label(
                                    RichText::new(format!("Proceso: {}", ev.process_name))
                                        .size(11.0)
                                        .color(p.text_secondary),
                                );
                            });
                            if resp.response.interact(egui::Sense::click()).clicked() {
                                self.selected_event_id = Some(ev.event_id.clone());
                            }
                            ui.add_space(4.0);
                        }
                    });
            }

            // Panel derecho: Inspector de Agente IA (Fase 2)
            cols[1].label(
                RichText::new("Inspector Agente IA (Contrato agent_bridge — Fase 2)")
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
                            .max_height(260.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new(pretty).monospace().size(11.5));
                            });
                    });
                cols[1].add_space(8.0);
                egui::Frame::new()
                    .fill(p.surface_bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(4.0)
                    .inner_margin(Margin::same(10))
                    .show(&mut cols[1], |ui| {
                        ui.label(RichText::new("Veredicto del Agente (Fase 2)").strong());
                        ui.label(
                            RichText::new(
                                "Canal tokio broadcast + log JSONL activos. En Fase 2 el agente \
                                 consumirá este payload, verificará reputación de IP/hash SHA-256 \
                                 y mostrará aquí la explicación en lenguaje simple.",
                            )
                            .size(12.0)
                            .color(p.text_secondary),
                        );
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
            settings_card(ui, "Apariencia", p, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Tema de interfaz:");
                    if ui
                        .selectable_label(self.theme_mode == ThemeMode::Light, "Claro (Fluent)")
                        .clicked()
                    {
                        self.theme_mode = ThemeMode::Light;
                    }
                    if ui
                        .selectable_label(self.theme_mode == ThemeMode::Dark, "Oscuro (Fluent)")
                        .clicked()
                    {
                        self.theme_mode = ThemeMode::Dark;
                    }
                });
            });
            ui.add_space(8.0);

            settings_card(ui, "Privacidad y Modo Institucional", p, |ui| {
                let mut strict = snap.strict_mode;
                if ui
                    .checkbox(
                        &mut strict,
                        "Modo Institucional Estricto (100% pasivo, bloquea consultas HTTP externas)",
                    )
                    .changed()
                {
                    self.send_cmd(UiCommand::SetStrictMode(strict));
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let enabled = !snap.strict_mode && !snap.isp_lookup_in_progress;
                    if ui
                        .add_enabled(enabled, egui::Button::new("Consultar ISP público (opt-in)"))
                        .clicked()
                    {
                        self.send_cmd(UiCommand::TriggerIspLookup);
                    }
                    if snap.isp_lookup_in_progress {
                        ui.label(RichText::new("Consultando...").color(p.text_muted));
                    } else if snap.strict_mode {
                        ui.label(
                            RichText::new("Desactivá el modo estricto para habilitar esta consulta.")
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
                    ui.add(egui::DragValue::new(&mut self.exfil_threshold_draft).range(128.0..=102400.0).speed(64.0));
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

            settings_card(ui, "Lista blanca y auditoría", p, |ui| {
                ui.label(format!("Procesos confiables en sesión: {}", snap.trusted_count));
                ui.label(format!("Registro JSONL: {}", snap.event_log_path));
                ui.add_space(4.0);
                if ui.button("Reiniciar lista blanca de sesión").clicked() {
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

        // Repintado liviano (~500ms) para mantener bajo consumo de CPU.
        ui.ctx().request_repaint_after(Duration::from_millis(500));

        self.draw_nav_rail(ui, &snap, &p);

        // Panel principal blanco con esquina superior izquierda redondeada (estilo Win11)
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
                    NavTab::Alerts => self.draw_alerts_tab(ui, &snap, &p),
                    NavTab::Settings => self.draw_settings_tab(ui, &snap, &p),
                }
            });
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
    let font = egui::FontId::proportional(10.5);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font.clone(), color);
    let size = galley.size() + egui::vec2(10.0, 4.0);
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
