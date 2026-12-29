#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_bridge;
mod core;
mod guardian;
mod monitor;
mod ui;

use crate::agent_bridge::bus::EventBus;
use crate::agent_bridge::schema::Severity;
use crate::core::config::AppConfig;
use crate::core::models::{
    format_rate_bps, AppSnapshot, ExposureKind, MetricHistory, SecurityStatus, UiCommand,
};
use crate::guardian::engine::GuardianEngine;
use crate::monitor::connections::ConnectionMonitor;
use crate::monitor::latency::LatencyProbe;
use crate::monitor::network::{fetch_public_isp_blocking, NetworkMonitor};
use crate::ui::app::RustNoodApp;
use chrono::Utc;
use std::time::{Duration, Instant};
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
    if cli.allow_isp {
        config.strict_institutional_mode = false;
    }

    let initial_snapshot = AppSnapshot {
        strict_mode: config.strict_institutional_mode,
        exfil_threshold_kbps: config.exfil_threshold_kbps,
        exfil_sustain_secs: config.exfil_sustain_secs,
        event_log_path: config.event_log_path.to_string_lossy().to_string(),
        ..Default::default()
    };

    let (snap_tx, snap_rx) = watch::channel(initial_snapshot);
    let (cmd_tx, cmd_rx) = mpsc::channel::<UiCommand>(64);

    if cli.headless {
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(run_headless(config, snap_tx, cmd_rx, cli.ticks));
        return;
    }

    // Lanzar motor de monitoreo y guardián en runtime tokio en segundo plano.
    let bg_config = config.clone();
    std::thread::Builder::new()
        .name("rustnood-engine".to_string())
        .spawn(move || {
            let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
            rt.block_on(run_engine_loop(bg_config, snap_tx, cmd_rx, None, false));
        })
        .expect("spawn engine thread");

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("RustNood — Guardián de Red")
            .with_inner_size([1040.0, 680.0])
            .with_min_inner_size([820.0, 520.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "RustNood — Guardián de Red",
        options,
        Box::new(move |_cc| Ok(Box::new(RustNoodApp::new(snap_rx, cmd_tx)))),
    );
}

async fn run_headless(
    config: AppConfig,
    snap_tx: watch::Sender<AppSnapshot>,
    cmd_rx: mpsc::Receiver<UiCommand>,
    max_ticks: Option<u64>,
) {
    println!("=== RustNood MVP (modo --headless, 100% pasivo) ===");
    println!(
        "Modo estricto: {} | Log JSONL: {}",
        config.strict_institutional_mode,
        config.event_log_path.display()
    );
    run_engine_loop(config, snap_tx, cmd_rx, max_ticks, true).await;
}

