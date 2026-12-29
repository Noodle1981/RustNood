#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_bridge;
mod core;
mod guardian;
mod monitor;
mod storage;
mod ui;
#[cfg(test)]
mod nfr_tests;

use crate::core::config::AppConfig;
use crate::core::engine_loop::{run_engine_loop, run_headless};
use crate::core::models::{AppSnapshot, UiCommand};
use crate::storage::db::Storage;
use crate::ui::app::{InitialUiPrefs, RustNoodApp};
use tokio::sync::{mpsc, watch};

struct CliArgs {
    headless: bool,
    ticks: Option<u64>,
    allow_isp: bool,
}

fn parse_args() -> CliArgs {
    let args: Vec<String> = std::env::args().collect();
    let mut headless = false;
    let mut ticks = None;
    let mut allow_isp = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--headless" => headless = true,
            "--allow-isp" => allow_isp = true,
            "--ticks" => {
                if let Some(next) = args.get(i + 1) {
                    ticks = next.parse::<u64>().ok();
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }

    CliArgs {
        headless,
        ticks,
        allow_isp,
    }
}

fn main() {
    let cli = parse_args();
    let mut config = AppConfig::default();

    let mut ui_prefs = InitialUiPrefs::default();
    if let Ok(db) = Storage::open(&config.db_path) {
        if let Ok(settings) = db.load_all_settings() {
            if let Some(v) = settings.get("strict_mode") {
                config.strict_institutional_mode = v != "false";
            }
            if let Some(v) = settings.get("exfil_threshold_kbps") {
                if let Ok(n) = v.parse::<f64>() {
                    config.exfil_threshold_kbps = n;
                }
            }
            if let Some(v) = settings.get("exfil_sustain_secs") {
                if let Ok(n) = v.parse::<u64>() {
                    config.exfil_sustain_secs = n;
                }
            }
            if let Some(v) = settings.get("theme") {
                ui_prefs.dark_theme = v == "dark";
            }
            if let Some(v) = settings.get("group_processes") {
                ui_prefs.group_processes = v != "false";
            }
            if let Some(v) = settings.get("hide_closed_conns") {
                ui_prefs.hide_closed_conns = v != "false";
            }
        }
    }

    if cli.allow_isp {
        config.strict_institutional_mode = false;
    }

    let initial_snapshot = AppSnapshot {
        strict_mode: config.strict_institutional_mode,
        exfil_threshold_kbps: config.exfil_threshold_kbps,
        exfil_sustain_secs: config.exfil_sustain_secs,
        event_log_path: config.event_log_path.to_string_lossy().to_string(),
        db_path: config.db_path.to_string_lossy().to_string(),
        ..Default::default()
    };

    let (snap_tx, snap_rx) = watch::channel(initial_snapshot);
    let (cmd_tx, cmd_rx) = mpsc::channel::<UiCommand>(64);

    if cli.headless {
        match tokio::runtime::Runtime::new() {
            Ok(rt) => rt.block_on(run_headless(config, snap_tx, cmd_rx, cli.ticks)),
            Err(e) => eprintln!("Error iniciando runtime Tokio: {e}"),
        }
        return;
    }

    let bg_config = config.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("rustnood-engine".to_string())
        .spawn(move || match tokio::runtime::Runtime::new() {
            Ok(rt) => rt.block_on(run_engine_loop(bg_config, snap_tx, cmd_rx, None, false)),
            Err(err) => eprintln!("Error iniciando runtime Tokio en segundo plano: {err}"),
        })
    {
        eprintln!("Error creando hilo de monitoreo: {e}");
        return;
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("RustNood — Guardián de Red")
            .with_inner_size([1140.0, 720.0])
            .with_min_inner_size([880.0, 560.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "RustNood — Guardián de Red",
        options,
        Box::new(move |_cc| Ok(Box::new(RustNoodApp::new(snap_rx, cmd_tx, ui_prefs)))),
    );
}
