# SETUP — Instalación automática del sistema QA (para la IA)

> **Para el auditor (humano):** abrí tu asistente de IA en la **raíz del repositorio** a auditar y escribí:
> *"Ejecutá el setup de QA siguiendo `<ruta-de-esta-plantilla>/SETUP.md`."*
>
> **Para la IA:** este documento es tu instrucción completa. Ejecutá los pasos **en orden**, sin saltear ninguno, y reportá al final. Todo lo que escribas va dentro de `qa/`; **no modifiques el código del proyecto**.

---

## Reglas generales (aplican a todos los pasos)

1. **No inventes ni asumas el stack de antemano.** Esta plantilla es universal (sirve para cualquier lenguaje, framework o topología). Descubrí primero qué arquitectura tiene el repositorio inspeccionando sus archivos reales. Lo que no puedas verificar en el código o la documentación se marca `(por confirmar)`.
2. **Confidencialidad de la auditoría / Modo del proyecto:**
   - **Modo Auditor Externo (por defecto):** El equipo auditado no debe saber qué herramientas se usan. En archivos visibles no se mencionan nombres de skills ni `skills.sh`. Se ignoran los archivos privados vía `.git/info/exclude`.
   - **Modo Proyecto Propio / Equipo Interno:** Si el repositorio es propio y el equipo trabaja en conjunto, no hace falta ocultar skills ni aislar con exclude. Se puede trabajar de forma transparente y verificar con `node qa/scripts/setup-helper.js verificar --propio`.
3. **Archivos privados en auditoría externa:**
   `qa/plantillas/`, `qa/scripts/`, `qa/skills/`, `qa/alcance.md`, `qa/protocolo-pre-deploy.md`.
4. **Skills del proyecto:** si el proyecto ya tiene skills instaladas (en `.agents/skills/`, `.claude/skills/`, `.cursor/`, etc.), **se aprovechan y se copian a `qa/skills/`** sin borrar las originales de los agentes. Si faltan categorías, se instalan desde `skills.sh`.
5. **No hagas commit ni push** salvo que el auditor lo pida explícitamente.
6. Idioma: español. Comandos de ejemplo en PowerShell/bash indistinto; `node` debe estar disponible.
7. **Estándar de documentación de API (OpenAPI + Scalar):** Siempre que el proyecto exponga una API o endpoints HTTP, la herramienta de visualización interactiva **preferida por el equipo de sistemas es Scalar**. Si ya existe otra instalada (Swagger UI, Redoc, etc.), se prioriza la migración o convivencia hacia Scalar reutilizando el mismo contrato OpenAPI.

---

## Paso 0 — Precondiciones

- Confirmá que estás en la raíz de un repositorio git (`git rev-parse --show-toplevel`).
- Si ya existe una carpeta `qa/` en la raíz: **detenete y preguntá** al auditor si sobrescribir, actualizar o cancelar.
- Verificá `node -v` (≥ 18) y acceso a red para `npx` (paso 4).

## Paso 1 — Copiar la plantilla y proteger lo privado

1. Copiá **toda** la carpeta de la plantilla (la que contiene este `SETUP.md`) a `<raíz-del-repo>/qa/`.
2. Ejecutá, en este orden:
   ```bash
   node qa/scripts/setup-helper.js ignorar     # agrega los privados a .git/info/exclude
   node qa/scripts/setup-helper.js snapshot    # foto de skills/lockfiles ANTES de instalar nada
   ```
   El `snapshot` es obligatorio antes del paso 4: es lo que permite distinguir las skills nuevas de las que ya existían.

## Paso 2 — Descubrir la topología, el stack y la arquitectura

No des por sentado ningún framework ni estructura de carpetas. Seguí este orden de descubrimiento:

1. **Identificá la topología del repositorio** listando la raíz y el primer/segundo nivel de directorios:
   - **Monorepo / Multipaquete:** carpetas separadas como `frontend/`, `backend/`, `client/`, `server/`, `api/`, `web/`, `apps/*`, `packages/*`, `services/*`.
   - **Full-stack integrado / Monolito moderno:** un solo proyecto en la raíz que combina servidor y vistas (ej. Next.js, Nuxt, Remix, SvelteKit, ASP.NET MVC/Blazor, Django, Rails, Laravel, Spring MVC).
   - **Solo Backend / API / Microservicio:** sin interfaz gráfica de usuario.
   - **Solo Frontend / SPA / Mobile:** consume servicios externos sin backend propio en este repo.

