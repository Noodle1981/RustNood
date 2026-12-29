use crate::agent_bridge::schema::{EventKind, SecurityEvent, Severity};
use crate::core::models::{ActiveConnection, ExposureKind};
use crate::guardian::rules::{exposed_port_reason, exposed_port_severity};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

pub struct GuardianEngine {
    whitelist: HashSet<String>,
    cooldowns: HashMap<String, Instant>,
    cooldown_duration: Duration,
    baseline_initialized: bool,
    exfil_threshold_kbps: f64,
    exfil_sustain_secs: u64,
    high_tx_since: Option<Instant>,
}

impl GuardianEngine {
    pub fn new(
        alert_cooldown_secs: u64,
        exfil_threshold_kbps: f64,
        exfil_sustain_secs: u64,
    ) -> Self {
        Self {
            whitelist: HashSet::new(),
            cooldowns: HashMap::new(),
            cooldown_duration: Duration::from_secs(alert_cooldown_secs),
            baseline_initialized: false,
            exfil_threshold_kbps,
            exfil_sustain_secs,
            high_tx_since: None,
        }
    }

    pub fn trusted_count(&self) -> usize {
        self.whitelist.len()
    }

    pub fn trust_process(&mut self, process_key: String) {
        self.whitelist.insert(process_key.to_lowercase());
    }

    pub fn reset_whitelist(&mut self) {
        self.whitelist.clear();
        self.baseline_initialized = false;
    }

    pub fn update_exfil_config(&mut self, threshold_kbps: f64, sustain_secs: u64) {
        self.exfil_threshold_kbps = threshold_kbps.max(128.0);
        self.exfil_sustain_secs = sustain_secs.max(3);
        self.high_tx_since = None;
    }

    /// Evalúa las conexiones y velocidad de subida del tick actual.
    /// Devuelve la lista de `SecurityEvent` nuevos que pasaron el filtro de cooldown.
    pub fn evaluate(
        &mut self,
        connections: &mut [ActiveConnection],
        upload_bps: f64,
        now: Instant,
    ) -> Vec<SecurityEvent> {
        // Warmup inicial: carga en lista blanca los procesos ya activos al arrancar
        // para no generar falsos positivos masivos al abrir la app.
        if !self.baseline_initialized {
            for conn in connections.iter() {
                self.whitelist.insert(conn.process_key());
            }
            self.baseline_initialized = true;
        }

        let mut events = Vec::new();

        for conn in connections.iter_mut() {
            let key = conn.process_key();
            let trusted = self.whitelist.contains(&key);
            conn.is_trusted = trusted;

            // 1. Auditoría de exposición (0.0.0.0 / ::)
            if conn.exposure == ExposureKind::ExposedAllInterfaces {
                let dedup_key = format!("exposed:{}:{}:{}", conn.protocol, conn.local_port, key);
                if self.allow_emit(&dedup_key, now) {
                    let sev = exposed_port_severity(conn.local_port);
                    let reason = exposed_port_reason(&conn.protocol, &conn.local_addr, conn.local_port);
                    events.push(SecurityEvent::new(
                        sev,
                        EventKind::ExposedPort,
                        conn.pid,
                        conn.process_name.clone(),
                        conn.process_path.clone(),
                        conn.process_sha256.clone(),
                        conn.local_addr.clone(),
                        conn.local_port,
                        conn.remote_ip.clone(),
                        conn.remote_port,
                        conn.protocol.clone(),
                        reason,
                    ));
                }
            }

            // 2. Detección de proceso nuevo abriendo conexión externa
            if conn.exposure == ExposureKind::ExternalOutbound && !trusted {
                conn.is_new_process = true;
                let dedup_key = format!("newproc:{}:{}", key, conn.remote_ip);
                if self.allow_emit(&dedup_key, now) {
                    let reason = format!(
                        "Proceso nuevo '{}' abrió conexión externa hacia {}:{} ({})",
                        conn.process_name, conn.remote_ip, conn.remote_port, conn.protocol
                    );
                    events.push(SecurityEvent::new(
                        Severity::Warning,
                        EventKind::NewProcessConnection,
                        conn.pid,
                        conn.process_name.clone(),
                        conn.process_path.clone(),
                        conn.process_sha256.clone(),
                        conn.local_addr.clone(),
                        conn.local_port,
                        conn.remote_ip.clone(),
                        conn.remote_port,
                        conn.protocol.clone(),
                        reason,
                    ));
                }
            }
        }

        // 3. Detector de exfiltración (pico sostenido de tráfico saliente)
        let tx_kbps = upload_bps / 1024.0;
        if tx_kbps >= self.exfil_threshold_kbps {
            let started = *self.high_tx_since.get_or_insert(now);
            if now.duration_since(started) >= Duration::from_secs(self.exfil_sustain_secs)
                && self.allow_emit("exfil:global", now)
            {
                let top_conn = connections
                    .iter()
                    .find(|c| c.exposure == ExposureKind::ExternalOutbound && c.state == "ESTABLISHED");
                let (pid, name, path, sha, laddr, lport, rip, rport, proto) = match top_conn {
                    Some(c) => (
                        c.pid,
                        c.process_name.clone(),
                        c.process_path.clone(),
                        c.process_sha256.clone(),
                        c.local_addr.clone(),
                        c.local_port,
                        c.remote_ip.clone(),
                        c.remote_port,
                        c.protocol.clone(),
                    ),
                    None => (
                        None,
                        "Tráfico agregado".to_string(),
                        None,
                        None,
                        "0.0.0.0".to_string(),
                        0,
                        "N/A".to_string(),
                        0,
                        "TCP/UDP".to_string(),
                    ),
                };
                let reason = format!(
                    "Subida sostenida de {:.1} KB/s durante {}s (umbral {:.0} KB/s)",
                    tx_kbps, self.exfil_sustain_secs, self.exfil_threshold_kbps
                );
                events.push(SecurityEvent::new(
                    Severity::Critical,
                    EventKind::ExfiltrationSpike,
                    pid,
                    name,
                    path,
                    sha,
                    laddr,
                    lport,
                    rip,
                    rport,
                    proto,
                    reason,
                ));
            }
        } else {
            self.high_tx_since = None;
        }

        events
    }

