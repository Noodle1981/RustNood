use crate::agent_bridge::schema::SecurityEvent;
use std::collections::VecDeque;
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;
use tokio::sync::broadcast;

const MAX_RECENT_EVENTS: usize = 200;

/// Canal de eventos para desacoplar el motor Guardián de la UI y del futuro Agente IA.
pub struct EventBus {
    sender: broadcast::Sender<SecurityEvent>,
    recent: VecDeque<SecurityEvent>,
    log_path: PathBuf,
}

impl EventBus {
    pub fn new(log_path: PathBuf) -> Self {
        let (sender, _) = broadcast::channel(256);
        Self {
            sender,
            recent: VecDeque::with_capacity(MAX_RECENT_EVENTS),
            log_path,
        }
    }

    pub fn seed_recent(&mut self, mut initial: Vec<SecurityEvent>) {
        initial.reverse(); // Más antiguos primero para que recent_vec() devuelva más recientes arriba
        for ev in initial {
            if self.recent.len() >= MAX_RECENT_EVENTS {
                self.recent.pop_front();
            }
            self.recent.push_back(ev);
        }
    }

    #[allow(dead_code)]
    pub fn subscribe(&self) -> broadcast::Receiver<SecurityEvent> {
        self.sender.subscribe()
    }

    pub fn log_path(&self) -> &PathBuf {
        &self.log_path
    }

    pub fn recent_vec(&self) -> Vec<SecurityEvent> {
        self.recent.iter().rev().cloned().collect()
    }

    /// Actualiza en memoria las ocurrencias de una alerta deduplicada sin volver a escribir JSONL.
    pub fn touch_occurrence(&mut self, alert_key: &str, occurrences: u64, ts: chrono::DateTime<chrono::Utc>) {
        if alert_key.is_empty() {
            return;
        }
        if let Some(existing) = self.recent.iter_mut().find(|e| e.alert_key == alert_key) {
            existing.occurrences = occurrences;
            existing.timestamp = ts;
        }
    }

    pub async fn emit(&mut self, event: SecurityEvent) {
        if !event.alert_key.is_empty() {
            self.recent.retain(|e| e.alert_key != event.alert_key);
        }
        if self.recent.len() >= MAX_RECENT_EVENTS {
            self.recent.pop_front();
        }
        self.recent.push_back(event.clone());

        // Notificar a suscriptores en tiempo real (UI, CLI o futuro agente IA).
        let _ = self.sender.send(event.clone());

        // Persistir línea JSONL sin bloquear el hilo de interfaz.
        if let Ok(mut line) = serde_json::to_string(&event) {
            line.push('\n');
            if let Ok(mut file) = tokio::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.log_path)
                .await
            {
                let _ = file.write_all(line.as_bytes()).await;
            }
        }
    }
}
