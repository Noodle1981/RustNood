use super::*;
use std::net::IpAddr;

#[test]
fn settings_and_trusted_processes_persist() {
    let db = Storage::open_in_memory().expect("in-memory sqlite");
    db.set_setting("theme", "dark").expect("set setting");
    assert_eq!(
        db.get_setting("theme").expect("get setting"),
        Some("dark".to_string())
    );

    let proc_rec = TrustedProcessRecord {
        process_key: "c:\\app\\tool.exe".to_string(),
        process_name: "tool.exe".to_string(),
        process_path: Some("C:\\app\\tool.exe".to_string()),
        sha256: Some("abc123".to_string()),
        trusted_at: Utc::now().to_rfc3339(),
    };
    db.upsert_trusted_process(&proc_rec).expect("upsert proc");
    let loaded = db.load_trusted_processes().expect("load procs");
    assert_eq!(loaded.len(), 1);
    assert_eq!(
        loaded["c:\\app\\tool.exe"].sha256.as_deref(),
        Some("abc123")
    );
}

#[test]
fn known_devices_register_and_preserve_custom_name() {
    let db = Storage::open_in_memory().expect("in-memory sqlite");
    let now = Utc::now().to_rfc3339();
    let dev = KnownDeviceRecord {
        device_id: "AA:BB:CC:DD:EE:FF".to_string(),
        mac: Some("AA:BB:CC:DD:EE:FF".to_string()),
        last_ip: "192.168.100.1".to_string(),
        hostname: Some("router.local".to_string()),
        vendor: Some("TP-Link".to_string()),
        custom_name: None,
        device_kind: "Router".to_string(),
        trust_state: DeviceTrust::Unknown,
        notes: String::new(),
        first_seen: now.clone(),
        last_seen: now.clone(),
    };
    db.upsert_device(&dev).expect("upsert device");
    db.register_device_metadata(
        "AA:BB:CC:DD:EE:FF",
        Some("Router Principal"),
        "Router",
        DeviceTrust::Trusted,
        "Gateway fibra",
    )
    .expect("register metadata");

    let mut updated = dev;
    updated.last_ip = "192.168.100.254".to_string();
    db.upsert_device(&updated).expect("re-upsert");

    let devices = db.load_known_devices().expect("load devices");
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].custom_name.as_deref(), Some("Router Principal"));
    assert_eq!(devices[0].trust_state, DeviceTrust::Trusted);
    assert_eq!(devices[0].last_ip, "192.168.100.254");
}

#[test]
fn ip_intel_cache_respects_ttl() {
    let db = Storage::open_in_memory().expect("in-memory sqlite");
    let now = Utc::now().timestamp();
    db.upsert_ip_intel(&IpIntelRecord {
        ip: "1.1.1.1".to_string(),
        ptr_domain: Some("one.one.one.one".to_string()),
        country_code: Some("AU".to_string()),
        org_asn: Some("Cloudflare".to_string()),
        updated_at: now,
    })
    .expect("insert fresh");
    db.upsert_ip_intel(&IpIntelRecord {
        ip: "8.8.8.8".to_string(),
        ptr_domain: Some("dns.google".to_string()),
        country_code: Some("US".to_string()),
        org_asn: Some("Google".to_string()),
        updated_at: now - IP_INTEL_TTL_SECS - 10,
    })
    .expect("insert expired");

    let valid = db.load_valid_ip_intel(now).expect("load valid");
    assert_eq!(valid.len(), 1);
    assert!(valid.contains_key(&"1.1.1.1".parse::<IpAddr>().unwrap()));
}

#[test]
fn security_events_upsert_deduplicates_by_alert_key() {
    let db = Storage::open_in_memory().expect("in-memory sqlite");
    let now = Utc::now().to_rfc3339();
    let mut ev = StoredEventRecord {
        event_id: "evt-1".to_string(),
        alert_key: "exposed:TCP:445:system".to_string(),
        first_seen: now.clone(),
        last_seen: now.clone(),
        occurrences: 1,
        severity: "Critical".to_string(),
        event_kind: "ExposedPort".to_string(),
        pid: Some(4),
        process_name: "System (Kernel)".to_string(),
        process_path: None,
        process_sha256: None,
        local_addr: "0.0.0.0".to_string(),
        local_port: 445,
        remote_ip: "0.0.0.0".to_string(),
        remote_port: 0,
        protocol: "TCP".to_string(),
        service_name: Some("SMB (Archivos Windows)".to_string()),
        firewall_protected: false,
        reason: "Puerto SMB expuesto".to_string(),
        advice: Some("Bloquear en firewall".to_string()),
    };
    db.upsert_security_event(&ev).expect("first insert");

    ev.event_id = "evt-2".to_string();
    ev.occurrences = 5;
    db.upsert_security_event(&ev).expect("upsert update");

    let loaded = db.load_recent_events(10).expect("load events");
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].occurrences, 5);
}
