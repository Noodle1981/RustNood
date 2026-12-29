use crate::core::models::{AppSnapshot, UiCommand};
use crate::ui::theme::{Palette, ThemeMode};
use crate::ui::widgets::settings_card;
use eframe::egui::{self, RichText};

pub struct SettingsDraft {
    pub exfil_threshold_kbps: f64,
    pub exfil_sustain_secs: u64,
    pub synced: bool,
}

impl Default for SettingsDraft {
    fn default() -> Self {
        Self {
            exfil_threshold_kbps: 2048.0,
            exfil_sustain_secs: 10,
            synced: false,
        }
    }
}

pub fn draw_settings_tab(
    ui: &mut egui::Ui,
    snap: &AppSnapshot,
    theme_mode: &mut ThemeMode,
    draft: &mut SettingsDraft,
    p: &Palette,
    send_cmd: &impl Fn(UiCommand),
) {
    if !draft.synced {
        draft.exfil_threshold_kbps = snap.exfil_threshold_kbps;
        draft.exfil_sustain_secs = snap.exfil_sustain_secs;
        draft.synced = true;
    }

    ui.vertical(|ui| {
        settings_card(ui, "Apariencia (persistente en SQLite)", p, |ui| {
            ui.horizontal(|ui| {
                ui.label("Tema de interfaz:");
                if ui
                    .selectable_label(*theme_mode == ThemeMode::Light, "Claro (Fluent)")
                    .clicked()
                {
                    *theme_mode = ThemeMode::Light;
                    send_cmd(UiCommand::SaveSetting {
                        key: "theme".to_string(),
                        value: "light".to_string(),
                    });
                }
                if ui
                    .selectable_label(*theme_mode == ThemeMode::Dark, "Oscuro (Fluent)")
                    .clicked()
                {
                    *theme_mode = ThemeMode::Dark;
                    send_cmd(UiCommand::SaveSetting {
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
                send_cmd(UiCommand::SetStrictMode(strict));
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let enabled = !snap.strict_mode && !snap.isp_lookup_in_progress;
                if ui
                    .add_enabled(enabled, egui::Button::new("Consultar ISP público ahora"))
                    .clicked()
                {
                    send_cmd(UiCommand::TriggerIspLookup);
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
                    egui::DragValue::new(&mut draft.exfil_threshold_kbps)
                        .range(128.0..=102400.0)
                        .speed(64.0),
                );
                ui.add_space(12.0);
                ui.label("Duración sostenida (seg):");
                ui.add(egui::DragValue::new(&mut draft.exfil_sustain_secs).range(3..=120));
                ui.add_space(12.0);
                if ui.button("Aplicar").clicked() {
                    send_cmd(UiCommand::UpdateExfilConfig {
                        threshold_kbps: draft.exfil_threshold_kbps,
                        sustain_secs: draft.exfil_sustain_secs,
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
                send_cmd(UiCommand::ResetWhitelist);
            }
        });
    });
}
