use crate::guardian::ports_db::RiskLevel;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct FirewallProfileStatus {
    pub name: String,
    pub enabled: bool,
    pub default_inbound_block: bool,
}

#[derive(Clone, Debug)]
pub struct FirewallRuleInfo {
    pub name: String,
    pub protocol: String, // "TCP", "UDP", "ANY"
    pub local_port: Option<String>,
    pub app_path: Option<String>,
    pub active: bool,
    pub is_inbound: bool,
    pub is_allow: bool,
    pub is_orphan: bool,
}

#[derive(Clone, Debug)]
pub struct FirewallRecommendation {
    pub severity: RiskLevel,
    pub title: String,
    pub explanation: String,
    pub command: String,
}

#[derive(Clone, Debug, Default)]
pub struct FirewallReport {
    pub available: bool,
    pub platform_note: String,
    pub profiles: Vec<FirewallProfileStatus>,
    pub inbound_allow_rules: Vec<FirewallRuleInfo>,
    pub orphan_rule_count: usize,
    pub recommendations: Vec<FirewallRecommendation>,
}

impl FirewallReport {
    /// True si al menos un perfil está activo y bloquea conexiones entrantes por defecto.
    pub fn blocks_inbound_by_default(&self) -> bool {
        self.available
            && !self.profiles.is_empty()
            && self
                .profiles
                .iter()
                .all(|p| p.enabled && p.default_inbound_block)
    }

    /// Verifica si existe una regla `Inbound Allow` activa que cubra el puerto o el ejecutable.
    pub fn has_inbound_allow_for(
        &self,
        protocol: &str,
        local_port: u16,
        process_path: Option<&str>,
    ) -> bool {
        let proto_up = protocol.to_uppercase();
        let proc_norm = process_path.map(|p| normalize_win_path(p));

        self.inbound_allow_rules.iter().any(|r| {
            if !r.active || !r.is_inbound || !r.is_allow {
                return false;
            }
            let proto_ok = r.protocol == "ANY" || r.protocol == proto_up;
            if !proto_ok {
                return false;
            }
            let port_match = match r.local_port.as_deref() {
                Some(spec) => port_matches_spec(local_port, spec),
                None => false,
            };
            let app_match = match (&r.app_path, &proc_norm) {
                (Some(rule_app), Some(p)) => normalize_win_path(rule_app) == *p,
                _ => false,
            };
            // Regla que coincide por puerto (si no restringe app, si no conocemos la ruta del proceso, o si coincide la app),
            // o por app sin restricción de puerto
            (port_match && (r.app_path.is_none() || proc_norm.is_none() || app_match))
                || (app_match && r.local_port.is_none())
        })
    }
}

/// Parsea una regla de Firewall de Windows en formato del Registro (`v2.31|Action=Allow|...`).
pub fn parse_windows_firewall_rule(key_name: &str, raw: &str) -> Option<FirewallRuleInfo> {
    let mut action = "";
    let mut active = false;
    let mut dir = "";
    let mut proto_num = "";
    let mut lport: Option<String> = None;
    let mut app: Option<String> = None;
    let mut display_name: Option<String> = None;

    for part in raw.split('|') {
        if let Some((k, v)) = part.split_once('=') {
            match k {
                "Action" => action = v,
                "Active" => active = v.eq_ignore_ascii_case("TRUE"),
                "Dir" => dir = v,
                "Protocol" => proto_num = v,
                "LPort" => lport = Some(v.to_string()),
                "App" => app = Some(expand_win_env_vars(v)),
                "Name" => display_name = Some(v.to_string()),
                _ => {}
            }
        }
    }

    let is_inbound = dir.eq_ignore_ascii_case("In");
    let is_allow = action.eq_ignore_ascii_case("Allow");
    if !active || !is_inbound || !is_allow {
        return None;
    }

    let protocol = match proto_num {
        "6" => "TCP".to_string(),
        "17" => "UDP".to_string(),
        "" => "ANY".to_string(),
        other => other.to_string(),
    };

    let name = display_name
        .filter(|n| !n.starts_with('@'))
        .unwrap_or_else(|| key_name.to_string());

    let is_orphan = app
        .as_deref()
        .map(|p| is_concrete_windows_exe(p) && !Path::new(p).exists())
        .unwrap_or(false);

    Some(FirewallRuleInfo {
        name,
        protocol,
        local_port: lport,
        app_path: app,
        active,
        is_inbound,
        is_allow,
        is_orphan,
    })
}

