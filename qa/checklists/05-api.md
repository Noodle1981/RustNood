# 05 — API RESTful, Contratos y Documentación

- [ ] **Sincronización cliente ↔ servidor**: Cada endpoint consumido por el frontend coincide exactamente en método HTTP, ruta y nombres de propiedades con la definición del backend.
- [ ] **Verbos y códigos HTTP semánticos**: `POST` para creación (`201`), `GET` para lectura (`200`), `PUT/PATCH` para actualización (`200/204`), `DELETE` para bajas (`200/204`), `400` para validación de negocio y `404` para recursos inexistentes.
- [ ] **Validación estricta de payloads (Anti Mass-Assignment)**: Parámetros de entrada mapeados a DTOs/Requests específicos, impidiendo que el cliente inyecte campos restringidos de permisos, claves o metadatos de auditoría.
- [ ] **Especificación OpenAPI al día**: Contrato OpenAPI 3.x con esquemas de solicitud, respuestas de error y esquemas de autenticación actualizados.
- [ ] **Documentación interactiva con Scalar**: Visor de API configurado preferentemente con Scalar (consumiendo el contrato OpenAPI del proyecto); si existe otro visor (Swagger UI, Redoc, etc.), migrar o consolidar en Scalar.
- [ ] **Protección de documentación en producción**: Documentación Swagger/OpenAPI deshabilitada o protegida bajo autenticación administrativa en entornos productivos abiertos.
