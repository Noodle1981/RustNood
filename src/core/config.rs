use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppConfig {
    /// Cuando es true, no se realiza ninguna consulta HTTP externa ni barrido activo LAN.
    pub strict_institutional_mode: bool,
    /// Intervalo de muestreo del monitor en milisegundos.
    pub poll_interval_ms: u64,
    /// Destino usado para medir latencia (ICMP con fallback TCP:443).
    pub ping_target: String,
    /// Umbral de subida sostenida en KB/s para disparar alerta de exfiltración.
    pub exfil_threshold_kbps: f64,
    /// Segundos consecutivos por encima del umbral para confirmar exfiltración.
    pub exfil_sustain_secs: u64,
    /// Archivo JSONL donde se persisten los eventos de seguridad.
    pub event_log_path: PathBuf,
    /// Base de datos SQLite embebida (dispositivos LAN, whitelist, caché IP, configuración).
    pub db_path: PathBuf,
    /// Tiempo de enfriamiento para alertas globales (exfiltración).
    pub alert_cooldown_secs: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            strict_institutional_mode: true,
            poll_interval_ms: 1000,
            ping_target: "1.1.1.1".to_string(),
            exfil_threshold_kbps: 2048.0,
            exfil_sustain_secs: 10,
            event_log_path: PathBuf::from("rustnood_events.jsonl"),
            db_path: PathBuf::from("rustnood.db"),
            alert_cooldown_secs: 60,
        }
    }
}
