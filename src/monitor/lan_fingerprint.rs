use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};

/// Envía 1 solo paquete multicast SSDP (`M-SEARCH`) a `239.255.255.250:1900`
/// y recolecta respuestas de Smart TVs, Chromecast, impresoras y routers UPnP.
pub async fn discover_ssdp_names(wait_ms: u64) -> HashMap<Ipv4Addr, String> {
    let mut found = HashMap::new();
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0").await else {
        return found;
    };
    let req = b"M-SEARCH * HTTP/1.1\r\n\
                HOST: 239.255.255.250:1900\r\n\
                MAN: \"ssdp:discover\"\r\n\
                MX: 1\r\n\
                ST: ssdp:all\r\n\r\n";
    let mcast: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(239, 255, 255, 250)), 1900);
    if sock.send_to(req, mcast).await.is_err() {
        return found;
    }

    let deadline = tokio::time::Instant::now() + Duration::from_millis(wait_ms);
    let mut buf = [0u8; 2048];
    let mut locations: HashMap<Ipv4Addr, String> = HashMap::new();
    while let Some(rem) = deadline.checked_duration_since(tokio::time::Instant::now()) {
        if rem.is_zero() {
            break;
        }
        match tokio::time::timeout(rem, sock.recv_from(&mut buf)).await {
            Ok(Ok((n, SocketAddr::V4(src)))) => {
                let text = String::from_utf8_lossy(&buf[..n]);
                if let Some(loc) = parse_ssdp_location(&text) {
                    locations.entry(*src.ip()).or_insert(loc);
                }
            }
            _ => break,
        }
    }

    // Leer `<friendlyName>` real desde la URL XML local del dispositivo UPnP (ej. Smart TV / Router)
    for (ip, url) in locations {
        if let Ok(Some(friendly)) =
            tokio::task::spawn_blocking(move || fetch_upnp_friendly_name(&url)).await
        {
            found.insert(ip, friendly);
        }
    }
    found
}

/// Extrae el encabezado `LOCATION:` (URL XML local de descripción UPnP).
pub fn parse_ssdp_location(resp: &str) -> Option<String> {
    for line in resp.lines() {
        let trimmed = line.trim();
        if trimmed.len() > 9 && trimmed[..9].eq_ignore_ascii_case("location:") {
            let val = trimmed[9..].trim();
            if val.starts_with("http://") {
                return Some(val.to_string());
            }
        }
    }
    None
}

/// Extrae `<friendlyName>...</friendlyName>` de un XML UPnP (nombre real del televisor/router).
pub fn extract_upnp_friendly_name(xml: &str) -> Option<String> {
    let lower = xml.to_lowercase();
    let start = lower.find("<friendlyname>")? + 14;
    let end = lower[start..].find("</friendlyname>")? + start;
    let name = xml[start..end].trim();
    if name.is_empty() {
        None
    } else {
        Some(name.chars().take(40).collect())
    }
}

fn fetch_upnp_friendly_name(url: &str) -> Option<String> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_millis(450)))
        .build();
    let agent: ureq::Agent = config.into();
    let mut resp = agent.get(url).call().ok()?;
    let body = resp.body_mut().read_to_string().ok()?;
    extract_upnp_friendly_name(&body)
}

/// Paquete estándar NetBIOS `NBSTAT` (Node Status Request, UDP 137).
const NBSTAT_REQUEST: [u8; 50] = [
    0xA5, 0x5A, // Transaction ID
    0x00, 0x00, // Flags (query)
    0x00, 0x01, // Questions = 1
    0x00, 0x00, // Answer RRs = 0
    0x00, 0x00, // Authority RRs = 0
    0x00, 0x00, // Additional RRs = 0
    0x20, // Length 32: encoded "*"
    0x43, 0x4B, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41,
    0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41, 0x41,
    0x00, // Null terminator
    0x00, 0x21, // Type: NBSTAT
    0x00, 0x01, // Class: IN
];

