use crate::monitor::oui_db::normalize_mac;
use std::net::Ipv4Addr;

#[derive(Clone, Debug)]
pub struct ArpEntry {
    pub ip: Ipv4Addr,
    pub mac: String,
}

/// Parsea la salida de `arp -a` (Windows en español/inglés) o `/proc/net/arp` (Linux).
pub fn parse_arp_output(text: &str) -> Vec<ArpEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        if tokens.len() < 2 {
            continue;
        }
        let Ok(ip) = tokens[0].parse::<Ipv4Addr>() else {
            continue;
        };
        if ip.is_multicast() || ip.is_broadcast() || ip.is_loopback() || ip.octets()[3] == 255 {
            continue;
        }
        let mac_opt = tokens.iter().skip(1).find_map(|t| {
            if t.contains('-') || t.contains(':') {
                normalize_mac(t)
            } else {
                None
            }
        });
        if let Some(mac) = mac_opt {
            entries.push(ArpEntry { ip, mac });
        }
    }
    entries
}

/// Lee la tabla ARP/vecinos del sistema operativo de forma 100 % pasiva (sin enviar paquetes).
pub fn read_arp_table_blocking() -> Vec<ArpEntry> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let Ok(out) = std::process::Command::new("arp")
            .arg("-a")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&out.stdout);
        parse_arp_output(&text)
    }

    #[cfg(not(windows))]
    {
        let Ok(text) = std::fs::read_to_string("/proc/net/arp") else {
            return Vec::new();
        };
        parse_arp_output(&text)
    }
}

/// Calcula el prefijo `/24` a partir de una IPv4 local (ej. `192.168.100.31` -> `192.168.100.0/24`).
pub fn subnet_cidr_from_ip(local_ip: &str) -> Option<(Ipv4Addr, String)> {
    let ip: Ipv4Addr = local_ip.parse().ok()?;
    let [a, b, c, _] = ip.octets();
    Some((ip, format!("{a}.{b}.{c}.0/24")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_arp_and_filters_multicast() {
        let sample = r#"
Interfaz: 192.168.100.31 --- 0xc
  Dirección de Internet          Dirección física      Tipo
  192.168.100.1         50-c7-bf-aa-bb-cc     dinámico
  192.168.100.255       ff-ff-ff-ff-ff-ff     estático
  224.0.0.22            01-00-5e-00-00-16     estático
  192.168.100.42        a4-83-e7-12-34-56     dinámico
"#;
        let parsed = parse_arp_output(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].ip, Ipv4Addr::new(192, 168, 100, 1));
        assert_eq!(parsed[0].mac, "50:C7:BF:AA:BB:CC");
        assert_eq!(parsed[1].ip, Ipv4Addr::new(192, 168, 100, 42));
    }
}