2. **Leé la documentación y configuración existente** (en raíz y subproyectos): `README*`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `context.md`, `docs/`, reglas del editor (`.cursor/`, `.github/copilot-instructions.md`), `docker-compose*.yml`, `Dockerfile*`, CI (`.github/workflows/`, `.gitlab-ci.yml`).

3. **Inspeccioná los manifiestos** (tanto en la raíz como en subcarpetas) para detectar lenguajes, frameworks y **versiones exactas**:

   | Manifiesto | Ecosistema y qué buscar |
   |---|---|
   | `package.json` | JS/TS — Frontend (React, Next, Vue, Nuxt, Angular, Svelte, Astro) · Backend (Express, NestJS, Fastify, Hono, Koa) · ORM (Prisma, TypeORM, Drizzle, Sequelize, Knex, Mongoose) |
   | `*.csproj`, `*.sln` | .NET — ASP.NET Core (Controllers / Minimal APIs / Blazor / Razor), Entity Framework Core, Dapper, MediatR |
   | `pyproject.toml`, `requirements.txt`, `Pipfile` | Python — FastAPI, Django, Flask, SQLAlchemy, Tortoise, Pydantic, Celery |
   | `pom.xml`, `build.gradle*` | Java / Kotlin — Spring Boot, Quarkus, Micronaut, JPA / Hibernate, MyBatis |
   | `composer.json` | PHP — Laravel, Symfony, Slim, Eloquent, Doctrine |
   | `go.mod` | Go — Gin, Echo, Fiber, Chi, net/http, GORM, sqlx, sqlc |
   | `Cargo.toml` | Rust — Actix, Axum, Rocket, Diesel, SQLx, SeaORM |
   | `Gemfile` | Ruby — Ruby on Rails, Sinatra, ActiveRecord, Sequel |

4. **Mapeá dónde viven realmente las capas en el árbol de directorios** (explorá las carpetas reales del proyecto antes de configurar):

   | Capa a medir | Qué buscar en el árbol real del proyecto | Patrones típicos de acceso directo a BD prohibidos en la capa de entrada |
   |---|---|---|
   | **Vistas / Páginas Frontend** *(si hay UI)* | Carpetas de páginas o pantallas de ruta (`pages/`, `views/`, `screens/`, `app/**/page.*`, `Views/`, `templates/`) y componentes complejos (`components/`, `features/`, `modules/`) | — |
   | **Controladores / Handlers Backend** *(si hay servidor)* | Puntos de entrada HTTP/API (`controllers/`, `routes/`, `handlers/`, `endpoints/`, `api/`, `resolvers/`, `views.py`, `*Controller.*`) | Según ORM/driver detectado: `prisma\.`, `db\.`, `knex\(`, `getRepository`, `DbContext`, `SqlConnection`, `EntityManager`, `JdbcTemplate`, `DB::`, `::query\(`, `->where\(`, `session\.query`, `SELECT .* FROM` |
   | **Servicios / Casos de Uso** *(opcional)* | Capa de lógica de negocio (`services/`, `use-cases/`, `application/`, `handlers/`) | — |

5. **Configurá `qa/scripts/qa.config.json`**:
   - Copiá `qa/scripts/qa.config.example.json` → `qa/scripts/qa.config.json`.
   - Completá `proyecto`, `institucion`, `area` y el objeto `stack` con lo detectado.
   - Revisá `excluirGlobal`: asegurate de excluir todas las carpetas de dependencias, compilación, caché o autogeneradas propias del stack detectado (`node_modules`, `dist`, `build`, `bin`, `obj`, `target`, `vendor`, `.venv`, `venv`, `__pycache__`, `storage`, `.next`, `.nuxt`, `coverage`, `migrations`, `qa`, `qa-plantilla`).
   - En `categorias`, incluí **solo las capas que existan en el proyecto** (ej. si es solo API, omití `vistas`; si es solo SPA, omití `controladores`). Podés agregar una tercera categoría (como `servicios` o `componentes`) si la arquitectura lo amerita.
   - Asigná en el campo `checklist` de cada categoría el nombre del archivo de checklist que le corresponderá en el paso 8 (ej. `02-backend-<stack>.md`, `03-frontend-<stack>.md`).
   - Umbrales de referencia: **vistas 500 líneas** (crítico 800), **controladores 200 líneas** (crítico 300).
   - En `documentacion` y `codigo` colocá las rutas reales detectadas en el repositorio.

