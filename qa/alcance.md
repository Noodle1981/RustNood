# Alcance vigente de la auditoría — RustNood

> Se actualiza cuando el equipo avanza. Cada cambio de frontera queda con fecha y commit.

| Campo | Valor |
|---|---|
| Fecha | 2026-12-29 |
| Commit base | `f70061c` (+ evolución integral Fase 1–4 en working tree) |
| Producto / módulo | RustNood — Guardián de red pasivo y analizador de tráfico en tiempo real (App nativa Rust + egui + SQLite) |
| Flujo en alcance | Monitoreo de red/latencia, procesos agrupados con dirección Entrante/Saliente, `ports_db`, deduplicación con estado, Firewall Advisor (Registro Windows), lector `pfirewall.log`, `ip_intel` asíncrono, escáner LAN (ARP pasivo + `/24` opt-in) y persistencia SQLite (`rustnood.db`) |
| Última vista/funcionalidad validada | Pestañas Rendimiento, Procesos agrupados, Red Local (LAN), Firewall, Alertas y Configuración (`cargo test` 24/24 + `--headless --ticks 3`) |
| Fuera de alcance | Fase 2 — Agente Investigador IA externo consumidor de `rustnood_events.jsonl` |
| Accesos provisorios / riesgos aceptados temporalmente | Lectura de `pfirewall.log` desactivada por defecto en Windows sin elevación (guiada en UI con comando `netsh`) |

## Método
Se audita cada vista y módulo siguiendo el flujo **UI (`src/ui/`) → Comandos/Snapshot (`src/main.rs`, `src/core/`) → Monitores/Guardián (`src/monitor/`, `src/guardian/`) → Persistencia SQLite (`src/storage/db.rs`)**.

## Mapa vista → código
| Vista | Componente UI | Orquestación | Monitores / Guardián | Tablas SQLite |
|---|---|---|---|---|
| Rendimiento | `src/ui/app.rs` (`draw_performance_tab`) + `charts.rs` | `src/main.rs` | `src/monitor/network.rs`, `latency.rs` | `app_settings` |
| Procesos y red | `src/ui/app.rs` (`draw_processes_tab`) | `src/main.rs` | `src/monitor/connections.rs`, `ip_intel.rs`, `guardian/ports_db.rs`, `engine.rs` | `trusted_processes`, `ip_intel_cache` |
| Red Local (LAN) | `src/ui/lan_view.rs` | `src/main.rs` | `src/monitor/lan_scanner.rs`, `oui_db.rs` | `known_devices` |
| Firewall | `src/ui/firewall_view.rs` | `src/main.rs` | `src/guardian/firewall_advisor.rs`, `monitor/firewall_drops.rs` | — |
| Alertas | `src/ui/app.rs` (`draw_alerts_tab`) | `src/main.rs` | `src/guardian/engine.rs`, `agent_bridge/bus.rs` | `security_events` (+ `rustnood_events.jsonl`) |
| Configuración | `src/ui/app.rs` (`draw_settings_tab`) | `src/main.rs` | `src/core/config.rs` | `app_settings`, `trusted_processes` |

## Reglas de negocio relevantes (fuente)
| Regla | Dónde está documentada | Dónde se implementa |
|---|---|---|
| Modo Institucional Estricto 100 % pasivo por defecto | `README.md`, `reglas.md` | `src/core/config.rs`, `src/main.rs`, `src/monitor/ip_intel.rs` |
| Clasificación de 45+ puertos y escalamiento en `Downloads`/`Temp`/falso `System32` | `reglas.md` | `src/guardian/ports_db.rs` |
| Deduplicación con estado (`ActiveAlert`) + cruce Firewall `0.0.0.0` | `reglas.md` | `src/guardian/engine.rs`, `src/guardian/firewall_advisor.rs` |
| Persistencia portable SQLite (`WAL` + `STRICT`) sin servidores externos | `reglas.md` | `src/storage/db.rs` |
