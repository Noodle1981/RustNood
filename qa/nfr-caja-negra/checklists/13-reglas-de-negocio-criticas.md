# 13 — Reglas Críticas del Guardián y Clasificación de Red

> Gate 2 (NFR / Caja Negra — Precisión de Alertas y Modo Institucional). Un ítem se tilda `[x]` **solo con evidencia enlazada**.

- [x] **Modo Institucional Estricto = 0 tráfico externo no autorizado**: Con Modo Institucional Estricto activado, RustNood no dispara peticiones HTTPS a `ipwho.is`/`ipapi.co` y deshabilita el botón de escaneo activo `/24`.
  - Severidad: Crítica
  - Evidencia: `qa/nfr-caja-negra/evidencia/headless-5-ticks-2026-12-29.log` (`Modo estricto: true`, 0 peticiones HTTP externas en 5 ticks) + guardas en `src/core/cmd_handler.rs` y `src/monitor/ip_intel.rs`
  - Estado: Verificado
- [x] **Reducción de falsos positivos (Chrome / Windows Firewall)**: Los puertos UDP `5353`/efímeros de Chrome y puertos `0.0.0.0` bloqueados por defecto por el Firewall de Windows se degradan a `INFO` / `PROTEGIDO FW` sin disparar alertas críticas falsas.
  - Severidad: Alta
  - Evidencia: `nfr_tests::nfr_13_and_14_firewall_non_admin_and_false_positive_reduction` (`ok`) + `qa/nfr-caja-negra/evidencia/headless-5-ticks-2026-12-29.log` (49 reglas Allow, 8 expuestos reales, 0 falsas alertas)
  - Estado: Verificado
- [x] **Escalamiento inmediato ante binarios en `Downloads` / `Temp` o falso `svchost.exe`**: Un socket abierto por un ejecutable desde `\Downloads\` o `\Temp\` escala a `CRÍTICO` aunque use un puerto común.
  - Severidad: Crítica
  - Evidencia: `nfr_tests::nfr_13_and_14_firewall_non_admin_and_false_positive_reduction` + `guardian::ports_db::tests::downloads_path_and_spoofed_svchost_escalate_to_critical` (`ok`) — log `qa/nfr-caja-negra/evidencia/nfr-automatizadas-2026-12-29.log`
  - Estado: Verificado
- [x] **Clasificación precisa de dirección (`⬅ ENTRANTE` vs `➡ SALIENTE` vs `ESCUCHANDO`)**: Las conexiones salientes a navegadores/YouTube aparecen como `➡ SALIENTE` con IP remota/dominio visible y los puertos en escucha como `ESCUCHANDO`.
  - Severidad: Alta
  - Evidencia: `monitor::connections::tests::classifies_inbound_outbound_and_listening` (`ok`) + captura en vivo de 147–150 sockets en `qa/nfr-caja-negra/evidencia/headless-5-ticks-2026-12-29.log`
  - Estado: Verificado
