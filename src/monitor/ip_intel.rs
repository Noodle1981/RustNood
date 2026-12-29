use crate::core::models::is_non_public_ip;
use crate::storage::db::IpIntelRecord;
use chrono::Utc;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

#[derive(Clone, Debug, Default)]
pub struct RemoteIntel {
    pub ptr_domain: Option<String>,
    pub country_code: Option<String>,
    pub org_asn: Option<String>,
}

pub struct IpIntelManager {
    cache: HashMap<IpAddr, RemoteIntel>,
    in_flight: HashSet<IpAddr>,
    req_tx: mpsc::Sender<IpAddr>,
    res_rx: mpsc::Receiver<(IpAddr, RemoteIntel)>,
    strict_mode: Arc<AtomicBool>,
}

impl IpIntelManager {
    pub fn new(
        initial_cache: HashMap<IpAddr, IpIntelRecord>,
        strict_mode_init: bool,
    ) -> Self {
        let mut cache = HashMap::with_capacity(initial_cache.len());
        for (ip, rec) in initial_cache {
            cache.insert(
                ip,
                RemoteIntel {
                    ptr_domain: rec.ptr_domain,
                    country_code: rec.country_code,
                    org_asn: rec.org_asn,
                },
            );
        }

        let strict_mode = Arc::new(AtomicBool::new(strict_mode_init));
        let (req_tx, mut req_rx) = mpsc::channel::<IpAddr>(256);
        let (res_tx, res_rx) = mpsc::channel::<(IpAddr, RemoteIntel)>(256);

        let worker_strict = Arc::clone(&strict_mode);
        tokio::spawn(async move {
            let mut last_http_at = tokio::time::Instant::now() - Duration::from_secs(2);
            while let Some(ip) = req_rx.recv().await {
                // 1. Reverse DNS (resolver del propio sistema operativo)
                let ptr_domain = tokio::task::spawn_blocking(move || {
                    dns_lookup::lookup_addr(&ip).ok().filter(|h| h != &ip.to_string())
                })
                .await
                .ok()
                .flatten();

                // 2. GeoIP / ASN solo para IPs públicas cuando Modo Institucional Estricto == false
                let mut country_code = None;
                let mut org_asn = None;
                if !worker_strict.load(Ordering::Relaxed) && !is_non_public_ip(ip) {
                    let elapsed = last_http_at.elapsed();
                    if elapsed < Duration::from_secs(1) {
                        tokio::time::sleep(Duration::from_secs(1) - elapsed).await;
                    }
                    last_http_at = tokio::time::Instant::now();
                    if let Ok(Some((cc, org))) =
                        tokio::task::spawn_blocking(move || fetch_ipwho_geo_blocking(ip)).await
                    {
                        country_code = cc;
                        org_asn = org;
                    }
                }

                let _ = res_tx
                    .send((
                        ip,
                        RemoteIntel {
                            ptr_domain,
                            country_code,
                            org_asn,
                        },
                    ))
                    .await;
            }
        });

        Self {
            cache,
            in_flight: HashSet::new(),
            req_tx,
            res_rx,
            strict_mode,
        }
    }

    pub fn set_strict_mode(&mut self, strict: bool) {
        let prev = self.strict_mode.swap(strict, Ordering::Relaxed);
        // Si desactivó modo estricto, permitir re-enriquecer IPs públicas que solo tenían PTR
        if prev && !strict {
            self.cache
                .retain(|ip, v| is_non_public_ip(*ip) || v.country_code.is_some() || v.org_asn.is_some());
        }
    }

    /// Drena resultados completados y devuelve los registros nuevos listos para persistir en SQLite.
    pub fn poll_results(&mut self) -> Vec<IpIntelRecord> {
        let mut to_persist = Vec::new();
        let now = Utc::now().timestamp();
        while let Ok((ip, intel)) = self.res_rx.try_recv() {
            self.in_flight.remove(&ip);
            let entry = self.cache.entry(ip).or_default();
            if intel.ptr_domain.is_some() {
                entry.ptr_domain = intel.ptr_domain;
            }
            if intel.country_code.is_some() {
                entry.country_code = intel.country_code;
            }
            if intel.org_asn.is_some() {
                entry.org_asn = intel.org_asn;
            }
            to_persist.push(IpIntelRecord {
                ip: ip.to_string(),
                ptr_domain: entry.ptr_domain.clone(),
                country_code: entry.country_code.clone(),
                org_asn: entry.org_asn.clone(),
                updated_at: now,
            });
        }
        to_persist
    }

    /// Devuelve la inteligencia cacheada si existe, o encola la IP para consulta asíncrona.
    pub fn get_or_queue(&mut self, ip_str: &str) -> Option<&RemoteIntel> {
        let Ok(ip) = ip_str.parse::<IpAddr>() else {
            return None;
        };
        if ip.is_loopback() || ip.is_unspecified() {
            return None;
        }
        if self.cache.contains_key(&ip) {
            return self.cache.get(&ip);
        }
        if !self.in_flight.contains(&ip) && self.req_tx.try_send(ip).is_ok() {
            self.in_flight.insert(ip);
        }
        None
    }
}

#[derive(Deserialize)]
struct GeoConn {
    org: Option<String>,
    isp: Option<String>,
}

#[derive(Deserialize)]
struct GeoResp {
    success: Option<bool>,
    country_code: Option<String>,
    connection: Option<GeoConn>,
}

fn fetch_ipwho_geo_blocking(ip: IpAddr) -> Option<(Option<String>, Option<String>)> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(4)))
        .build();
    let agent: ureq::Agent = config.into();
    let url = format!("https://ipwho.is/{ip}");
    let mut resp = agent
        .get(&url)
        .header("User-Agent", "RustNood/0.2")
        .call()
        .ok()?;
    let body: GeoResp = resp.body_mut().read_json().ok()?;
    if !body.success.unwrap_or(true) {
        return None;
    }
    let org = body.connection.and_then(|c| {
        c.org
            .filter(|s| !s.is_empty())
            .or_else(|| c.isp.filter(|s| !s.is_empty()))
    });
    Some((body.country_code, org))
}