async fn run_engine_loop(
    config: AppConfig,
    snap_tx: watch::Sender<AppSnapshot>,
    mut cmd_rx: mpsc::Receiver<UiCommand>,
    max_ticks: Option<u64>,
    print_stdout: bool,
) {
    let mut net_mon = NetworkMonitor::new();
    let mut latency_probe = LatencyProbe::new(&config.ping_target);
    let mut conn_mon = ConnectionMonitor::new();
    let mut guardian = GuardianEngine::new(
        config.alert_cooldown_secs,
        config.exfil_threshold_kbps,
        config.exfil_sustain_secs,
    );
    let mut bus = EventBus::new(config.event_log_path.clone());
    let mut history = MetricHistory::default();

    let mut strict_mode = config.strict_institutional_mode;
    let mut paused = false;
    let mut exfil_threshold_kbps = config.exfil_threshold_kbps;
    let mut exfil_sustain_secs = config.exfil_sustain_secs;
    let mut tick_count = 0u64;

    let (isp_res_tx, mut isp_res_rx) = mpsc::channel::<Result<(String, String), String>>(2);
    let mut isp_lookup_in_progress = false;

    let mut interval = tokio::time::interval(Duration::from_millis(config.poll_interval_ms));

    loop {
        interval.tick().await;

        // Procesar comandos pendientes desde la UI
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                UiCommand::TrustProcess(key) => guardian.trust_process(key),
                UiCommand::ResetWhitelist => guardian.reset_whitelist(),
                UiCommand::SetStrictMode(s) => {
                    strict_mode = s;
                }
                UiCommand::TriggerIspLookup => {
                    if !strict_mode && !isp_lookup_in_progress {
                        isp_lookup_in_progress = true;
                        let tx = isp_res_tx.clone();
                        tokio::task::spawn_blocking(move || {
                            let res = fetch_public_isp_blocking();
                            let _ = tx.blocking_send(res);
                        });
                    }
                }
                UiCommand::UpdateExfilConfig {
                    threshold_kbps,
                    sustain_secs,
                } => {
                    exfil_threshold_kbps = threshold_kbps;
                    exfil_sustain_secs = sustain_secs;
                    guardian.update_exfil_config(threshold_kbps, sustain_secs);
                }
                UiCommand::SetPaused(p) => paused = p,
            }
        }

        // Recibir resultado de lookup ISP opt-in si terminó
        while let Ok(res) = isp_res_rx.try_recv() {
            isp_lookup_in_progress = false;
            if let Ok((ip, org)) = res {
                net_mon.public_ip = Some(ip);
                net_mon.public_isp = Some(org);
            }
        }

        if paused {
            let mut cur = snap_tx.borrow().clone();
            cur.paused = true;
            cur.strict_mode = strict_mode;
            cur.isp_lookup_in_progress = isp_lookup_in_progress;
            let _ = snap_tx.send(cur);
            continue;
        }

        tick_count += 1;

        let (latency_ms, latency_method) = latency_probe.measure().await;
        let network = net_mon.sample(latency_ms, latency_method);
        let mut connections = conn_mon.snapshot_connections();

        // Evaluar reglas del Guardián
        let mut new_events = guardian.evaluate(&mut connections, network.upload_bps, Instant::now());

        // Calcular hash SHA-256 lazy para eventos generados (si hay ruta de binario)
        for ev in &mut new_events {
            if ev.process_sha256.is_none() {
                if let Some(ref path) = ev.process_path {
                    ev.process_sha256 = conn_mon.get_or_compute_sha256(path);
                }
            }
            if let Some(ref sha) = ev.process_sha256 {
                for c in &mut connections {
                    if c.pid == ev.pid && c.process_sha256.is_none() {
                        c.process_sha256 = Some(sha.clone());
                    }
                }
            }
            bus.emit(ev.clone()).await;
            if print_stdout {
                if let Ok(json_line) = serde_json::to_string(ev) {
                    println!("EVENT_JSON: {json_line}");
                }
            }
        }

        let exposed_count = connections
            .iter()
            .filter(|c| c.exposure == ExposureKind::ExposedAllInterfaces)
            .count();
        let new_process_count = connections.iter().filter(|c| c.is_new_process).count();
        let events_recent = bus.recent_vec();

        let status = if events_recent.iter().any(|e| e.severity == Severity::Critical)
            || new_process_count > 0
        {
            SecurityStatus::Alert
        } else if exposed_count > 0 || !events_recent.is_empty() {
            SecurityStatus::Attention
        } else {
            SecurityStatus::Protected
        };

        history.push_sample(
            network.download_bps / 1024.0,
            network.upload_bps / 1024.0,
            network.latency_ms.unwrap_or(0.0),
            connections.len() as f64,
            exposed_count as f64,
            events_recent.len() as f64,
        );

        if print_stdout {
            let lat_s = network
                .latency_ms
                .map(|m| format!("{:.1} ms ({})", m, network.latency_method))
                .unwrap_or_else(|| "Sin respuesta".to_string());
            let dns_s = if network.dns_servers.is_empty() {
                "—".to_string()
            } else {
                network.dns_servers.join(", ")
            };
            println!(
                "\n[Tick #{tick_count}] {} ({}) | IP: {} | GW: {} | DNS: {} | Ping: {} | ↓ {} | ↑ {}",
                network.interface_type,
                network.interface_name,
                network.local_ip,
                network.gateway_ip,
                dns_s,
                lat_s,
                format_rate_bps(network.download_bps),
                format_rate_bps(network.upload_bps),
            );
            println!(
                "  Conexiones: {} | Expuestos (0.0.0.0/::): {} | Nuevos: {} | Estado: {}",
                connections.len(),
                exposed_count,
                new_process_count,
                status.label()
            );
            for c in connections.iter().take(12) {
                let tag = if c.is_new_process {
                    "NUEVO"
                } else {
                    c.exposure.label()
                };
                println!(
                    "    - [{tag}] {} {} (PID {:?}) {}:{} -> {}:{} ({})",
                    c.protocol,
                    c.process_name,
                    c.pid,
                    c.local_addr,
                    c.local_port,
                    c.remote_ip,
                    c.remote_port,
                    c.state
                );
            }
            if connections.len() > 12 {
                println!("    ... y {} sockets más", connections.len() - 12);
            }
        }

        let snap = AppSnapshot {
            network,
            connections,
            history: history.clone(),
            events: events_recent,
            status,
            trusted_count: guardian.trusted_count(),
            exposed_count,
            new_process_count,
            strict_mode,
            paused: false,
            isp_lookup_in_progress,
            exfil_threshold_kbps,
            exfil_sustain_secs,
            event_log_path: bus.log_path().to_string_lossy().to_string(),
            last_updated: Utc::now(),
            tick_count,
        };
        let _ = snap_tx.send(snap);

        if let Some(limit) = max_ticks {
            if tick_count >= limit {
                break;
            }
        }
    }
}
