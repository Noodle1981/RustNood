# 13 — Reglas Críticas del Guardián y Clasificación de Red

> Gate 2 (NFR / Caja Negra — Precisión de Alertas y Modo Institucional). Un ítem se tilda `[x]` **solo con evidencia enlazada**.

- [ ] **Modo Institucional Estricto = 0 tráfico externo no autorizado**: Con Modo Institucional Estricto activado, RustNood no dispara peticiones HTTPS a `ipwho.is`/`ipapi.co` y deshabilita el botón de escaneo activo `/24`.
  - Severidad: Crítica
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Reducción de falsos positivos (Chrome / Windows Firewall)**: Los puertos UDP `5353`/efímeros de Chrome y puertos `0.0.0.0` bloqueados por defecto por el Firewall de Windows se degradan a `INFO` / `PROTEGIDO FW` sin disparar alertas críticas falsas.
  - Severidad: Alta
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Escalamiento inmediato ante binarios en `Downloads` / `Temp` o falso `svchost.exe`**: Un socket abierto por un ejecutable desde `\Downloads\` o `\Temp\` escala a `CRÍTICO` aunque use un puerto común.
  - Severidad: Crítica
  - Evidencia:
  - Estado: Sin verificar
- [ ] **Clasificación precisa de dirección (`⬅ ENTRANTE` vs `➡ SALIENTE` vs `ESCUCHANDO`)**: Las conexiones salientes a navegadores/YouTube aparecen como `➡ SALIENTE` con IP remota/dominio visible y los puertos en escucha como `ESCUCHANDO`.
  - Severidad: Alta
  - Evidencia:
  - Estado: Sin verificar
