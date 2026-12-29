# USAR ESTA PLANTILLA (Leer primero)

Plantilla integral de aseguramiento de calidad (QA) con **dos compuertas** (Quality Gates), auditoría técnica pre-deploy y generación de informes ejecutivos oficiales. Sirve para cualquier proyecto de software.

| Compuerta | Pregunta que responde | Cómo se verifica |
|---|---|---|
| **Gate 1 — Caja Blanca** (`caja-blanca/`) | ¿Está bien construido el código y listo para desplegar? | Leyendo código + métricas de complejidad |
| **Gate 2 — NFR / Caja Negra** (`nfr-caja-negra/`) | ¿Se comporta bien cuando algo sale mal? (concurrencia, idempotencia, integridad, reglas de negocio, autorización, recuperación) | **Con evidencia de ejecución**: pruebas automatizadas, pruebas manuales o respuesta de un responsable |

---

## 📁 Estructura de la Plantilla

```
qa/
├── README.md                       # GENERADO: veredicto GO/NO-GO combinado + índice de aplicabilidad (no editar)
├── alcance-release.md              # Checklists N/A en este release + entorno/accesos del QA
├── caja-blanca/                    # GATE 1
│   └── checklists/                 # 01 al 10 (seguridad, backend, frontend, BD, API, testing, legacy, deploy, git, docs)
├── nfr-caja-negra/                 # GATE 2
│   ├── checklists/                 # 11 al 15 (concurrencia, integridad, negocio, autorización, operación)
│   ├── pruebas-automatizadas/      # pytest+httpx, k6, (Playwright) — caja negra por HTTP
│   ├── pruebas-manuales/           # matriz de escenarios y flujos por rol
│   └── evidencia/                  # XML/logs/capturas/respuestas (ver su README: qué se versiona y qué no)
├── deuda-tecnica/                  # Registro vivo (AUD-NNN) con columnas Gate y Checklist de origen — compartido
├── feedback/                       # Registro de feedback funcional (FB-NNN) — compartido
├── pedidos/                        # Pedidos de cambio / reportes a responsables + generados/ HTML
├── informes/
│   ├── metricas-complejidad.json   # Salida del analizador de código (Gate 1)
│   ├── RANKING_COMPLEJIDAD.md
│   └── generados/                  # Tarjetas Maestras HTML (una por gate) y SEMAFORO_PRE_DEPLOY.md
├── alcance.md                      # Frontera de auditoría (privado)
├── protocolo-pre-deploy.md         # Criterios del semáforo GO / NO-GO (privado)
├── prompt_QA.md                    # Guía y prompt para el equipo de desarrollo e IA
├── plantillas/                     # Modelos y prompts (privado)
├── skills/                         # Skills instaladas para auditoría (privado)
└── scripts/                        # Automatización y setup (privado)
```

---

## 🚀 Pasos para un proyecto nuevo (Setup con IA)

1. **Copiar la plantilla:** copiá la carpeta `qa-plantilla` dentro de la raíz del repositorio y renombrala como **`qa/`**.
2. **Ejecutar el Setup Automático:** abrí tu asistente de IA en la raíz del repositorio y pegá:

   > *"Ejecutá el setup de QA siguiendo `qa/SETUP.md`."*

   La IA se encargará de:
   - Detectar la arquitectura y el stack del proyecto y **medir el código primero**.
   - Buscar e instalar en `qa/skills/` las skills adecuadas de [skills.sh](https://skills.sh) (Gate 1 y Gate 2).
   - Proteger los archivos privados en `.git/info/exclude` (modo auditor externo).
   - Adaptar los 10 checklists del Gate 1 y los 5 del Gate 2 (con `No aplica` donde corresponda).
   - Adaptar las pruebas automatizadas del Gate 2 al contrato real de la API.
   - Generar las Tarjetas Maestras y el `qa/prompt_QA.md` para el equipo.

---

## 🔄 Flujo de trabajo de una pasada

1. **Gate 1:** `node qa/scripts/nueva-pasada.js --gate=blanca` → auditar con IA punto por punto y tildar `[x]` lo verificado en el código.
2. **Gate 2:** `node qa/scripts/nueva-pasada.js --gate=nfr` → ejecutar `node qa/scripts/correr-pruebas.js`, hacer las pruebas manuales y anotar `Evidencia:` en cada ítem. Lo que dependa de la BD o infraestructura sin acceso: pedirlo con `plantillas/plantilla-pedido-evidencia.md` (`Estado: Reportado`) y volver a verificar cuando respondan.
3. **Semáforo combinado:** `node qa/scripts/semaforo.js` → `GO / CONDICIONAL / NO-GO` en `qa/README.md` (resumen + índice de aplicabilidad) y `informes/generados/SEMAFORO_PRE_DEPLOY.md` (detalle). Firmar con `plantillas/plantilla-acta-go-no-go.md`.
4. **Seguimiento desde las tarjetas HTML:** cada tarjeta muestra automáticamente los hallazgos **`AUD-NNN` abiertos** de su compuerta (leídos desde `deuda-tecnica/registro.md`). Al resolver y tildar un ítem, se cierra su `AUD-NNN` pasando a `Resuelto`.

### Qué script sirve a qué compuerta
- **Gate 1:** `analizar-complejidad.js` (métricas) y `qa.config.json`.
- **Gate 2:** `correr-pruebas.js` (+ `nfr-caja-negra/pruebas-automatizadas/`).
- **Compartidos:** `nueva-pasada.js`, `generar-tarjetas-checklists.js`, `semaforo.js`, `setup-helper.js` (`mover-skills` filtra skills no-QA y `verificar` ignora falsos positivos de términos genéricos), informes y setup.

> `node qa/scripts/nueva-pasada.js` (sin flags) hace **reset total de ambas compuertas**. Para conservar las marcas: `--conservar`.

Más comandos: `qa/scripts/comando.txt` y los scripts de `qa/package.json`.
