use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

static EVENT_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

impl Severity {
    pub fn label(&self) -> &'static str {
        match self {
            Severity::Info => "INFO",
            Severity::Warning => "AVISO",
            Severity::Critical => "CRÍTICO",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    NewProcessConnection,
    ExposedPort,
    ExfiltrationSpike,
    SystemInfo,
}

impl EventKind {
    pub fn label(&self) -> &'static str {
        match self {
            EventKind::NewProcessConnection => "Proceso nuevo",
            EventKind::ExposedPort => "Puerto expuesto",
            EventKind::ExfiltrationSpike => "Pico de salida",
            EventKind::SystemInfo => "Sistema",
        }
    }
}

/// Contrato de datos serializable para el futuro Agente Investigador IA (Fase 2).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecurityEvent {
    pub event_id: String,
    pub timestamp: DateTime<Utc>,
    pub severity: Severity,
    pub event_kind: EventKind,
    pub pid: Option<u32>,
    pub process_name: String,
    pub process_path: Option<String>,
    pub process_sha256: Option<String>,
    pub local_addr: String,
    pub local_port: u16,
    pub remote_ip: String,
    pub remote_port: u16,
    pub protocol: String,
    pub reason: String,
}

impl SecurityEvent {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        severity: Severity,
        event_kind: EventKind,
        pid: Option<u32>,
        process_name: String,
        process_path: Option<String>,
        process_sha256: Option<String>,
        local_addr: String,
        local_port: u16,
        remote_ip: String,
        remote_port: u16,
        protocol: String,
        reason: String,
    ) -> Self {
        let now = Utc::now();
        let seq = EVENT_SEQ.fetch_add(1, Ordering::Relaxed);
        let event_id = format!("evt-{}-{:04}", now.timestamp_millis(), seq);
        Self {
            event_id,
            timestamp: now,
            severity,
            event_kind,
            pid,
            process_name,
            process_path,
            process_sha256,
            local_addr,
            local_port,
            remote_ip,
            remote_port,
            protocol,
            reason,
        }
    }
}

/// Estructura preparada para recibir el veredicto del Agente IA en Fase 2.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgentVerdict {
    pub event_id: String,
    pub risk_score: u8,
    pub summary: String,
    pub recommended_action: String,
    pub sources: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn security_event_roundtrip_json() {
        let ev = SecurityEvent::new(
            Severity::Warning,
            EventKind::ExposedPort,
            Some(1234),
            "app.exe".to_string(),
            Some("C:\\app.exe".to_string()),
            Some("deadbeef".to_string()),
            "0.0.0.0".to_string(),
            8080,
            "0.0.0.0".to_string(),
            0,
            "TCP".to_string(),
            "Puerto escuchando en todas las interfaces".to_string(),
        );
        let json = serde_json::to_string(&ev).expect("serialize");
        let parsed: SecurityEvent = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(ev, parsed);
        assert!(json.contains("\"event_id\""));
        assert!(json.contains("\"process_sha256\""));
        assert!(json.contains("\"severity\":\"Warning\""));
    }
}
