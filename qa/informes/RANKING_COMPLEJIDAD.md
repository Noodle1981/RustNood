# Ranking de complejidad — RustNood

> Generado: 2026-12-29 · commit `f70061c` · rama `main`

## Vistas y componentes UI (egui) (umbral 450 lín · crítico 700 lín)

Archivos: 7 · sobre umbral: **2** · críticos: **1**

| Líneas | Estado | Archivo | Acceso a datos |
|---:|---|---|---|
| 1428 | 🔴 Crítico | `src/ui/app.rs` | — |
| 555 | 🟡 Sobre umbral | `src/ui/lan_view.rs` | — |
| 261 | 🟢 Óptimo | `src/ui/firewall_view.rs` | — |
| 223 | 🟢 Óptimo | `src/ui/charts.rs` | — |
| 114 | 🟢 Óptimo | `src/ui/icons.rs` | — |
| 105 | 🟢 Óptimo | `src/ui/theme.rs` | — |
| 7 | 🟢 Óptimo | `src/ui/mod.rs` | — |

**Acción sugerida:** Extraer pestañas y widgets complejos en submódulos dentro de src/ui/ (ej. processes_view.rs, performance_view.rs)

## Motor, Monitores y Guardián (Rust) (umbral 350 lín · crítico 550 lín)

Archivos: 20 · sobre umbral: **6** · críticos: **3**

| Líneas | Estado | Archivo | Acceso a datos |
|---:|---|---|---|
| 791 | 🔴 Crítico | `src/main.rs` | — |
| 613 | 🔴 Crítico | `src/guardian/ports_db.rs` | — |
| 593 | 🔴 Crítico | `src/guardian/engine.rs` | — |
| 493 | 🟡 Sobre umbral | `src/monitor/lan_scanner.rs` | — |
| 439 | 🟡 Sobre umbral | `src/core/models.rs` | — |
| 417 | 🟡 Sobre umbral | `src/guardian/firewall_advisor.rs` | — |
| 303 | 🔵 Moderado | `src/monitor/connections.rs` | — |
| 300 | 🔵 Moderado | `src/monitor/network.rs` | — |
| 202 | 🟢 Óptimo | `src/agent_bridge/schema.rs` | — |
| 188 | 🟢 Óptimo | `src/monitor/ip_intel.rs` | — |
| 187 | 🟢 Óptimo | `src/monitor/firewall_drops.rs` | — |
| 157 | 🟢 Óptimo | `src/monitor/oui_db.rs` | — |
| 86 | 🟢 Óptimo | `src/agent_bridge/bus.rs` | — |
| 58 | 🟢 Óptimo | `src/monitor/latency.rs` | — |
| 37 | 🟢 Óptimo | `src/core/config.rs` | — |
| 28 | 🟢 Óptimo | `src/guardian/rules.rs` | — |
| 8 | 🟢 Óptimo | `src/monitor/mod.rs` | — |
| 5 | 🟢 Óptimo | `src/guardian/mod.rs` | — |
| 3 | 🟢 Óptimo | `src/agent_bridge/mod.rs` | — |
| 3 | 🟢 Óptimo | `src/core/mod.rs` | — |

**Acción sugerida:** Separar orquestación del loop principal y mantener todo el SQL encapsulado en src/storage/db.rs

## Capa de Persistencia SQLite (umbral 400 lín · crítico 650 lín)

Archivos: 2 · sobre umbral: **1** · críticos: **1**

| Líneas | Estado | Archivo | Acceso a datos |
|---:|---|---|---|
| 666 | 🔴 Crítico | `src/storage/db.rs` | — |
| 2 | 🟢 Óptimo | `src/storage/mod.rs` | — |

**Acción sugerida:** Dividir repositorios por entidad (devices_repo.rs, events_repo.rs, settings_repo.rs) si supera umbral

## Control de versiones

- Commits totales: 2
- Convención de commits (últimos 2): **100%**
- Tags: 0 — **sin tags de versión**

## Documentación

- Última actualización de docs (README.md, reglas.md): 2026-12-29
- Último cambio de código: 2026-12-29
- Commits de código desde la última actualización de docs: **0**
