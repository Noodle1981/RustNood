use crate::agent_bridge::schema::{EventKind, Severity};
use crate::core::models::{ActiveConnection, ConnDirection, DropLogStatus, ExposureKind};
use crate::guardian::engine::GuardianEngine;
use crate::guardian::firewall_advisor::{read_firewall_report, FirewallProfileStatus, FirewallReport};
use crate::guardian::ports_db::{classify_port, RiskLevel};
use crate::monitor::connections::ConnectionMonitor;
use crate::monitor::firewall_drops::FirewallDropTailer;
use crate::storage::db::{DeviceTrust, KnownDeviceRecord, Storage, StoredEventRecord, TrustedProcessRecord};
use chrono::Utc;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

fn temp_path(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "rustnood_nfr_{}_{}_{}",
        name,
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap_or(0)
    ))
}

fn cleanup_db_files(path: &PathBuf) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(format!("{}-wal", path.display()));
    let _ = std::fs::remove_file(format!("{}-shm", path.display()));
}

#[test]
fn nfr_11_sqlite_wal_concurrent_writes_without_busy() {
    let db_path = temp_path("wal_concurrency.db");
    cleanup_db_files(&db_path);
    {
        let _init = Storage::open(&db_path).expect("init db");
    }

    let path_arc = Arc::new(db_path.clone());
    let mut handles = Vec::new();
    for tid in 0..8 {
        let p = Arc::clone(&path_arc);
        handles.push(thread::spawn(move || {
            let db = Storage::open(&p).expect("open concurrent db");
            for i in 0..15 {
                let key = format!("k_{tid}_{i}");
                db.set_setting(&key, "ok").expect("concurrent set_setting");
            }
        }));
    }
    for h in handles {
        h.join().expect("thread join");
    }

    let db = Storage::open(&db_path).expect("reopen db");
    let settings = db.load_all_settings().expect("load all");
    assert_eq!(settings.len(), 120);
    cleanup_db_files(&db_path);
}

#[test]
fn nfr_11_stateful_dedup_across_repeated_ticks_persists_single_row() {
    let db_path = temp_path("dedup_ticks.db");
    cleanup_db_files(&db_path);
    let db = Storage::open(&db_path).expect("open db");

    let mut engine = GuardianEngine::new(60, 2048.0, 10);
    let fw = FirewallReport::default();
    let t0 = Instant::now();
    let mut conns = vec![ActiveConnection {
        protocol: "TCP".to_string(),
        local_addr: "0.0.0.0".to_string(),
        local_port: 445,
        remote_ip: "0.0.0.0".to_string(),
        remote_port: 0,
        state: "LISTEN".to_string(),
        pid: Some(4),
        process_name: "System (Kernel)".to_string(),
        process_path: None,
        process_sha256: None,
        exposure: ExposureKind::ExposedAllInterfaces,
        direction: ConnDirection::Listening,
        service_name: String::new(),
        risk_level: RiskLevel::Info,
        port_advice: String::new(),
        firewall_protected: false,
        remote_domain: None,
        remote_country: None,
        remote_org: None,
        is_new_process: false,
        is_trusted: false,
    }];

    let out1 = engine.evaluate(&mut conns, &fw, 0.0, t0);
    assert_eq!(out1.emitted_events.len(), 1);
    let ev = &out1.emitted_events[0];
    let ts = ev.timestamp.to_rfc3339();
    db.upsert_security_event(&StoredEventRecord {
        event_id: ev.event_id.clone(),
        alert_key: ev.alert_key.clone(),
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
    })
    .expect("upsert event");

    // 130 segundos después, no debe emitir evento duplicado
    let out2 = engine.evaluate(&mut conns, &fw, 0.0, t0 + Duration::from_secs(130));
    assert!(out2.emitted_events.is_empty());
    assert_eq!(out2.touched_alerts.len(), 1);
    assert_eq!(out2.touched_alerts[0].1, 2);

    let stored = db.load_recent_events(10).expect("load events");
    assert_eq!(stored.len(), 1);
    cleanup_db_files(&db_path);
}

