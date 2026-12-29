# 15 — Operación, Resiliencia y Recuperación

> Gate 2 (NFR / Caja Negra — Caídas de Red, Proxies y Rendimiento). Un ítem se tilda `[x]` **solo con evidencia enlazada**.

- [ ] **Resiliencia sin conexión a Internet o tras proxy corporativo**: Desconectar Wi-Fi/Ethernet o bloquear `ipwho.is`/`ipapi.co`; RustNood sigue monitoreando la red local, muestra el motivo del error de ISP en la tarjeta de **Rendimiento** y reintenta automáticamente cada 60 s.
  - Severidad: Alta
  - Evidencia: (requiere prueba manual desconectando Wi-Fi/Ethernet en la PC del usuario)
  - Estado: Sin verificar
- [x] **Recuperación ante `rustnood.db` borrada o nueva**: Eliminar `rustnood.db` y abrir la aplicación; se recrea el esquema completo (`PRAGMA user_version = 1`) sin errores.
  - Severidad: Crítica
  - Evidencia: `nfr_tests::nfr_15_recovery_when_database_deleted` (`ok`, borrado físico y recreación limpia de tablas `STRICT`) — log `qa/nfr-caja-negra/evidencia/nfr-automatizadas-2026-12-29.log`
  - Estado: Verificado
- [ ] **Estabilidad y bajo consumo en ejecución prolongada**: Dejar RustNood abierto 15+ minutos con la pestaña de Procesos agrupados activa; verificar memoria estable (sin fugas en `history` ni `recent` buffers) y CPU baja en reposo.
  - Severidad: Media
  - Evidencia: (requiere observación manual en GUI durante 15+ minutos)
  - Estado: Sin verificar
- [x] **Modo `--headless` operativo en servidor/consola**: Ejecutar `rustnood.exe --headless --ticks 5` en terminal y confirmar salida limpia, métricas legibles y código de salida `0`.
  - Severidad: Media
  - Evidencia: `qa/nfr-caja-negra/evidencia/headless-5-ticks-2026-12-29.log` (5 ticks completos, salida limpia, exit code `0`)
  - Estado: Verificado
