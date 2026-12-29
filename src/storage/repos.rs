use crate::storage::db::{Storage, IP_INTEL_TTL_SECS};
use crate::storage::records::{DeviceTrust, IpIntelRecord, KnownDeviceRecord, StoredEventRecord};
use chrono::Utc;
use rusqlite::{params, Result as SqlResult};
use std::collections::HashMap;
use std::net::IpAddr;

impl Storage {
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