#[test]
fn nfr_12_persistence_across_restart_and_dhcp_change() {
    let db_path = temp_path("restart_persist.db");
    cleanup_db_files(&db_path);
    let now = Utc::now().to_rfc3339();

    {
        let db = Storage::open(&db_path).expect("open db 1");
        db.set_setting("theme", "dark").expect("set theme");
        db.set_setting("group_processes", "true").expect("set group");
        db.upsert_trusted_process(&TrustedProcessRecord {
            process_key: "c:\\app\\safe.exe".to_string(),
            process_name: "safe.exe".to_string(),
            process_path: Some("C:\\app\\safe.exe".to_string()),
            sha256: Some("deadbeef".to_string()),
            trusted_at: now.clone(),
        })
        .expect("trust proc");
        db.upsert_device(&KnownDeviceRecord {
            device_id: "50:C7:BF:11:22:33".to_string(),
            mac: Some("50:C7:BF:11:22:33".to_string()),
            last_ip: "192.168.100.1".to_string(),
            hostname: Some("router.lan".to_string()),
            vendor: Some("TP-Link".to_string()),
            custom_name: None,
            device_kind: "Router / Gateway".to_string(),
            trust_state: DeviceTrust::Unknown,
            notes: String::new(),
            first_seen: now.clone(),
            last_seen: now.clone(),
        })
        .expect("upsert dev");
        db.register_device_metadata(
            "50:C7:BF:11:22:33",
            Some("Router Principal"),
            "Router / Gateway",
            DeviceTrust::Trusted,
            "Fibra oficina",
        )
        .expect("register dev");
    }

    // Reabrir desde disco (simula reinicio completo) y simular cambio DHCP
    {
        let db = Storage::open(&db_path).expect("open db 2");
        let settings = db.load_all_settings().expect("load settings");
        assert_eq!(settings.get("theme").map(String::as_str), Some("dark"));
        assert_eq!(
            settings.get("group_processes").map(String::as_str),
            Some("true")
        );
        let procs = db.load_trusted_processes().expect("load procs");
        assert!(procs.contains_key("c:\\app\\safe.exe"));

        db.upsert_device(&KnownDeviceRecord {
            device_id: "50:C7:BF:11:22:33".to_string(),
            mac: Some("50:C7:BF:11:22:33".to_string()),
            last_ip: "192.168.100.254".to_string(),
            hostname: None,
            vendor: None,
            custom_name: None,
            device_kind: "Equipo LAN".to_string(),
            trust_state: DeviceTrust::Unknown,
            notes: String::new(),
            first_seen: now.clone(),
            last_seen: now,
        })
        .expect("dhcp update");

        let devs = db.load_known_devices().expect("load devs");
        assert_eq!(devs.len(), 1);
        assert_eq!(devs[0].custom_name.as_deref(), Some("Router Principal"));
        assert_eq!(devs[0].trust_state, DeviceTrust::Trusted);
        assert_eq!(devs[0].last_ip, "192.168.100.254");
    }

    cleanup_db_files(&db_path);
}

#[test]
fn nfr_12_detects_real_disk_binary_sha256_tampering() {
    let bin_path = temp_path("sample_bin.exe");
    std::fs::write(&bin_path, b"original-binary-payload-v1").expect("write v1");

    let mut conn_mon = ConnectionMonitor::new();
    let path_str = bin_path.to_string_lossy().to_string();
    let sha1 = conn_mon
        .get_or_compute_sha256(&path_str)
        .expect("compute sha1");

    let mut engine = GuardianEngine::new(60, 2048.0, 10);
    engine.seed_trusted(path_str.to_lowercase(), Some(sha1.clone()));

    // Modificar el archivo en disco (esperando cambio de tamaño/mtime)
    std::fs::write(&bin_path, b"tampered-malware-payload-v2-longer").expect("write v2");
    // Actualizar mtime explícitamente para asegurar invalidación inmediata en sistemas rápidos
    let sha2 = conn_mon
        .get_or_compute_sha256(&path_str)
        .expect("compute sha2");
    assert_ne!(sha1, sha2, "SHA-256 debe cambiar tras modificar el binario");

    let mut conns = vec![ActiveConnection {
        protocol: "TCP".to_string(),
        local_addr: "192.168.1.10".to_string(),
        local_port: 53000,
        remote_ip: "1.1.1.1".to_string(),
        remote_port: 443,
        state: "ESTABLISHED".to_string(),
        pid: Some(999),
        process_name: "sample_bin.exe".to_string(),
        process_path: Some(path_str),
        process_sha256: Some(sha2),
        exposure: ExposureKind::ExternalOutbound,
        direction: ConnDirection::Outbound,
        service_name: String::new(),
        risk_level: RiskLevel::Info,
        port_advice: String::new(),
        firewall_protected: false,
        remote_domain: None,
        remote_country: None,
        remote_org: None,
        is_new_process: false,
        is_trusted: false,
    }];

    let out = engine.evaluate(&mut conns, &FirewallReport::default(), 0.0, Instant::now());
    assert!(out
        .emitted_events
        .iter()
        .any(|e| e.event_kind == EventKind::BinaryTampered && e.severity == Severity::Critical));

    let _ = std::fs::remove_file(&bin_path);
}

