# 02 — Backend y Motor (Rust + Tokio)

> Gate 1 (Caja Blanca) — Motor de monitoreo, Guardián, Firewall y Escáner LAN.

## Arquitectura y Buenas Prácticas Rust
- [x] **Cero `unwrap()` / `expect()` en rutas de ejecución de producción**: Revisar `src/main.rs`, `src/monitor/`, `src/guardian/` y `src/storage/` para asegurar manejo explícito con `Result` / `Option` sin panics ante fallos de red, permisos o SO.
- [x] **Borrowing sobre `.clone()` innecesarios**: Verificar que las funciones de clasificación (`ports_db.rs`, `firewall_advisor.rs`, `connections.rs`) reciban `&str` / `&[T]` y usen `Cow<'static, str>` en vez de alocar `String` en cada tick.
- [x] **Concurrencia acotada y timeouts estrictos**: Confirmar en `src/monitor/lan_scanner.rs` (`Semaphore(48)` + timeouts ICMP/TCP) y `src/monitor/ip_intel.rs` (cola `mpsc` + rate-limit `1 req/s`) que no hay fugas de tareas ni bloqueos del runtime Tokio.
- [x] **Separación estricta de persistencia (obligatorio)**: Confirmar que `src/monitor/` y `src/guardian/` no ejecutan SQL directo; toda lectura/escritura SQLite pasa exclusivamente por `src/storage/db.rs`.
- [x] **Deduplicación con estado en el Guardián**: Verificar en `src/guardian/engine.rs` que `ActiveAlert` incrementa `occurrences` sin re-emitir eventos JSON duplicados por cada tick salvo escalamiento de severidad.
- [x] **Cruce Firewall + Puertos `0.0.0.0`**: Confirmar que `firewall_advisor.rs` degrada a `Info` (`Protegido por Firewall`) solo cuando todos los perfiles activos bloquean por defecto y no existe regla `Inbound Allow` coincidente.

## Hallazgos de la medición
- [x] **Dividir `src/main.rs` (791 lín — Crítico)**: extraer el bucle del motor (`run_engine_loop`, handlers de `UiCommand` y persistencia de eventos) hacia `src/core/engine_loop.rs` dejando `main.rs` solo para CLI y arranque.
- [x] **Dividir `src/guardian/ports_db.rs` (613 lín — Crítico)**: separar el catálogo estático `KNOWN_PORTS` en `src/guardian/ports_catalog.rs` y mantener la heurística `classify_port()` limpia en `ports_db.rs`.
- [x] **Dividir `src/guardian/engine.rs` (593 lín — Crítico)**: extraer helpers de evaluación de exposición/exfiltración y tests extensos para bajar de 350 líneas.
- [x] **Modularizar `src/monitor/lan_scanner.rs` (493 lín — Sobre umbral)**: separar lectura/parseo ARP en `src/monitor/arp.rs` del barrido activo `/24`.
- [x] **Dividir `src/core/models.rs` (439 lín — Sobre umbral)**: separar modelos de red/conexiones de modelos de LAN y comandos `UiCommand`.
- [x] **Modularizar `src/guardian/firewall_advisor.rs` (417 lín — Sobre umbral)**: separar parseo de reglas Windows/Linux del generador de recomendaciones.
