use crate::core::models::LanDevice;
use crate::monitor::oui_db::{is_randomized_mac, lookup_vendor, normalize_mac};
use crate::storage::db::{DeviceTrust, KnownDeviceRecord};
use chrono::Utc;
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, Semaphore};

#[derive(Clone, Debug)]
pub struct ArpEntry {
    pub ip: Ipv4Addr,
    pub mac: String,
}

#[derive(Clone, Debug)]
pub struct DiscoveredHost {
    pub ip: Ipv4Addr,
    pub mac: Option<String>,
    pub hostname: Option<String>,
    pub rtt_ms: Option<f64>,
    pub open_ports: Vec<u16>,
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
        // Descartar multicast (224.0.0.0/4), broadcast y loopback
        if ip.is_multicast() || ip.is_broadcast() || ip.is_loopback() || ip.octets()[3] == 255 {
            continue;
        }
        // Buscar el token que parezca MAC (en Windows es tokens[1], en /proc/net/arp es tokens[3])
        let mac_opt = tokens
            .iter()
            .skip(1)
            .find_map(|t| {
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

/// Lee la tabla ARP/vecinos del sistema operativo de forma 100% pasiva (sin enviar paquetes).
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

/// Escaneo activo bajo demanda de la subred `/24` con concurrencia acotada.
/// Envía avances de progreso (`0.0..=1.0`) por `progress_tx`.
pub async fn scan_subnet_active(
    local_ip_str: &str,
    gateway_ip_str: &str,
    progress_tx: mpsc::Sender<f32>,
) -> Vec<DiscoveredHost> {
    let Some((local_v4, _)) = subnet_cidr_from_ip(local_ip_str) else {
        return Vec::new();
    };
    let [a, b, c, _] = local_v4.octets();
    let gw_v4 = gateway_ip_str.parse::<Ipv4Addr>().ok();

    let sem = Arc::new(Semaphore::new(48));
    let mut handles = Vec::with_capacity(254);

    for last in 1u8..=254u8 {
        let target = Ipv4Addr::new(a, b, c, last);
        let permit_sem = Arc::clone(&sem);
        let is_self = target == local_v4;

        handles.push(tokio::spawn(async move {
            let _permit = permit_sem.acquire_owned().await.ok()?;
            if is_self {
                return Some(DiscoveredHost {
                    ip: target,
                    mac: None,
                    hostname: None,
                    rtt_ms: Some(0.1),
                    open_ports: Vec::new(),
                });
            }

            let t0 = Instant::now();
            // 1. Intento de ping ICMP rápido (250ms)
            let icmp_rtt = match tokio::time::timeout(
                Duration::from_millis(260),
                surge_ping::ping(IpAddr::V4(target), &[0u8; 8]),
            )
            .await
            {
                Ok(Ok((_, dur))) => Some(dur.as_secs_f64() * 1000.0),
                _ => None,
            };

            // 2. Probing TCP liviano a puertos representativos (ayuda a despertar ARP e identificar tipo)
            let probe_ports: &[u16] = &[80, 443, 445, 22, 8008, 9100, 62078];
            let mut open_ports = Vec::new();
            let mut tcp_responded = false;
            for &port in probe_ports {
                let addr = SocketAddr::new(IpAddr::V4(target), port);
                match tokio::time::timeout(Duration::from_millis(140), TcpStream::connect(addr))
                    .await
                {
                    Ok(Ok(_)) => {
                        open_ports.push(port);
                        tcp_responded = true;
                    }
                    Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                        // RST inmediato confirma que el host está vivo en la LAN
                        tcp_responded = true;
                    }
                    _ => {}
                }
            }

            if icmp_rtt.is_some() || tcp_responded {
                let rtt = icmp_rtt.or_else(|| Some(t0.elapsed().as_secs_f64() * 1000.0));
                Some(DiscoveredHost {
                    ip: target,
                    mac: None,
                    hostname: None,
                    rtt_ms: rtt,
                    open_ports,
                })
            } else {
                None
            }
        }));
    }

    let mut found: HashMap<Ipv4Addr, DiscoveredHost> = HashMap::new();
    let total = handles.len() as f32;
    for (idx, h) in handles.into_iter().enumerate() {
        if let Ok(Some(host)) = h.await {
            found.insert(host.ip, host);
        }
        if idx % 16 == 0 || idx + 1 == 254 {
            let _ = progress_tx.try_send(((idx + 1) as f32 / total).min(0.95));
        }
    }

    // Re-leer tabla ARP del SO para obtener las MAC recién resueltas
    let arp_entries = tokio::task::spawn_blocking(read_arp_table_blocking)
        .await
        .unwrap_or_default();

    for arp in arp_entries {
        if arp.ip.octets()[0..3] != [a, b, c] {
            continue;
        }
        found
            .entry(arp.ip)
            .and_modify(|h| h.mac = Some(arp.mac.clone()))
            .or_insert_with(|| DiscoveredHost {
                ip: arp.ip,
                mac: Some(arp.mac),
                hostname: None,
                rtt_ms: None,
                open_ports: Vec::new(),
            });
    }

    // Asegurar que el gateway siempre figure si fue detectado
    if let Some(gw) = gw_v4 {
        found.entry(gw).or_insert_with(|| DiscoveredHost {
            ip: gw,
            mac: None,
            hostname: None,
            rtt_ms: None,
            open_ports: Vec::new(),
        });
    }

    // Resolver nombres locales (PTR / NetBIOS / mDNS del resolver del SO) en paralelo
    let mut enriched = Vec::with_capacity(found.len());
    let mut dns_handles = Vec::with_capacity(found.len());
    for (_, mut host) in found {
        dns_handles.push(tokio::spawn(async move {
            let ip_addr = IpAddr::V4(host.ip);
            host.hostname = tokio::task::spawn_blocking(move || {
                dns_lookup::lookup_addr(&ip_addr)
                    .ok()
                    .filter(|h| h != &ip_addr.to_string())
            })
            .await
            .ok()
            .flatten();
            host
        }));
    }
    for h in dns_handles {
        if let Ok(host) = h.await {
            enriched.push(host);
        }
    }

    let _ = progress_tx.try_send(1.0);
    enriched
}

/// Deduce el tipo de equipo a partir de su rol, puertos abiertos y fabricante MAC.
pub fn infer_device_kind(
    is_gateway: bool,
    is_local_host: bool,
    vendor: Option<&str>,
    mac: Option<&str>,
    open_ports: &[u16],
) -> &'static str {
    if is_gateway {
        return "Router / Gateway";
    }
    if is_local_host {
        return "Este Equipo";
    }
    if open_ports.contains(&9100)
        || matches!(vendor, Some("HP") | Some("Brother") | Some("Epson"))
    {
        return "Impresora";
    }
    if open_ports.contains(&8008)
        || matches!(
            vendor,
            Some("LG Electronics") | Some("Sony") | Some("Google / Chromecast")
        )
    {
        return "Smart TV / Cast";
    }
    if open_ports.contains(&62078)
        || matches!(
            vendor,
            Some("Apple") | Some("Samsung") | Some("Xiaomi") | Some("Motorola")
        )
    {
        return "Móvil / Tablet";
    }
    if matches!(vendor, Some("Espressif (IoT)") | Some("Raspberry Pi")) {
        return "IoT / Embebido";
    }
    if matches!(
        vendor,
        Some("TP-Link")
            | Some("Huawei")
            | Some("ZTE")
            | Some("Ubiquiti")
            | Some("MikroTik")
            | Some("Cisco")
            | Some("Netgear")
            | Some("Linksys")
            | Some("D-Link")
    ) {
        return "Router / AP";
    }
    if open_ports.contains(&445) || open_ports.contains(&22) {
        return "PC / Servidor";
    }
    if mac.map(is_randomized_mac).unwrap_or(false) {
        return "Móvil (MAC Privada)";
    }
    "Equipo LAN"
}

/// Mezcla hosts descubiertos en vivo con registros guardados en SQLite (`known_devices`),
/// devolviendo la lista para la UI, los registros actualizados a persistir y los dispositivos nuevos.
pub fn merge_lan_devices(
    discovered: &[DiscoveredHost],
    stored: &[KnownDeviceRecord],
    local_ip: &str,
    gateway_ip: &str,
) -> (Vec<LanDevice>, Vec<KnownDeviceRecord>, Vec<LanDevice>) {
    let now = Utc::now().to_rfc3339();
    let mut stored_by_id: HashMap<String, KnownDeviceRecord> = HashMap::new();
    let mut stored_by_ip: HashMap<String, String> = HashMap::new();
    for rec in stored {
        stored_by_id.insert(rec.device_id.clone(), rec.clone());
        stored_by_ip.insert(rec.last_ip.clone(), rec.device_id.clone());
    }

    let mut online_ids = std::collections::HashSet::new();
    let mut devices = Vec::new();
    let mut to_persist = Vec::new();
    let mut newly_seen = Vec::new();

    for host in discovered {
        let ip_str = host.ip.to_string();
        let is_gateway = ip_str == gateway_ip;
        let is_local_host = ip_str == local_ip;
        let device_id = host
            .mac
            .clone()
            .or_else(|| stored_by_ip.get(&ip_str).cloned())
            .unwrap_or_else(|| format!("ip:{ip_str}"));

        let vendor = host
            .mac
            .as_deref()
            .and_then(lookup_vendor)
            .map(|s| s.to_string());

        let inferred_kind = infer_device_kind(
            is_gateway,
            is_local_host,
            vendor.as_deref(),
            host.mac.as_deref(),
            &host.open_ports,
        )
        .to_string();

        let existing = stored_by_id.get(&device_id);
        let is_brand_new = existing.is_none() && !is_local_host && !is_gateway;

        let trust_state = existing
            .map(|e| e.trust_state)
            .unwrap_or_else(|| {
                if is_local_host || is_gateway {
                    DeviceTrust::Trusted
                } else {
                    DeviceTrust::Unknown
                }
            });

        let custom_name = existing.and_then(|e| e.custom_name.clone());
        let device_kind = existing
            .filter(|e| e.custom_name.is_some())
            .map(|e| e.device_kind.clone())
            .unwrap_or(inferred_kind);
        let notes = existing.map(|e| e.notes.clone()).unwrap_or_default();
        let first_seen = existing
            .map(|e| e.first_seen.clone())
            .unwrap_or_else(|| now.clone());
        let hostname = host
            .hostname
            .clone()
            .or_else(|| existing.and_then(|e| e.hostname.clone()));
        let vendor_final = vendor.or_else(|| existing.and_then(|e| e.vendor.clone()));

        online_ids.insert(device_id.clone());

        let db_rec = KnownDeviceRecord {
            device_id: device_id.clone(),
            mac: host.mac.clone().or_else(|| existing.and_then(|e| e.mac.clone())),
            last_ip: ip_str.clone(),
            hostname: hostname.clone(),
            vendor: vendor_final.clone(),
            custom_name: custom_name.clone(),
            device_kind: device_kind.clone(),
            trust_state,
            notes: notes.clone(),
            first_seen: first_seen.clone(),
            last_seen: now.clone(),
        };
        to_persist.push(db_rec);

        let dev = LanDevice {
            device_id,
            ip: ip_str,
            mac: host.mac.clone().or_else(|| existing.and_then(|e| e.mac.clone())),
            hostname,
            vendor: vendor_final,
            custom_name,
            device_kind,
            trust_state,
            notes,
            online: true,
            is_gateway,
            is_local_host,
            rtt_ms: host.rtt_ms,
            open_ports: host.open_ports.clone(),
            first_seen,
            last_seen: now.clone(),
        };
        if is_brand_new {
            newly_seen.push(dev.clone());
        }
        devices.push(dev);
    }

    // Agregar dispositivos registrados previamente que hoy están offline
    for rec in stored {
        if !online_ids.contains(&rec.device_id) {
            devices.push(LanDevice {
                device_id: rec.device_id.clone(),
                ip: rec.last_ip.clone(),
                mac: rec.mac.clone(),
                hostname: rec.hostname.clone(),
                vendor: rec.vendor.clone(),
                custom_name: rec.custom_name.clone(),
                device_kind: rec.device_kind.clone(),
                trust_state: rec.trust_state,
                notes: rec.notes.clone(),
                online: false,
                is_gateway: rec.last_ip == gateway_ip,
                is_local_host: rec.last_ip == local_ip,
                rtt_ms: None,
                open_ports: Vec::new(),
                first_seen: rec.first_seen.clone(),
                last_seen: rec.last_seen.clone(),
            });
        }
    }

    // Orden: Gateway primero, luego Este equipo, luego Online (nuevos primero), luego Offline
    devices.sort_by(|a, b| {
        b.is_gateway
            .cmp(&a.is_gateway)
            .then_with(|| b.is_local_host.cmp(&a.is_local_host))
            .then_with(|| b.online.cmp(&a.online))
            .then_with(|| a.ip.cmp(&b.ip))
    });

    (devices, to_persist, newly_seen)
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

    #[test]
    fn infers_device_kinds_correctly() {
        assert_eq!(
            infer_device_kind(true, false, Some("TP-Link"), None, &[]),
            "Router / Gateway"
        );
        assert_eq!(
            infer_device_kind(false, false, Some("HP"), None, &[9100]),
            "Impresora"
        );
        assert_eq!(
            infer_device_kind(false, false, Some("Apple"), None, &[]),
            "Móvil / Tablet"
        );
    }
}