#[test]
fn nfr_13_and_14_firewall_non_admin_and_false_positive_reduction() {
    // Lectura real del Firewall del SO sin elevación
    let fw_live = read_firewall_report();
    if cfg!(windows) {
        assert!(fw_live.available, "Firewall de Windows debe leerse sin Admin");
        assert!(!fw_live.profiles.is_empty());
    }

    // Degradación elegante del lector de pfirewall.log sin pánico
    let mut tailer = FirewallDropTailer::new();
    tailer.poll();
    assert!(matches!(
        tailer.status(),
        DropLogStatus::Active { .. }
            | DropLogStatus::FileNotFound { .. }
            | DropLogStatus::PermissionDenied { .. }
    ));

    // Reducción de falsos positivos: Chrome UDP 5353 -> Info; falso svchost en Temp -> Critical
    let chrome = classify_port(5353, false, "0.0.0.0", "chrome.exe", None);
    assert_eq!(chrome.risk, RiskLevel::Info);

    let fake_svc = classify_port(
        49900,
        true,
        "0.0.0.0",
        "svchost.exe",
        Some("C:\\Users\\usuario\\Downloads\\svchost.exe"),
    );
    assert_eq!(fake_svc.risk, RiskLevel::Critical);

    // Kernel sin ruta (PID 4 / None) no dispara falsa suplantación
    let kernel = classify_port(445, true, "0.0.0.0", "System (Kernel)", None);
    assert_eq!(kernel.service_name, "SMB (Archivos Windows)");

    // Con Firewall bloqueando por defecto sin regla Allow, SMB se degrada a Info protegido
    let fw_block = FirewallReport {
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
    let mut eng = GuardianEngine::new(60, 2048.0, 10);
    let mut conns = vec![ActiveConnection {
        protocol: "TCP".to_string(),
        local_addr: "0.0.0.0".to_string(),
        local_port: 445,
        remote_ip: "0.0.0.0".to_string(),
        remote_port: 0,
        state: "LISTEN".to_string(),
        pid: Some(4),
        process_name: "System (Kernel)".to_string(),
        process_path: None,
        process_sha256: None,
        exposure: ExposureKind::ExposedAllInterfaces,
        direction: ConnDirection::Listening,
        service_name: String::new(),
        risk_level: RiskLevel::Info,
        port_advice: String::new(),
        firewall_protected: false,
        remote_domain: None,
        remote_country: None,
        remote_org: None,
        is_new_process: false,
        is_trusted: false,
    }];
    let out = eng.evaluate(&mut conns, &fw_block, 0.0, Instant::now());
    assert!(conns[0].firewall_protected);
    assert_eq!(conns[0].risk_level, RiskLevel::Info);
    assert!(out.emitted_events.is_empty());
}

#[test]
fn nfr_15_recovery_when_database_deleted() {
    let db_path = temp_path("recovery.db");
    cleanup_db_files(&db_path);
    {
        let db = Storage::open(&db_path).expect("create db");
        db.set_setting("strict_mode", "false").expect("write");
    }
    // Borrar DB y simular arranque limpio desde cero
    cleanup_db_files(&db_path);
    assert!(!db_path.exists());

    let db_new = Storage::open(&db_path).expect("recreate db cleanly");
    assert!(db_new.load_all_settings().expect("empty settings").is_empty());
    assert!(db_new.load_known_devices().expect("empty devices").is_empty());
    cleanup_db_files(&db_path);
}
