use crate::agent_bridge::schema::{EventKind, SecurityEvent, Severity};
use crate::core::models::{ActiveConnection, ConnDirection, ExposureKind};
use crate::guardian::firewall_advisor::FirewallReport;
use crate::guardian::ports_db::{classify_port, lookup_service_name, RiskLevel};
use chrono::{DateTime, Utc};
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct ActiveAlert {
    pub first_seen: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
    pub occurrences: u64,
    pub last_severity: Severity,
}

pub struct EvaluationOutcome {
    /// Eventos nuevos o que escalaron severidad (se emiten al EventBus / JSONL).
    pub emitted_events: Vec<SecurityEvent>,
    /// Alertas ya existentes cuya cuenta de ocurrencias se incrementó sin re-emitir JSON.
    pub touched_alerts: Vec<(String, u64, DateTime<Utc>)>,
}

pub struct GuardianEngine {
    whitelist: HashSet<String>,
    trusted_hashes: HashMap<String, String>,
    active_alerts: HashMap<String, ActiveAlert>,
    exfil_last_emit: Option<Instant>,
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
            trusted_hashes: HashMap::new(),
            active_alerts: HashMap::new(),
            exfil_last_emit: None,
            cooldown_duration: Duration::from_secs(alert_cooldown_secs),
            baseline_initialized: false,
            exfil_threshold_kbps,
            exfil_sustain_secs,
            high_tx_since: None,
        }
    }

    /// Hidrata procesos confiables persistidos en SQLite.
    pub fn seed_trusted(&mut self, process_key: String, sha256: Option<String>) {
        let k = process_key.to_lowercase();
        self.whitelist.insert(k.clone());
        if let Some(h) = sha256 {
            self.trusted_hashes.insert(k, h);
        }
    }

    /// Hidrata alertas activas desde SQLite para evitar duplicados al reiniciar la app.
    pub fn seed_active_alert(
        &mut self,
        alert_key: String,
        first_seen: DateTime<Utc>,
        last_seen: DateTime<Utc>,
        occurrences: u64,
        severity: Severity,
    ) {
        if !alert_key.is_empty() {
            self.active_alerts.insert(
                alert_key,
                ActiveAlert {
                    first_seen,
                    last_seen,
                    occurrences,
                    last_severity: severity,
                },
            );
        }
    }

    pub fn trusted_count(&self) -> usize {
        self.whitelist.len()
    }

    pub fn trust_process(&mut self, process_key: String, sha256: Option<String>) {
        let k = process_key.to_lowercase();
        self.whitelist.insert(k.clone());
        if let Some(h) = sha256 {
            self.trusted_hashes.insert(k, h);
        }
    }

    pub fn reset_whitelist(&mut self) {
        self.whitelist.clear();
        self.trusted_hashes.clear();
        self.baseline_initialized = false;
    }

    pub fn update_exfil_config(&mut self, threshold_kbps: f64, sustain_secs: u64) {
        self.exfil_threshold_kbps = threshold_kbps.max(128.0);
        self.exfil_sustain_secs = sustain_secs.max(3);
        self.high_tx_since = None;
    }

    /// Evalúa las conexiones, cruza con `ports_db` y `FirewallReport`, y aplica deduplicación con estado.
    pub fn evaluate(
        &mut self,
        connections: &mut [ActiveConnection],
        firewall: &FirewallReport,
        upload_bps: f64,
        now_inst: Instant,
    ) -> EvaluationOutcome {
        let now_utc = Utc::now();

        // Warmup inicial: carga en lista blanca los procesos ya activos al arrancar
        if !self.baseline_initialized {
            for conn in connections.iter() {
                self.whitelist.insert(conn.process_key());
            }
            self.baseline_initialized = true;
        }

        let fw_blocks_by_default = firewall.blocks_inbound_by_default();
        let mut emitted_events = Vec::new();
        let mut touched_alerts = Vec::new();

        for conn in connections.iter_mut() {
            let key = conn.process_key();
            let trusted = self.whitelist.contains(&key);
            conn.is_trusted = trusted;

            let is_tcp = conn.protocol.eq_ignore_ascii_case("TCP");

            // 1. Enriquecimiento con ports_db.rs
            if conn.direction == ConnDirection::Outbound && conn.remote_port > 0 {
                if let Some(svc) = lookup_service_name(conn.remote_port, is_tcp) {
                    conn.service_name = svc.to_string();
                } else {
                    conn.service_name = format!("Puerto {}", conn.remote_port);
                }
                conn.risk_level = if crate::guardian::ports_db::is_suspicious_path(
                    conn.process_path.as_deref(),
                ) {
                    RiskLevel::Critical
                } else if trusted {
                    RiskLevel::Safe
                } else {
                    RiskLevel::Warning
                };
                conn.port_advice = if conn.risk_level == RiskLevel::Critical {
                    "¡Atención! Proceso saliente ejecutado desde Descargas o Temp.".to_string()
                } else {
                    "Conexión saliente activa.".to_string()
                };
            } else {
                let intel = classify_port(
                    conn.local_port,
                    is_tcp,
                    &conn.local_addr,
                    &conn.process_name,
                    conn.process_path.as_deref(),
                );
                conn.service_name = intel.service_name.into_owned();
                conn.risk_level = intel.risk;
                conn.port_advice = intel.advice.into_owned();
            }

            // 2. Cruce inteligente Puerto 0.0.0.0 + Firewall pasivo
            if conn.exposure == ExposureKind::ExposedAllInterfaces {
                let explicitly_allowed = firewall.has_inbound_allow_for(
                    &conn.protocol,
                    conn.local_port,
                    conn.process_path.as_deref(),
                );

                if fw_blocks_by_default && !explicitly_allowed {
                    conn.firewall_protected = true;
                    if conn.risk_level >= RiskLevel::Warning {
                        conn.risk_level = RiskLevel::Info;
                    }
                    conn.port_advice = format!(
                        "Protegido por Firewall (tráfico entrante bloqueado por defecto). {}",
                        conn.port_advice
                    );
                } else {
                    conn.firewall_protected = false;
                }

                // Emitir alerta solo si el riesgo final amerita atención (Warning o Critical)
                if conn.risk_level >= RiskLevel::Warning {
                    let sev = risk_to_severity(conn.risk_level);
                    let alert_key = format!(
                        "exposed:{}:{}:{}:{}",
                        conn.protocol, conn.local_addr, conn.local_port, key
                    );
                    let reason = format!(
                        "{} ({} {}) escuchando en {} (expuesto sin bloqueo de firewall)",
                        conn.service_name, conn.protocol, conn.local_port, conn.local_addr
                    );
                    if let Some(occ) = self.register_alert(&alert_key, sev, now_utc, &mut touched_alerts) {
                        let ev = SecurityEvent::new(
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
                        )
                        .with_context(
                            alert_key,
                            occ,
                            Some(conn.service_name.clone()),
                            Some(conn.port_advice.clone()),
                            conn.firewall_protected,
                        );
                        emitted_events.push(ev);
                    }
                }
            }

            // 3. Verificación de integridad SHA-256 en procesos confiables persistidos
            if let (Some(expected_sha), Some(actual_sha)) =
                (self.trusted_hashes.get(&key), conn.process_sha256.as_ref())
            {
                if expected_sha != actual_sha {
                    let alert_key = format!("tamper:{key}");
                    if let Some(occ) = self.register_alert(
                        &alert_key,
                        Severity::Critical,
                        now_utc,
                        &mut touched_alerts,
                    ) {
                        let reason = format!(
                            "El binario confiable '{}' cambió su hash SHA-256 en disco",
                            conn.process_name
                        );
                        let ev = SecurityEvent::new(
                            Severity::Critical,
                            EventKind::BinaryTampered,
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
                        )
                        .with_context(
                            alert_key,
                            occ,
                            Some(conn.service_name.clone()),
                            Some("Verifica si fue una actualización legítima o una alteración no autorizada.".to_string()),
                            false,
                        );
                        emitted_events.push(ev);
                    }
                }
            }

            // 4. Detección de proceso nuevo abriendo conexión externa
            if conn.exposure == ExposureKind::ExternalOutbound && !trusted && !conn.is_closed_state() {
                conn.is_new_process = true;
                let sev = if conn.risk_level == RiskLevel::Critical {
                    Severity::Critical
                } else {
                    Severity::Warning
                };
                let alert_key = format!("newproc:{}:{}", key, conn.remote_ip);
                if let Some(occ) = self.register_alert(&alert_key, sev, now_utc, &mut touched_alerts) {
                    let reason = format!(
                        "Proceso nuevo '{}' abrió conexión saliente hacia {}:{} ({})",
                        conn.process_name, conn.remote_ip, conn.remote_port, conn.service_name
                    );
                    let ev = SecurityEvent::new(
                        sev,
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
                    )
                    .with_context(
                        alert_key,
                        occ,
                        Some(conn.service_name.clone()),
                        Some(conn.port_advice.clone()),
                        false,
                    );
                    emitted_events.push(ev);
                }
            }
        }

        // 5. Detector de exfiltración (pico sostenido de tráfico saliente)
        let tx_kbps = upload_bps / 1024.0;
        if tx_kbps >= self.exfil_threshold_kbps {
            let started = *self.high_tx_since.get_or_insert(now_inst);
            let cooldown_ok = self
                .exfil_last_emit
                .map(|last| now_inst.duration_since(last) >= self.cooldown_duration)
                .unwrap_or(true);
            if now_inst.duration_since(started) >= Duration::from_secs(self.exfil_sustain_secs)
                && cooldown_ok
            {
                self.exfil_last_emit = Some(now_inst);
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
                let ev = SecurityEvent::new(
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
                )
                .with_context(
                    format!("exfil:{}", now_utc.timestamp()),
                    1,
                    Some("Tráfico Saliente".to_string()),
                    Some("Revisa si estás subiendo archivos o backups intencionalmente.".to_string()),
                    false,
                );
                emitted_events.push(ev);
            }
        } else {
            self.high_tx_since = None;
        }

        EvaluationOutcome {
            emitted_events,
            touched_alerts,
        }
    }

    /// Deduplicación con estado: devuelve `Some(occurrences)` solo si es nueva o escaló severidad.
    fn register_alert(
        &mut self,
        alert_key: &str,
        severity: Severity,
        now: DateTime<Utc>,
        touched: &mut Vec<(String, u64, DateTime<Utc>)>,
    ) -> Option<u64> {
        if let Some(existing) = self.active_alerts.get_mut(alert_key) {
            existing.occurrences += 1;
            existing.last_seen = now;
            if severity > existing.last_severity {
                existing.last_severity = severity;
                return Some(existing.occurrences);
            }
            touched.push((alert_key.to_string(), existing.occurrences, now));
            return None;
        }

        self.active_alerts.insert(
            alert_key.to_string(),
            ActiveAlert {
                first_seen: now,
                last_seen: now,
                occurrences: 1,
                last_severity: severity,
            },
        );
        Some(1)
    }
}

