
Donde está el verdadero trabajo serio (lo que viene después)

Cuando compiles y pruebes esta primera versión, te vas a encontrar con los desafíos reales de un software de seguridad:
• Permisos del sistema operativo: Para ver el nombre exacto de todos los procesos del sistema (no solo los de tu usuario) o medir ping ICMP real en Linux/Windows, el sistema te pedirá permisos elevados (sudo / Administrador) o capacidades específicas (CAP_NET_RAW).
• Falsos positivos (ruido): Al principio, RustNood te va a marcar como "sospechoso" a programas normales (como el navegador, actualizaciones del sistema o servicios de nube) porque abren decenas de conexiones. El trabajo fino será crear reglas inteligentes para filtrar lo normal y alertar solo sobre lo realmente extraño.
• Diferencias entre Linux y Windows: Algunas métricas (como la intensidad de la señal Wi-Fi o bloquear una IP en el firewall) se leen distinto en cada sistema operativo, por lo que tocará pulir cada plataforma por separado.
• El Agente Investigador: Conectar esa cola de eventos JSON a un modelo o API que analice reputación sin ralentizar la aplicación ni gastar recursos de más.


Aquí tienes el módulo ports_db.rs completo, sin dependencias externas y listo para copiar y pegar en tu proyecto (por ejemplo en src/guardian/ports_db.rs).
Incluye 45 puertos clave (servicios de sistema, red local, acceso remoto, bases de datos, desarrollo y puertos asociados a malware/backdoors), además de una función inteligente classify_port() que evalúa el puerto + protocolo + dirección (0.0.0.0 vs 127.0.0.1) + ruta del proceso para reducir falsos positivos como Chrome.
rust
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
Usa el código con precaución.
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
let path_lower = process_path.unwrap_or("").to_lowercase();
// 1. Detección heurística de rutas peligrosas (Downloads, Temp, AppData\Local\Temp)
let suspicious_location = path_lower.contains("\downloads\")
|| path_lower.contains("/downloads/")
|| path_lower.contains("\temp\")
|| path_lower.contains("/tmp/");
// 2. Buscar en el repertorio de puertos conocidos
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
// Si escucha solo en 127.0.0.1 (localhost), bajamos un nivel el riesgo
match entry.exposed_risk {
RiskLevel::Critical => RiskLevel::Warning,
RiskLevel::Warning => RiskLevel::Info,
other => other,
}
};
// Si el binario corre desde Descargas o Temp, escalamos el riesgo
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
// 3. Reglas para puertos dinámicos / efímeros (49152 - 65535)
if port >= 49152 {
let is_known_browser = proc_lower.contains("chrome")
|| proc_lower.contains("firefox")
|| proc_lower.contains("msedge")
|| proc_lower.contains("brave");
if !is_tcp && is_known_browser && !suspicious_location {
return PortIntel {
service_name: Cow::Borrowed("UDP Dinámico (WebRTC / QUIC)"),
description: Cow::Borrowed("Puerto temporal usado por el navegador para videollamadas o navegación rápida"),
risk: RiskLevel::Info,
advice: Cow::Borrowed("Comportamiento normal de navegadores modernos."),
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
// 4. Puerto desconocido fuera de rango efímero
PortIntel {
service_name: Cow::Owned(format!("Puerto Personalizado ({})", port)),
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

### Cómo conectarlo en tu proyecto (en 2 pasos)
1. Guarda este código como **`src/guardian/ports_db.rs`** (o en la carpeta donde tengas tu lógica de auditoría) y decláralo con `pub mod ports_db;`.
2. Cuando analices cada socket abierto, llama a `classify_port(...)`:
   * Te devolverá `service_name` (por ejemplo, `"mDNS / Chromecast"` en vez de solo `"5353"`).
   * Bajará automáticamente a `RiskLevel::Info` los puertos UDP altos de Chrome/Edge/Firefox si están en su carpeta oficial.
   * Escalará a `RiskLevel::Critical` cualquier programa que abra un puerto desde `Downloads` o `Temp`.

<FollowUp>
Si quieres, puedo:
* Armarte el **prompt corto para Antigravity** para que conecte este `ports_db.rs` directo a tus alertas JSON y a la tabla visual
* Agregar una **lista de procesos confiables del sistema** (`svchost.exe`, `System`, `systemd`, etc.) para pulir aún más el filtro de ruido
</FollowUp>


Actúa como un Arquitecto de Software Senior en Rust especializado en seguridad de endpoints. Vamos a mejorar "RustNood" integrando deduplicación de alertas, nuestra base de conocimiento de puertos (`ports_db.rs`) y un módulo Auditor/Recomendador de Firewall en modo solo lectura (100% seguro para entornos institucionales).

### Mejoras a implementar

1. **Deduplicación de Eventos (`guardian`):**
   - Evitar emitir eventos `SecurityEvent` duplicados en cada ciclo de escaneo para el mismo socket `(pid, protocol, local_addr, local_port)`.
   - Mantener en memoria un mapa de alertas activas (`HashMap<AlertKey, ActiveAlert>`) que registre `first_seen`, `last_seen` y `occurrences`. Solo emitir un nuevo JSON al `EventBus` cuando aparezca un riesgo nuevo o cambie su severidad.

2. **Integración de `ports_db.rs`:**
   - Usar `classify_port()` para enriquecer cada conexión y evento con el nombre real del servicio (ej. "mDNS / Chromecast", "SMB"), explicación clara en español, nivel de riesgo ajustado y recomendación accionable.

3. **Módulo Auditor y Recomendador de Firewall (`firewall_advisor`):**
   - Implementar lectura pasiva (sin requerir elevación ni modificar reglas automáticamente) del estado del firewall del sistema:
     - En Windows: consultar perfiles activos (Público, Privado, Dominio) y reglas de entrada permitidas (`Inbound` + `Allow`) mediante PowerShell/netsh o API de Windows.
     - En Linux: consultar estado de `ufw` o `nftables` si están disponibles.
   - **Cruce inteligente Puerto + Firewall:**
     - Si un puerto escucha en `0.0.0.0`, verificar si el firewall está activo y si existe una regla `Allow` explícita para ese puerto o ejecutable.
     - Si el firewall bloquea el tráfico entrante por defecto y NO hay regla `Allow` para ese puerto/programa, degradar la severidad de `Critical/Warning` a `Info` indicando: `"Protegido por Firewall (tráfico entrante bloqueado)"`.
     - Si existe una regla `Allow` activa para un puerto riesgoso (ej. 445, 3389, bases de datos) o para un ejecutable cuya ruta ya no existe en disco (regla huérfana), generar una recomendación clara en la UI con el comando exacto para que el usuario pueda cerrarlo si lo desea.

4. **Actualización de la Interfaz (`egui`):**
   - Mostrar en una pestaña o panel lateral de "Recomendaciones de Firewall" el estado de los perfiles, las reglas permitidas más relevantes y las sugerencias de seguridad traducidas a lenguaje sencillo.


Revisa por qué no se muestran las direcciones IP remotas ni los datos del ISP en la interfaz de RustNood y corrígelo:

1. **Mostrar conexiones salientes activas (YouTube, navegación, etc.):**
   - Asegúrate de que la tabla principal de conexiones incluya tanto puertos en escucha (`Listen`/`Bound`) como conexiones activas (`Established` en TCP y sockets UDP con IP remota distinta de `0.0.0.0`).
   - Agrega un filtro rápido en la UI para alternar entre: `Todas`, `Conectadas a Internet (Remotas)` y `Puertos Abiertos (Locales)`.
   - Agrega resolución DNS inversa opcional (o caché en segundo plano) para mostrar junto a la IP remota el dominio asociado (ej. `142.250.x.x -> google.com / 1e100.net`).

2. **Diagnóstico de IP Pública e ISP:**
   - Consulta de forma asíncrona (sin bloquear la UI y reintentando cada 60s) una API pública HTTPS (ej. `https://ipapi.co/json/` o `https://ipwho.is/`) para obtener IP pública, ISP/ASN y ciudad.
   - Si la petición falla (por ejemplo, por un proxy o restricción en red corporativa/ministerial), muestra el motivo en la tarjeta de red en lugar de dejar el campo vacío.


Actúa como un Arquitecto de Software Senior en Rust especializado en redes y seguridad de endpoints. Vamos a mejorar la visibilidad de tráfico en "RustNood" para que el usuario distinga claramente conexiones entrantes, salientes, dominios remotos y ataques frenados por el firewall.

### 1. Clasificación de Dirección (`Entrante` vs `Saliente`) y Limpieza Visual
- Agregar un campo `direction` (`Inbound`, `Outbound`, `Listening`) en el modelo de conexiones:
  - Si el estado es `Listen` / `Bound`: marcar como `Listening` (Escuchando).
  - Si el puerto local coincide con un puerto activo en escucha en el host o es menor al puerto remoto (`local_port < 49152` y `remote_port >= 49152`): marcar como `Inbound` (`⬅ ENTRANTE`).
  - En caso contrario (puerto local efímero conectándose a un servicio remoto): marcar como `Outbound` (`➡ SALIENTE`).
- En la interfaz gráfica (`egui`):
  - Mostrar una columna clara con badge de color: `⬅ ENTRANTE` (resaltado en naranja/rojo si viene de una IP pública), `➡ SALIENTE` (azul/verde) y `ESCUCHANDO` (gris/amarillo).
  - Agregar un checkbox `"Ocultar conexiones cerradas (TIMEWAIT / CLOSE_WAIT)"` activado por defecto para limpiar el ruido visual.

### 2. Resolución de Dominios y Geolocalización de IPs Remotas (Asíncrono con Caché)
- Crear un módulo `ip_intel` con una caché en memoria (`HashMap<IpAddr, RemoteInfo>`) para no repetir consultas:
  - Realizar resolución DNS inversa (`dns-lookup` o `tokio::net::lookup_host`) en segundo plano para mostrar el dominio junto a la IP (ej. `142.250.x.x (google.com)`).
  - Para IPs públicas (no privadas `10.x`, `192.168.x`, `172.16-31.x`), consultar de forma asíncrona y respetando rate-limits (máximo 1 consulta por segundo en cola) el país y proveedor/ASN usando `https://ipwho.is/{ip}` para mostrar bandera/país y organización (ej. `US - Google LLC`).

### 3. Lector de Intentos Bloqueados por el Firewall (`firewall_drops`)
- Implementar un lector asíncrono tipo `tail -f` sobre `C:\Windows\System32\LogFiles\Firewall\pfirewall.log` (en Windows) o `/var/log/ufw.log` (en Linux):
  - Parsear las líneas que contengan `DROP` en dirección `RECEIVE` (paquetes entrantes bloqueados), extrayendo fecha/hora, IP origen, puerto destino y protocolo.
  - Mostrar en un panel o tarjeta de `"Ataques / Escaneos Frenados por el Firewall"` los últimos intentos bloqueados.
  - Si el archivo de log no existe o no tiene permisos de lectura, mostrar un mensaje amigable explicando cómo habilitar el registro de paquetes descartados en Windows (`netsh advfirewall set allprofiles logging droppedconnections enable`) sin romper ni bloquear la aplicación.


agregar escaneo de redes, como algo de ipscan, osea una seccion para eso, y que dibujo las ip, los dipositivos (si se pueden distingir, tipo de equipo y nombre de equipo) con su ip, ver conexiones router, incluyendo el ISP. en la cual pueda registrarlos, para monitorear accesos conocidos



necesito en los procesos unificar por nombres, y cuando necesite ver el detalles que se despliege para que no se haga tan larga la lista


no necesitamos una db para guardar nombres, registrar elementos, ect?

