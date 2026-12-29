# Alcance del release — RustNood v0.2.0

> Declará acá qué checklists **no aplican a este release** y por qué. `node qa/scripts/semaforo.js` los excluye del veredicto y los muestra como **N/A** en `qa/README.md`.
> Para exclusiones permanentes del proyecto usá `> No aplica: <motivo>` dentro del propio checklist.

- **Release / versión:** v0.2.0 (Evolución Integral Desktop: SQLite + `ports_db` + Firewall Advisor + LAN Scanner + Procesos Agrupados)
- **Fecha:** 2026-12-29
- **Entorno de pruebas:** Local Windows 11 / AMD64 (`cargo test`, `cargo run -- --headless --ticks 3`, `cargo run` GUI) — sin servidor HTTP
- **Perfiles de ejecución de prueba:** Usuario estándar sin Administrador (por defecto) + prueba opcional con `pfirewall.log` habilitado
- **¿El QA tiene acceso a la base de datos?** Sí (`rustnood.db` local SQLite + `Connection::open_in_memory()` en tests)

## Checklists excluidos en este release

Formato (una línea por checklist, nombre exacto del archivo + motivo verificable):

```
- 13-reglas-de-negocio-criticas.md: este release no toca cálculos ni importes
```

<!-- Todos los checklists 01..10 y 11..15 han sido adaptados a software nativo Rust y aplican a este release. -->
