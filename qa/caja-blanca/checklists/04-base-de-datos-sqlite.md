# 04 — Base de Datos Embebida (`SQLite` + `rusqlite`)

> Gate 1 (Caja Blanca) — Persistencia portable en `rustnood.db`.

## Configuración y Pragmas Críticos
- [x] **Modo WAL y concurrencia segura**: Verificar en `src/storage/db.rs` la ejecución de `PRAGMA journal_mode = WAL;`, `PRAGMA synchronous = NORMAL;`, `PRAGMA foreign_keys = ON;` y `PRAGMA busy_timeout = 5000;` al abrir la conexión.
- [x] **Migraciones versionadas**: Confirmar uso de `PRAGMA user_version` dentro de transacción `BEGIN ... COMMIT` para evolucionar el esquema sin pérdida de datos.

## Esquema, Integridad e Índices
- [x] **Tablas `STRICT`**: Confirmar que las 5 tablas (`app_settings`, `trusted_processes`, `known_devices`, `ip_intel_cache`, `security_events`) declaran `STRICT` para validación estricta de tipos.
- [x] **Claves naturales e índices adecuados**: Verificar índices `idx_known_devices_ip` y `idx_security_events_last_seen` y unicidad en `alert_key` para deduplicación mediante `ON CONFLICT ... DO UPDATE`.
- [x] **Preservación de alias de dispositivos**: Confirmar que `upsert_device` nunca sobrescribe `custom_name` ni `trust_state` cuando cambia la IP DHCP de una MAC ya registrada.
- [x] **Expiración TTL de caché IP**: Confirmar que `load_valid_ip_intel` filtra entradas vencidas (> 7 días) y evita consultas redundantes a `ipwho.is`.
- [x] **Cero exposición de DB en Git ni en el `.exe`**: Verificar que `rustnood.db`, `rustnood.db-wal` y `rustnood.db-shm` figuran en `.gitignore`.

## Hallazgos de la medición
- [x] **Dividir `src/storage/db.rs` (666 lín — Crítico)**: separar migraciones/conexión (`src/storage/db.rs`) de los repositorios por entidad (`devices_repo.rs`, `events_repo.rs`, `intel_repo.rs`) para bajar de 400 líneas por archivo.
