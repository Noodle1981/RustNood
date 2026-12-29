use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension, Result as SqlResult};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::Path;

const IP_INTEL_TTL_SECS: i64 = 7 * 24 * 3600; // 7 días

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

pub struct Storage {
    conn: Connection,
}

impl Storage {
    pub fn open(path: &Path) -> SqlResult<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let conn = Connection::open(path)?;
        let storage = Self { conn };
        storage.configure_pragmas()?;
        storage.run_migrations()?;
        Ok(storage)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> SqlResult<Self> {
        let conn = Connection::open_in_memory()?;
        let storage = Self { conn };
        storage.configure_pragmas()?;
        storage.run_migrations()?;
        Ok(storage)
    }

    fn configure_pragmas(&self) -> SqlResult<()> {
        self.conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
    }

    fn run_migrations(&self) -> SqlResult<()> {
        let version: i32 = self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?;

        if version < 1 {
            self.conn.execute_batch(
                "BEGIN;
                 CREATE TABLE IF NOT EXISTS app_settings (
                     key TEXT PRIMARY KEY,
                     value TEXT NOT NULL,
                     updated_at TEXT NOT NULL
                 ) STRICT;

                 CREATE TABLE IF NOT EXISTS trusted_processes (
                     process_key TEXT PRIMARY KEY,
                     process_name TEXT NOT NULL,
                     process_path TEXT,
                     sha256 TEXT,
                     trusted_at TEXT NOT NULL
                 ) STRICT;

                 CREATE TABLE IF NOT EXISTS known_devices (
                     device_id TEXT PRIMARY KEY,
                     mac TEXT,
                     last_ip TEXT NOT NULL,
                     hostname TEXT,
                     vendor TEXT,
                     custom_name TEXT,
                     device_kind TEXT NOT NULL,
                     trust_state TEXT NOT NULL,
                     notes TEXT NOT NULL DEFAULT '',
                     first_seen TEXT NOT NULL,
                     last_seen TEXT NOT NULL
                 ) STRICT;
                 CREATE INDEX IF NOT EXISTS idx_known_devices_ip ON known_devices(last_ip);

                 CREATE TABLE IF NOT EXISTS ip_intel_cache (
                     ip TEXT PRIMARY KEY,
                     ptr_domain TEXT,
                     country_code TEXT,
                     org_asn TEXT,
                     updated_at INTEGER NOT NULL
                 ) STRICT;

                 CREATE TABLE IF NOT EXISTS security_events (
                     event_id TEXT PRIMARY KEY,
                     alert_key TEXT NOT NULL UNIQUE,
                     first_seen TEXT NOT NULL,
                     last_seen TEXT NOT NULL,
                     occurrences INTEGER NOT NULL,
                     severity TEXT NOT NULL,
                     event_kind TEXT NOT NULL,
                     pid INTEGER,
                     process_name TEXT NOT NULL,
                     process_path TEXT,
                     process_sha256 TEXT,
                     local_addr TEXT NOT NULL,
                     local_port INTEGER NOT NULL,
                     remote_ip TEXT NOT NULL,
                     remote_port INTEGER NOT NULL,
                     protocol TEXT NOT NULL,
                     service_name TEXT,
                     firewall_protected INTEGER NOT NULL DEFAULT 0,
                     reason TEXT NOT NULL,
                     advice TEXT
                 ) STRICT;
                 CREATE INDEX IF NOT EXISTS idx_security_events_last_seen
                     ON security_events(last_seen DESC);

                 PRAGMA user_version = 1;
                 COMMIT;",
            )?;
        }

        Ok(())
    }

    // --- SETTINGS ---

