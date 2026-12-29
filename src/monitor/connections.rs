use crate::core::models::{ActiveConnection, ConnDirection, ExposureKind};
use crate::guardian::ports_db::RiskLevel;
use netstat2::{get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufReader, Read};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

const MAX_HASH_FILE_BYTES: u64 = 100 * 1024 * 1024; // 100 MB

pub struct ConnectionMonitor {
    sys: System,
    last_proc_refresh: Option<Instant>,
    hash_cache: HashMap<PathBuf, (SystemTime, u64, String)>,
}

impl ConnectionMonitor {
    pub fn new() -> Self {
        let mut sys = System::new().expect("init sysinfo System");
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
        );
        Self {
            sys,
            last_proc_refresh: Some(Instant::now()),
            hash_cache: HashMap::new(),
        }
    }

    pub fn snapshot_connections(&mut self) -> Vec<ActiveConnection> {
        // Refresco liviano de procesos cada 2s (sin refresh_all).
        if self
            .last_proc_refresh
            .map(|t| t.elapsed() >= Duration::from_secs(2))
            .unwrap_or(true)
        {
            self.sys.refresh_processes_specifics(
                ProcessesToUpdate::All,
                true,
                ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
            );
            self.last_proc_refresh = Some(Instant::now());
        }

        let af_flags = AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6;
        let proto_flags = ProtocolFlags::TCP | ProtocolFlags::UDP;
        let Ok(sockets) = get_sockets_info(af_flags, proto_flags) else {
            return Vec::new();
        };

        // 1ra pasada: recolectar puertos TCP en escucha local para distinguir tráfico Entrante vs Saliente.
        let mut listening_tcp_ports: HashSet<u16> = HashSet::new();
        for sock in &sockets {
            if let ProtocolSocketInfo::Tcp(tcp) = &sock.protocol_socket_info {
                if tcp.state == TcpState::Listen {
                    listening_tcp_ports.insert(tcp.local_port);
                }
            }
        }

        let mut results = Vec::with_capacity(sockets.len());

        for sock in sockets {
            let pid = sock.associated_pids.first().copied();
            let (process_name, process_path) = self.resolve_process(pid);

            match sock.protocol_socket_info {
                ProtocolSocketInfo::Tcp(tcp) => {
                    let exposure = classify_tcp_exposure(tcp.local_addr, tcp.remote_addr, tcp.state);
                    let direction = classify_tcp_direction(
                        tcp.local_addr,
                        tcp.local_port,
                        tcp.remote_addr,
                        tcp.remote_port,
                        tcp.state,
                        &listening_tcp_ports,
                    );
                    let state_str = format!("{:?}", tcp.state).to_uppercase();
                    results.push(ActiveConnection {
                        protocol: "TCP".to_string(),
                        local_addr: tcp.local_addr.to_string(),
                        local_port: tcp.local_port,
                        remote_ip: tcp.remote_addr.to_string(),
                        remote_port: tcp.remote_port,
                        state: state_str,
                        pid,
                        process_name,
                        process_path,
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
                    });
                }
                ProtocolSocketInfo::Udp(udp) => {
                    let exposure = classify_udp_exposure(udp.local_addr);
                    let direction = if udp.local_addr.is_loopback() {
                        ConnDirection::Loopback
                    } else {
                        ConnDirection::Listening
                    };
                    results.push(ActiveConnection {
                        protocol: "UDP".to_string(),
                        local_addr: udp.local_addr.to_string(),
                        local_port: udp.local_port,
                        remote_ip: "*".to_string(),
                        remote_port: 0,
                        state: "BOUND".to_string(),
                        pid,
                        process_name,
                        process_path,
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
                    });
                }
            }
        }

        // Orden consistente: primero entrantes/salientes activas, luego escuchando, luego loopback.
        results.sort_by(|a, b| {
            let dir_rank = |d: ConnDirection| match d {
                ConnDirection::Inbound => 0,
                ConnDirection::Outbound => 1,
                ConnDirection::Listening => 2,
                ConnDirection::Loopback => 3,
            };
            dir_rank(a.direction)
                .cmp(&dir_rank(b.direction))
                .then_with(|| a.process_name.to_lowercase().cmp(&b.process_name.to_lowercase()))
                .then_with(|| a.local_port.cmp(&b.local_port))
        });

        results
    }

    /// Calcula y cachea el hash SHA-256 de forma lazy solo cuando se necesita.
    pub fn get_or_compute_sha256(&mut self, path_str: &str) -> Option<String> {
        let path = Path::new(path_str);
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() > MAX_HASH_FILE_BYTES {
            return None;
        }
        let mtime = meta.modified().ok()?;
        let size = meta.len();
        if let Some((cached_mtime, cached_size, cached_hash)) = self.hash_cache.get(path) {
            if *cached_mtime == mtime && *cached_size == size {
                return Some(cached_hash.clone());
            }
        }
        let hash = compute_file_sha256(path)?;
        self.hash_cache
            .insert(path.to_path_buf(), (mtime, size, hash.clone()));
        Some(hash)
    }

    fn resolve_process(&self, pid: Option<u32>) -> (String, Option<String>) {
        let Some(p) = pid else {
            return ("Sistema / Sin permisos".to_string(), None);
        };
        if p == 0 {
            return ("Idle del sistema".to_string(), None);
        }
        if p == 4 && cfg!(windows) {
            return ("System (Kernel)".to_string(), None);
        }
        if let Some(proc_info) = self.sys.process(Pid::from_u32(p)) {
            let name = proc_info.name().to_string_lossy().to_string();
            let exe = proc_info.exe().map(|path| path.to_string_lossy().to_string());
            (name, exe)
        } else {
            (format!("PID {}", p), None)
        }
    }
}

