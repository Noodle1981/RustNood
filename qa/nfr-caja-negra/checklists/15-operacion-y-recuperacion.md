# 15 — Operación, Resiliencia y Recuperación

> Gate 2 (NFR / Caja Negra — Caídas de Red, Proxies y Rendimiento). Un ítem se tilda `[x]` **solo con evidencia enlazada**.

- [ ] **Resiliencia sin conexión a Internet o tras proxy corporativo**: Desconectar Wi-Fi/Ethernet o bloquear `ipwho.is`/`ipapi.co`; RustNood sigue monitoreando la red local, muestra el motivo del error de ISP en la tarjeta de **Rendimiento** y reintenta automáticamente cada 60 s.
  - Severidad: Alta
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Recuperación ante `rustnood.db` borrada o nueva**: Eliminar `rustnood.db` y abrir la aplicación; se recrea el esquema completo (`PRAGMA user_version = 1`) sin errores.
  - Severidad: Crítica
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Estabilidad y bajo consumo en ejecución prolongada**: Dejar RustNood abierto 15+ minutos con la pestaña de Procesos agrupados activa; verificar memoria estable (sin fugas en `history` ni `recent` buffers) y CPU baja en reposo.
  - Severidad: Media
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Modo `--headless` operativo en servidor/consola**: Ejecutar `rustnood.exe --headless --ticks 5` en terminal y confirmar salida limpia, métricas legibles y código de salida `0`.
  - Severidad: Media
  - Evidencia:
  - Estado: Sin verificar
