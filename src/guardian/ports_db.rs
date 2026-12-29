pub use crate::guardian::ports_catalog::{RiskLevel, TransportProto};
use crate::guardian::ports_catalog::KNOWN_PORTS;
use std::borrow::Cow;

#[derive(Debug, Clone)]
pub struct PortIntel {
    pub service_name: Cow<'static, str>,
    #[allow(dead_code)]
    pub description: Cow<'static, str>,
    pub risk: RiskLevel,
    pub advice: Cow<'static, str>,
}

const WINDOWS_SYSTEM_NAMES: &[&str] = &[
    "svchost.exe",
    "lsass.exe",
    "services.exe",
    "wininit.exe",
    "spoolsv.exe",
    "csrss.exe",
    "smss.exe",
    "system",
    "system (kernel)",
];

/// Verifica si un proceso con nombre de sistema Windows está en su ruta oficial o falsificado.
pub fn check_windows_system_binary(process_name: &str, process_path: Option<&str>) -> Option<bool> {
    let lower = process_name.to_lowercase();
    if !WINDOWS_SYSTEM_NAMES.iter().any(|&n| n == lower) {
        return None;
    }
    if lower == "system" || lower == "system (kernel)" {
        return Some(true);
    }
    match process_path {
        None | Some("") => Some(true),
        Some(p) => {
            let norm = p.to_lowercase().replace('/', "\\");
            let ok = norm.starts_with("c:\\windows\\system32\\")
                || norm.starts_with("c:\\windows\\syswow64\\");
            Some(ok)
        }
    }
}

pub fn is_suspicious_path(process_path: Option<&str>) -> bool {
    let path_lower = process_path.unwrap_or("").to_lowercase();
    path_lower.contains("\\downloads\\")
        || path_lower.contains("/downloads/")
        || path_lower.contains("\\temp\\")
        || path_lower.contains("\\appdata\\local\\temp\\")
        || path_lower.contains("/tmp/")
}

/// Evalúa un puerto combinando protocolo, dirección de escucha y contexto del ejecutable.
pub fn classify_port(
    port: u16,
    is_tcp: bool,
    local_addr: &str,
    process_name: &str,
    process_path: Option<&str>,
) -> PortIntel {
    let is_exposed_all = local_addr == "0.0.0.0" || local_addr == "::";
    let proc_lower = process_name.to_lowercase();
    let suspicious_location = is_suspicious_path(process_path);

    if check_windows_system_binary(process_name, process_path) == Some(false) {
        return PortIntel {
            service_name: Cow::Owned(format!("Suplantación sospechosa ({port})")),
            description: Cow::Borrowed("Ejecutable con nombre de proceso del sistema fuera de System32"),
            risk: RiskLevel::Critical,
            advice: Cow::Borrowed("¡ALERTA CRÍTICA! Un proceso con nombre reservado de Windows se ejecuta desde una ruta no oficial."),
        };
    }

    if let Some(entry) = KNOWN_PORTS.iter().find(|e| {
        e.port == port
            && match e.proto {
                TransportProto::Any => true,
                TransportProto::Tcp => is_tcp,
                TransportProto::Udp => !is_tcp,
            }
    }) {
        let mut risk = if is_exposed_all {
            entry.exposed_risk
        } else {
            match entry.exposed_risk {
                RiskLevel::Critical => RiskLevel::Warning,
                RiskLevel::Warning => RiskLevel::Info,
                other => other,
            }
        };

        if suspicious_location && risk < RiskLevel::Critical {
            risk = RiskLevel::Critical;
        }

        return PortIntel {
            service_name: Cow::Borrowed(entry.service),
            description: Cow::Borrowed(entry.description),
            risk,
            advice: if suspicious_location {
                Cow::Borrowed("¡Atención! Este programa se ejecuta desde una carpeta temporal o de Descargas.")
            } else {
                Cow::Borrowed(entry.advice)
            },
        };
    }

    if port >= 49152 {
        let is_known_browser = proc_lower.contains("chrome")
            || proc_lower.contains("firefox")
            || proc_lower.contains("msedge")
            || proc_lower.contains("brave")
            || proc_lower.contains("webview");

        if !is_tcp && is_known_browser && !suspicious_location {
            return PortIntel {
                service_name: Cow::Borrowed("UDP Dinámico (WebRTC / QUIC)"),
                description: Cow::Borrowed("Puerto temporal usado por el navegador para videollamadas o navegación rápida"),
                risk: RiskLevel::Info,
                advice: Cow::Borrowed("Comportamiento normal de navegadores modernos."),
            };
        }

        if check_windows_system_binary(process_name, process_path) == Some(true)
            && !suspicious_location
        {
            return PortIntel {
                service_name: Cow::Borrowed("RPC Dinámico Windows"),
                description: Cow::Borrowed("Puerto efímero interno del sistema operativo Windows"),
                risk: RiskLevel::Info,
                advice: Cow::Borrowed("Comportamiento normal de servicios de Windows; protegido si el Firewall está activo."),
            };
        }

        return PortIntel {
            service_name: Cow::Borrowed("Puerto Dinámico / Efímero"),
            description: Cow::Borrowed("Puerto temporal asignado por el sistema operativo a una aplicación"),
            risk: if suspicious_location {
                RiskLevel::Critical
            } else if is_exposed_all && is_tcp {
                RiskLevel::Warning
            } else {
                RiskLevel::Info
            },
            advice: Cow::Borrowed("Normal para conexiones activas; verifica el proceso si permanece escuchando en TCP."),
        };
    }

    PortIntel {
        service_name: Cow::Owned(format!("Puerto Personalizado ({port})")),
        description: Cow::Borrowed("Servicio no estándar o aplicación específica"),
        risk: if suspicious_location {
            RiskLevel::Critical
        } else if is_exposed_all {
            RiskLevel::Warning
        } else {
            RiskLevel::Info
        },
        advice: Cow::Borrowed("Verifica que reconozcas el programa propietario de este puerto."),
    }
}

