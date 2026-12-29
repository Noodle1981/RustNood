# 03 — Frontend y Experiencia de Usuario

- [ ] **Límite de tamaño de vistas (< 500 lín)**: Ningún componente de página o vista debe superar las ~500 líneas de código.
- [ ] **Modularidad y subcomponentes (Partials)**: Pantallas complejas descomponen sus secciones en subcomponentes (`components/`) específicos y reutilizables.
- [ ] **Separación de lógica y estado**: Lógica de fetching, transformación de datos y manejo de formularios extraída a hooks o servicios desacoplados de la UI.
- [ ] **Eliminación de waterfalls en peticiones**: Llamadas asíncronas independientes ejecutadas en paralelo; sin esperas encadenadas innecesarias.
- [ ] **Optimización de renderizado y estado**: Prevención de re-renders masivos; memorización o derivación adecuada en filtrados y listados extensos.
- [ ] **Control de envíos duplicados**: Formularios y botones de acción deshabilitados durante peticiones en curso (`loading / isSubmitting`) para evitar registros duplicados.
- [ ] **Manejo de sesión y expiración**: Sesión de usuario persistida de forma segura; redirección limpia a login ante respuestas `401 Unauthorized` sin bucles de navegación.
- [ ] **Accesibilidad y diseño responsive**: Formularios con etiquetas semánticas, contraste adecuado y adaptabilidad fluida a diferentes resoluciones de pantalla.
- [ ] **Compilación y verificación de tipos**: El proyecto compila y empaqueta en modo producción sin errores ni advertencias críticas de tipado o linter.