    pub fn set_setting(&self, key: &str, value: &str) -> SqlResult<()> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO app_settings (key, value, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET
                 value = excluded.value,
                 updated_at = excluded.updated_at",
            params![key, value, now],
        )?;
        Ok(())
    }

    pub fn get_setting(&self, key: &str) -> SqlResult<Option<String>> {
        self.conn
            .query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
    }

    pub fn load_all_settings(&self) -> SqlResult<HashMap<String, String>> {
        let mut stmt = self.conn.prepare("SELECT key, value FROM app_settings")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        let mut map = HashMap::new();
        for row in rows {
            let (k, v) = row?;
            map.insert(k, v);
        }
        Ok(map)
    }

    // --- TRUSTED PROCESSES ---

    pub fn upsert_trusted_process(&self, rec: &TrustedProcessRecord) -> SqlResult<()> {
        self.conn.execute(
            "INSERT INTO trusted_processes (process_key, process_name, process_path, sha256, trusted_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(process_key) DO UPDATE SET
                 process_name = excluded.process_name,
                 process_path = COALESCE(excluded.process_path, trusted_processes.process_path),
                 sha256 = COALESCE(excluded.sha256, trusted_processes.sha256),
                 trusted_at = excluded.trusted_at",
            params![
                rec.process_key,
                rec.process_name,
                rec.process_path,
                rec.sha256,
                rec.trusted_at
            ],
        )?;
        Ok(())
    }

    pub fn load_trusted_processes(&self) -> SqlResult<HashMap<String, TrustedProcessRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT process_key, process_name, process_path, sha256, trusted_at
             FROM trusted_processes",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(TrustedProcessRecord {
                process_key: r.get(0)?,
                process_name: r.get(1)?,
                process_path: r.get(2)?,
                sha256: r.get(3)?,
                trusted_at: r.get(4)?,
            })
        })?;
        let mut map = HashMap::new();
        for row in rows {
            let rec = row?;
            map.insert(rec.process_key.clone(), rec);
        }
        Ok(map)
    }

    pub fn clear_trusted_processes(&self) -> SqlResult<()> {
        self.conn.execute("DELETE FROM trusted_processes", [])?;
        Ok(())
    }

    // --- KNOWN LAN DEVICES ---

    pub fn upsert_device(&self, rec: &KnownDeviceRecord) -> SqlResult<()> {
        self.conn.execute(
            "INSERT INTO known_devices (
                 device_id, mac, last_ip, hostname, vendor, custom_name,
                 device_kind, trust_state, notes, first_seen, last_seen
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(device_id) DO UPDATE SET
                 mac = COALESCE(excluded.mac, known_devices.mac),
                 last_ip = excluded.last_ip,
                 hostname = COALESCE(excluded.hostname, known_devices.hostname),
                 vendor = COALESCE(excluded.vendor, known_devices.vendor),
                 custom_name = COALESCE(excluded.custom_name, known_devices.custom_name),
                 device_kind = CASE
                     WHEN known_devices.custom_name IS NOT NULL AND known_devices.device_kind != 'Desconocido'
                     THEN known_devices.device_kind
                     ELSE excluded.device_kind
                 END,
                 last_seen = excluded.last_seen",
            params![
                rec.device_id,
                rec.mac,
                rec.last_ip,
                rec.hostname,
                rec.vendor,
                rec.custom_name,
                rec.device_kind,
                rec.trust_state.as_str(),
                rec.notes,
                rec.first_seen,
                rec.last_seen
            ],
        )?;
        Ok(())
    }

    pub fn register_device_metadata(
        &self,
        device_id: &str,
        custom_name: Option<&str>,
        device_kind: &str,
        trust_state: DeviceTrust,
        notes: &str,
    ) -> SqlResult<()> {
        let now = Utc::now().to_rfc3339();
        self.conn.execute(
            "UPDATE known_devices
             SET custom_name = ?2,
                 device_kind = ?3,
                 trust_state = ?4,
                 notes = ?5,
                 last_seen = ?6
             WHERE device_id = ?1",
            params![
                device_id,
                custom_name,
                device_kind,
                trust_state.as_str(),
                notes,
                now
            ],
        )?;
        Ok(())
    }

    pub fn load_known_devices(&self) -> SqlResult<Vec<KnownDeviceRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT device_id, mac, last_ip, hostname, vendor, custom_name,
                    device_kind, trust_state, notes, first_seen, last_seen
             FROM known_devices
             ORDER BY last_seen DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let trust_s: String = r.get(7)?;
            Ok(KnownDeviceRecord {
                device_id: r.get(0)?,
                mac: r.get(1)?,
                last_ip: r.get(2)?,
                hostname: r.get(3)?,
                vendor: r.get(4)?,
                custom_name: r.get(5)?,
                device_kind: r.get(6)?,
                trust_state: DeviceTrust::from_str(&trust_s),
                notes: r.get(8)?,
                first_seen: r.get(9)?,
                last_seen: r.get(10)?,
            })
        })?;
        rows.collect()
    }

    // --- IP INTEL CACHE ---

    pub fn upsert_ip_intel(&self, rec: &IpIntelRecord) -> SqlResult<()> {
        self.conn.execute(
            "INSERT INTO ip_intel_cache (ip, ptr_domain, country_code, org_asn, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(ip) DO UPDATE SET
                 ptr_domain = COALESCE(excluded.ptr_domain, ip_intel_cache.ptr_domain),
                 country_code = COALESCE(excluded.country_code, ip_intel_cache.country_code),
                 org_asn = COALESCE(excluded.org_asn, ip_intel_cache.org_asn),
                 updated_at = excluded.updated_at",
            params![
                rec.ip,
                rec.ptr_domain,
                rec.country_code,
                rec.org_asn,
                rec.updated_at
            ],
        )?;
        Ok(())
    }

    pub fn load_valid_ip_intel(&self, now_epoch: i64) -> SqlResult<HashMap<IpAddr, IpIntelRecord>> {
        let min_ts = now_epoch.saturating_sub(IP_INTEL_TTL_SECS);
        let mut stmt = self.conn.prepare(
            "SELECT ip, ptr_domain, country_code, org_asn, updated_at
             FROM ip_intel_cache
             WHERE updated_at >= ?1",
        )?;
        let rows = stmt.query_map(params![min_ts], |r| {
            Ok(IpIntelRecord {
                ip: r.get(0)?,
                ptr_domain: r.get(1)?,
                country_code: r.get(2)?,
                org_asn: r.get(3)?,
                updated_at: r.get(4)?,
            })
        })?;
        let mut map = HashMap::new();
        for row in rows {
            let rec = row?;
            if let Ok(ip) = rec.ip.parse::<IpAddr>() {
                map.insert(ip, rec);
            }
        }
        Ok(map)
    }

    // --- SECURITY EVENTS (DEDUPLICATED) ---

    pub fn upsert_security_event(&self, ev: &StoredEventRecord) -> SqlResult<()> {
        self.conn.execute(
            "INSERT INTO security_events (
                 event_id, alert_key, first_seen, last_seen, occurrences,
                 severity, event_kind, pid, process_name, process_path,
                 process_sha256, local_addr, local_port, remote_ip, remote_port,
                 protocol, service_name, firewall_protected, reason, advice
             ) VALUES (
                 ?1, ?2, ?3, ?4, ?5,
                 ?6, ?7, ?8, ?9, ?10,
                 ?11, ?12, ?13, ?14, ?15,
                 ?16, ?17, ?18, ?19, ?20
             )
             ON CONFLICT(alert_key) DO UPDATE SET
                 last_seen = excluded.last_seen,
                 occurrences = excluded.occurrences,
                 severity = excluded.severity,
                 pid = excluded.pid,
                 process_sha256 = COALESCE(excluded.process_sha256, security_events.process_sha256),
                 service_name = COALESCE(excluded.service_name, security_events.service_name),
                 firewall_protected = excluded.firewall_protected,
                 reason = excluded.reason,
                 advice = COALESCE(excluded.advice, security_events.advice)",
            params![
                ev.event_id,
                ev.alert_key,
                ev.first_seen,
                ev.last_seen,
                ev.occurrences as i64,
                ev.severity,
                ev.event_kind,
                ev.pid.map(|p| p as i64),
                ev.process_name,
                ev.process_path,
                ev.process_sha256,
                ev.local_addr,
                ev.local_port as i64,
                ev.remote_ip,
                ev.remote_port as i64,
                ev.protocol,
                ev.service_name,
                if ev.firewall_protected { 1i64 } else { 0i64 },
                ev.reason,
                ev.advice
            ],
        )?;
        Ok(())
    }

    pub fn load_recent_events(&self, limit: usize) -> SqlResult<Vec<StoredEventRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT event_id, alert_key, first_seen, last_seen, occurrences,
                    severity, event_kind, pid, process_name, process_path,
                    process_sha256, local_addr, local_port, remote_ip, remote_port,
                    protocol, service_name, firewall_protected, reason, advice
             FROM security_events
             ORDER BY last_seen DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            let pid_opt: Option<i64> = r.get(7)?;
            let fw_int: i64 = r.get(17)?;
            Ok(StoredEventRecord {
                event_id: r.get(0)?,
                alert_key: r.get(1)?,
                first_seen: r.get(2)?,
                last_seen: r.get(3)?,
                occurrences: r.get::<_, i64>(4)?.max(1) as u64,
                severity: r.get(5)?,
                event_kind: r.get(6)?,
                pid: pid_opt.map(|v| v as u32),
                process_name: r.get(8)?,
                process_path: r.get(9)?,
                process_sha256: r.get(10)?,
                local_addr: r.get(11)?,
                local_port: r.get::<_, i64>(12)? as u16,
                remote_ip: r.get(13)?,
                remote_port: r.get::<_, i64>(14)? as u16,
                protocol: r.get(15)?,
                service_name: r.get(16)?,
                firewall_protected: fw_int != 0,
                reason: r.get(18)?,
                advice: r.get(19)?,
            })
        })?;
        rows.collect()
    }
}

pub fn parse_rfc3339_or_now(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

#[cfg(test)]
mod tests {
    use super::*;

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

        // Re-upsert con nueva IP no debe borrar custom_name ni trust_state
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
}
