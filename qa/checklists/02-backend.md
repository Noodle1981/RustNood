# 02 — Backend y Arquitectura

- [ ] **Capas y separación de responsabilidades**: Arquitectura en capas claramente delimitada (Rutas → Controladores → Casos de uso / Servicios → Acceso a datos).
- [ ] **Controladores delgados (Thin Controllers < 200 lín)**: Los controladores actúan como adaptadores HTTP finos sin acumular lógica de negocio ni cálculos complejos.
- [ ] **Cero acceso directo a datos en controladores**: Prohibido inyectar o consultar directamente la base de datos (DbContext, ORM o consultas SQL) desde controladores; toda interacción se delega a servicios o casos de uso.
- [ ] **Validación de entrada y contratos HTTP**: Validación estricta de esquemas y payloads por endpoint; códigos de estado HTTP semánticos y formato de error consistente (`ProblemDetails` o formato estándar).
- [ ] **Manejo centralizado de excepciones**: Middleware o filtro global de errores; excepciones asíncronas capturadas de forma ordenada.
- [ ] **Logging estructurado**: Bitácora con logger estructurado y semántico en lugar de mensajes planos por consola.
- [ ] **Configuración centralizada y tipada**: La aplicación valida variables obligatorias y falla al arrancar si falta configuración crítica.
- [ ] **Resiliencia en integraciones externas**: Clientes HTTP y servicios externos con timeout definido, reintentos acotados y plan de contingencia documentado.
- [ ] **Patrones asíncronos**: Propagación adecuada de señales de cancelación (`CancellationToken` o equivalente) en llamadas asíncronas y operaciones de base de datos.
- [ ] **Health Check y apagado ordenado**: Endpoint de salud de solo lectura sin efectos secundarios y respuesta adecuada a señales de terminación del proceso.