/// Consulta el nombre NetBIOS real (`DESKTOP-XXXX`, etc.) de un host Windows/Samba en UDP 137.
pub async fn query_netbios_name(ip: Ipv4Addr, timeout_ms: u64) -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").await.ok()?;
    let target = SocketAddr::new(IpAddr::V4(ip), 137);
    sock.send_to(&NBSTAT_REQUEST, target).await.ok()?;

    let mut buf = [0u8; 512];
    let (n, _) = tokio::time::timeout(Duration::from_millis(timeout_ms), sock.recv_from(&mut buf))
        .await
        .ok()?
        .ok()?;
    parse_nbstat_response(&buf[..n])
}

/// Parsea una respuesta NetBIOS `NBSTAT` y devuelve el primer nombre Workstation (`0x00`, único).
pub fn parse_nbstat_response(pkt: &[u8]) -> Option<String> {
    // Cabecera DNS/NBNS (12 bytes) + nombre pregunta (34 bytes) + tipo/clase/TTL/rdlen (10 bytes) = 56 bytes
    if pkt.len() < 57 {
        return None;
    }
    let num_names = pkt[56] as usize;
    let mut offset = 57;
    let mut fallback = None;

    for _ in 0..num_names {
        if offset + 18 > pkt.len() {
            break;
        }
        let raw_name = &pkt[offset..offset + 15];
        let suffix = pkt[offset + 15];
        let flags = u16::from_be_bytes([pkt[offset + 16], pkt[offset + 17]]);
        let is_group = (flags & 0x8000) != 0;

        let name = String::from_utf8_lossy(raw_name).trim().to_string();
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_graphic() || c == ' ') {
            // Tipo 0x00 único = Workstation Service (nombre real de la PC)
            if suffix == 0x00 && !is_group {
                return Some(name);
            }
            if fallback.is_none() && !is_group {
                fallback = Some(name);
            }
        }
        offset += 18;
    }
    fallback
}

