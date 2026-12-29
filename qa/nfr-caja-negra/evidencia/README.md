# Política de evidencia (Gate 2)

Acá se guarda lo que **demuestra** que un ítem del Gate 2 está verificado. El campo `Evidencia:` del checklist apunta a un archivo de esta carpeta.

## Sí se versiona (liviano y reproducible)
- Reportes de pruebas: `pytest-AAAA-MM-DD.xml` y `.log` (generados por `node qa/scripts/correr-pruebas.js`).
- Resúmenes `.json` / `.csv` y salidas de `k6` en texto.
- Capturas pequeñas (`.png` / `.jpg`) y respuestas de responsables en texto o PDF liviano.

## No se versiona (ver `.gitignore` de esta carpeta)
- Videos y grabaciones de pantalla.
- Dumps o backups de base de datos (aunque sean de prueba).
- Archivos `.env`, credenciales, tokens y cookies.
- Cualquier archivo mayor a ~5 MB: guardalo en el repositorio documental del equipo y anotá el enlace en `Evidencia:`.

## Reglas de seguridad
1. **Nunca** guardes tokens, contraseñas ni datos personales reales. Usá datos ficticios o anonimizados.
2. Antes de adjuntar un log o una captura, revisá que no muestre `Authorization: Bearer ...`, cookies ni datos de personas. `correr-pruebas.js` avisa si detecta algo parecido a un token.
3. Una evidencia debe poder rastrearse: fecha, commit/entorno y quién la obtuvo.
