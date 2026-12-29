# 🤖 Guía y Prompt de QA para el Equipo de Desarrollo

Este documento está diseñado para que los desarrolladores y sus asistentes de Inteligencia Artificial (Cursor, Claude Code, GitHub Copilot, Gemini, etc.) sepan exactamente cómo trabajar con el sistema de calidad de **dos compuertas**, auditar y resolver los puntos pendientes.

---

## 💡 ¿Cómo se complementan las Tarjetas HTML y los Checklists Markdown?

* **Para el Desarrollador (Humano):**
  Abrí en tu navegador **`qa/informes/generados/TARJETA_MAESTRA_CAJA_BLANCA.html`** (Gate 1 — técnico) y **`qa/informes/generados/TARJETA_MAESTRA_NFR.html`** (Gate 2 — resiliencia y caja negra).
  Son tus **tableros visuales interactivos**: podés filtrar por *"Pendientes"*, ver las métricas de líneas (LOC), los **hallazgos `AUD-NNN` abiertos de cada compuerta** y elegir qué ítem abordar. El veredicto combinado vive en **`qa/README.md`**.

* **Para la Inteligencia Artificial (Agente de Código):**
  **Mandala a leer los Markdown fuente de verdad**: `qa/caja-blanca/checklists/` (`01`–`10`) y `qa/nfr-caja-negra/checklists/` (`11`–`15`). La IA marca `[x]` a medida que resuelve y verifica cada punto, y cierra el `AUD-NNN` correspondiente en `qa/deuda-tecnica/registro.md`.

---

## 📋 Prompt para pasarle a tu Asistente de IA

> **Instrucciones para el desarrollador:**  
> Copiá el bloque de abajo, completá el checklist o punto que elegiste en la tarjeta visual y pegáselo a tu IA en la raíz del proyecto.

```markdown
Actuá como desarrollador senior de este proyecto: {{PROYECTO}} (Stack: {{STACK}}).

Tu objetivo es resolver los requerimientos de QA asignados.

### 1. FUENTE DE VERDAD
Leé el archivo de checklist correspondiente en:
- **Gate 1 — Caja Blanca (`qa/caja-blanca/checklists/`):**
{{LISTA_CHECKLISTS}}
- **Gate 2 — NFR / Caja Negra (`qa/nfr-caja-negra/checklists/`):**
  - `11-concurrencia-e-idempotencia.md`
  - `12-integridad-transaccional.md`
  - `13-reglas-de-negocio-criticas.md`
  - `14-autorizacion-en-ejecucion.md`
  - `15-operacion-y-recuperacion.md`

### 2. TAREA A RESOLVER
Quiero que resuelvas el/los siguiente(s) punto(s):
👉 [ESCRIBÍ ACÁ EL ÍTEM, `AUD-NNN` O CHECKLIST QUE QUERÉS RESOLVER]

### 3. REGLAS ESTRICTAS DE IMPLEMENTACIÓN
1. **No inventar ni romper compatibilidad:** Mantené el estilo de código del proyecto, la tipificación estricta y los contratos de API existentes.
2. **Controladores Delgados en Backend:** Los controladores deben ser delgados (< 200 líneas). Cero acceso directo a base de datos (DbContext / ORM) desde un Controller; toda consulta o mutación debe encapsularse en servicios o casos de uso.
3. **Modularidad en Frontend:** Ninguna vista o página debe ser un monolito (> 500 líneas). Si agregás o refactorizás lógica extensa, extraé componentes en partials (`components/`) o custom hooks/composables.
4. **Verificación:** Corré las pruebas automatizadas y el build del frontend. Para Gate 2, usá `node qa/scripts/correr-pruebas.js` solo contra un entorno de pruebas aislado.

### 4. CIERRE Y ACTUALIZACIÓN
Una vez que el código esté corregido y verificado:
1. Mostrame un resumen conciso de los archivos modificados y la solución aplicada.
2. **Regla de pasadas limpias:** una nueva pasada completa arranca siempre con `node qa/scripts/nueva-pasada.js` (0% destildado). Solo se cambia `- [ ]` a `- [x]` tras **verificar o testear el ítem en el commit actual** (sin arrastrar tildes de pasadas previas). En Gate 2 exigí `Evidencia:` real y `Estado: Verificado`.
3. **Mantener enunciados neutros:** no reescribas el texto del ítem del checklist como `"resuelto en <sha>"`; dejalo como criterio verificable. Los cierres, fechas y commits van únicamente en `qa/deuda-tecnica/registro.md`.
4. Si el ítem resuelto tiene un hallazgo **`AUD-NNN`** abierto en `qa/deuda-tecnica/registro.md`, pasalo automáticamente de `Abierto` a **`Resuelto`** con la fecha de cierre.
5. Ejecutá `node qa/scripts/analizar-complejidad.js`, `node qa/scripts/generar-tarjetas-checklists.js --sin-metricas` y `node qa/scripts/semaforo.js`.
```

---

## 🔄 Flujo de Trabajo Recomendado (Paso a Paso)

```mermaid
flowchart TD
    A["1. Dev abre Tarjeta Gate 1 o Gate 2 en el navegador"] --> B["2. Filtra 'Pendientes' o mira AUD-NNN abiertos"]
    B --> C["3. Pasa el Prompt_QA a su IA indicando el checklist"]
    C --> D["4. La IA corrige, verifica y marca [x] en el checklist .md"]
    D --> E["5. Cierra AUD-NNN en registro.md y corre semaforo.js"]
    E --> F["6. Se actualizan ambas Tarjetas HTML y qa/README.md"]
```

1. **Primero Gate 1 (`TARJETA_MAESTRA_CAJA_BLANCA.html`):** asegurar código limpio, compilación y pruebas unitarias.
2. **Después Gate 2 (`TARJETA_MAESTRA_NFR.html`):** validar concurrencia, idempotencia, integridad, negocio, autorización y operación con evidencia real.
3. **Cierre automático:** cada `AUD-NNN` resuelto pasa a `Resuelto` en `qa/deuda-tecnica/registro.md` y desaparece del bloque de hallazgos abiertos de su tarjeta HTML.
4. **Veredicto final:** revisar `qa/README.md` (`🟢 GO` / `🟡 CONDICIONAL` / `🔴 NO-GO`).
