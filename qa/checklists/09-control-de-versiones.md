# 09 — Control de Versiones

- [ ] **Convención de commits**: Mensajes de commit con prefijo convencional (`feat:`, `fix:`, `docs:`, `chore:`, `refactor:`, `test:`) y descripción clara de los cambios.
- [ ] **Estrategia de ramas y revisiones**: Trabajo organizado en ramas por funcionalidad o corrección; revisiones de código antes de mergear a la rama principal.
- [ ] **Etiquetado de versiones (Tags)**: Creación de tags SemVer o de fecha (`v1.0.0`, `vYYYY.MM.DD`) antes de cada pase a producción.
- [ ] **Configuración de exclusiones (.gitignore)**: Reglas de exclusión coherentes con el stack tecnológico; sin archivos temporales, binarios de compilación ni carpetas de dependencias versionadas.
- [ ] **Privacidad de herramientas de auditoría**: Reglas de exclusión locales configuradas (`.git/info/exclude`) para resguardar las herramientas privadas de auditoría sin ensuciar el repositorio compartido.
- [ ] **Repositorio libre de binarios y volcados masivos**: Sin copias de seguridad de base de datos (`.sql`, `.bak`), instaladores o archivos pesados innecesarios dentro del repositorio.
