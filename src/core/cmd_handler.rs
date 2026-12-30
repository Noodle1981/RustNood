use crate::agent_bridge::schema::SecurityEvent;
use crate::core::models::{LanScanState, UiCommand};
use crate::guardian::engine::GuardianEngine;
use crate::monitor::arp::{read_arp_table_blocking, ArpEntry};
use crate::monitor::connections::ConnectionMonitor;
use crate::monitor::ip_intel::IpIntelManager;
use crate::monitor::lan_scanner::{scan_subnet_active, DiscoveredHost};
use crate::monitor::network::{fetch_public_isp_blocking, NetworkMonitor, PublicIspInfo};
use crate::storage::db::{KnownDeviceRecord, Storage, StoredEventRecord, TrustedProcessRecord};
use chrono::Utc;
use std::time::Instant;
use tokio::sync::mpsc;

pub struct CmdContext<'a> {
    pub db: &'a Option<Storage>,
    pub net_mon: &'a NetworkMonitor,
    pub conn_mon: &'a mut ConnectionMonitor,
    pub guardian: &'a mut GuardianEngine,
    pub ip_intel: &'a mut IpIntelManager,
    pub lan_state: &'a mut LanScanState,
    pub stored_devices: &'a mut Vec<KnownDeviceRecord>,
    pub strict_mode: &'a mut bool,
    pub paused: &'a mut bool,
    pub exfil_threshold_kbps: &'a mut f64,
    pub exfil_sustain_secs: &'a mut u64,
    pub isp_lookup_in_progress: &'a mut bool,
    pub last_isp_attempt: &'a mut Option<Instant>,
    pub isp_res_tx: &'a mpsc::Sender<Result<PublicIspInfo, String>>,
    pub lan_prog_tx: &'a mpsc::Sender<f32>,
    pub lan_res_tx: &'a mpsc::Sender<(Vec<DiscoveredHost>, String)>,
}

pub fn handle_ui_command(cmd: UiCommand, ctx: &mut CmdContext<'_>) {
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
                    .and_then(|p| ctx.conn_mon.get_or_compute_sha256(p))
            });
            ctx.guardian
                .trust_process(process_key.clone(), computed_sha.clone());
            if let Some(ref storage) = ctx.db {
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
            ctx.guardian.reset_whitelist();
            if let Some(ref storage) = ctx.db {
                let _ = storage.clear_trusted_processes();
            }
        }
        UiCommand::SetStrictMode(s) => {
            *ctx.strict_mode = s;
            ctx.ip_intel.set_strict_mode(s);
            if let Some(ref storage) = ctx.db {
                let _ = storage.set_setting("strict_mode", if s { "true" } else { "false" });
            }
            if !*ctx.strict_mode
                && ctx.net_mon.public_isp.is_none()
                && !*ctx.isp_lookup_in_progress
            {
                spawn_isp_lookup(ctx.isp_lookup_in_progress, ctx.last_isp_attempt, ctx.isp_res_tx);
            }
        }
        UiCommand::TriggerIspLookup => {
            if !*ctx.strict_mode && !*ctx.isp_lookup_in_progress {
                spawn_isp_lookup(ctx.isp_lookup_in_progress, ctx.last_isp_attempt, ctx.isp_res_tx);
            }
        }
        UiCommand::UpdateExfilConfig {
            threshold_kbps,
            sustain_secs,
        } => {
            *ctx.exfil_threshold_kbps = threshold_kbps.max(128.0);
            *ctx.exfil_sustain_secs = sustain_secs.max(3);
            ctx.guardian
                .update_exfil_config(*ctx.exfil_threshold_kbps, *ctx.exfil_sustain_secs);
            if let Some(ref storage) = ctx.db {
                let _ = storage.set_setting(
                    "exfil_threshold_kbps",
                    &ctx.exfil_threshold_kbps.to_string(),
                );
                let _ = storage
                    .set_setting("exfil_sustain_secs", &ctx.exfil_sustain_secs.to_string());
            }
        }
        UiCommand::SetPaused(p) => {
            *ctx.paused = p;
        }
        UiCommand::RefreshArpLan => {
            let lip = ctx.net_mon.local_ip().to_string();
            let gip = ctx.net_mon.gateway_ip().to_string();
            let res_tx = ctx.lan_res_tx.clone();
            tokio::task::spawn_blocking(move || {
                let hosts = arp_to_discovered(read_arp_table_blocking(), &lip, &gip);
                let _ = res_tx.blocking_send((hosts, "ARP Pasivo".to_string()));
            });
        }
        UiCommand::TriggerActiveLanScan => {
            if !*ctx.strict_mode && !ctx.lan_state.scanning {
                ctx.lan_state.scanning = true;
                ctx.lan_state.progress = 0.02;
                let lip = ctx.net_mon.local_ip().to_string();
                let gip = ctx.net_mon.gateway_ip().to_string();
                // Equipos que ya tienen hostname o alias guardado en SQLite no se vuelven a interrogar
                let mut cached_ids = std::collections::HashSet::new();
                for dev in ctx.stored_devices.iter() {
                    let has_name = dev
                        .custom_name
                        .as_deref()
                        .map(|s| !s.trim().is_empty())
                        .unwrap_or(false)
                        || dev
                            .hostname
                            .as_deref()
                            .map(|s| !s.trim().is_empty())
                            .unwrap_or(false);
                    if has_name {
                        cached_ids.insert(dev.device_id.clone());
                        cached_ids.insert(format!("ip:{}", dev.last_ip));
                    }
                }
                let ptx = ctx.lan_prog_tx.clone();
                let rtx = ctx.lan_res_tx.clone();
                tokio::spawn(async move {
                    let hosts = scan_subnet_active(&lip, &gip, cached_ids, ptx).await;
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
            if let Some(ref storage) = ctx.db {
                let _ = storage.register_device_metadata(
                    &device_id,
                    custom_name.as_deref(),
                    &device_kind,
                    trust_state,
                    &notes,
                );
                if let Ok(devs) = storage.load_known_devices() {
                    *ctx.stored_devices = devs;
                }
            }
            for d in &mut ctx.lan_state.devices {
                if d.device_id == device_id {
                    d.custom_name = custom_name.clone();
                    d.device_kind = device_kind.clone();
                    d.trust_state = trust_state;
                    d.notes = notes.clone();
                }
            }
        }
        UiCommand::SaveSetting { key, value } => {
            if let Some(ref storage) = ctx.db {
                let _ = storage.set_setting(&key, &value);
            }
        }
    }
}

pub fn spawn_isp_lookup(
    in_progress: &mut bool,
    last_attempt: &mut Option<Instant>,
    tx: &mpsc::Sender<Result<PublicIspInfo, String>>,
) {
    *in_progress = true;
    *last_attempt = Some(Instant::now());
    let tx_clone = tx.clone();
    tokio::task::spawn_blocking(move || {
        let res = fetch_public_isp_blocking();
        let _ = tx_clone.blocking_send(res);
    });
}

pub fn arp_to_discovered(
    arp: Vec<ArpEntry>,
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

pub fn persist_event_if_db(db: &Option<Storage>, ev: &SecurityEvent) {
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
