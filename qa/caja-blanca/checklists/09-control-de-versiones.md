# 09 — Control de Versiones (Git)

> Gate 1 (Caja Blanca) — Convención de commits, ramas y etiquetado de releases.

## Hallazgos de la medición
- [ ] **Etiquetar releases con Git tags (0 tags actuales)**: Crear tags semánticos (ej. `v0.1.0`, `v0.2.0`) al cerrar cada hito validado por QA.
- [ ] **Mantener 100 % de commits convencionales**: Continuar usando prefijos `feat:`, `fix:`, `refactor:`, `docs:`, `test:`, `chore:` (actualmente 100 % en los últimos commits).
- [ ] **No subir archivos binarios ni temporales**: Verificar `git status` antes de cada commit para evitar incluir `target/`, `rustnood.db*` o `rustnood_events.jsonl`.
