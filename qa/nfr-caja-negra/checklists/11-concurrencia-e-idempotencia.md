# 11 — Concurrencia e Idempotencia (Motor Tokio y UI)

> Gate 2 (NFR / Caja Negra — Software Nativo Rust). Un ítem se tilda `[x]` **solo con evidencia enlazada** (test, log, captura o verificación en ejecución).

## Operaciones concurrentes en ejecución

- [ ] **Escaneo LAN `/24` no congela la UI ni duplica tareas**: Pulsar repetidas veces "Escanear subred /24" mientras hay un escaneo en curso ignora peticiones extra (`lan_state.scanning == true`) y la UI sigue respondiendo a 60 fps.
  - Severidad: Alta
  - Evidencia: (requiere verificación visual manual en GUI `cargo run` con Modo Estricto desactivado)
  - Estado: Sin verificar
- [x] **Deduplicación de alertas ante ticks repetidos**: Mantener un puerto expuesto abierto durante > 120 segundos genera exactamente 1 evento JSON en `rustnood_events.jsonl` y 1 fila en `security_events` (incrementando `occurrences`), sin duplicar alertas.
  - Severidad: Crítica
  - Evidencia: `nfr_tests::nfr_11_stateful_dedup_across_repeated_ticks_persists_single_row` (`ok`, 130s simulados → 1 fila en SQLite) — log `qa/nfr-caja-negra/evidencia/nfr-automatizadas-2026-12-29.log`
  - Estado: Verificado
- [x] **Consultas ISP y GeoIP sin tormenta de peticiones**: Cambiar el Modo Institucional Estricto o abrir decenas de conexiones salientes simultáneas respeta la cola `1 req/s` en `ip_intel` y evita consultas duplicadas para la misma IP.
  - Severidad: Alta
  - Evidencia: `storage::db::tests::ip_intel_cache_respects_ttl` (`ok`) + verificación `in_flight` + throttle `1 req/s` en `src/monitor/ip_intel.rs` + log `qa/nfr-caja-negra/evidencia/headless-5-ticks-2026-12-29.log` (150 sockets sin bloqueos)
  - Estado: Verificado
- [x] **Acceso concurrente a SQLite sin `SQLITE_BUSY`**: Ejecutar simultáneamente registro de dispositivo LAN, marcado de proceso confiable y escritura de caché `ip_intel` no produce fallos ni pérdida de escritura (WAL + `busy_timeout = 5000`).
  - Severidad: Crítica
  - Evidencia: `nfr_tests::nfr_11_sqlite_wal_concurrent_writes_without_busy` (`ok`, 8 hilos × 15 escrituras = 120 registros concurrentes, 0 `SQLITE_BUSY`) — log `qa/nfr-caja-negra/evidencia/nfr-automatizadas-2026-12-29.log`
  - Estado: Verificado