fn risk_to_severity(r: RiskLevel) -> Severity {
    match r {
        RiskLevel::Critical => Severity::Critical,
        RiskLevel::Warning => Severity::Warning,
        RiskLevel::Info | RiskLevel::Safe => Severity::Info,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guardian::firewall_advisor::FirewallProfileStatus;

    fn make_conn(
        name: &str,
        local_addr: &str,
        local_port: u16,
        remote_ip: &str,
        remote_port: u16,
        exposure: ExposureKind,
        direction: ConnDirection,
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
            direction,
            service_name: String::new(),
            risk_level: RiskLevel::Info,
            port_advice: String::new(),
            firewall_protected: false,
            remote_domain: None,
            remote_country: None,
            remote_org: None,
            is_new_process: false,
            is_trusted: false,
        }
    }

    #[test]
    fn stateful_dedup_suppresses_repeated_alerts_even_after_cooldown() {
        let mut engine = GuardianEngine::new(60, 2048.0, 10);
        let fw = FirewallReport::default();
        let t0 = Instant::now();
        let mut conns = vec![make_conn(
            "svc.exe",
            "0.0.0.0",
            445,
            "0.0.0.0",
            0,
            ExposureKind::ExposedAllInterfaces,
            ConnDirection::Listening,
        )];

        let out1 = engine.evaluate(&mut conns, &fw, 0.0, t0);
        assert_eq!(out1.emitted_events.len(), 1);
        assert_eq!(out1.emitted_events[0].severity, Severity::Critical);
        assert_eq!(
            out1.emitted_events[0].service_name.as_deref(),
            Some("SMB (Archivos Windows)")
        );

        // Incluso 120 segundos después no debe duplicar el evento JSON
        let out2 = engine.evaluate(&mut conns, &fw, 0.0, t0 + Duration::from_secs(120));
        assert!(out2.emitted_events.is_empty());
        assert_eq!(out2.touched_alerts.len(), 1);
        assert_eq!(out2.touched_alerts[0].1, 2);
    }

    #[test]
    fn firewall_default_block_downgrades_unallowed_exposed_port_to_info() {
        let mut engine = GuardianEngine::new(60, 2048.0, 10);
        let fw = FirewallReport {
            available: true,
            platform_note: String::new(),
            profiles: vec![FirewallProfileStatus {
                name: "Público".to_string(),
                enabled: true,
                default_inbound_block: true,
            }],
            inbound_allow_rules: vec![],
            orphan_rule_count: 0,
            recommendations: vec![],
        };
        let mut conns = vec![make_conn(
            "System (Kernel)",
            "0.0.0.0",
            445,
            "0.0.0.0",
            0,
            ExposureKind::ExposedAllInterfaces,
            ConnDirection::Listening,
        )];

        let out = engine.evaluate(&mut conns, &fw, 0.0, Instant::now());
        assert!(conns[0].firewall_protected);
        assert_eq!(conns[0].risk_level, RiskLevel::Info);
        assert!(out.emitted_events.is_empty());
    }

    #[test]
    fn detects_new_process_and_respects_trust() {
        let mut engine = GuardianEngine::new(60, 2048.0, 10);
        let fw = FirewallReport::default();
        let t0 = Instant::now();
        let mut base = vec![make_conn(
            "browser.exe",
            "192.168.1.10",
            51000,
            "1.1.1.1",
            443,
            ExposureKind::ExternalOutbound,
            ConnDirection::Outbound,
        )];
        assert!(engine.evaluate(&mut base, &fw, 0.0, t0).emitted_events.is_empty());

        let mut next = vec![make_conn(
            "unknown.exe",
            "192.168.1.10",
            52000,
            "93.184.216.34",
            443,
            ExposureKind::ExternalOutbound,
            ConnDirection::Outbound,
        )];
        let out = engine.evaluate(&mut next, &fw, 0.0, t0 + Duration::from_secs(2));
        assert_eq!(out.emitted_events.len(), 1);
        assert_eq!(out.emitted_events[0].event_kind, EventKind::NewProcessConnection);
        assert!(next[0].is_new_process);

        engine.trust_process(next[0].process_key(), None);
        next[0].is_new_process = false;
        let out_after = engine.evaluate(&mut next, &fw, 0.0, t0 + Duration::from_secs(120));
        assert!(out_after.emitted_events.is_empty());
        assert!(next[0].is_trusted);
    }

    #[test]
    fn triggers_exfiltration_only_after_sustained_duration() {
        let mut engine = GuardianEngine::new(60, 1000.0, 10);
        let fw = FirewallReport::default();
        let t0 = Instant::now();
        let mut conns = vec![make_conn(
            "uploader.exe",
            "192.168.1.10",
            55000,
            "198.51.100.5",
            443,
            ExposureKind::ExternalOutbound,
            ConnDirection::Outbound,
        )];
        let upload_bps = 1500.0 * 1024.0;
        assert!(engine.evaluate(&mut conns, &fw, upload_bps, t0).emitted_events.is_empty());
        assert!(engine
            .evaluate(&mut conns, &fw, upload_bps, t0 + Duration::from_secs(5))
            .emitted_events
            .is_empty());
        let out = engine.evaluate(&mut conns, &fw, upload_bps, t0 + Duration::from_secs(11));
        assert_eq!(out.emitted_events.len(), 1);
        assert_eq!(out.emitted_events[0].event_kind, EventKind::ExfiltrationSpike);
        assert_eq!(out.emitted_events[0].severity, Severity::Critical);
    }
}
