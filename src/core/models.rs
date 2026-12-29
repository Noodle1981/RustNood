use crate::agent_bridge::schema::SecurityEvent;
use crate::guardian::firewall_advisor::FirewallReport;
use crate::guardian::ports_db::RiskLevel;
use crate::storage::db::DeviceTrust;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const HISTORY_LEN: usize = 60;

#[derive(Clone, Debug, Default)]
pub struct NetworkHealth {
    pub interface_name: String,
    pub interface_type: String,
    pub local_ip: String,
    pub gateway_ip: String,
    pub dns_servers: Vec<String>,
    pub public_isp: Option<String>,
    pub public_ip: Option<String>,
    pub public_location: Option<String>,
    pub public_isp_error: Option<String>,
    pub download_bps: f64,
    pub upload_bps: f64,
    pub latency_ms: Option<f64>,
    pub latency_method: String,
    pub uptime_secs: u64,
    pub link_speed_mbps: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExposureKind {
    /// Solo escucha en 127.0.0.1 / ::1
    LocalOnly,
    /// Escucha en 0.0.0.0 / :: (expuesto a toda la red)
    ExposedAllInterfaces,
    /// Conexión saliente hacia una IP externa o de red local
    ExternalOutbound,
    /// Socket escuchando en una IP específica de interfaz
    ExternalInbound,
}

impl ExposureKind {
    pub fn label(&self) -> &'static str {
        match self {
            ExposureKind::LocalOnly => "LOCAL",
            ExposureKind::ExposedAllInterfaces => "EXPUESTO 0.0.0.0",
            ExposureKind::ExternalOutbound => "EXTERNO",
            ExposureKind::ExternalInbound => "INTERFAZ",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnDirection {
    Listening,
    Inbound,
    Outbound,
    Loopback,
}

impl ConnDirection {
    pub fn label(&self) -> &'static str {
        match self {
            ConnDirection::Listening => "ESCUCHANDO",
            ConnDirection::Inbound => "⬅ ENTRANTE",
            ConnDirection::Outbound => "➡ SALIENTE",
            ConnDirection::Loopback => "LOCAL",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ActiveConnection {
    pub protocol: String,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_ip: String,
    pub remote_port: u16,
    pub state: String,
    pub pid: Option<u32>,
    pub process_name: String,
    pub process_path: Option<String>,
    pub process_sha256: Option<String>,
    pub exposure: ExposureKind,
    pub direction: ConnDirection,
    pub service_name: String,
    pub risk_level: RiskLevel,
    pub port_advice: String,
    pub firewall_protected: bool,
    pub remote_domain: Option<String>,
    pub remote_country: Option<String>,
    pub remote_org: Option<String>,
    pub is_new_process: bool,
    pub is_trusted: bool,
}

impl ActiveConnection {
    /// Clave normalizada para whitelist persistente (ruta si existe, si no nombre).
    pub fn process_key(&self) -> String {
        if let Some(path) = &self.process_path {
            if !path.is_empty() {
                return path.to_lowercase();
            }
        }
        self.process_name.to_lowercase()
    }

    pub fn is_closed_state(&self) -> bool {
        matches!(
            self.state.as_str(),
            "TIMEWAIT" | "TIME_WAIT" | "CLOSEWAIT" | "CLOSE_WAIT" | "FINWAIT1" | "FINWAIT2" | "CLOSED" | "CLOSING" | "LASTACK"
        )
    }

    pub fn is_remote_public(&self) -> bool {
        let Ok(ip) = self.remote_ip.parse::<std::net::IpAddr>() else {
            return false;
        };
        !is_non_public_ip(ip)
    }
}

pub fn is_non_public_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (v4.octets()[0] == 100 && (v4.octets()[1] & 0b1100_0000) == 64) // CGNAT 100.64/10
        }
        std::net::IpAddr::V6(v6) => {
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || ((v6.segments()[0] & 0xfe00) == 0xfc00) // ULA fc00::/7
                || ((v6.segments()[0] & 0xffc0) == 0xfe80) // link-local fe80::/10
        }
    }
}

#[derive(Clone, Debug)]
pub struct FirewallDropEvent {
    pub timestamp: String,
    pub src_ip: String,
    pub dst_port: u16,
    pub protocol: String,
    pub service_name: String,
    pub remote_info: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DropLogStatus {
    Active { path: String },
    FileNotFound { path: String },
    PermissionDenied { path: String },
}

impl Default for DropLogStatus {
    fn default() -> Self {
        DropLogStatus::FileNotFound {
            path: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct LanDevice {
    pub device_id: String,
    pub ip: String,
    pub mac: Option<String>,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub custom_name: Option<String>,
    pub device_kind: String,
    pub trust_state: DeviceTrust,
    pub notes: String,
    pub online: bool,
    pub is_gateway: bool,
    pub is_local_host: bool,
    pub rtt_ms: Option<f64>,
    pub open_ports: Vec<u16>,
    pub first_seen: String,
    pub last_seen: String,
}

impl LanDevice {
    pub fn display_name(&self) -> String {
        if let Some(ref custom) = self.custom_name {
            if !custom.trim().is_empty() {
                return custom.clone();
            }
        }
        if self.is_gateway {
            return "Router / Gateway".to_string();
        }
        if self.is_local_host {
            return "Este equipo".to_string();
        }
        if let Some(ref host) = self.hostname {
            if !host.trim().is_empty() {
                return host.clone();
            }
        }
        if let Some(ref vendor) = self.vendor {
            return format!("Equipo {vendor}");
        }
        self.ip.clone()
    }
}

#[derive(Clone, Debug, Default)]
pub struct LanScanState {
    pub devices: Vec<LanDevice>,
    pub scanning: bool,
    pub progress: f32,
    pub subnet_cidr: String,
    pub last_scan_mode: String,
    pub last_scan_at: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MetricHistory {
    pub rx_kbps: VecDeque<f64>,
    pub tx_kbps: VecDeque<f64>,
    pub latency_ms: VecDeque<f64>,
    pub active_connections: VecDeque<f64>,
    pub exposed_ports: VecDeque<f64>,
    pub alert_count: VecDeque<f64>,
}

impl Default for MetricHistory {
    fn default() -> Self {
        let zeros = || VecDeque::from(vec![0.0; HISTORY_LEN]);
        Self {
            rx_kbps: zeros(),
            tx_kbps: zeros(),
            latency_ms: zeros(),
            active_connections: zeros(),
            exposed_ports: zeros(),
            alert_count: zeros(),
        }
    }
}

impl MetricHistory {
    pub fn push_sample(
        &mut self,
        rx_kbps: f64,
        tx_kbps: f64,
        latency_ms: f64,
        connections: f64,
        exposed: f64,
        alerts: f64,
    ) {
        push_ring(&mut self.rx_kbps, rx_kbps);
        push_ring(&mut self.tx_kbps, tx_kbps);
        push_ring(&mut self.latency_ms, latency_ms);
        push_ring(&mut self.active_connections, connections);
        push_ring(&mut self.exposed_ports, exposed);
        push_ring(&mut self.alert_count, alerts);
    }
}

fn push_ring(q: &mut VecDeque<f64>, val: f64) {
    if q.len() >= HISTORY_LEN {
        q.pop_front();
    }
    q.push_back(if val.is_finite() && val >= 0.0 {
        val
    } else {
        0.0
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecurityStatus {
    Protected,
    Attention,
    Alert,
}

impl SecurityStatus {
    pub fn label(&self) -> &'static str {
        match self {
            SecurityStatus::Protected => "Protegido",
            SecurityStatus::Attention => "Atención",
            SecurityStatus::Alert => "Alerta",
        }
    }
}

#[derive(Clone, Debug)]
pub struct AppSnapshot {
    pub network: NetworkHealth,
    pub connections: Vec<ActiveConnection>,
    pub history: MetricHistory,
    pub events: Vec<SecurityEvent>,
    pub firewall: FirewallReport,
    pub firewall_drops: Vec<FirewallDropEvent>,
    pub drop_log_status: DropLogStatus,
    pub lan: LanScanState,
    pub status: SecurityStatus,
    pub trusted_count: usize,
    pub exposed_count: usize,
    pub new_process_count: usize,
    pub strict_mode: bool,
    pub paused: bool,
    pub isp_lookup_in_progress: bool,
    pub exfil_threshold_kbps: f64,
    pub exfil_sustain_secs: u64,
    pub event_log_path: String,
    pub db_path: String,
    pub last_updated: DateTime<Utc>,
    pub tick_count: u64,
}

impl Default for AppSnapshot {
    fn default() -> Self {
        Self {
            network: NetworkHealth {
                interface_name: "Detectando...".to_string(),
                interface_type: "Red".to_string(),
                local_ip: "—".to_string(),
                gateway_ip: "—".to_string(),
                dns_servers: vec![],
                latency_method: "Iniciando".to_string(),
                ..Default::default()
            },
            connections: Vec::new(),
            history: MetricHistory::default(),
            events: Vec::new(),
            firewall: FirewallReport::default(),
            firewall_drops: Vec::new(),
            drop_log_status: DropLogStatus::default(),
            lan: LanScanState::default(),
            status: SecurityStatus::Protected,
            trusted_count: 0,
            exposed_count: 0,
            new_process_count: 0,
            strict_mode: true,
            paused: false,
            isp_lookup_in_progress: false,
            exfil_threshold_kbps: 2048.0,
            exfil_sustain_secs: 10,
            event_log_path: "rustnood_events.jsonl".to_string(),
            db_path: "rustnood.db".to_string(),
            last_updated: Utc::now(),
            tick_count: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub enum UiCommand {
    TrustProcess {
        process_key: String,
        process_name: String,
        process_path: Option<String>,
        sha256: Option<String>,
    },
    ResetWhitelist,
    SetStrictMode(bool),
    TriggerIspLookup,
    UpdateExfilConfig {
        threshold_kbps: f64,
        sustain_secs: u64,
    },
    SetPaused(bool),
    RefreshArpLan,
    TriggerActiveLanScan,
    RegisterLanDevice {
        device_id: String,
        custom_name: Option<String>,
        device_kind: String,
        trust_state: DeviceTrust,
        notes: String,
    },
    SaveSetting {
        key: String,
        value: String,
    },
}

pub fn format_rate_bps(bps: f64) -> String {
    let kbps = bps / 1024.0;
    if kbps >= 1024.0 {
        format!("{:.2} MB/s", kbps / 1024.0)
    } else if kbps >= 1.0 {
        format!("{:.1} KB/s", kbps)
    } else {
        format!("{:.0} B/s", bps.max(0.0))
    }
}

pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let rem = secs % 86_400;
    let hours = rem / 3_600;
    let mins = (rem % 3_600) / 60;
    let s = rem % 60;
    format!("{}:{:02}:{:02}:{:02}", days, hours, mins, s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_helpers_work() {
        assert_eq!(format_rate_bps(512.0), "512 B/s");
        assert_eq!(format_rate_bps(2048.0), "2.0 KB/s");
        assert_eq!(format_rate_bps(2.5 * 1024.0 * 1024.0), "2.50 MB/s");
        assert_eq!(format_uptime(3661), "0:01:01:01");
    }

    #[test]
    fn metric_history_keeps_fixed_capacity() {
        let mut h = MetricHistory::default();
        assert_eq!(h.rx_kbps.len(), HISTORY_LEN);
        for i in 1..=100 {
            h.push_sample(i as f64, 0.0, 0.0, 0.0, 0.0, 0.0);
        }
        assert_eq!(h.rx_kbps.len(), HISTORY_LEN);
        assert_eq!(h.rx_kbps.back().copied(), Some(100.0));
    }

    #[test]
    fn identifies_non_public_ips() {
        assert!(is_non_public_ip("192.168.1.1".parse().unwrap()));
        assert!(is_non_public_ip("10.0.0.5".parse().unwrap()));
        assert!(is_non_public_ip("127.0.0.1".parse().unwrap()));
        assert!(!is_non_public_ip("1.1.1.1".parse().unwrap()));
        assert!(!is_non_public_ip("142.250.79.14".parse().unwrap()));
    }
}
