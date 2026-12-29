use crate::agent_bridge::schema::Severity;

/// Puertos comúnmente sensibles cuando están expuestos en 0.0.0.0 / ::.
pub fn exposed_port_severity(port: u16) -> Severity {
    match port {
        22 | 23 | 135 | 139 | 445 | 1433 | 1521 | 3306 | 3389 | 5432 | 5900 | 6379 | 27017 => {
            Severity::Critical
        }
        _ => Severity::Warning,
    }
}

pub fn exposed_port_reason(protocol: &str, local_addr: &str, port: u16) -> String {
    let risk = match port {
        22 => " (SSH)",
        23 => " (Telnet inseguro)",
        445 => " (SMB/Archivos compartidos)",
        3389 => " (Escritorio remoto RDP)",
        3306 | 5432 | 1433 | 27017 => " (Base de datos)",
        6379 => " (Redis)",
        5900 => " (VNC)",
        _ => "",
    };
    format!(
        "Puerto {protocol} {port}{risk} escuchando en {local_addr} (expuesto a toda la red)"
    )
}