fn expand_win_env_vars(path: &str) -> String {
    let mut out = path.to_string();
    for (token, env_key, fallback) in [
        ("%SystemRoot%", "SystemRoot", "C:\\Windows"),
        ("%ProgramFiles%", "ProgramFiles", "C:\\Program Files"),
        (
            "%ProgramFiles(x86)%",
            "ProgramFiles(x86)",
            "C:\\Program Files (x86)",
        ),
        ("%USERPROFILE%", "USERPROFILE", ""),
    ] {
        if out.to_lowercase().contains(&token.to_lowercase()) {
            let val = std::env::var(env_key).unwrap_or_else(|_| fallback.to_string());
            if !val.is_empty() {
                // Reemplazo insensible a mayúsculas
                let lower = out.to_lowercase();
                let tok_lower = token.to_lowercase();
                if let Some(pos) = lower.find(&tok_lower) {
                    out.replace_range(pos..pos + token.len(), &val);
                }
            }
        }
    }
    out
}

fn is_concrete_windows_exe(path: &str) -> bool {
    let lower = path.to_lowercase();
    lower.ends_with(".exe") && lower.len() > 3 && lower.as_bytes()[1] == b':'
}

fn normalize_win_path(p: &str) -> String {
    p.trim().to_lowercase().replace('/', "\\")
}

fn port_matches_spec(port: u16, spec: &str) -> bool {
    let spec = spec.trim();
    if spec.eq_ignore_ascii_case("any") || spec == "*" {
        return true;
    }
    for token in spec.split(',') {
        let t = token.trim();
        if let Some((start_s, end_s)) = t.split_once('-') {
            if let (Ok(s), Ok(e)) = (start_s.trim().parse::<u16>(), end_s.trim().parse::<u16>()) {
                if port >= s && port <= e {
                    return true;
                }
            }
        } else if let Ok(p) = t.parse::<u16>() {
            if p == port {
                return true;
            }
        }
    }
    false
}

/// Construye recomendaciones accionables a partir de perfiles y reglas `Inbound Allow`.
fn build_recommendations(
    profiles: &[FirewallProfileStatus],
    rules: &[FirewallRuleInfo],
) -> Vec<FirewallRecommendation> {
    let mut recs = Vec::new();

    for prof in profiles {
        if !prof.enabled {
            recs.push(FirewallRecommendation {
                severity: RiskLevel::Critical,
                title: format!("Perfil de Firewall '{}' desactivado", prof.name),
                explanation: "Tu equipo acepta tráfico entrante sin filtrado en este perfil de red."
                    .to_string(),
                command: "netsh advfirewall set allprofiles state on".to_string(),
            });
        }
    }

    const HIGH_RISK_PORTS: &[(u16, &str)] = &[
        (21, "FTP"),
        (23, "Telnet"),
        (139, "NetBIOS"),
        (445, "SMB (Archivos Windows)"),
        (1433, "SQL Server"),
        (3306, "MySQL"),
        (3389, "RDP (Escritorio Remoto)"),
        (5432, "PostgreSQL"),
        (5900, "VNC"),
        (6379, "Redis"),
        (27017, "MongoDB"),
    ];

    for rule in rules {
        if let Some(ref port_spec) = rule.local_port {
            for &(risky_port, svc_name) in HIGH_RISK_PORTS {
                if port_matches_spec(risky_port, port_spec) {
                    recs.push(FirewallRecommendation {
                        severity: RiskLevel::Warning,
                        title: format!(
                            "Regla entrante abierta para {} (puerto {})",
                            svc_name, risky_port
                        ),
                        explanation: format!(
                            "La regla '{}' permite conexiones entrantes al puerto {} ({}). Si no necesitas acceso remoto, deshabilítala.",
                            rule.name, risky_port, rule.protocol
                        ),
                        command: format!(
                            "netsh advfirewall firewall set rule name=\"{}\" new enable=no",
                            rule.name
                        ),
                    });
                    break;
                }
            }
        }
        if rule.is_orphan {
            let app_str = rule.app_path.as_deref().unwrap_or("desconocido");
            recs.push(FirewallRecommendation {
                severity: RiskLevel::Info,
                title: format!("Regla huérfana: {}", rule.name),
                explanation: format!(
                    "Permite tráfico entrante a '{}' pero ese ejecutable ya no existe en disco.",
                    app_str
                ),
                command: format!(
                    "netsh advfirewall firewall delete rule name=\"{}\"",
                    rule.name
                ),
            });
        }
    }

    recs.sort_by(|a, b| b.severity.cmp(&a.severity));
    recs.truncate(40);
    recs
}

