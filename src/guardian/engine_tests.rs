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
        all_rules: vec![],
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

#[test]
fn detects_binary_tampering_when_trusted_sha256_changes() {
    let mut engine = GuardianEngine::new(60, 2048.0, 10);
    let fw = FirewallReport::default();
    let t0 = Instant::now();

    engine.seed_trusted(
        "c:\\test\\trusted.exe".to_string(),
        Some("sha_original".to_string()),
    );
    let mut conns = vec![make_conn(
        "trusted.exe",
        "192.168.1.10",
        52000,
        "1.1.1.1",
        443,
        ExposureKind::ExternalOutbound,
        ConnDirection::Outbound,
    )];
    conns[0].process_sha256 = Some("sha_modificado".to_string());

    let out = engine.evaluate(&mut conns, &fw, 0.0, t0);
    assert_eq!(out.emitted_events.len(), 1);
    assert_eq!(out.emitted_events[0].event_kind, EventKind::BinaryTampered);
    assert_eq!(out.emitted_events[0].severity, Severity::Critical);
}
