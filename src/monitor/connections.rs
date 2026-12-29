use crate::core::models::{ActiveConnection, ExposureKind};
use netstat2::{get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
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
    hash_cache: HashMap<PathBuf, (SystemTime, String)>,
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

        let mut results = Vec::with_capacity(sockets.len());

        for sock in sockets {
            let pid = sock.associated_pids.first().copied();
            let (process_name, process_path) = self.resolve_process(pid);

            match sock.protocol_socket_info {
                ProtocolSocketInfo::Tcp(tcp) => {
                    let exposure = classify_tcp_exposure(tcp.local_addr, tcp.remote_addr, tcp.state);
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
                        is_new_process: false,
                        is_trusted: false,
                    });
                }
                ProtocolSocketInfo::Udp(udp) => {
                    let exposure = classify_udp_exposure(udp.local_addr);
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
                        is_new_process: false,
                        is_trusted: false,
                    });
                }
            }
        }

        // Orden consistente: primero expuestos, luego externos, luego locales.
        results.sort_by(|a, b| {
            let rank = |e: ExposureKind| match e {
                ExposureKind::ExposedAllInterfaces => 0,
                ExposureKind::ExternalOutbound => 1,
                ExposureKind::ExternalInbound => 2,
                ExposureKind::LocalOnly => 3,
            };
            rank(a.exposure)
                .cmp(&rank(b.exposure))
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
        if let Some((cached_mtime, cached_hash)) = self.hash_cache.get(path) {
            if *cached_mtime == mtime {
                return Some(cached_hash.clone());
            }
        }
        let hash = compute_file_sha256(path)?;
        self.hash_cache
            .insert(path.to_path_buf(), (mtime, hash.clone()));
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

pub fn classify_tcp_exposure(local_addr: IpAddr, remote_addr: IpAddr, state: TcpState) -> ExposureKind {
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
