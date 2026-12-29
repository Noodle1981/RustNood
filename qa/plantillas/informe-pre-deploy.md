# Plantilla — Informe pre-deploy

```md
# Informe pre-deploy — <entorno> — <fecha> — commit <sha>
## Semáforo: 🟢 GO | 🟡 GO con riesgos | 🔴 NO-GO
## Resumen (5 líneas) · Top bloqueantes · Límites de la auditoría
## Hallazgos por severidad
### AUD-NNN — Título
- Área · Reglas
- Evidencia (archivo:línea)
- Riesgo
- Cómo corregirlo
- Criterio de aceptación [ ]
## Orden sugerido de resolución
## Comparación con la auditoría anterior (Resueltos / Parciales / No resueltos / Nuevos / Regresiones)
## Verificaciones manuales pendientes
## Aprobación: QA ____  Dev ____  Fecha ____
```

## Estados de un hallazgo
✅ Resuelto · 🟡 Parcial · ❌ No resuelto · 🆕 Nuevo · ⚠️ Regresión · 💬 Discutido · 🤝 Riesgo aceptado.

## Doble verificación por ítem
| Verificado por código (commit) | Prueba manual |
|---|---|
| ✅ archivo:línea | ☐ pendiente / ✅ OK / ❌ falla + captura |

