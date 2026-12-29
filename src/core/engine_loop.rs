use crate::agent_bridge::bus::EventBus;
use crate::agent_bridge::schema::{EventKind, SecurityEvent, Severity};
use crate::core::cmd_handler::{
    arp_to_discovered, handle_ui_command, persist_event_if_db, spawn_isp_lookup, CmdContext,
};
use crate::core::config::AppConfig;
use crate::core::models::{
    format_rate_bps, AppSnapshot, ExposureKind, LanScanState, MetricHistory, SecurityStatus,
    UiCommand,
};
use crate::guardian::engine::GuardianEngine;
use crate::guardian::firewall_advisor::read_firewall_report;
use crate::monitor::arp::{read_arp_table_blocking, subnet_cidr_from_ip};
use crate::monitor::connections::ConnectionMonitor;
use crate::monitor::firewall_drops::FirewallDropTailer;
use crate::monitor::ip_intel::IpIntelManager;
use crate::monitor::lan_scanner::{merge_lan_devices, DiscoveredHost};
use crate::monitor::latency::LatencyProbe;
use crate::monitor::network::{NetworkMonitor, PublicIspInfo};
use crate::storage::db::{parse_rfc3339_or_now, Storage};
use chrono::Utc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};

pub async fn run_headless(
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

pub async fn run_engine_loop(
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

    let mut lan_state = LanScanState {
        subnet_cidr: subnet_cidr_from_ip(net_mon.local_ip())
            .map(|(_, c)| c)
            .unwrap_or_default(),
        last_scan_mode: "ARP Pasivo".to_string(),
        ..Default::default()
    };
    {
        let arp_hosts =
            arp_to_discovered(read_arp_table_blocking(), net_mon.local_ip(), net_mon.gateway_ip());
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

        while let Ok(cmd) = cmd_rx.try_recv() {
            let mut ctx = CmdContext {
                db: &db,
                net_mon: &net_mon,
                conn_mon: &mut conn_mon,
                guardian: &mut guardian,
                ip_intel: &mut ip_intel,
                lan_state: &mut lan_state,
                stored_devices: &mut stored_devices,
                strict_mode: &mut strict_mode,
                paused: &mut paused,
                exfil_threshold_kbps: &mut exfil_threshold_kbps,
                exfil_sustain_secs: &mut exfil_sustain_secs,
                isp_lookup_in_progress: &mut isp_lookup_in_progress,
                last_isp_attempt: &mut last_isp_attempt,
                isp_res_tx: &isp_res_tx,
                lan_prog_tx: &lan_prog_tx,
                lan_res_tx: &lan_res_tx,
            };
            handle_ui_command(cmd, &mut ctx);
        }

        if !strict_mode
            && net_mon.public_isp.is_none()
            && !isp_lookup_in_progress
            && last_isp_attempt
                .map(|t| t.elapsed() >= Duration::from_secs(60))
                .unwrap_or(true)
        {
            spawn_isp_lookup(&mut isp_lookup_in_progress, &mut last_isp_attempt, &isp_res_tx);
        }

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

        let new_intel = ip_intel.poll_results();
        if let Some(ref storage) = db {
            for rec in &new_intel {
                let _ = storage.upsert_ip_intel(rec);
            }
        }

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

        for c in &mut connections {
            if let Some(intel) = ip_intel.get_or_queue(&c.remote_ip) {
                c.remote_domain = intel.ptr_domain.clone();
                c.remote_country = intel.country_code.clone();
                c.remote_org = intel.org_asn.clone();
            }
            if c.process_sha256.is_none() && guardian.has_trusted_hash(&c.process_key()) {
                if let Some(ref path) = c.process_path {
                    c.process_sha256 = conn_mon.get_or_compute_sha256(path);
                }
            }
        }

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