pub fn classify_tcp_direction(
    local_addr: IpAddr,
    local_port: u16,
    remote_addr: IpAddr,
    remote_port: u16,
    state: TcpState,
    listening_tcp_ports: &HashSet<u16>,
) -> ConnDirection {
    if state == TcpState::Listen {
        if local_addr.is_loopback() {
            return ConnDirection::Loopback;
        }
        return ConnDirection::Listening;
    }
    if remote_addr.is_loopback() || remote_addr.is_unspecified() {
        return ConnDirection::Loopback;
    }
    if listening_tcp_ports.contains(&local_port)
        || (local_port < 49152 && remote_port >= 49152)
    {
        ConnDirection::Inbound
    } else {
        ConnDirection::Outbound
    }
}

pub fn classify_tcp_exposure(
    local_addr: IpAddr,
    remote_addr: IpAddr,
    state: TcpState,
) -> ExposureKind {
    if state == TcpState::Listen {
        if local_addr.is_loopback() {
            ExposureKind::LocalOnly
        } else if local_addr.is_unspecified() {
            ExposureKind::ExposedAllInterfaces
        } else {
            ExposureKind::ExternalInbound
        }
    } else if remote_addr.is_loopback() || remote_addr.is_unspecified() {
        ExposureKind::LocalOnly
    } else {
        ExposureKind::ExternalOutbound
    }
}

pub fn classify_udp_exposure(local_addr: IpAddr) -> ExposureKind {
    if local_addr.is_loopback() {
        ExposureKind::LocalOnly
    } else if local_addr.is_unspecified() {
        ExposureKind::ExposedAllInterfaces
    } else {
        ExposureKind::ExternalInbound
    }
}

fn compute_file_sha256(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = reader.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_inbound_outbound_and_listening() {
        let mut listening = HashSet::new();
        listening.insert(8080);

        let local: IpAddr = "192.168.1.10".parse().unwrap();
        let remote: IpAddr = "142.250.79.14".parse().unwrap();

        assert_eq!(
            classify_tcp_direction(local, 54000, remote, 443, TcpState::Established, &listening),
            ConnDirection::Outbound
        );
        assert_eq!(
            classify_tcp_direction(local, 8080, remote, 51234, TcpState::Established, &listening),
            ConnDirection::Inbound
        );
        assert_eq!(
            classify_tcp_direction(
                "0.0.0.0".parse().unwrap(),
                8080,
                "0.0.0.0".parse().unwrap(),
                0,
                TcpState::Listen,
                &listening
            ),
            ConnDirection::Listening
        );
    }
}
