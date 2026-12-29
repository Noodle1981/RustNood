# 04 — Base de Datos y Persistencia

- [ ] **Migraciones versionadas**: Modificaciones de esquema gestionadas exclusivamente mediante migraciones versionadas y ordenadas; sin ejecución de cambios automáticos destructivos en producción.
- [ ] **Optimización de consultas de solo lectura**: Consultas sin tracking de entidades (`AsNoTracking` o equivalente) en lecturas operativas y listados masivos.
- [ ] **Proyecciones acotadas**: Selección de columnas específicas necesarias en lugar de traer la entidad completa con todas sus relaciones asociadas.
- [ ] **Prevención de problemas N+1**: Inclusiones de relaciones estructuradas y controladas; prevención de consultas iterativas en bucles.
- [ ] **Operaciones masivas y transacciones**: Inserciones o actualizaciones en lote agrupadas; transacciones atómicas en operaciones que involucran múltiples tablas dependientes.
- [ ] **Cobertura de índices de rendimiento**: Índices definidos para filtros frecuentes, ordenamientos cronológicos, claves de búsqueda de bandejas activas e índices únicos en claves de negocio.
- [ ] **Integridad referencial y cascadas**: Restricciones de clave foránea configuradas explícitamente (`RESTRICT` en datos críticos históricos, `CASCADE` solo en dependencias directas).
- [ ] **Auditoría inmutable de cambios**: Registro inmutable de alteraciones críticas (usuario, fecha, datos anteriores y datos nuevos) para trazabilidad.
