pub use crate::guardian::firewall_recs::FirewallRecommendation;
use crate::guardian::firewall_recs::{build_recommendations, port_matches_spec};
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

#[derive(Clone, Debug, Default)]
pub struct FirewallReport {
    pub available: bool,
    pub platform_note: String,
    pub profiles: Vec<FirewallProfileStatus>,
    pub all_rules: Vec<FirewallRuleInfo>,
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
        let proc_norm = process_path.map(normalize_win_path);

        self.inbound_allow_rules.iter().any(|r| {
            if !r.active || !r.is_inbound || !r.is_allow {
                return false;
            }
            if r.protocol != "ANY" && r.protocol != proto_up {
                return false;
            }
            let port_match = r
                .local_port
                .as_deref()
                .map(|spec| port_matches_spec(local_port, spec))
                .unwrap_or(false);
            let app_match = match (&r.app_path, &proc_norm) {
                (Some(rule_app), Some(p)) => normalize_win_path(rule_app) == *p,
                _ => false,
            };
            (port_match && (r.app_path.is_none() || proc_norm.is_none() || app_match))
                || (app_match && r.local_port.is_none())
        })
    }
}

/// Parsea una regla de Firewall de Windows en formato del Registro (`v2.31|Action=Allow|...`),
/// conservando reglas Permitidas y Denegadas, Entrantes y Salientes, Activas e Inactivas.
pub fn parse_windows_firewall_rule_any(key_name: &str, raw: &str) -> Option<FirewallRuleInfo> {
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

    if action.is_empty() || dir.is_empty() {
        return None;
    }

    let is_inbound = dir.eq_ignore_ascii_case("In");
    let is_allow = action.eq_ignore_ascii_case("Allow");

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

/// Parsea solo reglas activas `Inbound Allow` (compatibilidad con tests y auditoría).
#[cfg(test)]
pub fn parse_windows_firewall_rule(key_name: &str, raw: &str) -> Option<FirewallRuleInfo> {
    parse_windows_firewall_rule_any(key_name, raw)
        .filter(|r| r.active && r.is_inbound && r.is_allow)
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
        let lower = out.to_lowercase();
        let tok_lower = token.to_lowercase();
        if let Some(pos) = lower.find(&tok_lower) {
            let val = std::env::var(env_key).unwrap_or_else(|_| fallback.to_string());
            if !val.is_empty() {
                out.replace_range(pos..pos + token.len(), &val);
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
            let default_in: u32 = key.get_value("DefaultInboundAction").unwrap_or(1);
            profiles.push(FirewallProfileStatus {
                name: label.to_string(),
                enabled: enabled != 0,
                default_inbound_block: default_in != 0,
            });
        }
    }

    let mut all_rules = Vec::new();
    if let Ok(rules_key) = hklm.open_subkey(format!("{base}\\FirewallRules")) {
        for (name, val) in rules_key.enum_values().flatten() {
            let raw_opt = String::from_utf8(val.bytes)
                .ok()
                .or_else(|| rules_key.get_value::<String, _>(&name).ok());
            if let Some(raw) = raw_opt {
                if let Some(parsed) = parse_windows_firewall_rule_any(&name, &raw) {
                    all_rules.push(parsed);
                }
            }
        }
    }

    // Ordenar: activas primero, luego denegadas/permitidas, luego alfabético
    all_rules.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| a.is_allow.cmp(&b.is_allow))
            .then_with(|| b.is_inbound.cmp(&a.is_inbound))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let inbound_allow_rules: Vec<FirewallRuleInfo> = all_rules
        .iter()
        .filter(|r| r.active && r.is_inbound && r.is_allow)
        .cloned()
        .collect();

    let orphan_rule_count = inbound_allow_rules.iter().filter(|r| r.is_orphan).count();
    let recommendations = build_recommendations(&profiles, &inbound_allow_rules);

    FirewallReport {
        available: !profiles.is_empty(),
        platform_note: format!(
            "Registro de Windows (sin Admin) · {} reglas totales ({} activas)",
            all_rules.len(),
            all_rules.iter().filter(|r| r.active).count()
        ),
        profiles,
        all_rules,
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
        all_rules: Vec::new(),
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
            all_rules: vec![parsed.clone()],
            inbound_allow_rules: vec![parsed],
            orphan_rule_count: 1,
            recommendations: vec![],
        };
        assert!(report.blocks_inbound_by_default());
        assert!(report.has_inbound_allow_for("TCP", 8005, None));
        assert!(!report.has_inbound_allow_for("TCP", 445, None));
    }
}