/// Extrae `<title>...</title>` de una respuesta HTML ligera.
pub fn extract_html_title(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let start = lower.find("<title")?;
    let after_open = lower[start..].find('>')? + start + 1;
    let end = lower[after_open..].find("</title>")? + after_open;
    let title = html[after_open..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if title.is_empty() {
        None
    } else {
        Some(title.chars().take(40).collect())
    }
}

/// Banner ligero en puertos ya abiertos (8008 Chromecast, 80 HTTP `<title>`, 22 SSH).
pub async fn fetch_light_banner(ip: Ipv4Addr, open_ports: &[u16]) -> Option<String> {
    if open_ports.contains(&8008) {
        if let Some(name) = fetch_chromecast_name(ip).await {
            return Some(name);
        }
    }
    if open_ports.contains(&80) {
        if let Some(title) = fetch_http_title(ip, 80).await {
            return Some(title);
        }
    }
    if open_ports.contains(&22) {
        if let Some(ssh) = fetch_ssh_banner(ip).await {
            return Some(ssh);
        }
    }
    None
}

async fn fetch_chromecast_name(ip: Ipv4Addr) -> Option<String> {
    let addr = SocketAddr::new(IpAddr::V4(ip), 8008);
    let mut stream = tokio::time::timeout(Duration::from_millis(300), TcpStream::connect(addr))
        .await
        .ok()?
        .ok()?;
    let req = format!("GET /setup/eureka_info HTTP/1.0\r\nHost: {ip}\r\n\r\n");
    stream.write_all(req.as_bytes()).await.ok()?;
    let mut buf = vec![0u8; 2048];
    let n = tokio::time::timeout(Duration::from_millis(300), stream.read(&mut buf))
        .await
        .ok()?
        .ok()?;
    let text = String::from_utf8_lossy(&buf[..n]);
    let idx = text.find("\"name\":\"")? + 8;
    let end = text[idx..].find('"')? + idx;
    let name = text[idx..end].trim();
    if name.is_empty() {
        None
    } else {
        Some(name.chars().take(36).collect())
    }
}

async fn fetch_http_title(ip: Ipv4Addr, port: u16) -> Option<String> {
    let addr = SocketAddr::new(IpAddr::V4(ip), port);
    let mut stream = tokio::time::timeout(Duration::from_millis(300), TcpStream::connect(addr))
        .await
        .ok()?
        .ok()?;
    let req = format!("GET / HTTP/1.0\r\nHost: {ip}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.ok()?;
    let mut buf = vec![0u8; 4096];
    let n = tokio::time::timeout(Duration::from_millis(300), stream.read(&mut buf))
        .await
        .ok()?
        .ok()?;
    let text = String::from_utf8_lossy(&buf[..n]);
    extract_html_title(&text)
}

async fn fetch_ssh_banner(ip: Ipv4Addr) -> Option<String> {
    let addr = SocketAddr::new(IpAddr::V4(ip), 22);
    let mut stream = tokio::time::timeout(Duration::from_millis(300), TcpStream::connect(addr))
        .await
        .ok()?
        .ok()?;
    let mut buf = [0u8; 128];
    let n = tokio::time::timeout(Duration::from_millis(300), stream.read(&mut buf))
        .await
        .ok()?
        .ok()?;
    let line = String::from_utf8_lossy(&buf[..n])
        .lines()
        .next()?
        .trim()
        .to_string();
    if line.starts_with("SSH-") {
        Some(line.chars().take(36).collect())
    } else {
        None
    }
}

/// Cascada con corte rápido (short-circuit):
/// SSDP/UPnP -> NetBIOS UDP 137 -> Reverse DNS -> Banner ligero (8008/80/22).
///
/// Si alguno responde, descarta inmediatamente los pasos restantes.
pub async fn resolve_host_name_waterfall(
    ip: Ipv4Addr,
    open_ports: &[u16],
    ssdp_hint: Option<String>,
) -> Option<String> {
    if let Some(name) = ssdp_hint {
        return Some(name);
    }
    if let Some(nb) = query_netbios_name(ip, 250).await {
        return Some(nb);
    }
    let ip_addr = IpAddr::V4(ip);
    if let Ok(Some(ptr)) = tokio::task::spawn_blocking(move || {
        dns_lookup::lookup_addr(&ip_addr)
            .ok()
            .filter(|h| h != &ip_addr.to_string())
    })
    .await
    {
        return Some(ptr);
    }
    fetch_light_banner(ip, open_ports).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_nbstat_workstation_name() {
        let mut pkt = vec![0u8; 57 + 18];
        pkt[56] = 1; // 1 name
        let name = b"DESKTOP-OFICINA";
        pkt[57..57 + 15].copy_from_slice(name);
        pkt[57 + 15] = 0x00; // Workstation
        pkt[57 + 16] = 0x04; // Unique (bit 15 = 0)
        pkt[57 + 17] = 0x00;
        assert_eq!(
            parse_nbstat_response(&pkt).as_deref(),
            Some("DESKTOP-OFICINA")
        );
    }

    #[test]
    fn extracts_html_title_and_ssdp_server() {
        let html = "<html><head><TITLE>  TP-Link Archer C6  </TITLE></head></html>";
        assert_eq!(extract_html_title(html).as_deref(), Some("TP-Link Archer C6"));

        let ssdp = "HTTP/1.1 200 OK\r\nLOCATION: http://192.168.100.48:52235/dmr/SamsungMRDesc.xml\r\n\r\n";
        assert_eq!(
            parse_ssdp_location(ssdp).as_deref(),
            Some("http://192.168.100.48:52235/dmr/SamsungMRDesc.xml")
        );
        let xml = "<device><friendlyName>Smart TV Living</friendlyName></device>";
        assert_eq!(
            extract_upnp_friendly_name(xml).as_deref(),
            Some("Smart TV Living")
        );
    }
}
