#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_bridge;
mod core;
mod guardian;
mod monitor;
mod storage;
mod ui;

use crate::agent_bridge::bus::EventBus;
use crate::agent_bridge::schema::{EventKind, SecurityEvent, Severity};
use crate::core::config::AppConfig;
use crate::core::models::{
    format_rate_bps, AppSnapshot, ExposureKind, LanScanState, MetricHistory, SecurityStatus,
    UiCommand,
};
use crate::guardian::engine::GuardianEngine;
use crate::guardian::firewall_advisor::read_firewall_report;
use crate::monitor::connections::ConnectionMonitor;
use crate::monitor::firewall_drops::FirewallDropTailer;
use crate::monitor::ip_intel::IpIntelManager;
use crate::monitor::lan_scanner::{
    merge_lan_devices, read_arp_table_blocking, scan_subnet_active, subnet_cidr_from_ip,
    DiscoveredHost,
};
use crate::monitor::latency::LatencyProbe;
use crate::monitor::network::{fetch_public_isp_blocking, NetworkMonitor, PublicIspInfo};
use crate::storage::db::{
    parse_rfc3339_or_now, Storage, StoredEventRecord, TrustedProcessRecord,
};
use crate::ui::app::{InitialUiPrefs, RustNoodApp};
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

    // Cargar preferencias iniciales de SQLite para arrancar la UI con tema y flags guardados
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
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(run_headless(config, snap_tx, cmd_rx, cli.ticks));
        return;
    }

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

