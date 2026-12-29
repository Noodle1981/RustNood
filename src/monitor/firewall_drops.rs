use crate::core::models::{DropLogStatus, FirewallDropEvent};
use crate::guardian::ports_db::lookup_service_name;
use std::collections::VecDeque;
use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind, Seek, SeekFrom};
use std::path::PathBuf;

const MAX_DROP_EVENTS: usize = 100;

pub struct FirewallDropTailer {
    path: PathBuf,
    offset: u64,
    recent: VecDeque<FirewallDropEvent>,
    status: DropLogStatus,
}

impl FirewallDropTailer {
    pub fn new() -> Self {
        let path = default_firewall_log_path();
        let status = DropLogStatus::FileNotFound {
            path: path.to_string_lossy().to_string(),
        };
        Self {
            path,
            offset: 0,
            recent: VecDeque::with_capacity(MAX_DROP_EVENTS),
            status,
        }
    }

    pub fn status(&self) -> DropLogStatus {
        self.status.clone()
    }

    pub fn recent_vec(&self) -> Vec<FirewallDropEvent> {
        self.recent.iter().rev().cloned().collect()
    }

    pub fn poll(&mut self) {
        let path_str = self.path.to_string_lossy().to_string();
        let file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::PermissionDenied => {
                self.status = DropLogStatus::PermissionDenied { path: path_str };
                return;
            }
            Err(_) => {
                self.status = DropLogStatus::FileNotFound { path: path_str };
                return;
            }
        };

        self.status = DropLogStatus::Active { path: path_str };

        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        if len < self.offset {
            // Log rotado
            self.offset = 0;
        }
        // En la primera lectura, empezar desde los últimos 32 KB para no leer gigabytes
        if self.offset == 0 && len > 32_768 {
            self.offset = len - 32_768;
        }

        let mut reader = BufReader::new(file);
        if reader.seek(SeekFrom::Start(self.offset)).is_err() {
            return;
        }

        let mut line = String::new();
        while let Ok(n) = reader.read_line(&mut line) {
            if n == 0 {
                break;
            }
            self.offset += n as u64;
            if let Some(ev) = parse_firewall_drop_line(&line) {
                if self.recent.len() >= MAX_DROP_EVENTS {
                    self.recent.pop_front();
                }
                self.recent.push_back(ev);
            }
            line.clear();
        }
    }
}

fn default_firewall_log_path() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Windows\System32\LogFiles\Firewall\pfirewall.log")
    } else {
        PathBuf::from("/var/log/ufw.log")
    }
}

/// Parsea líneas DROP RECEIVE de Windows `pfirewall.log` o `[UFW BLOCK]` de Linux `/var/log/ufw.log`.
pub fn parse_firewall_drop_line(line: &str) -> Option<FirewallDropEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }

    // Formato Windows pfirewall.log:
    // date time action protocol src-ip dst-ip src-port dst-port size tcpflags tcpsyn tcpack tcpwin icmptype icmpcode info path
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() >= 17 && parts[2].eq_ignore_ascii_case("DROP") {
        let path_dir = parts[16];
        if !path_dir.eq_ignore_ascii_case("RECEIVE") {
            return None;
        }
        let timestamp = format!("{} {}", parts[0], parts[1]);
        let protocol = parts[3].to_uppercase();
        let src_ip = parts[4].to_string();
        let dst_port = parts[7].parse::<u16>().unwrap_or(0);
        let is_tcp = protocol == "TCP";
        let service_name = lookup_service_name(dst_port, is_tcp)
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Puerto {dst_port}"));

        return Some(FirewallDropEvent {
            timestamp,
            src_ip,
            dst_port,
            protocol,
            service_name,
            remote_info: None,
        });
    }

    // Formato Linux UFW: ... [UFW BLOCK] ... SRC=1.2.3.4 ... PROTO=TCP ... DPT=445
    if trimmed.contains("[UFW BLOCK]") {
        let mut src_ip = None;
        let mut proto = "TCP".to_string();
        let mut dst_port = 0u16;
        for tok in trimmed.split_whitespace() {
            if let Some(v) = tok.strip_prefix("SRC=") {
                src_ip = Some(v.to_string());
            } else if let Some(v) = tok.strip_prefix("PROTO=") {
                proto = v.to_uppercase();
            } else if let Some(v) = tok.strip_prefix("DPT=") {
                dst_port = v.parse::<u16>().unwrap_or(0);
            }
        }
        let src_ip = src_ip?;
        let ts = parts.iter().take(3).copied().collect::<Vec<_>>().join(" ");
        let service_name = lookup_service_name(dst_port, proto == "TCP")
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("Puerto {dst_port}"));
        return Some(FirewallDropEvent {
            timestamp: ts,
            src_ip,
            dst_port,
            protocol: proto,
            service_name,
            remote_info: None,
        });
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_pfirewall_drop_receive() {
        let line = "2026-12-29 19:20:05 DROP TCP 185.220.101.4 192.168.100.31 51234 445 52 S 0 0 0 - - - RECEIVE";
        let ev = parse_firewall_drop_line(line).expect("should parse DROP RECEIVE");
        assert_eq!(ev.src_ip, "185.220.101.4");
        assert_eq!(ev.dst_port, 445);
        assert_eq!(ev.protocol, "TCP");
        assert_eq!(ev.service_name, "SMB (Archivos Windows)");

        let send_line = "2026-12-29 19:20:05 DROP TCP 192.168.100.31 1.1.1.1 51234 443 52 S 0 0 0 - - - SEND";
        assert!(parse_firewall_drop_line(send_line).is_none());
    }

    #[test]
    fn parses_linux_ufw_block_line() {
        let line = "Dec 29 19:20:05 host kernel: [UFW BLOCK] IN=eth0 OUT= SRC=45.33.32.156 DST=192.168.1.5 PROTO=TCP SPT=41234 DPT=22 WINDOW=1024";
        let ev = parse_firewall_drop_line(line).expect("should parse UFW BLOCK");
        assert_eq!(ev.src_ip, "45.33.32.156");
        assert_eq!(ev.dst_port, 22);
        assert_eq!(ev.service_name, "SSH / SFTP");
    }
}
