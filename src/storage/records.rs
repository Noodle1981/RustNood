use chrono::{DateTime, Utc};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustedProcessRecord {
    pub process_key: String,
    pub process_name: String,
    pub process_path: Option<String>,
    pub sha256: Option<String>,
    pub trusted_at: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceTrust {
    Trusted,
    Unknown,
    Watch,
}

impl DeviceTrust {
    pub fn as_str(&self) -> &'static str {
        match self {
            DeviceTrust::Trusted => "trusted",
            DeviceTrust::Unknown => "unknown",
            DeviceTrust::Watch => "watch",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "trusted" => DeviceTrust::Trusted,
            "watch" => DeviceTrust::Watch,
            _ => DeviceTrust::Unknown,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            DeviceTrust::Trusted => "Confiable",
            DeviceTrust::Unknown => "Nuevo",
            DeviceTrust::Watch => "Vigilar",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KnownDeviceRecord {
    pub device_id: String,
    pub mac: Option<String>,
    pub last_ip: String,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub custom_name: Option<String>,
    pub device_kind: String,
    pub trust_state: DeviceTrust,
    pub notes: String,
    pub first_seen: String,
    pub last_seen: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IpIntelRecord {
    pub ip: String,
    pub ptr_domain: Option<String>,
    pub country_code: Option<String>,
    pub org_asn: Option<String>,
    pub updated_at: i64,
}

#[derive(Clone, Debug)]
pub struct StoredEventRecord {
    pub event_id: String,
    pub alert_key: String,
    pub first_seen: String,
    pub last_seen: String,
    pub occurrences: u64,
    pub severity: String,
    pub event_kind: String,
    pub pid: Option<u32>,
    pub process_name: String,
    pub process_path: Option<String>,
    pub process_sha256: Option<String>,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_ip: String,
    pub remote_port: u16,
    pub protocol: String,
    pub service_name: Option<String>,
    pub firewall_protected: bool,
    pub reason: String,
    pub advice: Option<String>,
}

pub fn parse_rfc3339_or_now(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}