#[cfg(windows)]
pub fn read_firewall_report() -> FirewallReport {
    use winreg::enums::HKEY_LOCAL_MACHINE;
    use winreg::RegKey;

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let base = "SYSTEM\\CurrentControlSet\\Services\\SharedAccess\\Parameters\\FirewallPolicy";

    let mut profiles = Vec::new();
    for (subkey, label) in [
        ("DomainProfile", "Dominio"),
        ("StandardProfile", "Privado"),
        ("PublicProfile", "Público"),
    ] {
        let full = format!("{base}\\{subkey}");
        if let Ok(key) = hklm.open_subkey(&full) {
            let enabled: u32 = key.get_value("EnableFirewall").unwrap_or(0);
            // DefaultInboundAction: 1 = Block (o ausente = Block por defecto en Windows), 0 = Allow
            let default_in: u32 = key.get_value("DefaultInboundAction").unwrap_or(1);
            profiles.push(FirewallProfileStatus {
                name: label.to_string(),
                enabled: enabled != 0,
                default_inbound_block: default_in != 0,
            });
        }
    }

    let mut inbound_allow_rules = Vec::new();
    if let Ok(rules_key) = hklm.open_subkey(format!("{base}\\FirewallRules")) {
        for item in rules_key.enum_values().flatten() {
            let (name, val) = item;
            if let Ok(raw) = String::from_utf8(val.bytes.clone()) {
                if let Some(parsed) = parse_windows_firewall_rule(&name, &raw) {
                    inbound_allow_rules.push(parsed);
                }
            } else {
                // Los valores REG_SZ en winreg también se pueden leer directo como String
                if let Ok(raw_str) = rules_key.get_value::<String, _>(&name) {
                    if let Some(parsed) = parse_windows_firewall_rule(&name, &raw_str) {
                        inbound_allow_rules.push(parsed);
                    }
                }
            }
        }
    }

    let orphan_rule_count = inbound_allow_rules.iter().filter(|r| r.is_orphan).count();
    let recommendations = build_recommendations(&profiles, &inbound_allow_rules);

    FirewallReport {
        available: !profiles.is_empty(),
        platform_note: format!(
            "Lectura nativa desde Registro de Windows (sin permisos de Admin) · {} reglas Inbound Allow activas",
            inbound_allow_rules.len()
        ),
        profiles,
        inbound_allow_rules,
        orphan_rule_count,
        recommendations,
    }
}

#[cfg(not(windows))]
pub fn read_firewall_report() -> FirewallReport {
    let mut profiles = Vec::new();
    if let Ok(cfg) = std::fs::read_to_string("/etc/ufw/ufw.conf") {
        let enabled = cfg
            .lines()
            .any(|l| l.trim().eq_ignore_ascii_case("ENABLED=yes"));
        profiles.push(FirewallProfileStatus {
            name: "UFW (Linux)".to_string(),
            enabled,
            default_inbound_block: enabled,
        });
    }
    let recommendations = build_recommendations(&profiles, &[]);
    FirewallReport {
        available: !profiles.is_empty(),
        platform_note: if profiles.is_empty() {
            "No se detectó configuración pasiva de UFW en /etc/ufw/ufw.conf".to_string()
        } else {
            "Lectura pasiva desde /etc/ufw/ufw.conf".to_string()
        },
        profiles,
        inbound_allow_rules: Vec::new(),
        orphan_rule_count: 0,
        recommendations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_windows_registry_inbound_allow_rule() {
        let raw = "v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=6|LPort=3389|App=%SystemRoot%\\system32\\svchost.exe|Name=Remote Desktop|";
        let parsed = parse_windows_firewall_rule("RDP-In-TCP", raw).expect("should parse");
        assert_eq!(parsed.name, "Remote Desktop");
        assert_eq!(parsed.protocol, "TCP");
        assert_eq!(parsed.local_port.as_deref(), Some("3389"));
        assert!(parsed.active && parsed.is_inbound && parsed.is_allow);
    }

    #[test]
    fn ignores_outbound_or_disabled_rules() {
        let out = "v2.31|Action=Allow|Active=TRUE|Dir=Out|Protocol=6|LPort=80|";
        assert!(parse_windows_firewall_rule("OutRule", out).is_none());

        let disabled = "v2.31|Action=Allow|Active=FALSE|Dir=In|Protocol=6|LPort=445|";
        assert!(parse_windows_firewall_rule("DisabledRule", disabled).is_none());
    }

    #[test]
    fn detects_orphan_rule_and_matches_port_ranges() {
        let raw = "v2.31|Action=Allow|Active=TRUE|Dir=In|Protocol=6|LPort=8000-8010|App=C:\\NonExistentFolder12345\\ghost.exe|Name=GhostApp|";
        let parsed = parse_windows_firewall_rule("Ghost", raw).expect("should parse");
        assert!(parsed.is_orphan);

        let report = FirewallReport {
            available: true,
            platform_note: String::new(),
            profiles: vec![FirewallProfileStatus {
                name: "Público".to_string(),
                enabled: true,
                default_inbound_block: true,
            }],
            inbound_allow_rules: vec![parsed],
            orphan_rule_count: 1,
            recommendations: vec![],
        };
        assert!(report.blocks_inbound_by_default());
        assert!(report.has_inbound_allow_for("TCP", 8005, None));
        assert!(!report.has_inbound_allow_for("TCP", 445, None));
    }
}
