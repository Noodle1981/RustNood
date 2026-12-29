# Pruebas automatizadas (Gate 2 — NFR / Caja Negra)

Pruebas **de caja negra por HTTP**: no necesitan acceso a la base de datos ni al código. Se ejecutan contra un **entorno de pruebas** (nunca producción) y su resultado queda como **evidencia** que se enlaza en los checklists `11` a `15`.

## Estructura

```
pruebas-automatizadas/
├── python/          # pytest + httpx (API: concurrencia, idempotencia, autorización, bordes)
├── k6/              # carga y concurrencia con k6 (opcional)
└── (e2e/)           # Playwright para flujos críticos de UI (crear si el proyecto lo necesita)
```

## Cómo correrlas

```bash
cd qa/nfr-caja-negra/pruebas-automatizadas/python
cp .env.example .env          # completar URL de pruebas y tokens por rol
pip install -r requirements.txt
cd ../../../..                 # raíz del repo
node qa/scripts/correr-pruebas.js
```

El runner guarda en `qa/nfr-caja-negra/evidencia/`: reporte JUnit XML (`pytest-AAAA-MM-DD.xml`) y log completo. Ese archivo es lo que se anota en el campo `Evidencia:` del ítem.

## Reglas

1. **Solo entorno de pruebas y datos ficticios.** `conftest.py` aborta si la URL parece producción (salvo `QA_PERMITIR_PROD=1`, que no debe usarse).
2. **Una prueba por riesgo, nombrada por el ítem** (`test_11_doble_envio...`) para trazar checklist ↔ test.
3. **Una prueba que falla es un hallazgo**: registralo en `deuda-tecnica/registro.md` (`AUD-NNN`) y reportalo al responsable en `pedidos/`.
4. **Una prueba omitida (`skip`) no es evidencia.** Las plantillas vienen con `skip` hasta que las adaptes al proyecto.
5. **Sin acceso a la BD:** las verificaciones que necesitan ver la base (filas duplicadas, rollback real) se resuelven por API (listar/contar recursos) o se piden al responsable con `plantillas/plantilla-pedido-evidencia.md`.

## Herramientas recomendadas (las confirma el setup según el stack)

| Riesgo | Herramienta |
|---|---|
| API, concurrencia, idempotencia, autorización | `pytest` + `httpx` (+ `asyncio.gather`) |
| Casos borde automáticos desde OpenAPI | `schemathesis` |
| Carga / carrera masiva | `k6` o Locust |
| Flujos críticos de UI | Playwright |
