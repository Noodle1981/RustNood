use crate::core::models::NetworkHealth;
use default_net::interface::InterfaceType;
use serde::Deserialize;
use std::time::{Duration, Instant};
use sysinfo::{Networks, System};

#[derive(Clone, Debug)]
pub struct PublicIspInfo {
    pub ip: String,
    pub isp: String,
    pub location: Option<String>,
}

pub struct NetworkMonitor {
    networks: Networks,
    last_sample_at: Instant,
    last_if_refresh: Option<Instant>,
    cached_name: String,
    cached_type: String,
    cached_local_ip: String,
    cached_gateway_ip: String,
    cached_dns: Vec<String>,
    cached_speed_mbps: Option<u64>,
    pub public_isp: Option<String>,
    pub public_ip: Option<String>,
    pub public_location: Option<String>,
    pub public_isp_error: Option<String>,
    prev_total_rx: u64,
    prev_total_tx: u64,
    initialized_counters: bool,
}

impl NetworkMonitor {
    pub fn new() -> Self {
        let networks = Networks::new_with_refreshed_list().expect("init sysinfo Networks");
        let (rx, tx) = sum_non_loopback_bytes(&networks);
        let mut mon = Self {
            networks,
            last_sample_at: Instant::now(),
            last_if_refresh: None,
            cached_name: "Detectando...".to_string(),
            cached_type: "Red".to_string(),
            cached_local_ip: "—".to_string(),
            cached_gateway_ip: "—".to_string(),
            cached_dns: Vec::new(),
            cached_speed_mbps: None,
            public_isp: None,
            public_ip: None,
            public_location: None,
            public_isp_error: None,
            prev_total_rx: rx,
            prev_total_tx: tx,
            initialized_counters: true,
        };
        mon.refresh_interface_metadata();
        mon
    }

    pub fn local_ip(&self) -> &str {
        &self.cached_local_ip
    }

    pub fn gateway_ip(&self) -> &str {
        &self.cached_gateway_ip
    }

    pub fn sample(&mut self, latency_ms: Option<f64>, latency_method: String) -> NetworkHealth {
        // Refrescar metadatos de interfaz cada 15s (evita costo innecesario).
        if self
            .last_if_refresh
            .map(|t| t.elapsed() >= Duration::from_secs(15))
            .unwrap_or(true)
        {
            self.refresh_interface_metadata();
        }

        let now = Instant::now();
        let elapsed = now.duration_since(self.last_sample_at).as_secs_f64();
        self.last_sample_at = now;

        self.networks.refresh(true);

        // Intentamos primero coincidencia exacta con la interfaz activa;
        // si en Windows difiere el nombre/GUID, sumamos interfaces físicas no-loopback.
        let cached_os = std::ffi::OsStr::new(&self.cached_name);
        let (curr_rx, curr_tx) = match self.networks.get(cached_os) {
            Some(data) if data.total_received() > 0 || data.total_transmitted() > 0 => {
                (data.total_received(), data.total_transmitted())
            }
            _ => sum_non_loopback_bytes(&self.networks),
        };

        let (download_bps, upload_bps) = if self.initialized_counters && elapsed > 0.05 {
            let drx = curr_rx.saturating_sub(self.prev_total_rx) as f64;
            let dtx = curr_tx.saturating_sub(self.prev_total_tx) as f64;
            (drx / elapsed, dtx / elapsed)
        } else {
            (0.0, 0.0)
        };

        self.prev_total_rx = curr_rx;
        self.prev_total_tx = curr_tx;
        self.initialized_counters = true;

        NetworkHealth {
            interface_name: self.cached_name.clone(),
            interface_type: self.cached_type.clone(),
            local_ip: self.cached_local_ip.clone(),
            gateway_ip: self.cached_gateway_ip.clone(),
            dns_servers: self.cached_dns.clone(),
            public_isp: self.public_isp.clone(),
            public_ip: self.public_ip.clone(),
            public_location: self.public_location.clone(),
            public_isp_error: self.public_isp_error.clone(),
            download_bps,
            upload_bps,
            latency_ms,
            latency_method,
            uptime_secs: System::uptime().unwrap_or(0),
            link_speed_mbps: self.cached_speed_mbps,
        }
    }

    fn refresh_interface_metadata(&mut self) {
        self.last_if_refresh = Some(Instant::now());

        if let Ok(iface) = default_net::get_default_interface() {
            let display = iface
                .friendly_name
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| iface.name.clone());
            self.cached_name = display;
            self.cached_type = match iface.if_type {
                InterfaceType::Wireless80211 => "Wi-Fi".to_string(),
                InterfaceType::Ethernet | InterfaceType::GigabitEthernet => "Ethernet".to_string(),
                InterfaceType::Loopback => "Loopback".to_string(),
                _ => "Red".to_string(),
            };
            self.cached_local_ip = iface
                .ipv4
                .first()
                .map(|n| n.addr.to_string())
                .or_else(|| iface.ipv6.first().map(|n| n.addr.to_string()))
                .unwrap_or_else(|| "—".to_string());
            self.cached_gateway_ip = iface
                .gateway
                .as_ref()
                .map(|g| g.ip_addr.to_string())
                .unwrap_or_else(|| "—".to_string());
            self.cached_speed_mbps = iface.transmit_speed.map(|bps| bps / 1_000_000);
            self.cached_dns = read_system_dns(&self.cached_name);
        } else {
            self.cached_dns = read_system_dns(&self.cached_name);
        }
    }
}

