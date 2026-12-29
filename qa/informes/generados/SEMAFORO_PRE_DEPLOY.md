# Semáforo Pre-Deploy — 🔴 NO-GO

_Generado: 2026-12-29 · commit f70061c_

| Compuerta | Puntos | Validados | Reportados | Bloqueados | Críticos pend. | Altos / Gate 1 pend. |
|---|---|---|---|---|---|---|
| Gate 1 — Quality Gate Técnico (Caja Blanca) | 63 | 0 | 0 | 0 | 0 | 63 |
| Gate 2 — Funcional y Resiliencia (NFR / Caja Negra) | 19 | 0 | 0 | 0 | 8 | 9 |

## Gate 1 — Quality Gate Técnico (Caja Blanca)

**🟡 Pendientes Gate 1 (CONDICIONAL) (63):**
- 01-seguridad.md → Modo Institucional Estricto por defecto
- 01-seguridad.md → Sin elevación obligatoria ni drivers de captura
- 01-seguridad.md → Cero secretos o credenciales en el repositorio
- 01-seguridad.md → Validación de procesos del sistema Windows
- 01-seguridad.md → Detección de rutas sospechosas
- 01-seguridad.md → Verificación de alteración SHA-256
- 01-seguridad.md → Sin ejecución insegura de comandos del SO
- 01-seguridad.md → Cero código `unsafe` sin justificación
- 01-seguridad.md → Consultas SQL parametrizadas al 100 %
- 02-backend-rust.md → Cero `unwrap()` / `expect()` en rutas de ejecución de producción
- 02-backend-rust.md → Borrowing sobre `.clone()` innecesarios
- 02-backend-rust.md → Concurrencia acotada y timeouts estrictos
- 02-backend-rust.md → Separación estricta de persistencia (obligatorio)
- 02-backend-rust.md → Deduplicación con estado en el Guardián
- 02-backend-rust.md → Cruce Firewall + Puertos `0.0.0.0`
- 02-backend-rust.md → Dividir `src/main.rs` (791 lín — Crítico)
- 02-backend-rust.md → Dividir `src/guardian/ports_db.rs` (613 lín — Crítico)
- 02-backend-rust.md → Dividir `src/guardian/engine.rs` (593 lín — Crítico)
- 02-backend-rust.md → Modularizar `src/monitor/lan_scanner.rs` (493 lín — Sobre umbral)
- 02-backend-rust.md → Dividir `src/core/models.rs` (439 lín — Sobre umbral)
- 02-backend-rust.md → Modularizar `src/guardian/firewall_advisor.rs` (417 lín — Sobre umbral)
- 03-frontend-egui.md → Hilo gráfico 100 % no bloqueante
- 03-frontend-egui.md → Repintado liviano
- 03-frontend-egui.md → Cero acceso directo a datos (obligatorio)
- 03-frontend-egui.md → Agrupación por nombre de proceso con desplegable
- 03-frontend-egui.md → Dirección de tráfico y limpieza de ruido
- 03-frontend-egui.md → Mapa visual LAN y registro de equipos
- 03-frontend-egui.md → Panel de Firewall y degradación de `pfirewall.log`
- 03-frontend-egui.md → Dividir `src/ui/app.rs` (1428 lín — Crítico)
- 03-frontend-egui.md → Modularizar `src/ui/lan_view.rs` (555 lín — Sobre umbral)
- 04-base-de-datos-sqlite.md → Modo WAL y concurrencia segura
- 04-base-de-datos-sqlite.md → Migraciones versionadas
- 04-base-de-datos-sqlite.md → Tablas `STRICT`
- 04-base-de-datos-sqlite.md → Claves naturales e índices adecuados
- 04-base-de-datos-sqlite.md → Preservación de alias de dispositivos
- 04-base-de-datos-sqlite.md → Expiración TTL de caché IP
- 04-base-de-datos-sqlite.md → Cero exposición de DB en Git ni en el `.exe`
- 04-base-de-datos-sqlite.md → Dividir `src/storage/db.rs` (666 lín — Crítico)
- 05-api-integraciones.md → Timeouts explícitos en todas las llamadas HTTP
- 05-api-integraciones.md → Fallback y diagnóstico visible de ISP
- 05-api-integraciones.md → Rate-limit estricto en GeoIP
- 05-api-integraciones.md → Retrocompatibilidad de `SecurityEvent`
- 05-api-integraciones.md → Test de serialización round-trip
- 05-api-integraciones.md → OpenAPI / Scalar
- 06-testing.md → Suite unitaria completa verde
- 06-testing.md → Pruebas SQLite aisladas en memoria
- 06-testing.md → Prueba de integración `--headless`
- 06-testing.md → Análisis estático `cargo clippy`
- 07-legacy-y-limpieza.md → Eliminar código legado de `src/guardian/rules.rs`
- 07-legacy-y-limpieza.md → Resolver los 10 warnings del compilador
- 07-legacy-y-limpieza.md → Limpieza de `reglas.md`
- 07-legacy-y-limpieza.md → Sin archivos temporales versionados
- 08-deploy-y-entorno.md → Aislamiento total de QA en el binario (obligatorio)
- 08-deploy-y-entorno.md → Compilación Release limpia
- 08-deploy-y-entorno.md → Portabilidad SQLite `bundled`
- 08-deploy-y-entorno.md → Compatibilidad Windows y Linux
- 09-control-de-versiones.md → Etiquetar releases con Git tags (0 tags actuales)
- 09-control-de-versiones.md → Mantener 100 % de commits convencionales
- 09-control-de-versiones.md → No subir archivos binarios ni temporales
- 10-documentacion.md → Actualizar `README.md` con los nuevos módulos
- 10-documentacion.md → Documentar modos de operación (Pasivo vs Activo Opt-in)
- 10-documentacion.md → Documentar flujo rápido de desarrollo
- 10-documentacion.md → Documentar habilitación opcional de `pfirewall.log`

