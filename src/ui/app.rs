use crate::core::models::{format_rate_bps, AppSnapshot, SecurityStatus, UiCommand};
use crate::ui::alerts_view::draw_alerts_tab;
use crate::ui::firewall_view::{draw_firewall_tab, FirewallViewState};
use crate::ui::icons::{draw_nav_icon, NavIcon};
use crate::ui::lan_view::{draw_lan_tab, LanViewState};
use crate::ui::performance_view::{draw_performance_tab, PerfCard};
use crate::ui::processes_view::{draw_processes_tab, ProcessesViewState};
use crate::ui::settings_view::{draw_settings_tab, SettingsDraft};
use crate::ui::theme::{apply_theme, Palette, ThemeMode};
use eframe::egui::{self, CornerRadius, Margin, RichText, Stroke};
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
    processes_state: ProcessesViewState,
    lan_state: LanViewState,
    firewall_state: FirewallViewState,
    settings_draft: SettingsDraft,
    selected_event_id: Option<String>,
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
            processes_state: ProcessesViewState::new(prefs.group_processes, prefs.hide_closed_conns),
            lan_state: LanViewState::default(),
            firewall_state: FirewallViewState::default(),
            settings_draft: SettingsDraft::default(),
            selected_event_id: None,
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
                if self.rail_button(ui, NavIcon::Lan, &lan_label, self.active_tab == NavTab::Lan, p)
                {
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

            ui.add_space(6.0);
            let (mode_lbl, mode_tip) = if snap.strict_mode {
                (
                    "🔒 100% PASIVO",
                    "Modo Institucional Estricto activo (bloquea ISP, GeoIP y escaneo /24). Clic para cambiar a Modo Diagnóstico.",
                )
            } else {
                (
                    "🌐 MODO ACTIVO",
                    "Modo Diagnóstico activo (permite ISP, GeoIP y escaneo /24). Clic para volver a Modo 100% Pasivo.",
                )
            };
            if ui
                .selectable_label(!snap.strict_mode, RichText::new(mode_lbl).size(11.0).strong())
                .on_hover_text(mode_tip)
                .clicked()
            {
                self.send_cmd(UiCommand::SetStrictMode(!snap.strict_mode));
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
}

impl eframe::App for RustNoodApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let p = apply_theme(ui.ctx(), self.theme_mode);
        let snap = self.rx.borrow().clone();

        ui.ctx().request_repaint_after(Duration::from_millis(500));
        self.draw_nav_rail(ui, &snap, &p);

        let tx = self.tx.clone();
        let send = move |cmd: UiCommand| {
            let _ = tx.try_send(cmd);
        };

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
                    NavTab::Performance => {
                        draw_performance_tab(ui, &snap, &mut self.active_perf_card, &p);
                    }
                    NavTab::Processes => {
                        draw_processes_tab(ui, &snap, &mut self.processes_state, &p, &send);
                    }
                    NavTab::Lan => {
                        draw_lan_tab(ui, &snap, &mut self.lan_state, &p, &send);
                    }
                    NavTab::Firewall => {
                        draw_firewall_tab(
                            ui,
                            &snap,
                            &mut self.firewall_state,
                            &mut self.copied_feedback_until,
                            &p,
                        );
                    }
                    NavTab::Alerts => {
                        draw_alerts_tab(
                            ui,
                            &snap,
                            &mut self.selected_event_id,
                            &mut self.copied_feedback_until,
                            &p,
                        );
                    }
                    NavTab::Settings => {
                        draw_settings_tab(
                            ui,
                            &snap,
                            &mut self.theme_mode,
                            &mut self.settings_draft,
                            &p,
                            &send,
                        );
                    }
                }
            });
    }
}
