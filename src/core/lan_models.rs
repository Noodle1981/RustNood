use crate::storage::db::DeviceTrust;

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
    #[allow(dead_code)]
    pub first_seen: String,
    #[allow(dead_code)]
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
