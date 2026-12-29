"""Checklist 11 — Concurrencia e Idempotencia. Adaptar payloads y endpoints al proyecto.

Cada test referencia el ítem del checklist. Hasta completar el .env, se omiten (skip).
"""
import os
import uuid
from concurrent.futures import ThreadPoolExecutor

import httpx

from conftest import BASE_URL, requerir

N = int(os.getenv("QA_CONCURRENCIA", "20"))


def _payload_alta(clave: str) -> dict:
    # TODO: reemplazar por el cuerpo real del alta. 'clave' identifica el registro de prueba.
    return {"nombre": f"qa-{clave}"}


def test_11_doble_envio_crea_un_solo_registro(usuario_a):
    """11 · Doble envío (double submit): dos POST iguales seguidos => un solo registro."""
    requerir("QA_ENDPOINT_ALTA")
    ruta = os.environ["QA_ENDPOINT_ALTA"]
    clave = uuid.uuid4().hex[:8]
    r1 = usuario_a.post(ruta, json=_payload_alta(clave))
    r2 = usuario_a.post(ruta, json=_payload_alta(clave))
    assert r1.status_code < 400, r1.text
    # El segundo debe rechazarse (409/422) o devolver el MISMO recurso, nunca crear otro.
    assert r2.status_code in (200, 201, 409, 422), r2.text
    # Verificación por API (sin acceso a la BD): listar y contar coincidencias.
    listado = usuario_a.get(ruta).json()
    items = listado if isinstance(listado, list) else listado.get("items", [])
    coincidencias = [i for i in items if f"qa-{clave}" in str(i)]
    assert len(coincidencias) == 1, f"Se esperaba 1 registro, hay {len(coincidencias)}"


def test_11_carrera_por_recurso_limitado(usuario_a):
    """11 · Carrera por último cupo/stock: N requests simultáneos => un único ganador."""
    requerir("QA_ENDPOINT_RECURSO_LIMITADO")
    ruta = os.environ["QA_ENDPOINT_RECURSO_LIMITADO"]
    token = os.environ["QA_TOKEN_USUARIO_A"]

    def intento(_):
        with httpx.Client(base_url=BASE_URL, headers={"Authorization": f"Bearer {token}"}, timeout=15.0) as c:
            return c.post(ruta, json={}).status_code  # TODO: cuerpo real de la reserva

    with ThreadPoolExecutor(max_workers=N) as pool:
        codigos = list(pool.map(intento, range(N)))
    exitos = [c for c in codigos if c in (200, 201)]
    assert not any(c >= 500 for c in codigos), f"Errores 5xx bajo concurrencia: {codigos}"
    assert len(exitos) <= 1, f"Sobreventa: {len(exitos)} operaciones exitosas sobre 1 cupo ({codigos})"


def test_11_reintento_con_misma_clave_de_idempotencia(usuario_a):
    """11 · Reintento tras timeout: misma Idempotency-Key => mismo resultado, sin duplicar."""
    requerir("QA_ENDPOINT_ALTA")
    ruta = os.environ["QA_ENDPOINT_ALTA"]
    clave = uuid.uuid4().hex
    cab = {"Idempotency-Key": clave}
    r1 = usuario_a.post(ruta, json=_payload_alta(clave[:8]), headers=cab)
    r2 = usuario_a.post(ruta, json=_payload_alta(clave[:8]), headers=cab)
    assert r1.status_code < 400, r1.text
    assert r2.status_code == r1.status_code, "El reintento debe devolver el mismo estado"
    assert r2.json() == r1.json(), "El reintento debe devolver el mismo cuerpo (mismo recurso)"