## Paso 3 — Medir tamaños (ANTES de armar los checklists)

```bash
node qa/scripts/analizar-complejidad.js
```

Genera `qa/informes/metricas-complejidad.json` y `qa/informes/RANKING_COMPLEJIDAD.md` con:
- ranking de archivos por categoría y cantidad de líneas, con estado (óptimo / moderado / sobre umbral / crítico),
- controladores/handlers que acceden directo a la base de datos (con `archivo:línea`),
- control de versiones (convención de commits, tags) y frescura de la documentación (commits de código desde la última actualización de docs).

**Validá el resultado:** si alguna categoría da `0 archivos` o incluye archivos autogenerados/dependencias por error, ajustá las rutas, extensiones o exclusiones en `qa.config.json` y volvé a correr hasta que el conteo refleje fielmente el código fuente real. Guardá mentalmente el top de archivos grandes: son los primeros a auditar en el paso 8.

## Paso 4 — Elegir e instalar skills (decide la IA según el stack detectado)

1. Definí las categorías a cubrir según la arquitectura real detectada en el paso 2 (omití las que no apliquen):
   - **Backend**: buenas prácticas y arquitectura del lenguaje/framework detectado.
   - **Frontend**: buenas prácticas y rendimiento del framework UI detectado.
   - **Base de datos / ORM**: optimización de consultas y esquemas del motor/ORM detectado.
   - **Seguridad**: 1 o 2 (revisión de código seguro + OWASP Top 10).
   - **API**: diseño y contratos (REST, GraphQL, gRPC) si el proyecto expone o consume una API.
2. **Revisá skills preexistentes primero:** verificá el output del `snapshot` (paso 1). Si el proyecto ya tiene skills instaladas en `.agents/skills/` o carpetas similares que cubran alguna de estas categorías, **no hace falta reinstalarlas** (el paso 5 las copiará automáticamente a `qa/skills/`).
3. **Instalá únicamente las categorías faltantes:**
   - Buscá candidatos para las tecnologías detectadas: `npx skills find <término>` (ej. el nombre del framework backend, frontend, ORM, `security-review`, `owasp`, `api`).
   - Criterios de selección: coincide con el stack y versión del proyecto, autor reconocido/oficial, evaluación *Safe / Low Risk*.
   - Instalá de a una: `npx skills add <owner/repo@skill> -y`. Máximo recomendado: **6 skills en total**.

## Paso 5 — Mover / consolidar las skills en `qa/skills/` y limpiar

```bash
node qa/scripts/setup-helper.js mover-skills
```

El script se encarga automáticamente de:
- **Copiar a `qa/skills/` solo las skills preexistentes relacionadas con QA/arquitectura** detectadas en el repositorio (sin borrar las originales; omite skills ajenas como diseño o marketing salvo que se pase `--incluir-todas`).
- **Mover las skills nuevas** instaladas en el paso 4 a `qa/skills/`, limpiando sus copias temporales y restaurando `skills-lock.json`.
- Garantizar que `qa/skills/` quede poblada con la suite completa de skills para la auditoría.

## Paso 6 — Leer las skills

Leé cada `qa/skills/<skill>/SKILL.md` (y los archivos de referencia que citen, si los necesitás para precisar criterios). Extraé las reglas **verificables en código** que apliquen específicamente a la arquitectura del proyecto.

## Paso 7 — Completar contexto privado

1. `qa/alcance.md`: fecha, commit (`git log -1 --format=%h`), producto, flujos en alcance, última funcionalidad validada `(por confirmar)` si no surge, mapa vista/endpoint → código → tablas, y reglas de negocio con su fuente documental.
2. `qa/skills/qa-pre-deploy/SKILL.md`: completá *Contexto del proyecto* y la tabla **Skill → Checklist** con las skills consolidadas en `qa/skills/`.

## Paso 8 — Reescribir los checklists `qa/caja-blanca/checklists/01…10`

