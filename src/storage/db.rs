pub use crate::storage::records::{
    parse_rfc3339_or_now, DeviceTrust, IpIntelRecord, KnownDeviceRecord, StoredEventRecord,
    TrustedProcessRecord,
};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Result as SqlResult};
use std::collections::HashMap;
use std::path::Path;

pub(crate) const IP_INTEL_TTL_SECS: i64 = 7 * 24 * 3600; // 7 días

pub struct Storage {
    pub(crate) conn: Connection,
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

    #[allow(dead_code)]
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
}

#[cfg(test)]
#[path = "db_tests.rs"]
mod tests;