async fn run_headless(
    config: AppConfig,
    snap_tx: watch::Sender<AppSnapshot>,
    cmd_rx: mpsc::Receiver<UiCommand>,
    max_ticks: Option<u64>,
) {
    println!("=== RustNood (modo --headless) ===");
    println!(
        "Modo estricto: {} | DB: {} | Log JSONL: {}",
        config.strict_institutional_mode,
        config.db_path.display(),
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
    let db = Storage::open(&config.db_path).ok();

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

    // Hidratar desde SQLite (procesos confiables, alertas previas, caché IP y dispositivos LAN)
    let mut initial_ip_cache = std::collections::HashMap::new();
    let mut stored_devices = Vec::new();
    if let Some(ref storage) = db {
        if let Ok(procs) = storage.load_trusted_processes() {
            for (_, rec) in procs {
                guardian.seed_trusted(rec.process_key, rec.sha256);
            }
        }
        if let Ok(cached_ips) = storage.load_valid_ip_intel(Utc::now().timestamp()) {
            initial_ip_cache = cached_ips;
        }
        if let Ok(devs) = storage.load_known_devices() {
            stored_devices = devs;
        }
        if let Ok(stored_evs) = storage.load_recent_events(120) {
            let mut hydrated = Vec::with_capacity(stored_evs.len());
            for se in stored_evs {
                let sev = Severity::from_str(&se.severity);
                let kind = EventKind::from_str(&se.event_kind);
                let first_dt = parse_rfc3339_or_now(&se.first_seen);
                let last_dt = parse_rfc3339_or_now(&se.last_seen);
                guardian.seed_active_alert(
                    se.alert_key.clone(),
                    first_dt,
                    last_dt,
                    se.occurrences,
                    sev,
                );
                hydrated.push(SecurityEvent {
                    event_id: se.event_id,
                    timestamp: last_dt,
                    severity: sev,
                    event_kind: kind,
                    pid: se.pid,
                    process_name: se.process_name,
                    process_path: se.process_path,
                    process_sha256: se.process_sha256,
                    local_addr: se.local_addr,
                    local_port: se.local_port,
                    remote_ip: se.remote_ip,
                    remote_port: se.remote_port,
                    protocol: se.protocol,
                    reason: se.reason,
                    alert_key: se.alert_key,
                    occurrences: se.occurrences,
                    service_name: se.service_name,
                    advice: se.advice,
                    firewall_protected: se.firewall_protected,
                });
            }
            bus.seed_recent(hydrated);
        }
    }

    let mut strict_mode = config.strict_institutional_mode;
    let mut ip_intel = IpIntelManager::new(initial_ip_cache, strict_mode);
    let mut drop_tailer = FirewallDropTailer::new();
    drop_tailer.poll();

    let mut firewall_report = read_firewall_report();
    let mut last_fw_refresh = Instant::now();
    let mut last_drop_poll = Instant::now();

    // Estado LAN inicial (lectura ARP pasiva inmediata)
    let mut lan_state = LanScanState {
        subnet_cidr: subnet_cidr_from_ip(net_mon.local_ip())
            .map(|(_, c)| c)
            .unwrap_or_default(),
        last_scan_mode: "ARP Pasivo".to_string(),
        ..Default::default()
    };
    {
        let arp_hosts = arp_to_discovered(read_arp_table_blocking(), net_mon.local_ip(), net_mon.gateway_ip());
        let (merged, to_persist, _) = merge_lan_devices(
            &arp_hosts,
            &stored_devices,
            net_mon.local_ip(),
            net_mon.gateway_ip(),
        );
        if let Some(ref storage) = db {
            for rec in &to_persist {
                let _ = storage.upsert_device(rec);
            }
            if let Ok(devs) = storage.load_known_devices() {
                stored_devices = devs;
            }
        }
        lan_state.devices = merged;
        lan_state.last_scan_at = Some(Utc::now().format("%H:%M:%S").to_string());
    }

    let mut paused = false;
    let mut exfil_threshold_kbps = config.exfil_threshold_kbps;
    let mut exfil_sustain_secs = config.exfil_sustain_secs;
    let mut tick_count = 0u64;

    let (isp_res_tx, mut isp_res_rx) = mpsc::channel::<Result<PublicIspInfo, String>>(2);
    let mut isp_lookup_in_progress = false;
    let mut last_isp_attempt: Option<Instant> = None;

    let (lan_prog_tx, mut lan_prog_rx) = mpsc::channel::<f32>(32);
    let (lan_res_tx, mut lan_res_rx) = mpsc::channel::<(Vec<DiscoveredHost>, String)>(2);

    let mut interval = tokio::time::interval(Duration::from_millis(config.poll_interval_ms));

    loop {
        interval.tick().await;

        // 1. Procesar comandos desde la UI
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                UiCommand::TrustProcess {
                    process_key,
                    process_name,
                    process_path,
                    sha256,
                } => {
                    let computed_sha = sha256.or_else(|| {
                        process_path
                            .as_deref()
                            .and_then(|p| conn_mon.get_or_compute_sha256(p))
                    });
                    guardian.trust_process(process_key.clone(), computed_sha.clone());
                    if let Some(ref storage) = db {
                        let _ = storage.upsert_trusted_process(&TrustedProcessRecord {
                            process_key: process_key.to_lowercase(),
                            process_name,
                            process_path,
                            sha256: computed_sha,
                            trusted_at: Utc::now().to_rfc3339(),
                        });
                    }
                }
                UiCommand::ResetWhitelist => {
                    guardian.reset_whitelist();
                    if let Some(ref storage) = db {
                        let _ = storage.clear_trusted_processes();
                    }
                }
                UiCommand::SetStrictMode(s) => {
                    strict_mode = s;
                    ip_intel.set_strict_mode(s);
                    if let Some(ref storage) = db {
                        let _ = storage.set_setting("strict_mode", if s { "true" } else { "false" });
                    }
                    if !strict_mode && net_mon.public_isp.is_none() && !isp_lookup_in_progress {
                        isp_lookup_in_progress = true;
                        last_isp_attempt = Some(Instant::now());
                        let tx_clone = isp_res_tx.clone();
                        tokio::task::spawn_blocking(move || {
                            let res = fetch_public_isp_blocking();
                            let _ = tx_clone.blocking_send(res);
                        });
                    }
                }
                UiCommand::TriggerIspLookup => {
                    if !strict_mode && !isp_lookup_in_progress {
                        isp_lookup_in_progress = true;
                        last_isp_attempt = Some(Instant::now());
                        let tx_clone = isp_res_tx.clone();
                        tokio::task::spawn_blocking(move || {
                            let res = fetch_public_isp_blocking();
                            let _ = tx_clone.blocking_send(res);
                        });
                    }
                }
                UiCommand::UpdateExfilConfig {
                    threshold_kbps,
                    sustain_secs,
                } => {
                    exfil_threshold_kbps = threshold_kbps.max(128.0);
                    exfil_sustain_secs = sustain_secs.max(3);
                    guardian.update_exfil_config(exfil_threshold_kbps, exfil_sustain_secs);
                    if let Some(ref storage) = db {
                        let _ = storage.set_setting(
                            "exfil_threshold_kbps",
                            &exfil_threshold_kbps.to_string(),
                        );
                        let _ = storage.set_setting(
                            "exfil_sustain_secs",
                            &exfil_sustain_secs.to_string(),
                        );
                    }
                }
                UiCommand::SetPaused(p) => {
                    paused = p;
                }
                UiCommand::RefreshArpLan => {
                    let lip = net_mon.local_ip().to_string();
                    let gip = net_mon.gateway_ip().to_string();
                    let res_tx = lan_res_tx.clone();
                    tokio::task::spawn_blocking(move || {
                        let hosts = arp_to_discovered(read_arp_table_blocking(), &lip, &gip);
                        let _ = res_tx.blocking_send((hosts, "ARP Pasivo".to_string()));
                    });
                }
                UiCommand::TriggerActiveLanScan => {
                    if !strict_mode && !lan_state.scanning {
                        lan_state.scanning = true;
                        lan_state.progress = 0.02;
                        let lip = net_mon.local_ip().to_string();
                        let gip = net_mon.gateway_ip().to_string();
                        let ptx = lan_prog_tx.clone();
                        let rtx = lan_res_tx.clone();
                        tokio::spawn(async move {
                            let hosts = scan_subnet_active(&lip, &gip, ptx).await;
                            let _ = rtx.send((hosts, "Escaneo Activo /24".to_string())).await;
                        });
                    }
                }
                UiCommand::RegisterLanDevice {
                    device_id,
                    custom_name,
                    device_kind,
                    trust_state,
                    notes,
                } => {
                    if let Some(ref storage) = db {
                        let _ = storage.register_device_metadata(
                            &device_id,
                            custom_name.as_deref(),
                            &device_kind,
                            trust_state,
                            &notes,
                        );
                        if let Ok(devs) = storage.load_known_devices() {
                            stored_devices = devs;
                        }
                    }
                    for d in &mut lan_state.devices {
                        if d.device_id == device_id {
                            d.custom_name = custom_name.clone();
                            d.device_kind = device_kind.clone();
                            d.trust_state = trust_state;
                            d.notes = notes.clone();
                        }
                    }
                }
                UiCommand::SaveSetting { key, value } => {
                    if let Some(ref storage) = db {
                        let _ = storage.set_setting(&key, &value);
                    }
                }
            }
        }

        // 2. Auto-reintento de ISP cada 60s si modo estricto está desactivado y falta ISP
        if !strict_mode
            && net_mon.public_isp.is_none()
            && !isp_lookup_in_progress
            && last_isp_attempt
                .map(|t| t.elapsed() >= Duration::from_secs(60))
                .unwrap_or(true)
        {
            isp_lookup_in_progress = true;
            last_isp_attempt = Some(Instant::now());
            let tx_clone = isp_res_tx.clone();
            tokio::task::spawn_blocking(move || {
                let res = fetch_public_isp_blocking();
                let _ = tx_clone.blocking_send(res);
            });
        }

        // Recibir resultado de ISP
        while let Ok(res) = isp_res_rx.try_recv() {
            isp_lookup_in_progress = false;
            match res {
                Ok(info) => {
                    net_mon.public_ip = Some(info.ip);
                    net_mon.public_isp = Some(info.isp);
                    net_mon.public_location = info.location;
                    net_mon.public_isp_error = None;
                }
                Err(err) => {
                    net_mon.public_isp_error = Some(err);
                }
            }
        }

        // Recibir progreso y resultados de escaneo LAN
        while let Ok(prog) = lan_prog_rx.try_recv() {
            lan_state.progress = prog;
        }
        while let Ok((hosts, mode)) = lan_res_rx.try_recv() {
            lan_state.scanning = false;
            lan_state.progress = 1.0;
            lan_state.last_scan_mode = mode.clone();
            lan_state.last_scan_at = Some(Utc::now().format("%H:%M:%S").to_string());
            lan_state.subnet_cidr = subnet_cidr_from_ip(net_mon.local_ip())
                .map(|(_, c)| c)
                .unwrap_or_default();

            let (merged, to_persist, newly_seen) = merge_lan_devices(
                &hosts,
                &stored_devices,
                net_mon.local_ip(),
                net_mon.gateway_ip(),
            );
            if let Some(ref storage) = db {
                for rec in &to_persist {
                    let _ = storage.upsert_device(rec);
                }
                if let Ok(devs) = storage.load_known_devices() {
                    stored_devices = devs;
                }
            }
            lan_state.devices = merged;

            // Emitir evento si en escaneo activo apareció un equipo nuevo no registrado
            if mode.contains("Activo") {
                for dev in newly_seen {
                    let alert_key = format!("landev:{}", dev.device_id);
                    let ev = SecurityEvent::new(
                        Severity::Warning,
                        EventKind::NewLanDevice,
                        None,
                        dev.display_name(),
                        None,
                        None,
                        dev.ip.clone(),
                        0,
                        dev.mac.clone().unwrap_or_else(|| "Sin MAC".to_string()),
                        0,
                        "LAN".to_string(),
                        format!(
                            "Nuevo equipo detectado en tu red local: {} ({})",
                            dev.display_name(),
                            dev.ip
                        ),
                    )
                    .with_context(
                        alert_key,
                        1,
                        Some(dev.device_kind.clone()),
                        Some("Regístralo como Confiable en la pestaña Red Local si lo reconoces.".to_string()),
                        false,
                    );
                    persist_event_if_db(&db, &ev);
                    bus.emit(ev).await;
                }
            }
        }

        // Drenar resultados de IpIntel y guardarlos en caché SQLite
        let new_intel = ip_intel.poll_results();
        if let Some(ref storage) = db {
            for rec in &new_intel {
                let _ = storage.upsert_ip_intel(rec);
            }
        }

        // Refrescar Firewall cada 30s y log de drops cada 3s
        if last_fw_refresh.elapsed() >= Duration::from_secs(30) {
            firewall_report = read_firewall_report();
            last_fw_refresh = Instant::now();
        }
        if last_drop_poll.elapsed() >= Duration::from_secs(3) {
            drop_tailer.poll();
            last_drop_poll = Instant::now();
        }

        if paused {
            let mut cur = snap_tx.borrow().clone();
            cur.paused = true;
            cur.strict_mode = strict_mode;
            cur.isp_lookup_in_progress = isp_lookup_in_progress;
            cur.lan = lan_state.clone();
            cur.firewall = firewall_report.clone();
            let _ = snap_tx.send(cur);
            continue;
        }

        tick_count += 1;

        let (latency_ms, latency_method) = latency_probe.measure().await;
        let network = net_mon.sample(latency_ms, latency_method);
        let mut connections = conn_mon.snapshot_connections();

        // Enriquecer conexiones con DNS inverso / GeoIP asíncrono
        for c in &mut connections {
            if let Some(intel) = ip_intel.get_or_queue(&c.remote_ip) {
                c.remote_domain = intel.ptr_domain.clone();
                c.remote_country = intel.country_code.clone();
                c.remote_org = intel.org_asn.clone();
            }
        }

        // Evaluar reglas del Guardián (con ports_db + FirewallAdvisor + deduplicación con estado)
        let mut outcome = guardian.evaluate(
            &mut connections,
            &firewall_report,
            network.upload_bps,
            Instant::now(),
        );

        for (alert_key, occ, ts) in outcome.touched_alerts {
            bus.touch_occurrence(&alert_key, occ, ts);
        }

        for ev in &mut outcome.emitted_events {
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
            persist_event_if_db(&db, ev);
            bus.emit(ev.clone()).await;
            if print_stdout {
                if let Ok(json_line) = serde_json::to_string(ev) {
                    println!("EVENT_JSON: {json_line}");
                }
            }
        }

        let exposed_count = connections
            .iter()
            .filter(|c| c.exposure == ExposureKind::ExposedAllInterfaces && !c.firewall_protected)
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

        let mut drops = drop_tailer.recent_vec();
        for d in &mut drops {
            if let Some(intel) = ip_intel.get_or_queue(&d.src_ip) {
                let mut parts = Vec::new();
                if let Some(ref dom) = intel.ptr_domain {
                    parts.push(dom.clone());
                }
                if let Some(ref cc) = intel.country_code {
                    parts.push(cc.clone());
                }
                if let Some(ref org) = intel.org_asn {
                    parts.push(org.clone());
                }
                if !parts.is_empty() {
                    d.remote_info = Some(parts.join(" · "));
                }
            }
        }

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
                "  Conexiones: {} | Expuestos sin FW: {} | FW reglas Allow: {} | Equipos LAN: {} | Alertas únicas: {}",
                connections.len(),
                exposed_count,
                firewall_report.inbound_allow_rules.len(),
                lan_state.devices.len(),
                events_recent.len()
            );
        }

        let snap = AppSnapshot {
            network,
            connections,
            history: history.clone(),
            events: events_recent,
            firewall: firewall_report.clone(),
            firewall_drops: drops,
            drop_log_status: drop_tailer.status(),
            lan: lan_state.clone(),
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
            db_path: config.db_path.to_string_lossy().to_string(),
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

fn arp_to_discovered(
    arp: Vec<crate::monitor::lan_scanner::ArpEntry>,
    local_ip: &str,
    gateway_ip: &str,
) -> Vec<DiscoveredHost> {
    let mut hosts: Vec<DiscoveredHost> = arp
        .into_iter()
        .map(|a| DiscoveredHost {
            ip: a.ip,
            mac: Some(a.mac),
            hostname: None,
            rtt_ms: None,
            open_ports: Vec::new(),
        })
        .collect();

    if let Ok(local_v4) = local_ip.parse::<std::net::Ipv4Addr>() {
        if !hosts.iter().any(|h| h.ip == local_v4) {
            hosts.push(DiscoveredHost {
                ip: local_v4,
                mac: None,
                hostname: None,
                rtt_ms: Some(0.1),
                open_ports: Vec::new(),
            });
        }
    }
    if let Ok(gw_v4) = gateway_ip.parse::<std::net::Ipv4Addr>() {
        if !hosts.iter().any(|h| h.ip == gw_v4) {
            hosts.push(DiscoveredHost {
                ip: gw_v4,
                mac: None,
                hostname: None,
                rtt_ms: None,
                open_ports: Vec::new(),
            });
        }
    }
    hosts
}

fn persist_event_if_db(db: &Option<Storage>, ev: &SecurityEvent) {
    let Some(storage) = db else {
        return;
    };
    let ts = ev.timestamp.to_rfc3339();
    let rec = StoredEventRecord {
        event_id: ev.event_id.clone(),
        alert_key: if ev.alert_key.is_empty() {
            ev.event_id.clone()
        } else {
            ev.alert_key.clone()
        },
        first_seen: ts.clone(),
        last_seen: ts,
        occurrences: ev.occurrences,
        severity: format!("{:?}", ev.severity),
        event_kind: format!("{:?}", ev.event_kind),
        pid: ev.pid,
        process_name: ev.process_name.clone(),
        process_path: ev.process_path.clone(),
        process_sha256: ev.process_sha256.clone(),
        local_addr: ev.local_addr.clone(),
        local_port: ev.local_port,
        remote_ip: ev.remote_ip.clone(),
        remote_port: ev.remote_port,
        protocol: ev.protocol.clone(),
        service_name: ev.service_name.clone(),
        firewall_protected: ev.firewall_protected,
        reason: ev.reason.clone(),
        advice: ev.advice.clone(),
    };
    let _ = storage.upsert_security_event(&rec);
}