1. **Renombrá** los checklists técnicos según el stack real detectado (manteniendo la numeración `01` a `10`):
   - `02-backend.md` → `02-backend-<stack>.md`
   - `03-frontend.md` → `03-frontend-<stack>.md`
   - `04-base-de-datos.md` → `04-base-de-datos-<motor-u-orm>.md`
   - `05-api.md` → `05-api-<tipo>.md` (si aplica).
   Si alguna capa no existe en el proyecto (ej. no hay frontend o no hay BD), dejá el archivo con una única línea `> No aplica a este proyecto: <motivo>.` y sin ítems. Verificá que el campo `checklist` de cada categoría en `qa.config.json` coincida con los nombres finales.
2. **Conservá y adaptá** los ítems marcados `(obligatorio)` de la base (límites de tamaño, cero acceso directo a datos en controladores/handlers, control de versiones, documentación) y adaptá `07-legacy-y-limpieza.md` a la realidad del repositorio.
3. **Agregá** las reglas extraídas de las skills en el paso 6, traducidas a ítems concretos del proyecto con sus rutas y nombres reales. Formato de cada ítem:
   `- [ ] **Título corto**: criterio verificable (qué se revisa y dónde).`
4. En la sección **"Hallazgos de la medición"** de los checklists correspondientes (02, 03, etc.), agregá **un ítem por cada archivo sobre umbral**, ordenados de mayor a menor cantidad de líneas, indicando su tamaño actual y cómo dividirlo según su responsabilidad. Ejemplo:
   `- [ ] **Dividir \`<Archivo>\` (<N> lín)**: extraer <responsabilidad A> y <responsabilidad B> hacia <destino>.`
   En `09-control-de-versiones.md` y `10-documentacion.md`, incorporá los hallazgos objetivos que reportó el paso 3.
5. **Auditá primero los archivos más grandes** del ranking aplicando las reglas de las skills: si detectás un problema real con evidencia `archivo:línea`, registralo en `qa/deuda-tecnica/registro.md` (`AUD-NNN`, severidad, gate, checklist de origen, área, evidencia, criterio de aceptación).
6. Recordá la regla 2: **ningún nombre de skill** en los checklists visibles (salvo en Modo Proyecto Propio).

### Documentación de Contratos OpenAPI con Scalar (Estándar preferido)

Si el proyecto expone una API REST (o endpoints públicos/internos):
- **Herramienta estándar preferida:** **Scalar** para visualizar e interactuar con contratos OpenAPI.
- **Instalación según el stack del proyecto:**
  - **Next.js (App Router / Pages):** `@scalar/nextjs-api-reference`, creando el route handler (ej. `src/app/docs/route.ts` o `app/api-docs/[[...scalar]]/route.ts`) apuntando al archivo o endpoint OpenAPI (ej. `/openapi.json`).
  - **Express / Fastify / NestJS / Hono:** Paquetes oficiales `@scalar/express-api-reference`, `@scalar/fastify-api-reference`, `@scalar/nestjs-api-reference`, `@scalar/hono-api-reference`.
  - **.NET (ASP.NET Core):** Paquete NuGet `Scalar.AspNetCore` (`app.MapScalarApiReference()`).
  - **Python (FastAPI / Flask / Django):** Integración con `scalar_fastapi` o endpoint HTML con CDN `@scalar/api-reference`.
  - **Otros stacks / Legacy:** Endpoint o página HTML estática integrando `@scalar/api-reference` desde CDN apuntando al JSON/YAML de la especificación.
