/**
 * Definición central de las compuertas (gates) de calidad.
 * Lo consumen generar-tarjetas-checklists.js, nueva-pasada.js y semaforo.js.
 *
 * Gate 1 — Caja Blanca: calidad técnica del código (se verifica leyendo código y métricas).
 * Gate 2 — NFR / Caja Negra: comportamiento en ejecución (exige EVIDENCIA para tildar).
 */
const path = require('path');

const QA_DIR = path.resolve(__dirname, '..');

const GATES = {
  blanca: {
    id: 'blanca',
    nombre: 'Gate 1 — Quality Gate Técnico (Caja Blanca)',
    corto: 'Caja Blanca',
    dir: path.join(QA_DIR, 'caja-blanca', 'checklists'),
    tarjeta: 'TARJETA_MAESTRA_CAJA_BLANCA',
    exigeEvidencia: false
  },
  nfr: {
    id: 'nfr',
    nombre: 'Gate 2 — Funcional y Resiliencia (NFR / Caja Negra)',
    corto: 'NFR / Caja Negra',
    dir: path.join(QA_DIR, 'nfr-caja-negra', 'checklists'),
    tarjeta: 'TARJETA_MAESTRA_NFR',
    exigeEvidencia: true
  }
};

/** Estados válidos de un ítem (sublínea "  - Estado: ..."). */
const ESTADOS = ['Sin verificar', 'Verificado', 'Reportado', 'Bloqueado', 'Riesgo aceptado'];

/** Parsea --gate=blanca|nfr|todas (o --gate blanca). Por defecto: todas. */
function gatesDesdeArgs(argv, porDefecto = 'todas') {
  let valor = porDefecto;
  argv.forEach((a, i) => {
    if (a.startsWith('--gate=')) valor = a.split('=')[1];
    else if (a === '--gate' && argv[i + 1]) valor = argv[i + 1];
  });
  valor = String(valor).toLowerCase();
  if (valor === 'todas' || valor === 'todos' || valor === 'all') return Object.values(GATES);
  if (!GATES[valor]) {
    console.error(`Gate desconocido: "${valor}". Usá blanca | nfr | todas.`);
    process.exit(1);
  }
  return [GATES[valor]];
}

/**
 * Lee un checklist y devuelve sus ítems con metadatos de sublíneas:
 *   - [ ] **Título**: descripción
 *     - Severidad: Crítica | Alta | Media | Baja
 *     - Evidencia: ruta/test/log/captura
 *     - Estado: Sin verificar | Verificado | Reportado | Bloqueado | Riesgo aceptado ...
 */
function parsearChecklist(texto) {
  const lineas = texto.split(/\r?\n/);
  const items = [];
  let actual = null;
  for (const raw of lineas) {
    if (/^- \[[ xX]\]/.test(raw)) {
      actual = { checked: /^- \[[xX]\]/.test(raw), linea: raw, severidad: '', evidencia: '', estado: '', detalleEstado: '' };
      items.push(actual);
      continue;
    }
    const m = raw.match(/^\s+[-*]\s*(Severidad|Evidencia|Estado):\s*(.*)$/i);
    if (m && actual) {
      const k = m[1].toLowerCase();
      const v = m[2].trim();
      if (k === 'severidad') actual.severidad = v;
      else if (k === 'evidencia') actual.evidencia = v;
      else if (k === 'estado') {
        actual.detalleEstado = v;
        actual.estado = ESTADOS.find(e => v.toLowerCase().startsWith(e.toLowerCase())) || v;
      }
      continue;
    }
    if (raw.trim() !== '' && !/^\s/.test(raw)) actual = null;
  }
  return items;
}

module.exports = { GATES, ESTADOS, QA_DIR, gatesDesdeArgs, parsearChecklist };
