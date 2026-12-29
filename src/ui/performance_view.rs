use crate::core::models::{format_rate_bps, format_uptime, AppSnapshot};
use crate::ui::charts::{draw_taskmgr_chart, nice_scale_max};
use crate::ui::theme::Palette;
use crate::ui::widgets::{kpi_block, perf_sidebar_card, spec_row, truncate_chars};
use eframe::egui::{self, RichText};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PerfCard {
    Network,
    Latency,
    Connections,
    ExposedPorts,
    Alerts,
}

pub fn draw_performance_tab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    active_perf_card: &mut PerfCard,
    p: &Palette,
) {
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
                *active_perf_card == PerfCard::Network,
                p,
            ) {
                *active_perf_card = PerfCard::Network;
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
                *active_perf_card == PerfCard::Latency,
                p,
            ) {
                *active_perf_card = PerfCard::Latency;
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
                *active_perf_card == PerfCard::Connections,
                p,
            ) {
                *active_perf_card = PerfCard::Connections;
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
                *active_perf_card == PerfCard::ExposedPorts,
                p,
            ) {
                *active_perf_card = PerfCard::ExposedPorts;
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
                *active_perf_card == PerfCard::Alerts,
                p,
            ) {
                *active_perf_card = PerfCard::Alerts;
            }
        });

        ui.add_space(16.0);

        ui.vertical(|ui| {
            let chart_h = (ui.available_height() - 220.0).clamp(165.0, 305.0);

            match *active_perf_card {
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
                kpi_block(
                    &mut cols[0],
                    "Tiempo activo",
                    &format_uptime(snap.network.uptime_secs),
                    p,
                );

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