- **¿Qué hacemos si ya hay otra herramienta instalada (ej. Swagger UI, Redoc, Stoplight, RapiDoc)?**
  - **Preferencia obligatoria:** Scalar es la opción prioritaria y preferida institucionalmente.
  - **Estrategia ante convivencia y migración:**
    1. **Reutilizar la especificación:** No toques ni reemplaces el generador de esquemas OpenAPI existente (ej. Swashbuckle, decoradores de `@nestjs/swagger`, endpoint de FastAPI, o archivos `.json`/`.yaml`). Reutilizá esa misma especificación como fuente directa de datos para Scalar.
    2. **Montar Scalar en ruta dedicada:** Configurar Scalar en `/docs` o `/scalar` consumiendo la URL de la especificación ya generada.
    3. **Transición y deprecación ordenada:**
       - Si no existen dependencias externas críticas con la URL de Swagger UI (`/swagger`), se puede reemplazar la interfaz visual directamente por Scalar o configurar una redirección HTTP 301/302 de `/swagger` hacia `/docs`.
       - Si otros equipos o clientes externos aún dependen de la interfaz anterior, **mantené ambas en paralelo temporalmente** compartiendo la misma fuente de datos para no romper flujos de trabajo.
       - En el checklist de API (`05-api-*.md`), incorporá un ítem para formalizar la recomendación de consolidar en Scalar como visor oficial único.
    4. **Si el proyecto NO tenía OpenAPI ni visor previo:** Inicializá la especificación base (`public/openapi.json` o equivalente en la raíz estática) documentando los contratos detectados en el paso 2 y vinculala a la ruta de Scalar.

## Paso 8 bis — Preparar el Gate 2 (NFR / Caja Negra) en `qa/nfr-caja-negra/`

La plantilla tiene **dos compuertas**: Gate 1 (`qa/caja-blanca/`, código y arquitectura) y Gate 2 (`qa/nfr-caja-negra/`, comportamiento en ejecución: concurrencia, idempotencia, integridad, reglas de negocio, autorización y recuperación).

1. **Adaptar los checklists `11` a `15`** a lo descubierto en el Paso 2 (reglas de negocio, roles, cupos, cálculos, integraciones):
   - Si un checklist no aplica (por ejemplo, no hay dinero ni cupos), reemplazá sus ítems por `> No aplica: <motivo verificable>`; **no borres el archivo**.
   - Agregá ítems derivados de reglas reales del sistema. **Mantener el formato** de cada ítem: línea `- [ ] **Título**: criterio` y debajo las sublineas `Severidad:`, `Evidencia:` (vacía) y `Estado: Sin verificar`.
   - Severidades: `Crítica` (dinero, autorización, pérdida/corrupción de datos → NO-GO), `Alta`, `Media`, `Baja`.
   - **Nunca tildes `[x]` un ítem del Gate 2 sin evidencia.**
2. **Skills de apoyo del Gate 2:** repetí la lógica de los Pasos 4 a 6 buscando en `skills.sh` las que cubran testing de API, concurrencia/carga, E2E de UI y control de acceso (`npx skills find <tema>`), según el stack. Aplicá las mismas reglas de confidencialidad y de consolidación en `qa/skills/`.
3. **Adaptar las pruebas automatizadas** en `qa/nfr-caja-negra/pruebas-automatizadas/python/`:
   - Leé el contrato OpenAPI o las rutas reales y completá `.env.example` (endpoints, roles) y los `TODO` de payloads de los tests `test_11_*` y `test_14_*`. Agregá `test_12_*`, `test_13_*` y `test_15_*` según las reglas del sistema.
   - Las pruebas son **caja negra por HTTP** (no requieren acceso a la base de datos) y **solo se ejecutan contra el entorno de pruebas** que confirme el auditor. **No las ejecutes vos** contra producción ni sin URL de pruebas confirmada.
4. **Registrar en `qa/alcance-release.md`** (y referenciar desde `qa/alcance.md`): URL del entorno de pruebas, roles/usuarios de prueba disponibles y si el auditor tiene (o no) acceso a la base de datos; y listar allí los checklists que no aplican al release con su motivo. Lo que dependa de la BD o de infraestructura sin acceso se tramita con `qa/plantillas/plantilla-pedido-evidencia.md` (estado `Reportado`).
5. **Punto de entrada y acta:** `node qa/scripts/semaforo.js` genera `qa/README.md` (veredicto combinado + índice de aplicabilidad). No lo edites a mano. El acta firmable es `qa/plantillas/plantilla-acta-go-no-go.md`.
6. **Evidencia:** respetá `qa/nfr-caja-negra/evidencia/README.md` (qué se versiona y qué no; nunca tokens ni datos personales).

## Paso 9 — Prompts para el equipo y para el auditor

