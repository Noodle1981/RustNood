use crate::core::models::LanDevice;
pub use crate::monitor::arp::{read_arp_table_blocking, subnet_cidr_from_ip};
use crate::monitor::lan_fingerprint::{discover_ssdp_names, resolve_host_name_waterfall};
use crate::monitor::oui_db::{is_randomized_mac, lookup_vendor};
use crate::storage::db::{DeviceTrust, KnownDeviceRecord};
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, Semaphore};

#[derive(Clone, Debug)]
pub struct DiscoveredHost {
    pub ip: Ipv4Addr,
    pub mac: Option<String>,
    pub hostname: Option<String>,
    pub rtt_ms: Option<f64>,
    pub open_ports: Vec<u16>,
}

/// Escaneo activo bajo demanda de la subred `/24` con concurrencia acotada.
/// Omite consultas de fingerprinting para equipos que ya tienen nombre guardado en SQLite (`cached_ids`).
pub async fn scan_subnet_active(
    local_ip_str: &str,
    gateway_ip_str: &str,
    cached_ids: HashSet<String>,
    progress_tx: mpsc::Sender<f32>,
) -> Vec<DiscoveredHost> {
    let Some((local_v4, _)) = subnet_cidr_from_ip(local_ip_str) else {
        return Vec::new();
    };
    let [a, b, c, _] = local_v4.octets();
    let gw_v4 = gateway_ip_str.parse::<Ipv4Addr>().ok();

    // Lanzar 1 solo paquete multicast SSDP en paralelo al barrido
    let ssdp_handle = tokio::spawn(discover_ssdp_names(650));

    let sem = Arc::new(Semaphore::new(64));

    // Fase 0: Oleada rápida UDP (puerto 137) sobre los 254 hosts para forzar
    // resolución ARP Capa 2 del kernel (descubre PCs con Firewall, Smart TVs y celulares Wi-Fi).
    if let Ok(udp) = tokio::net::UdpSocket::bind("0.0.0.0:0").await {
        for last in 1u8..=254u8 {
            let target = Ipv4Addr::new(a, b, c, last);
            if target == local_v4 {
                continue;
            }
            let _ = udp
                .send_to(&[0u8], SocketAddr::new(IpAddr::V4(target), 137))
                .await;
        }
    }
    let _ = progress_tx.try_send(0.20);

    // Esperar brevemente a que los equipos (incluyendo celulares Wi-Fi en reposo) respondan ARP
    tokio::time::sleep(Duration::from_millis(650)).await;
    let _ = progress_tx.try_send(0.45);

    // Fuente de verdad en LAN: solo hosts que realmente respondieron ARP con MAC válida (+ este equipo y gateway)
    let arp_entries = tokio::task::spawn_blocking(read_arp_table_blocking)
        .await
        .unwrap_or_default();

    let mut found: HashMap<Ipv4Addr, DiscoveredHost> = HashMap::new();
    found.insert(
        local_v4,
        DiscoveredHost {
            ip: local_v4,
            mac: None,
            hostname: None,
            rtt_ms: Some(0.1),
            open_ports: Vec::new(),
        },
    );
    if let Some(gw) = gw_v4 {
        found.insert(
            gw,
            DiscoveredHost {
                ip: gw,
                mac: None,
                hostname: None,
                rtt_ms: None,
                open_ports: Vec::new(),
            },
        );
    }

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
    let _ = progress_tx.try_send(0.60);

    // Fase 1: Probing TCP rápido + RTT SOLO contra los equipos reales que aparecieron en ARP
    let probe_ports: &[u16] = &[80, 443, 445, 22, 8008, 8009, 9100, 62078];
    let mut probe_handles = Vec::with_capacity(found.len());
    for (_, mut host) in found {
        let permit_sem = Arc::clone(&sem);
        let is_self = host.ip == local_v4;
        probe_handles.push(tokio::spawn(async move {
            if is_self {
                return host;
            }
            let _permit = permit_sem.acquire_owned().await.ok();
            let t0 = Instant::now();
            let mut futs = Vec::with_capacity(probe_ports.len());
            for &port in probe_ports {
                let addr = SocketAddr::new(IpAddr::V4(host.ip), port);
                futs.push(tokio::spawn(async move {
                    let res =
                        tokio::time::timeout(Duration::from_millis(220), TcpStream::connect(addr))
                            .await;
                    (port, res)
                }));
            }
            let mut any_resp = false;
            for f in futs {
                if let Ok((port, res)) = f.await {
                    match res {
                        Ok(Ok(_)) => {
                            host.open_ports.push(port);
                            any_resp = true;
                        }
                        Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
                            any_resp = true;
                        }
                        _ => {}
                    }
                }
            }
            if any_resp {
                host.rtt_ms = Some(t0.elapsed().as_secs_f64() * 1000.0);
            }
            host
        }));
    }

    let mut found: HashMap<Ipv4Addr, DiscoveredHost> = HashMap::new();
    for h in probe_handles {
        if let Ok(host) = h.await {
            found.insert(host.ip, host);
        }
    }
    let _ = progress_tx.try_send(0.82);

    // Recolectar nombres SSDP recibidos por multicast
    let ssdp_names = ssdp_handle.await.unwrap_or_default();

    // Cascada de identificación con corte rápido (solo para equipos sin nombre ya guardado en SQLite)
    let mut enriched = Vec::with_capacity(found.len());
    let mut fp_handles = Vec::with_capacity(found.len());
    for (_, mut host) in found {
        let already_cached = host
            .mac
            .as_ref()
            .map(|m| cached_ids.contains(m))
            .unwrap_or(false)
            || cached_ids.contains(&format!("ip:{}", host.ip));
        let ssdp_hint = ssdp_names.get(&host.ip).cloned();

        fp_handles.push(tokio::spawn(async move {
            if !already_cached {
                host.hostname =
                    resolve_host_name_waterfall(host.ip, &host.open_ports, ssdp_hint).await;
            }
            host
        }));
    }
    for h in fp_handles {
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