/// Busca el nombre de un servicio conocido dado un puerto y protocolo.
pub fn lookup_service_name(port: u16, is_tcp: bool) -> Option<&'static str> {
    KNOWN_PORTS
        .iter()
        .find(|e| {
            e.port == port
                && match e.proto {
                    TransportProto::Any => true,
                    TransportProto::Tcp => is_tcp,
                    TransportProto::Udp => !is_tcp,
                }
        })
        .map(|e| e.service)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_mdns_and_ephemeral_udp_are_info() {
        let mdns = classify_port(
            5353,
            false,
            "0.0.0.0",
            "chrome.exe",
            Some("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"),
        );
        assert_eq!(mdns.service_name, "mDNS / Chromecast");
        assert_eq!(mdns.risk, RiskLevel::Info);

        let quic = classify_port(
            60082,
            false,
            "0.0.0.0",
            "chrome.exe",
            Some("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"),
        );
        assert_eq!(quic.risk, RiskLevel::Info);
    }

    #[test]
    fn smb_exposed_is_critical_but_localhost_downgrades() {
        let exposed = classify_port(445, true, "0.0.0.0", "System (Kernel)", None);
        assert_eq!(exposed.risk, RiskLevel::Critical);
        assert_eq!(exposed.service_name, "SMB (Archivos Windows)");

        let local = classify_port(5432, true, "127.0.0.1", "postgres.exe", None);
        assert_eq!(local.risk, RiskLevel::Warning);
    }

    #[test]
    fn downloads_path_and_spoofed_svchost_escalate_to_critical() {
        let dl = classify_port(
            8080,
            true,
            "127.0.0.1",
            "helper.exe",
            Some("C:\\Users\\usuario\\Downloads\\helper.exe"),
        );
        assert_eq!(dl.risk, RiskLevel::Critical);

        let fake_svc = classify_port(
            55000,
            true,
            "0.0.0.0",
            "svchost.exe",
            Some("C:\\Users\\usuario\\AppData\\Local\\Temp\\svchost.exe"),
        );
        assert_eq!(fake_svc.risk, RiskLevel::Critical);
    }
}