1. **Prompt para el equipo (visible):** copiá `qa/plantillas/prompt_QA.template.md` → `qa/prompt_QA.md` y reemplazá `{{PROYECTO}}`, `{{STACK}}` y `{{LISTA_CHECKLISTS}}` con los datos y nombres de archivos reales del proyecto.
2. **Prompt para el auditor (privado):** copiá `qa/plantillas/prompt_checklist.template.md` → `qa/plantillas/prompt_checklist.md` y reemplazá `{{PROYECTO}}` y `{{SKILLS}}` con las skills consolidadas en `qa/skills/`.
3. **Regla para agentes del repo (si existe `AGENTS.md`, opcional en modo propio):** actualizá las referencias de QA para que todo agente sincronice `qa/caja-blanca/checklists/`, `qa/nfr-caja-negra/checklists/` (solo `[x]` con `Evidencia:` real), cierre automáticamente los `AUD-NNN` resueltos en `qa/deuda-tecnica/registro.md` y ejecute `analizar-complejidad.js`, `generar-tarjetas-checklists.js --sin-metricas` y `semaforo.js`.

## Paso 10 — Generar la tarjeta maestra y pasadas de auditoría

### Generación directa de la Tarjeta Maestra:
```bash
node qa/scripts/generar-tarjetas-checklists.js
```
Genera `qa/informes/generados/TARJETA_MAESTRA_CAJA_BLANCA.html` y `TARJETA_MAESTRA_NFR.html` (y copias fechadas) con los checklists, el ranking de tamaños y las alertas de versiones/documentación.

### Ejecución de Nuevas Pasadas de Auditoría (Reset Total por defecto):
Para iniciar una nueva auditoría desde cero sin marcas ni evidencias previas:
```bash
node qa/scripts/nueva-pasada.js
```
*(Opcionales: `--gate=blanca`, `--gate=nfr` para resetear una sola compuerta, o `--conservar` para mantener marcas y solo regenerar tarjetas y semáforo.)*
* **Comportamiento automatizado:**
  1. Ejecuta el escaneo de complejidad (`qa/scripts/analizar-complejidad.js`) si se incluye Gate 1.
  2. Destilda el 100% de los casilleros en Gate 1 (`qa/caja-blanca/checklists/*.md`) y Gate 2 (`qa/nfr-caja-negra/checklists/*.md`, limpiando además `Evidencia:` y restaurando `Estado: Sin verificar`).
  3. Regenera automáticamente `TARJETA_MAESTRA_CAJA_BLANCA.html` y `TARJETA_MAESTRA_NFR.html` (cada una incluye el bloque desplegable con sus hallazgos `AUD-NNN` abiertos leídos de `qa/deuda-tecnica/registro.md`).
  4. Ejecuta `node qa/scripts/semaforo.js` para actualizar `qa/informes/generados/SEMAFORO_PRE_DEPLOY.md` y `qa/README.md`.

## Paso 11 — Archivar el setup y verificar

1. Mové `qa/SETUP.md` y `qa/USAR_ESTA_PLANTILLA.md` a `qa/plantillas/` (quedan privados, no se borran).
2. Ejecutá:
   ```bash
   node qa/scripts/setup-helper.js verificar
   ```
   *(O `node qa/scripts/setup-helper.js verificar --propio` si es un proyecto interno).*
   Confirma que los privados están ignorados y busca en los archivos visibles menciones a skills. **Si reporta coincidencias, corregilas y volvé a verificar** hasta que dé OK.
3. `git status -u` debe mostrar solo archivos visibles de `qa/`.

## Paso 12 — Reporte final al auditor

Respondé con:
- Topología y stack detectado (y lo que quedó `por confirmar`).
- Skills instaladas/reutilizadas y por qué (esto es solo para el auditor).
- Top de archivos sobre umbral por categoría y controladores/handlers con acceso directo a datos.
- Estado de control de versiones y documentación.
- Cantidad de ítems por checklist y hallazgos registrados en deuda técnica.
- Archivos visibles vs. privados.
- Próximo paso sugerido (ej. abrir `qa/README.md` y las tarjetas `TARJETA_MAESTRA_CAJA_BLANCA.html` y `TARJETA_MAESTRA_NFR.html`, ejecutar `node qa/scripts/nueva-pasada.js` si se desea iniciar otra pasada limpia desde 0%, y compartir `qa/prompt_QA.md` con el equipo). **No hagas commit** salvo pedido explícito.
