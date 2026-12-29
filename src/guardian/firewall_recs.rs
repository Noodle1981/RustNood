use crate::guardian::firewall_advisor::{FirewallProfileStatus, FirewallRuleInfo};
use crate::guardian::ports_db::RiskLevel;

#[derive(Clone, Debug)]
pub struct FirewallRecommendation {
    pub severity: RiskLevel,
    pub title: String,
    pub explanation: String,
    pub command: String,
}

pub fn port_matches_spec(port: u16, spec: &str) -> bool {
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

fn sanitize_netsh_arg(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '"' | '\r' | '\n' | ';' | '&' | '|' | '`'))
        .collect()
}

/// Construye recomendaciones accionables a partir de perfiles y reglas `Inbound Allow`.
pub fn build_recommendations(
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
                            sanitize_netsh_arg(&rule.name)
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
                    sanitize_netsh_arg(&rule.name)
                ),
            });
        }
    }

    recs.sort_by_key(|a| std::cmp::Reverse(a.severity));
    recs.truncate(40);
    recs
}
