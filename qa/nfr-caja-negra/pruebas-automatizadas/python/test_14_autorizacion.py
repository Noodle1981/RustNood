"""Checklist 14 — Autorización en ejecución (RBAC / IDOR). Adaptar rutas al proyecto."""
import os

from conftest import requerir


def test_14_endpoint_protegido_sin_sesion(anonimo):
    """14 · Endpoints sin autenticación: una ruta operativa sin token debe dar 401/403."""
    requerir("QA_ENDPOINT_ALTA")
    r = anonimo.get(os.environ["QA_ENDPOINT_ALTA"])
    assert r.status_code in (401, 403), f"Esperado 401/403 sin sesión, obtuvo {r.status_code}"


def test_14_rol_sin_privilegio_no_accede_a_admin(usuario_a):
    """14 · Matriz rol × endpoint: un usuario común no accede a rutas de administración."""
    requerir("QA_ENDPOINT_ADMIN")
    r = usuario_a.get(os.environ["QA_ENDPOINT_ADMIN"])
    assert r.status_code in (401, 403), f"Esperado 401/403, obtuvo {r.status_code}"


def test_14_idor_usuario_b_no_lee_recurso_de_a(usuario_b):
    """14 · IDOR/BOLA: el usuario B no puede leer ni modificar un recurso del usuario A."""
    requerir("QA_RECURSO_DE_A")
    ruta = os.environ["QA_RECURSO_DE_A"]
    lectura = usuario_b.get(ruta)
    assert lectura.status_code in (403, 404), f"IDOR en lectura: {lectura.status_code}"
    escritura = usuario_b.put(ruta, json={})
    assert escritura.status_code in (403, 404, 405, 422), f"IDOR en escritura: {escritura.status_code}"
    borrado = usuario_b.delete(ruta)
    assert borrado.status_code in (403, 404, 405), f"IDOR en borrado: {borrado.status_code}"


def test_14_mass_assignment_no_permite_escalar_rol(usuario_a):
    """14 · Escalada de privilegios: enviar 'rol: admin' en el body no debe cambiar el rol."""
    requerir("QA_ENDPOINT_ALTA")
    r = usuario_a.post(os.environ["QA_ENDPOINT_ALTA"], json={"nombre": "qa-mass-assign", "rol": "admin", "is_admin": True})
    # Aceptable: ignora los campos extra (2xx) o rechaza (4xx). Nunca debe reflejar el privilegio.
    assert "admin" not in str(r.json()).lower() or r.status_code >= 400, "El campo privilegiado fue aceptado"