fn sum_non_loopback_bytes(networks: &Networks) -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;
    for (name, data) in networks {
        let lower = name.to_string_lossy().to_lowercase();
        if lower.contains("loopback") || lower == "lo" {
            continue;
        }
        rx = rx.saturating_add(data.total_received());
        tx = tx.saturating_add(data.total_transmitted());
    }
    (rx, tx)
}

#[cfg(windows)]
fn read_system_dns(active_name: &str) -> Vec<String> {
    let Ok(adapters) = ipconfig::get_adapters() else {
        return Vec::new();
    };
    let active_lower = active_name.to_lowercase();
    if let Some(ad) = adapters.iter().find(|a| {
        !a.dns_servers().is_empty()
            && (a.friendly_name().to_lowercase() == active_lower
                || a.description().to_lowercase().contains(&active_lower))
    }) {
        return ad.dns_servers().iter().map(|ip| ip.to_string()).collect();
    }
    if let Some(ad) = adapters
        .iter()
        .find(|a| a.oper_status() == ipconfig::OperStatus::IfOperStatusUp && !a.dns_servers().is_empty())
    {
        return ad.dns_servers().iter().map(|ip| ip.to_string()).collect();
    }
    Vec::new()
}

#[cfg(not(windows))]
fn read_system_dns(_active_name: &str) -> Vec<String> {
    let Ok(content) = std::fs::read_to_string("/etc/resolv.conf") else {
        return Vec::new();
    };
    content
        .lines()
        .filter_map(|line| {
            let t = line.trim();
            if t.starts_with("nameserver") {
                t.split_whitespace().nth(1).map(|s| s.to_string())
            } else {
                None
            }
        })
        .collect()
}

#[derive(Deserialize)]
struct IpWhoIsConn {
    isp: Option<String>,
    org: Option<String>,
}

#[derive(Deserialize)]
struct IpWhoIsResponse {
    success: Option<bool>,
    ip: Option<String>,
    city: Option<String>,
    country_code: Option<String>,
    connection: Option<IpWhoIsConn>,
    message: Option<String>,
}

#[derive(Deserialize)]
struct IpApiResponse {
    ip: Option<String>,
    org: Option<String>,
    city: Option<String>,
    country_code: Option<String>,
}

/// Consulta externa OPT-IN para obtener IP pública, ISP y ciudad.
/// Intenta primero `ipwho.is` y hace fallback a `ipapi.co`.
pub fn fetch_public_isp_blocking() -> Result<PublicIspInfo, String> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(5)))
        .build();
    let agent: ureq::Agent = config.into();

    // 1. Primario: ipwho.is
    let primary_err = match agent
        .get("https://ipwho.is/")
        .header("User-Agent", "RustNood/0.2")
        .call()
    {
        Ok(mut resp) => match resp.body_mut().read_json::<IpWhoIsResponse>() {
            Ok(body) if body.success.unwrap_or(true) => {
                let ip = body.ip.unwrap_or_else(|| "Desconocida".to_string());
                let isp = body
                    .connection
                    .as_ref()
                    .and_then(|c| c.isp.clone().filter(|s| !s.is_empty()).or_else(|| c.org.clone()))
                    .unwrap_or_else(|| "Desconocido".to_string());
                let location = match (body.city, body.country_code) {
                    (Some(c), Some(cc)) if !c.is_empty() => Some(format!("{c}, {cc}")),
                    (_, Some(cc)) if !cc.is_empty() => Some(cc),
                    _ => None,
                };
                return Ok(PublicIspInfo { ip, isp, location });
            }
            Ok(body) => body
                .message
                .unwrap_or_else(|| "ipwho.is devolvió error".to_string()),
            Err(e) => format!("JSON inválido de ipwho.is: {e}"),
        },
        Err(e) => format!("Sin acceso a ipwho.is: {e}"),
    };

    // 2. Fallback: ipapi.co
    match agent
        .get("https://ipapi.co/json/")
        .header("User-Agent", "RustNood/0.2")
        .call()
    {
        Ok(mut resp) => match resp.body_mut().read_json::<IpApiResponse>() {
            Ok(body) => {
                let ip = body.ip.unwrap_or_else(|| "Desconocida".to_string());
                let isp = body.org.unwrap_or_else(|| "Desconocido".to_string());
                let location = match (body.city, body.country_code) {
                    (Some(c), Some(cc)) if !c.is_empty() => Some(format!("{c}, {cc}")),
                    (_, Some(cc)) if !cc.is_empty() => Some(cc),
                    _ => None,
                };
                Ok(PublicIspInfo { ip, isp, location })
            }
            Err(e) => Err(format!(
                "No se pudo consultar ISP (posible proxy/bloqueo): {primary_err} | fallback: {e}"
            )),
        },
        Err(e) => Err(format!(
            "No se pudo consultar ISP (posible proxy/red restringida): {primary_err} | fallback: {e}"
        )),
    }
}
