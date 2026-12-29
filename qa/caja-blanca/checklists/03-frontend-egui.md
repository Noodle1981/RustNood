# 03 — Frontend / Interfaz Nativa (`egui` / `eframe`)

> Gate 1 (Caja Blanca) — Interfaz de usuario estilo Administrador de tareas Windows 11.

## Rendimiento y Fluidez de UI
- [ ] **Hilo gráfico 100 % no bloqueante**: Confirmar que `src/ui/` nunca hace I/O de red, lecturas de Registro, SQLite ni `dns_lookup`; solo consume `watch::Receiver<AppSnapshot>` y envía `UiCommand` con `try_send`.
- [ ] **Repintado liviano**: Verificar en `src/ui/app.rs` que `request_repaint_after(Duration::from_millis(500))` mantiene bajo consumo de CPU en reposo.
- [ ] **Cero acceso directo a datos (obligatorio)**: Confirmar que ningún archivo de `src/ui/` importa `rusqlite` ni ejecuta consultas SQL.

## Usabilidad y Limpieza Visual
- [ ] **Agrupación por nombre de proceso con desplegable**: Verificar que la vista **Procesos y red** agrupa por defecto (`▶ / ▼`) con resumen de sockets/PIDs/riesgo y permite alternar a vista plana.
- [ ] **Dirección de tráfico y limpieza de ruido**: Confirmar badges `⬅ ENTRANTE`, `➡ SALIENTE`, `ESCUCHANDO` y checkbox `"Ocultar conexiones cerradas (TIME_WAIT / CLOSE_WAIT)"` activo por defecto.
- [ ] **Mapa visual LAN y registro de equipos**: Verificar en `src/ui/lan_view.rs` el lienzo `Internet / ISP ➔ Router ➔ Tu PC + Dispositivos`, barra de progreso del escaneo `/24` y guardado de alias/confianza en SQLite.
- [ ] **Panel de Firewall y degradación de `pfirewall.log`**: Verificar en `src/ui/firewall_view.rs` las tarjetas de perfiles, copia en 1 clic de comandos `netsh` y guía clara cuando el log de drops está desactivado.

## Hallazgos de la medición
- [ ] **Dividir `src/ui/app.rs` (1428 lín — Crítico)**: extraer las pestañas a submódulos dedicados (`src/ui/processes_view.rs`, `src/ui/performance_view.rs`, `src/ui/alerts_view.rs`, `src/ui/settings_view.rs`) y dejar `app.rs` como shell de navegación (< 300 líneas).
- [ ] **Modularizar `src/ui/lan_view.rs` (555 lín — Sobre umbral)**: extraer el lienzo `draw_topology_canvas` a `src/ui/lan_topology.rs` para mantener cada vista por debajo de 450 líneas.
