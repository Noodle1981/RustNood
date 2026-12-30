use crate::core::models::{AppSnapshot, LanDevice, UiCommand};
use crate::storage::db::DeviceTrust;
use crate::ui::lan_topology::draw_topology_canvas;
use crate::ui::theme::Palette;
use crate::ui::widgets::badge_pill;
use eframe::egui::{self, Margin, RichText, Stroke};
use egui_extras::{Column, TableBuilder};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LanFilter {
    #[default]
    All,
    Online,
    Known,
    Unknown,
}

#[derive(Default)]
pub struct LanViewState {
    pub filter: LanFilter,
    pub selected_device_id: Option<String>,
    pub edit_name: String,
    pub edit_kind: String,
    pub edit_trust: Option<DeviceTrust>,
    pub edit_notes: String,
    pub saved_until: Option<f64>,
}

pub fn draw_lan_tab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    state: &mut LanViewState,
    p: &Palette,
    send_cmd: &impl Fn(UiCommand),
) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Actualizar ARP (Pasivo)")
            .on_hover_text("Lee la tabla de vecinos ARP del sistema sin enviar ningún paquete.")
            .clicked()
        {
            send_cmd(UiCommand::RefreshArpLan);
        }

        let can_active_scan = !snap.strict_mode && !snap.lan.scanning;
        let scan_btn = ui.add_enabled(
            can_active_scan,
            egui::Button::new(if snap.lan.scanning {
                "Escaneando subred..."
            } else {
                "Escanear subred /24 (ipscan)"
            }),
        );
        if scan_btn.clicked() {
            send_cmd(UiCommand::TriggerActiveLanScan);
        }
        if snap.strict_mode {
            scan_btn.on_disabled_hover_text(
                "Activa 'MODO ACTIVO' en la barra superior (o en Configuración) para escanear toda la subred /24.",
            );
        }

        if snap.lan.scanning {
            ui.add(
                egui::ProgressBar::new(snap.lan.progress)
                    .desired_width(140.0)
                    .show_percentage(),
            );
        }

        ui.separator();

        for (flt, lbl) in [
            (LanFilter::All, "Todos"),
            (LanFilter::Online, "En línea"),
            (LanFilter::Known, "Conocidos"),
            (LanFilter::Unknown, "Nuevos"),
        ] {
            if ui.selectable_label(state.filter == flt, lbl).clicked() {
                state.filter = flt;
            }
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let sub = if snap.lan.subnet_cidr.is_empty() {
                "—"
            } else {
                &snap.lan.subnet_cidr
            };
            let online_cnt = snap.lan.devices.iter().filter(|d| d.online).count();
            ui.label(
                RichText::new(format!(
                    "Subred: {sub} · {online_cnt} online / {} registrados",
                    snap.lan.devices.len()
                ))
                .size(11.5)
                .color(p.text_secondary),
            );
        });
    });

    ui.add_space(8.0);

    if let Some(clicked_dev) =
        draw_topology_canvas(ui, snap, state.selected_device_id.as_deref(), p)
    {
        select_device_for_edit(state, &clicked_dev);
    }

    ui.add_space(8.0);

    let filtered: Vec<&LanDevice> = snap
        .lan
        .devices
        .iter()
        .filter(|d| match state.filter {
            LanFilter::All => true,
            LanFilter::Online => d.online,
            LanFilter::Known => d.trust_state == DeviceTrust::Trusted,
            LanFilter::Unknown => d.trust_state != DeviceTrust::Trusted,
        })
        .collect();

    let total_w = ui.available_width();
    let editor_w = 270.0_f32.min(total_w * 0.34);

    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width((total_w - editor_w - 14.0).max(320.0));
            TableBuilder::new(ui)
                .id_salt("lan_devices_table")
                .striped(true)
                .resizable(true)
                .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
                .column(Column::initial(155.0).at_least(110.0))
                .column(Column::initial(110.0).at_least(90.0))
                .column(Column::initial(125.0).at_least(95.0))
                .column(Column::initial(115.0).at_least(85.0))
                .column(Column::initial(62.0).at_least(50.0))
                .column(Column::remainder().at_least(82.0))
                .header(24.0, |mut header| {
                    for h in ["Equipo / Alias", "IP", "MAC", "Tipo / Marca", "Ping", "Estado"] {
                        header.col(|ui| {
                            ui.label(RichText::new(h).size(11.5).strong().color(p.text_secondary));
                        });
                    }
                })
                .body(|body| {
                    body.rows(25.0, filtered.len(), |mut row| {
                        let dev = filtered[row.index()];
                        let is_sel =
                            state.selected_device_id.as_deref() == Some(dev.device_id.as_str());

                        row.col(|ui| {
                            let dot_col = if !dev.online {
                                p.text_muted
                            } else if dev.trust_state == DeviceTrust::Watch {
                                p.accent_red
                            } else if dev.trust_state == DeviceTrust::Trusted {
                                p.accent_green
                            } else {
                                p.accent_amber
                            };
                            let (r, _) =
                                ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                            ui.painter().circle_filled(r.center(), 3.8, dot_col);
                            if ui
                                .selectable_label(is_sel, RichText::new(dev.display_name()).size(12.0))
                                .clicked()
                            {
                                select_device_for_edit(state, dev);
                            }
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&dev.ip).monospace().size(11.5));
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(dev.mac.as_deref().unwrap_or("—"))
                                    .monospace()
                                    .size(11.0)
                                    .color(p.text_secondary),
                            );
                        });
                        row.col(|ui| {
                            let info = match &dev.vendor {
                                Some(v) => format!("{} · {}", dev.device_kind, v),
                                None => dev.device_kind.clone(),
                            };
                            ui.label(RichText::new(info).size(11.0).color(p.text_secondary));
                        });
                        row.col(|ui| {
                            let rtt = dev
                                .rtt_ms
                                .map(|m| format!("{:.0} ms", m))
                                .unwrap_or_else(|| if dev.online { "ARP" } else { "Off" }.to_string());
                            ui.label(RichText::new(rtt).monospace().size(11.0).color(p.text_muted));
                        });
                        row.col(|ui| {
                            let (txt, col) = match dev.trust_state {
                                DeviceTrust::Trusted => ("CONFIABLE", p.accent_green),
                                DeviceTrust::Unknown => ("NUEVO", p.accent_amber),
                                DeviceTrust::Watch => ("VIGILAR", p.accent_red),
                            };
                            badge_pill(ui, txt, col, p);
                        });
                    });
                });
        });

        ui.add_space(10.0);

        ui.vertical(|ui| {
            ui.set_width(editor_w);
            egui::Frame::new()
                .fill(p.row_alt)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(6.0)
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Registrar equipo (SQLite)")
                            .size(13.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(4.0);

                    let selected = state
                        .selected_device_id
                        .as_deref()
                        .and_then(|id| snap.lan.devices.iter().find(|d| d.device_id == id));

                    if let Some(dev) = selected {
                        ui.label(
                            RichText::new(format!("IP: {}", dev.ip))
                                .monospace()
                                .size(11.5)
                                .color(p.text_secondary),
                        );
                        ui.label(
                            RichText::new(format!("MAC: {}", dev.mac.as_deref().unwrap_or("Sin MAC")))
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                        );
                        if let Some(ref v) = dev.vendor {
                            ui.label(RichText::new(format!("Fabricante: {v}")).size(11.5));
                        }
                        if !dev.open_ports.is_empty() {
                            let ports_s = dev
                                .open_ports
                                .iter()
                                .map(|p| p.to_string())
                                .collect::<Vec<_>>()
                                .join(", ");
                            ui.label(
                                RichText::new(format!("Puertos detectados: {ports_s}"))
                                    .size(11.0)
                                    .color(p.accent_blue),
                            );
                        }

                        ui.add_space(6.0);
                        ui.label(RichText::new("Alias / Nombre:").size(11.5));
                        ui.add(
                            egui::TextEdit::singleline(&mut state.edit_name)
                                .hint_text("Ej. Router Principal, Celular personal")
                                .desired_width(ui.available_width()),
                        );

                        ui.add_space(4.0);
                        ui.label(RichText::new("Tipo de equipo:").size(11.5));
                        egui::ComboBox::from_id_salt("lan_device_kind_combo")
                            .selected_text(&state.edit_kind)
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for kind in [
                                    "Router / Gateway",
                                    "PC / Servidor",
                                    "Móvil / Tablet",
                                    "Impresora",
                                    "Smart TV / Cast",
                                    "IoT / Embebido",
                                    "Equipo LAN",
                                ] {
                                    ui.selectable_value(
                                        &mut state.edit_kind,
                                        kind.to_string(),
                                        kind,
                                    );
                                }
                            });

                        ui.add_space(4.0);
                        ui.label(RichText::new("Estado de confianza:").size(11.5));
                        let cur_trust = state.edit_trust.unwrap_or(dev.trust_state);
                        ui.horizontal(|ui| {
                            for t in [DeviceTrust::Trusted, DeviceTrust::Unknown, DeviceTrust::Watch] {
                                if ui.selectable_label(cur_trust == t, t.label()).clicked() {
                                    state.edit_trust = Some(t);
                                }
                            }
                        });

                        ui.add_space(4.0);
                        ui.label(RichText::new("Notas:").size(11.5));
                        ui.add(
                            egui::TextEdit::singleline(&mut state.edit_notes)
                                .hint_text("Ubicación o dueño")
                                .desired_width(ui.available_width()),
                        );

                        ui.add_space(8.0);
                        let now_t = ui.input(|i| i.time);
                        ui.horizontal(|ui| {
                            if ui.button("Guardar en DB").clicked() {
                                let name_opt = if state.edit_name.trim().is_empty() {
                                    None
                                } else {
                                    Some(state.edit_name.trim().to_string())
                                };
                                send_cmd(UiCommand::RegisterLanDevice {
                                    device_id: dev.device_id.clone(),
                                    custom_name: name_opt,
                                    device_kind: state.edit_kind.clone(),
                                    trust_state: state.edit_trust.unwrap_or(dev.trust_state),
                                    notes: state.edit_notes.trim().to_string(),
                                });
                                state.saved_until = Some(now_t + 2.0);
                            }
                            if state.saved_until.map(|t| now_t < t).unwrap_or(false) {
                                ui.label(
                                    RichText::new("Guardado ✓")
                                        .color(p.accent_green)
                                        .size(11.5),
                                );
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new(
                                "Hacé clic en un nodo del mapa o en una fila de la tabla para asignarle nombre y registrarlo como conocido.",
                            )
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    }
                });
        });
    });
}

fn select_device_for_edit(state: &mut LanViewState, dev: &LanDevice) {
    state.selected_device_id = Some(dev.device_id.clone());
    state.edit_name = dev.custom_name.clone().unwrap_or_default();
    state.edit_kind = dev.device_kind.clone();
    state.edit_trust = Some(dev.trust_state);
    state.edit_notes = dev.notes.clone();
}