    fn allow_emit(&mut self, key: &str, now: Instant) -> bool {
        if let Some(last) = self.cooldowns.get(key) {
            if now.duration_since(*last) < self.cooldown_duration {
                return false;
            }
        }
        self.cooldowns.insert(key.to_string(), now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_conn(
        name: &str,
        local_addr: &str,
        local_port: u16,
        remote_ip: &str,
        remote_port: u16,
        exposure: ExposureKind,
    ) -> ActiveConnection {
        ActiveConnection {
            protocol: "TCP".to_string(),
            local_addr: local_addr.to_string(),
            local_port,
            remote_ip: remote_ip.to_string(),
            remote_port,
            state: "ESTABLISHED".to_string(),
            pid: Some(42),
            process_name: name.to_string(),
            process_path: Some(format!("C:\\test\\{name}")),
            process_sha256: None,
            exposure,
            is_new_process: false,
            is_trusted: false,
        }
    }

    #[test]
    fn detects_exposed_port_and_deduplicates_with_cooldown() {
        let mut engine = GuardianEngine::new(60, 2048.0, 10);
        let t0 = Instant::now();
        let mut conns = vec![
            make_conn("svc.exe", "0.0.0.0", 445, "0.0.0.0", 0, ExposureKind::ExposedAllInterfaces),
            make_conn("local.exe", "127.0.0.1", 8080, "127.0.0.1", 0, ExposureKind::LocalOnly),
        ];

        let evs1 = engine.evaluate(&mut conns, 0.0, t0);
        assert_eq!(evs1.len(), 1);
        assert_eq!(evs1[0].event_kind, EventKind::ExposedPort);
        assert_eq!(evs1[0].severity, Severity::Critical);
        assert_eq!(evs1[0].local_port, 445);

        let evs2 = engine.evaluate(&mut conns, 0.0, t0 + Duration::from_secs(5));
        assert!(evs2.is_empty(), "cooldown must suppress duplicate alerts");
    }

    #[test]
    fn detects_new_process_and_respects_trust() {
        let mut engine = GuardianEngine::new(60, 2048.0, 10);
        let t0 = Instant::now();
        let mut base = vec![make_conn(
            "browser.exe",
            "192.168.1.10",
            51000,
            "1.1.1.1",
            443,
            ExposureKind::ExternalOutbound,
        )];
        assert!(engine.evaluate(&mut base, 0.0, t0).is_empty());

        let mut next = vec![make_conn(
            "unknown.exe",
            "192.168.1.10",
            52000,
            "93.184.216.34",
            443,
            ExposureKind::ExternalOutbound,
        )];
        let evs = engine.evaluate(&mut next, 0.0, t0 + Duration::from_secs(2));
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].event_kind, EventKind::NewProcessConnection);
        assert!(next[0].is_new_process);

        // Confiar en el proceso debe silenciar alertas futuras.
        engine.trust_process(next[0].process_key());
        next[0].is_new_process = false;
        let evs_after = engine.evaluate(&mut next, 0.0, t0 + Duration::from_secs(120));
        assert!(evs_after.is_empty());
        assert!(next[0].is_trusted);
    }

    #[test]
    fn triggers_exfiltration_only_after_sustained_duration() {
        let mut engine = GuardianEngine::new(60, 1000.0, 10);
        let t0 = Instant::now();
        let mut conns = vec![make_conn(
            "uploader.exe",
            "192.168.1.10",
            55000,
            "198.51.100.5",
            443,
            ExposureKind::ExternalOutbound,
        )];
        let upload_bps = 1500.0 * 1024.0;
        assert!(engine.evaluate(&mut conns, upload_bps, t0).is_empty());
        assert!(engine
            .evaluate(&mut conns, upload_bps, t0 + Duration::from_secs(5))
            .is_empty());
        let evs = engine.evaluate(&mut conns, upload_bps, t0 + Duration::from_secs(11));
        assert_eq!(evs.len(), 1);
        assert_eq!(evs[0].event_kind, EventKind::ExfiltrationSpike);
        assert_eq!(evs[0].severity, Severity::Critical);
    }
}
