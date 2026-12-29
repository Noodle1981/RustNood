# 07 — Legacy, Limpieza y Mantenibilidad

- [ ] **Sin tecnologías deprecadas o reemplazadas**: Eliminación de archivos remanentes de arquitecturas o frameworks anteriores que ya no forman parte del stack oficial.
- [ ] **Sin copias del proyecto ni backups locales**: Ausencia de carpetas duplicadas (`backup/`, `old/`, `*-copy/`) dentro del árbol del repositorio.
- [ ] **Sin cachés ni artefactos de compilación**: Directorios autogenerados (`.vite/`, `storage/framework/`, `dist/`, `build/`) excluidos del control de versiones.
- [ ] **Un solo gestor de paquetes por módulo**: Sin convivencia conflictiva de lockfiles (`package-lock.json` junto a `pnpm-lock.yaml` o `yarn.lock`).
- [ ] **Una sola fuente canónica de esquemas y migraciones**: Sin scripts SQL antiguos o migraciones duplicadas fuera de la carpeta oficial de base de datos.
- [ ] **Sin volcados de datos ni binarios pesados**: Sin copias de bases de datos de prueba (`*_old.sqlite`, `*.sql`, `*.bak`) ni archivos pesados innecesarios en git.
- [ ] **Código libre de bloques comentados y funciones muertas**: Controladores, servicios y vistas limpios de código en desuso.
- [ ] **Sin mocks ni datos ficticios en código productivo**: Ausencia de objetos simulados (`demo-*`, datos hardcodeados de prueba) en flujos reales de producción.
- [ ] **Documentación libre de referencias obsoletas**: Guías y manuales actualizados sin instrucciones de versiones o arquitecturas pasadas.
