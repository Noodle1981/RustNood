"""Fixtures comunes de las pruebas NFR (caja negra por HTTP)."""
import os

import httpx
import pytest

try:
    from dotenv import load_dotenv
    load_dotenv()
except ImportError:  # python-dotenv es opcional si las variables ya están en el entorno
    pass

BASE_URL = os.getenv("QA_BASE_URL", "").rstrip("/")


def pytest_sessionstart(session):
    """Guardia de seguridad: no correr contra producción."""
    if os.getenv("QA_PERMITIR_PROD") == "1":
        return
    sospechoso = any(p in BASE_URL.lower() for p in ("prod", "produccion", "producción", "www."))
    if sospechoso:
        pytest.exit(f"QA_BASE_URL parece producción ({BASE_URL}). Usá un entorno de pruebas.", returncode=2)


def requerir(*nombres):
    """Omite la prueba (skip) si faltan variables de entorno; un skip NO es evidencia."""
    faltan = [n for n in nombres if not os.getenv(n)]
    if faltan:
        pytest.skip(f"Completar en .env: {', '.join(faltan)}")


def _cliente(token: str | None) -> httpx.Client:
    headers = {"Authorization": f"Bearer {token}"} if token else {}
    return httpx.Client(base_url=BASE_URL, headers=headers, timeout=15.0)


@pytest.fixture
def anonimo():
    requerir("QA_BASE_URL")
    with _cliente(None) as c:
        yield c


@pytest.fixture
def usuario_a():
    requerir("QA_BASE_URL", "QA_TOKEN_USUARIO_A")
    with _cliente(os.environ["QA_TOKEN_USUARIO_A"]) as c:
        yield c


@pytest.fixture
def usuario_b():
    requerir("QA_BASE_URL", "QA_TOKEN_USUARIO_B")
    with _cliente(os.environ["QA_TOKEN_USUARIO_B"]) as c:
        yield c


@pytest.fixture
def admin():
    requerir("QA_BASE_URL", "QA_TOKEN_ADMIN")
    with _cliente(os.environ["QA_TOKEN_ADMIN"]) as c:
        yield c
