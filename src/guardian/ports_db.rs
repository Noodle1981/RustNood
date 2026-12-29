use std::borrow::Cow;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportProto {
    Tcp,
    Udp,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskLevel {
    Safe,     // Normal / esperado
    Info,     // Informativo (ej. tráfico local mDNS o puertos efímeros)
    Warning,  // Precaución (ej. base de datos o servidor web expuesto)
    Critical, // Peligro alto (ej. SMB, RDP o puertos típicos de backdoors)
}

impl RiskLevel {
    pub fn label(&self) -> &'static str {
        match self {
            RiskLevel::Safe => "SEGURO",
            RiskLevel::Info => "INFO",
            RiskLevel::Warning => "AVISO",
            RiskLevel::Critical => "CRÍTICO",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PortIntel {
    pub service_name: Cow<'static, str>,
    pub description: Cow<'static, str>,
    pub risk: RiskLevel,
    pub advice: Cow<'static, str>,
}

struct PortEntry {
    port: u16,
    proto: TransportProto,
    service: &'static str,
    description: &'static str,
    exposed_risk: RiskLevel,
    advice: &'static str,
}

const KNOWN_PORTS: &[PortEntry] = &[
    // --- INFRAESTRUCTURA Y RED LOCAL ---
    PortEntry {
        port: 53,
        proto: TransportProto::Any,
        service: "DNS",
        description: "Resolución de nombres de dominio",
        exposed_risk: RiskLevel::Warning,
        advice: "Normal en routers o servicios locales; si no ejecutas un servidor DNS, revisa el proceso.",
    },
    PortEntry {
        port: 67,
        proto: TransportProto::Udp,
        service: "DHCP Server",
        description: "Asignación automática de direcciones IP en la red",
        exposed_risk: RiskLevel::Warning,
        advice: "Solo debe estar activo si este equipo comparte internet o actúa como router.",
    },
    PortEntry {
        port: 68,
        proto: TransportProto::Udp,
        service: "DHCP Client",
        description: "Obtención automática de IP para tu equipo",
        exposed_risk: RiskLevel::Safe,
        advice: "Servicio estándar del sistema operativo.",
    },
    PortEntry {
        port: 123,
        proto: TransportProto::Udp,
        service: "NTP",
        description: "Sincronización de hora y fecha del sistema",
        exposed_risk: RiskLevel::Safe,
        advice: "Tráfico estándar del sistema operativo.",
    },
    PortEntry {
        port: 135,
        proto: TransportProto::Tcp,
        service: "MSRPC (Endpoint Mapper)",
        description: "Servicio de llamadas a procedimiento remoto de Windows",
        exposed_risk: RiskLevel::Critical,
        advice: "Servicio interno de Windows; debe estar bloqueado hacia el exterior por el Firewall.",
    },
    PortEntry {
        port: 137,
        proto: TransportProto::Udp,
        service: "NetBIOS Name",
        description: "Descubrimiento de nombres de equipos en red Windows antigua",
        exposed_risk: RiskLevel::Warning,
        advice: "Protocolo heredado; recomendable desactivar si no usas redes antiguas.",
    },
    PortEntry {
        port: 138,
        proto: TransportProto::Udp,
        service: "NetBIOS Datagram",
        description: "Mensajería interna en red local Windows",
        exposed_risk: RiskLevel::Warning,
        advice: "Protocolo heredado de red local.",
    },
    PortEntry {
        port: 139,
        proto: TransportProto::Tcp,
        service: "NetBIOS Session",
        description: "Compartición clásica de archivos e impresoras",
        exposed_risk: RiskLevel::Critical,
        advice: "Evita exponer este puerto en redes públicas o institucionales.",
    },
    PortEntry {
        port: 161,
        proto: TransportProto::Udp,
        service: "SNMP",
        description: "Monitoreo y gestión remota de dispositivos de red",
        exposed_risk: RiskLevel::Warning,
        advice: "Puede filtrar información del sistema si está abierto sin cifrar.",
    },
    PortEntry {
        port: 1900,
        proto: TransportProto::Udp,
        service: "SSDP / UPnP",
        description: "Descubrimiento automático de Smart TVs, consolas e impresoras",
        exposed_risk: RiskLevel::Info,
        advice: "Normal en redes domésticas; conviene bloquear en redes públicas.",
    },
    PortEntry {
        port: 5353,
        proto: TransportProto::Udp,
        service: "mDNS / Chromecast",
        description: "Descubrimiento local de dispositivos (Google Cast / Bonjour)",
        exposed_risk: RiskLevel::Info,
        advice: "Normal en navegadores como Chrome o Edge para transmitir pantalla.",
    },
    PortEntry {
        port: 5355,
        proto: TransportProto::Any,
        service: "LLMNR",
        description: "Resolución de nombres local en Windows",
        exposed_risk: RiskLevel::Warning,
        advice: "Suele aprovecharse en ataques dentro de redes locales; ideal desactivarlo si no se usa.",
    },
    // --- ACCESO REMOTO Y ADMINISTRACIÓN (ALTO RIESGO EXPUESTO) ---
    PortEntry {
        port: 21,
        proto: TransportProto::Tcp,
        service: "FTP",
        description: "Transferencia de archivos sin cifrado",
        exposed_risk: RiskLevel::Critical,
        advice: "Protocolo inseguro (envía contraseñas en texto plano). Usa SFTP en su lugar.",
    },
    PortEntry {
        port: 22,
        proto: TransportProto::Tcp,
        service: "SSH / SFTP",
        description: "Control remoto por consola cifrada",
        exposed_risk: RiskLevel::Warning,
        advice: "Seguro si usas llaves SSH; ciérralo si no administras este equipo de forma remota.",
    },
    PortEntry {
        port: 23,
        proto: TransportProto::Tcp,
        service: "Telnet",
        description: "Acceso remoto antiguo sin cifrado",
        exposed_risk: RiskLevel::Critical,
        advice: "Muy inseguro. Desactívalo de inmediato si no es imprescindible.",
    },
    PortEntry {
        port: 445,
        proto: TransportProto::Tcp,
        service: "SMB (Archivos Windows)",
        description: "Compartición moderna de carpetas e impresoras en red",
        exposed_risk: RiskLevel::Critical,
        advice: "Vector principal de propagación de ransomware en red local. Bloquea en firewall si no compartes carpetas.",
    },
    PortEntry {
        port: 3389,
        proto: TransportProto::Any,
        service: "RDP (Escritorio Remoto)",
        description: "Control gráfico remoto de Windows",
        exposed_risk: RiskLevel::Critical,
        advice: "Objetivo muy frecuente de ataques de fuerza bruta. Restringe su acceso por firewall o VPN.",
    },
    PortEntry {
        port: 5900,
        proto: TransportProto::Tcp,
        service: "VNC",
        description: "Control remoto de pantalla",
        exposed_risk: RiskLevel::Critical,
        advice: "Asegúrate de que tenga contraseña robusta y no esté expuesto a toda la red.",
    },
    PortEntry {
        port: 5985,
        proto: TransportProto::Tcp,
        service: "WinRM (HTTP)",
        description: "Administración remota de Windows",
        exposed_risk: RiskLevel::Warning,
        advice: "Usado en entornos corporativos; revisa si corresponde a tu administración IT.",
    },
    // --- WEB, PROXIES Y DESARROLLO LOCAL ---
    PortEntry {
        port: 80,
        proto: TransportProto::Tcp,
        service: "HTTP",
        description: "Servidor web sin cifrado",
        exposed_risk: RiskLevel::Warning,
        advice: "Si desarrollas en local, vincula tu servidor a 127.0.0.1 en lugar de 0.0.0.0.",
    },
    PortEntry {
        port: 443,
        proto: TransportProto::Any,
        service: "HTTPS / QUIC",
        description: "Tráfico web cifrado estándar",
        exposed_risk: RiskLevel::Info,
        advice: "Normal como cliente; si está escuchando, verifica qué servidor web lo abrió.",
    },
    PortEntry {
        port: 3000,
        proto: TransportProto::Tcp,
        service: "Dev Web (Node/React/Vue)",
        description: "Servidor de desarrollo frontend o API local",
        exposed_risk: RiskLevel::Warning,
        advice: "Común al programar; cámbialo a 127.0.0.1 si no necesitas probar desde otro dispositivo.",
    },
    PortEntry {
        port: 5000,
        proto: TransportProto::Tcp,
        service: "Dev API (Flask/Python/.NET)",
        description: "Servidor local de aplicaciones o APIs",
        exposed_risk: RiskLevel::Warning,
        advice: "Verifica que solo sea un proyecto tuyo en ejecución.",
    },
    PortEntry {
        port: 5173,
        proto: TransportProto::Tcp,
        service: "Vite Dev Server",
        description: "Servidor de desarrollo web moderno (Vue/React)",
        exposed_risk: RiskLevel::Info,
        advice: "Normal mientras desarrollas aplicaciones web.",
    },
    PortEntry {
        port: 8000,
        proto: TransportProto::Tcp,
        service: "Dev Web (FastAPI/Django/Python)",
        description: "Servidor backend local",
        exposed_risk: RiskLevel::Warning,
        advice: "Si estás probando una API local, limita la escucha a 127.0.0.1 por seguridad.",
    },
    PortEntry {
        port: 8080,
        proto: TransportProto::Tcp,
        service: "HTTP Alternativo / Proxy",
        description: "Servidor web secundario o proxy local",
        exposed_risk: RiskLevel::Warning,
        advice: "Revisa qué programa abrió este puerto; a veces lo usan proxies o herramientas internas.",
    },
    PortEntry {
        port: 8443,
        proto: TransportProto::Tcp,
        service: "HTTPS Alternativo",
        description: "Panel web cifrado o servidor de aplicaciones",
        exposed_risk: RiskLevel::Warning,
        advice: "Verifica que pertenezca a un servicio legítimo instalado por ti.",
    },
    // --- BASES DE DATOS (NO DEBEN EXPONERSE A TODA LA RED) ---
    PortEntry {
        port: 1433,
        proto: TransportProto::Tcp,
        service: "Microsoft SQL Server",
        description: "Motor de base de datos SQL Server",
        exposed_risk: RiskLevel::Critical,
        advice: "Nunca expongas bases de datos a toda la red sin reglas estrictas de firewall.",
    },
    PortEntry {
        port: 1521,
        proto: TransportProto::Tcp,
        service: "Oracle DB",
        description: "Motor de base de datos Oracle",
        exposed_risk: RiskLevel::Critical,
        advice: "Restringe el acceso únicamente a redes autorizadas mediante firewall.",
    },
    PortEntry {
        port: 3306,
        proto: TransportProto::Tcp,
        service: "MySQL / MariaDB",
        description: "Motor de base de datos relacional",
        exposed_risk: RiskLevel::Critical,
        advice: "Configúralo para escuchar solo en 127.0.0.1 si es para uso local.",
    },
    PortEntry {
        port: 5432,
        proto: TransportProto::Tcp,
        service: "PostgreSQL",
        description: "Motor de base de datos PostgreSQL",
        exposed_risk: RiskLevel::Critical,
        advice: "Limita el acceso en pg_hba.conf y escucha solo en localhost si no recibes conexiones externas.",
    },
    PortEntry {
        port: 6379,
        proto: TransportProto::Tcp,
        service: "Redis",
        description: "Almacén de datos en memoria / caché",
        exposed_risk: RiskLevel::Critical,
        advice: "Redis suele carecer de autenticación por defecto; nunca debe quedar expuesto en 0.0.0.0.",
    },
    PortEntry {
        port: 27017,
        proto: TransportProto::Tcp,
        service: "MongoDB",
        description: "Base de datos documental NoSQL",
        exposed_risk: RiskLevel::Critical,
        advice: "Asegúrate de tener autenticación habilitada y restringir la IP de escucha.",
    },
    // --- CORREO Y MENSAJERÍA ---
    PortEntry {
        port: 25,
        proto: TransportProto::Tcp,
        service: "SMTP",
        description: "Envío de correo electrónico entre servidores",
        exposed_risk: RiskLevel::Warning,
        advice: "Inusual en una PC de usuario común; revisa qué proceso lo utiliza.",
    },
    PortEntry {
        port: 587,
        proto: TransportProto::Tcp,
        service: "SMTP Submission",
        description: "Envío autenticado de correos",
        exposed_risk: RiskLevel::Safe,
        advice: "Normal como conexión saliente de clientes de correo.",
    },
    PortEntry {
        port: 993,
        proto: TransportProto::Tcp,
        service: "IMAPS",
        description: "Lectura segura de correo electrónico",
        exposed_risk: RiskLevel::Safe,
        advice: "Normal como conexión saliente de clientes de correo.",
    },
    // --- PUERTOS HISTÓRICAMENTE ASOCIADOS A INTRUSIONES / BACKDOORS ---
    PortEntry {
        port: 1337,
        proto: TransportProto::Any,
        service: "Puerto No Estándar (1337)",
        description: "Asociado frecuentemente a herramientas de acceso remoto no autorizadas",
        exposed_risk: RiskLevel::Critical,
        advice: "Investiga de inmediato el ejecutable propietario de este socket.",
    },
    PortEntry {
        port: 4444,
        proto: TransportProto::Any,
        service: "Posible Backdoor / Reverse Shell",
        description: "Puerto por defecto en frameworks de intrusión (ej. Metasploit)",
        exposed_risk: RiskLevel::Critical,
        advice: "Alerta máxima: verifica la ruta y firma del proceso inmediatamente.",
    },
    PortEntry {
        port: 5555,
        proto: TransportProto::Tcp,
        service: "Android ADB / Acceso Remoto",
        description: "Depuración remota Android o túneles no autorizados",
        exposed_risk: RiskLevel::Critical,
        advice: "Si no estás depurando un teléfono Android por Wi-Fi, cierra este servicio.",
    },
    PortEntry {
        port: 6667,
        proto: TransportProto::Tcp,
        service: "IRC",
        description: "Chat IRC (usado históricamente por botnets para recibir órdenes)",
        exposed_risk: RiskLevel::Critical,
        advice: "Si no usas un cliente IRC intencionalmente, bloquea esta conexión.",
    },
    PortEntry {
        port: 31337,
        proto: TransportProto::Any,
        service: "Puerto Backdoor Clásico",
        description: "Puerto históricamente utilizado por troyanos y puertas traseras",
        exposed_risk: RiskLevel::Critical,
        advice: "Alerta máxima: revisa el proceso y su hash de inmediato.",
    },
];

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
/// Devuelve `Some(true)` si es legítimo de System32/Kernel, `Some(false)` si está falsificado
/// fuera de `C:\Windows\System32\`, o `None` si no es un proceso reservado del sistema.
pub fn check_windows_system_binary(process_name: &str, process_path: Option<&str>) -> Option<bool> {
    let lower = process_name.to_lowercase();
    if !WINDOWS_SYSTEM_NAMES.iter().any(|&n| n == lower) {
        return None;
    }
    if lower == "system" || lower == "system (kernel)" {
        return Some(true);
    }
    match process_path {
        // Sin permisos para leer ruta de un proceso elevado de Windows -> asumimos sistema real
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

    // 0. Detección de suplantación de proceso del sistema (ej. svchost.exe fuera de System32)
    if check_windows_system_binary(process_name, process_path) == Some(false) {
        return PortIntel {
            service_name: Cow::Owned(format!("Suplantación sospechosa ({port})")),
            description: Cow::Borrowed("Ejecutable con nombre de proceso del sistema fuera de System32"),
            risk: RiskLevel::Critical,
            advice: Cow::Borrowed("¡ALERTA CRÍTICA! Un proceso con nombre reservado de Windows se ejecuta desde una ruta no oficial."),
        };
    }

    // 1. Buscar en el repertorio de puertos conocidos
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

    // 2. Reglas para puertos dinámicos / efímeros (49152 - 65535)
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

    // 3. Puerto desconocido fuera de rango efímero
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

/// Busca el nombre de un servicio conocido dado un puerto y protocolo (útil para destino remoto).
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
            Some("C:\\Users\\Omar\\Downloads\\helper.exe"),
        );
        assert_eq!(dl.risk, RiskLevel::Critical);

        let fake_svc = classify_port(
            55000,
            true,
            "0.0.0.0",
            "svchost.exe",
            Some("C:\\Users\\Omar\\AppData\\Local\\Temp\\svchost.exe"),
        );
        assert_eq!(fake_svc.risk, RiskLevel::Critical);
    }
}