## Gate 2 — Funcional y Resiliencia (NFR / Caja Negra)

**🔴 Críticos sin validar (NO-GO) (8):**
- 11-concurrencia-e-idempotencia.md → Deduplicación de alertas ante ticks repetidos
- 11-concurrencia-e-idempotencia.md → Acceso concurrente a SQLite sin `SQLITE_BUSY`
- 12-integridad-transaccional.md → Persistencia de dispositivos LAN al reiniciar
- 12-integridad-transaccional.md → Detección de alteración de binario (`SHA-256`)
- 13-reglas-de-negocio-criticas.md → Modo Institucional Estricto = 0 tráfico externo no autorizado
- 13-reglas-de-negocio-criticas.md → Escalamiento inmediato ante binarios en `Downloads` / `Temp` o falso `svchost.exe`
- 14-autorizacion-en-ejecucion.md → Ejecución completa como usuario estándar (sin Administrador)
- 15-operacion-y-recuperacion.md → Recuperación ante `rustnood.db` borrada o nueva

**🟡 Pendientes de severidad Alta (CONDICIONAL) (9):**
- 11-concurrencia-e-idempotencia.md → Escaneo LAN `/24` no congela la UI ni duplica tareas
- 11-concurrencia-e-idempotencia.md → Consultas ISP y GeoIP sin tormenta de peticiones
- 12-integridad-transaccional.md → Preservación de alias ante cambio de IP (DHCP)
- 12-integridad-transaccional.md → Persistencia de lista blanca y preferencias de UI
- 13-reglas-de-negocio-criticas.md → Reducción de falsos positivos (Chrome / Windows Firewall)
- 13-reglas-de-negocio-criticas.md → Clasificación precisa de dirección (`⬅ ENTRANTE` vs `➡ SALIENTE` vs `ESCUCHANDO`)
- 14-autorizacion-en-ejecucion.md → Degradación elegante sin acceso a `pfirewall.log`
- 14-autorizacion-en-ejecucion.md → Procesos protegidos del kernel sin fallo
- 15-operacion-y-recuperacion.md → Resiliencia sin conexión a Internet o tras proxy corporativo

**ℹ Advertencias Media/Baja (2):**
- 15-operacion-y-recuperacion.md → Estabilidad y bajo consumo en ejecución prolongada
- 15-operacion-y-recuperacion.md → Modo `--headless` operativo en servidor/consola
