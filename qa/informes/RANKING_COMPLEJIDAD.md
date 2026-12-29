# Ranking de complejidad — RustNood

> Generado: 2026-12-29 · commit `ed6db60` · rama `qa`

## Vistas y componentes UI (egui) (umbral 450 lín · crítico 700 lín)

Archivos: 13 · sobre umbral: **1** · críticos: **0**

| Líneas | Estado | Archivo | Acceso a datos |
|---:|---|---|---|
| 489 | 🟡 Sobre umbral | `src/ui/processes_view.rs` | — |
| 362 | 🔵 Moderado | `src/ui/lan_view.rs` | — |
| 338 | 🔵 Moderado | `src/ui/app.rs` | — |
| 298 | 🔵 Moderado | `src/ui/performance_view.rs` | — |
| 261 | 🟢 Óptimo | `src/ui/firewall_view.rs` | — |
| 223 | 🟢 Óptimo | `src/ui/charts.rs` | — |
| 176 | 🟢 Óptimo | `src/ui/lan_topology.rs` | — |
| 131 | 🟢 Óptimo | `src/ui/settings_view.rs` | — |
| 129 | 🟢 Óptimo | `src/ui/widgets.rs` | — |
| 125 | 🟢 Óptimo | `src/ui/alerts_view.rs` | — |
| 114 | 🟢 Óptimo | `src/ui/icons.rs` | — |
| 105 | 🟢 Óptimo | `src/ui/theme.rs` | — |
| 13 | 🟢 Óptimo | `src/ui/mod.rs` | — |

**Acción sugerida:** Extraer pestañas y widgets complejos en submódulos dentro de src/ui/ (ej. processes_view.rs, performance_view.rs)

## Motor, Monitores y Guardián (Rust) (umbral 350 lín · crítico 550 lín)

Archivos: 26 · sobre umbral: **4** · críticos: **0**

| Líneas | Estado | Archivo | Acceso a datos |
|---:|---|---|---|
| 465 | 🟡 Sobre umbral | `src/core/engine_loop.rs` | — |
| 438 | 🟡 Sobre umbral | `src/guardian/engine.rs` | — |
| 405 | 🟡 Sobre umbral | `src/monitor/lan_scanner.rs` | — |
| 372 | 🟡 Sobre umbral | `src/guardian/ports_catalog.rs` | — |
| 315 | 🔵 Moderado | `src/core/models.rs` | — |
| 303 | 🔵 Moderado | `src/monitor/connections.rs` | — |
| 300 | 🔵 Moderado | `src/monitor/network.rs` | — |
| 299 | 🔵 Moderado | `src/guardian/firewall_advisor.rs` | — |
| 249 | 🔵 Moderado | `src/core/cmd_handler.rs` | — |
| 237 | 🔵 Moderado | `src/guardian/ports_db.rs` | — |
| 203 | 🟢 Óptimo | `src/agent_bridge/schema.rs` | — |
| 188 | 🟢 Óptimo | `src/monitor/ip_intel.rs` | — |
| 187 | 🟢 Óptimo | `src/monitor/firewall_drops.rs` | — |
| 187 | 🟢 Óptimo | `src/guardian/engine_tests.rs` | — |
| 157 | 🟢 Óptimo | `src/monitor/oui_db.rs` | — |
| 134 | 🟢 Óptimo | `src/main.rs` | — |
| 117 | 🟢 Óptimo | `src/guardian/firewall_recs.rs` | — |
| 115 | 🟢 Óptimo | `src/core/lan_models.rs` | — |
| 92 | 🟢 Óptimo | `src/monitor/arp.rs` | — |
| 86 | 🟢 Óptimo | `src/agent_bridge/bus.rs` | — |
| 58 | 🟢 Óptimo | `src/monitor/latency.rs` | — |
| 37 | 🟢 Óptimo | `src/core/config.rs` | — |
| 9 | 🟢 Óptimo | `src/monitor/mod.rs` | — |
| 6 | 🟢 Óptimo | `src/guardian/mod.rs` | — |
| 6 | 🟢 Óptimo | `src/core/mod.rs` | — |
| 3 | 🟢 Óptimo | `src/agent_bridge/mod.rs` | — |

**Acción sugerida:** Separar orquestación del loop principal y mantener todo el SQL encapsulado en src/storage/db.rs

## Capa de Persistencia SQLite (umbral 400 lín · crítico 650 lín)

Archivos: 5 · sobre umbral: **0** · críticos: **0**

| Líneas | Estado | Archivo | Acceso a datos |
|---:|---|---|---|
| 239 | 🟢 Óptimo | `src/storage/repos.rs` | — |
| 216 | 🟢 Óptimo | `src/storage/db.rs` | — |
| 129 | 🟢 Óptimo | `src/storage/db_tests.rs` | — |
| 98 | 🟢 Óptimo | `src/storage/records.rs` | — |
| 4 | 🟢 Óptimo | `src/storage/mod.rs` | — |

## Control de versiones

- Commits totales: 3
- Convención de commits (últimos 3): **100%**
- Tags: 0 — **sin tags de versión**

## Documentación

- Última actualización de docs (README.md, reglas.md): 2026-12-29
- Último cambio de código: 2026-12-29
- Commits de código desde la última actualización de docs: **0**
