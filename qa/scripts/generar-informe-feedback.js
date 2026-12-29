/**
 * Script generador de informes HTML ejecutivos imprimibles (A4 / PDF)
 * para presentación a Autoridades Ministeriales.
 *
 * Uso:
 *   node qa/scripts/generar-informe-feedback.js [ruta-al-markdown]
 *
 * Si no se especifica [ruta-al-markdown], busca automáticamente el último
 * archivo .md creado en qa/pedidos/ (excluyendo README.md).
 *
 * Ejemplo:
 *   node qa/scripts/generar-informe-feedback.js
 *   node qa/scripts/generar-informe-feedback.js qa/pedidos/PEDIDO_DE_CAMBIOS_AAAA-MM-DD.md
 */

const fs = require('fs');
const path = require('path');

const pedidosDir = path.join(__dirname, '..', 'pedidos');
const repoRoot = path.resolve(__dirname, '..', '..');
const configPath = path.join(__dirname, 'qa.config.json');
const config = fs.existsSync(configPath) ? JSON.parse(fs.readFileSync(configPath, 'utf-8')) : {};
const nombreProyecto = config.proyecto || 'Sistema Institucional';
const institucion = config.institucion || 'Gobierno de San Juan — Ministerio de Educación';
const areaResponsable = config.area || 'Área de Sistemas';

function obtenerUltimoPedidoPorFechaCreacion(dir) {
  if (!fs.existsSync(dir)) return null;

  const candidatos = fs
    .readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && /\.md$/i.test(entry.name) && !/^readme\.md$/i.test(entry.name))
    .map((entry) => {
      const fullPath = path.join(dir, entry.name);
      const stat = fs.statSync(fullPath);
      const createdMs = stat.birthtimeMs && stat.birthtimeMs > 0 ? stat.birthtimeMs : stat.mtimeMs;
      return {
        name: entry.name,
        fullPath,
        createdMs,
        modifiedMs: stat.mtimeMs
      };
    })
    .sort((a, b) => (b.createdMs - a.createdMs) || (b.modifiedMs - a.modifiedMs));

  return candidatos.length > 0 ? candidatos[0] : null;
}

let inputFile = process.argv[2] ? path.resolve(process.argv[2]) : null;
let autoDetectedInfo = null;

if (!inputFile) {
  autoDetectedInfo = obtenerUltimoPedidoPorFechaCreacion(pedidosDir);
  if (!autoDetectedInfo) {
    console.error(`Error: No se encontraron archivos .md de pedidos en: ${pedidosDir}`);
    process.exit(1);
  }
  inputFile = autoDetectedInfo.fullPath;
}

const logoCandidates = [
  config.logo ? path.resolve(repoRoot, config.logo) : null,
  path.join(__dirname, '..', 'logo.png'),
  path.join(__dirname, '..', 'logoMinisterio.png')
].filter(Boolean);
const logoPath = logoCandidates.find(p => fs.existsSync(p)) || '';

if (!fs.existsSync(inputFile)) {
  console.error(`Error: Archivo no encontrado: ${inputFile}`);
  process.exit(1);
}

const inputStat = fs.statSync(inputFile);
const inputCreatedDate = new Date(
  inputStat.birthtimeMs && inputStat.birthtimeMs > 0 ? inputStat.birthtimeMs : inputStat.mtimeMs
);
const defaultFecha = `${inputCreatedDate.getFullYear()}-${String(inputCreatedDate.getMonth() + 1).padStart(2, '0')}-${String(inputCreatedDate.getDate()).padStart(2, '0')}`;

// Convertir logo a base64
let logoBase64 = '';
if (logoPath && fs.existsSync(logoPath)) {
  const logoBuffer = fs.readFileSync(logoPath);
  const ext = path.extname(logoPath).toLowerCase();
  const mime = ext === '.svg' ? 'image/svg+xml' : ext === '.jpg' || ext === '.jpeg' ? 'image/jpeg' : ext === '.webp' ? 'image/webp' : 'image/png';
  logoBase64 = `data:${mime};base64,${logoBuffer.toString('base64')}`;
}

const mdContent = fs.readFileSync(inputFile, 'utf-8');

// Parsear contenido
const lines = mdContent.split(/\r?\n/);
let title = 'Informe de Avances y Pedido de Cambios';
let metadata = {
  para: 'Autoridades Ministeriales',
  de: 'Equipo de QA / Seguimiento y Desarrollo',
  objetivo: 'Seguimiento del estado de resolución de requerimientos y feedback funcional',
  entorno: '',
  fecha: defaultFecha
};

const sprints = [];
let currentSprint = null;
let currentItem = null;

let totalItems = 0;
let totalCompleted = 0;

for (let i = 0; i < lines.length; i++) {
  const line = lines[i];

  // Título principal
  if (line.startsWith('# ')) {
    title = line.replace('# ', '').trim();
    continue;
  }

  // Metadatos iniciales
  if (line.includes('**Para:**')) {
    const match = line.match(/\*\*Para:\*\*\s*([^*]+)/);
    if (match) metadata.para = match[1].replace(/·.*/, '').trim();
    const deMatch = line.match(/\*\*De:\*\*\s*(.+)/);
    if (deMatch) metadata.de = deMatch[1].trim();
    continue;
  }
  if (line.includes('**Objetivo:**')) {
    metadata.objetivo = line.replace(/^[-*\s]*\*\*Objetivo:\*\*/, '').trim();
    continue;
  }
  if (line.includes('**Fecha:**')) {
    metadata.fecha = line.replace(/^[-*\s]*\*\*Fecha:\*\*/, '').trim();
    continue;
  }

  // Detección de Sprint (##)
  if (line.startsWith('## ')) {
    if (currentItem && currentSprint) {
      currentSprint.items.push(currentItem);
      currentItem = null;
    }
    if (currentSprint) {
      sprints.push(currentSprint);
    }
    const sprintTitle = line.replace('## ', '').trim();
    currentSprint = {
      title: sprintTitle,
      items: [],
      nota: ''
    };
    continue;
  }

  // Nota de Sprint (> ⚠️ ...)
  if (currentSprint && line.startsWith('> ') && !currentItem) {
    currentSprint.nota += (currentSprint.nota ? '<br>' : '') + line.replace('> ', '').trim();
    continue;
  }

  // Detección de Item (- [x] o - [ ])
  const itemMatch = line.match(/^-\s*\[([ xX])\]\s*\*\*([A-Z0-9_-]+)\s*—\s*([^*]+)\*\*/);
  if (itemMatch) {
    if (currentItem && currentSprint) {
      currentSprint.items.push(currentItem);
    }
    const completed = itemMatch[1].toLowerCase() === 'x';
    totalItems++;
    if (completed) totalCompleted++;

    currentItem = {
      id: itemMatch[2].trim(),
      title: itemMatch[3].trim(),
      completed,
      details: []
    };
    continue;
  }

  // Si estamos dentro de un item, recolectar detalles
  if (currentItem) {
    if (line.trim().length > 0) {
      currentItem.details.push(line);
    }
  }
}

if (currentItem && currentSprint) {
  currentSprint.items.push(currentItem);
}
if (currentSprint) {
  sprints.push(currentSprint);
}

// Calcular métricas
const totalPending = totalItems - totalCompleted;
const percentCompleted = totalItems > 0 ? ((totalCompleted / totalItems) * 100).toFixed(1) : 0;

// Helper para formatear markdown simple a HTML
function formatMarkdownSimple(text) {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/\*([^*]+)\*/g, '<em>$1</em>')
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/&gt;\s*"(.*)"/g, '<blockquote>&ldquo;$1&rdquo;</blockquote>')
    .replace(/&gt;\s*(.*)/g, '<blockquote>$1</blockquote>');
}

function renderItemDetails(details) {
  if (!details || details.length === 0) return '';
  let html = '<div class="item-details">';
  let inList = false;
  
  for (let rawLine of details) {
    const trimmed = rawLine.trim();
    if (!trimmed) continue;

    if (trimmed.startsWith('- ') || trimmed.startsWith('• ') || /^\d+\.\s/.test(trimmed)) {
      if (!inList) {
        html += '<ul class="detail-list">';
        inList = true;
      }
      const itemText = trimmed.replace(/^[-•]\s*/, '').replace(/^\d+\.\s*/, '');
      html += `<li>${formatMarkdownSimple(itemText)}</li>`;
    } else {
      if (inList) {
        html += '</ul>';
        inList = false;
      }
      if (trimmed.startsWith('>')) {
        html += `<div class="quote-box">${formatMarkdownSimple(trimmed)}</div>`;
      } else {
        html += `<p class="detail-p">${formatMarkdownSimple(trimmed)}</p>`;
      }
    }
  }
  if (inList) html += '</ul>';
  html += '</div>';
  return html;
}

// Generar HTML
const html = `<!DOCTYPE html>
<html lang="es">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>${title} — Informe Ejecutivo</title>
  <style>
    :root {
      --primary: #0f3d64;
      --primary-dark: #0a2942;
      --primary-light: #e8f1f8;
      --accent: #d9531e;
      --success: #15803d;
      --success-bg: #dcfce7;
      --success-border: #86efac;
      --pending: #b45309;
      --pending-bg: #fef3c7;
      --pending-border: #fcd34d;
      --text: #1e293b;
      --text-muted: #64748b;
      --border: #e2e8f0;
      --bg-page: #f8fafc;
      --bg-card: #ffffff;
    }

    * {
      box-sizing: border-box;
      margin: 0;
      padding: 0;
    }

    body {
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
      color: var(--text);
      background-color: var(--bg-page);
      line-height: 1.5;
      font-size: 13.5px;
      padding-bottom: 50px;
    }

    /* Barra de herramientas superior (solo pantalla) */
    .toolbar {
      position: sticky;
      top: 0;
      z-index: 1000;
      background: #ffffff;
      border-bottom: 1px solid var(--border);
      padding: 12px 24px;
      display: flex;
      justify-content: space-between;
      align-items: center;
      box-shadow: 0 2px 6px rgba(0, 0, 0, 0.05);
    }
    .toolbar-title {
      font-weight: 700;
      color: var(--primary);
      font-size: 14px;
      display: flex;
      align-items: center;
      gap: 8px;
    }
    .toolbar-actions {
      display: flex;
      gap: 12px;
    }
    .btn {
      padding: 8px 16px;
      font-size: 13px;
      font-weight: 600;
      border-radius: 6px;
      cursor: pointer;
      display: inline-flex;
      align-items: center;
      gap: 6px;
      text-decoration: none;
      transition: all 0.2s ease;
      border: 1px solid transparent;
    }
    .btn-primary {
      background-color: var(--primary);
      color: #ffffff;
    }
    .btn-primary:hover {
      background-color: var(--primary-dark);
    }
    .btn-secondary {
      background-color: #ffffff;
      border-color: var(--border);
      color: var(--text);
    }
    .btn-secondary:hover {
      background-color: var(--bg-page);
    }

    /* Contenedor principal estilo documento */
    .document-container {
      max-width: 1000px;
      margin: 24px auto;
      background: var(--bg-card);
      border: 1px solid var(--border);
      border-radius: 10px;
      box-shadow: 0 4px 15px rgba(0, 0, 0, 0.03);
      padding: 40px 48px;
    }

    /* Encabezado Oficial */
    .header-official {
      display: flex;
      justify-content: space-between;
      align-items: center;
      border-bottom: 2px solid var(--primary);
      padding-bottom: 20px;
      margin-bottom: 24px;
    }
    .header-logo {
      max-height: 58px;
      max-width: 240px;
      object-fit: contain;
    }
    .header-titles {
      text-align: right;
    }
    .header-gov {
      font-size: 11px;
      font-weight: 700;
      letter-spacing: 1px;
      color: var(--accent);
      text-transform: uppercase;
    }
    .header-subgov {
      font-size: 13px;
      font-weight: 800;
      color: var(--primary);
    }
    .header-dept {
      font-size: 11px;
      color: var(--text-muted);
    }

    /* Título del Informe */
    .report-title-section {
      margin-bottom: 24px;
    }
    .report-title {
      font-size: 22px;
      font-weight: 800;
      color: var(--primary);
      line-height: 1.25;
      margin-bottom: 6px;
    }
    .report-subtitle {
      font-size: 13px;
      color: var(--text-muted);
    }

    /* Tabla de Metadatos */
    .meta-grid {
      display: grid;
      grid-template-columns: repeat(2, 1fr);
      gap: 12px;
      background: var(--primary-light);
      border: 1px solid #c7ddec;
      border-radius: 8px;
      padding: 14px 18px;
      margin-bottom: 28px;
    }
    .meta-item {
      display: flex;
      font-size: 12.5px;
    }
    .meta-label {
      font-weight: 700;
      color: var(--primary);
      min-width: 100px;
    }
    .meta-value {
      color: var(--text);
    }

    /* KPIs / Dashboard */
    .kpi-container {
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      gap: 12px;
      margin-bottom: 28px;
    }
    .kpi-card {
      border: 1px solid var(--border);
      border-radius: 8px;
      padding: 14px 16px;
      background: #ffffff;
      text-align: center;
      box-shadow: 0 1px 3px rgba(0,0,0,0.02);
    }
    .kpi-card.kpi-success {
      border-color: var(--success-border);
      background: var(--success-bg);
    }
    .kpi-val {
      font-size: 26px;
      font-weight: 800;
      line-height: 1;
      margin-bottom: 4px;
      color: var(--primary);
    }
    .kpi-card.kpi-success .kpi-val {
      color: var(--success);
    }
    .kpi-lbl {
      font-size: 11px;
      font-weight: 600;
      color: var(--text-muted);
      text-transform: uppercase;
      letter-spacing: 0.5px;
    }

    /* Resumen por Sprints */
    .sprint-summary-box {
      border: 1px solid var(--border);
      border-radius: 8px;
      background: #fafbfc;
      padding: 16px 20px;
      margin-bottom: 32px;
    }
    .sprint-summary-box h3 {
      font-size: 13.5px;
      font-weight: 700;
      color: var(--primary);
      margin-bottom: 12px;
      display: flex;
      align-items: center;
      gap: 6px;
    }
    .sprint-row {
      display: flex;
      align-items: center;
      gap: 12px;
      padding: 6px 0;
      border-bottom: 1px dashed var(--border);
      font-size: 12.5px;
    }
    .sprint-row:last-child {
      border-bottom: none;
    }
    .sprint-name {
      width: 240px;
      font-weight: 600;
      color: var(--text);
    }
    .sprint-bar-bg {
      flex: 1;
      height: 9px;
      background: #e2e8f0;
      border-radius: 5px;
      overflow: hidden;
    }
    .sprint-bar-fill {
      height: 100%;
      background: var(--success);
      border-radius: 5px;
    }
    .sprint-bar-fill.partial {
      background: var(--accent);
    }
    .sprint-count {
      width: 80px;
      text-align: right;
      font-weight: 700;
      font-size: 12px;
    }

    /* Sección de Sprint */
    .sprint-section {
      margin-top: 36px;
      page-break-inside: avoid;
    }
    .sprint-header {
      background: var(--primary);
      color: #ffffff;
      padding: 10px 16px;
      border-radius: 6px;
      font-size: 15px;
      font-weight: 700;
      display: flex;
      justify-content: space-between;
      align-items: center;
      margin-bottom: 14px;
    }
    .sprint-badge {
      background: rgba(255, 255, 255, 0.2);
      padding: 2px 8px;
      border-radius: 12px;
      font-size: 11px;
      font-weight: 600;
    }

    /* Tarjetas de Items */
    .item-card {
      border: 1px solid var(--border);
      border-radius: 8px;
      background: #ffffff;
      margin-bottom: 12px;
      padding: 14px 16px;
      page-break-inside: avoid;
      transition: border-color 0.15s ease;
    }
    .item-card.is-completed {
      border-left: 4px solid var(--success);
    }
    .item-card.is-pending {
      border-left: 4px solid var(--pending);
      background: #fffdfa;
    }
    .item-title-row {
      display: flex;
      align-items: flex-start;
      gap: 10px;
      margin-bottom: 8px;
    }
    .status-badge {
      display: inline-flex;
      align-items: center;
      gap: 4px;
      padding: 2px 7px;
      border-radius: 4px;
      font-size: 10.5px;
      font-weight: 700;
      letter-spacing: 0.5px;
      white-space: nowrap;
    }
    .status-completed {
      background: var(--success-bg);
      color: var(--success);
      border: 1px solid var(--success-border);
    }
    .status-pending {
      background: var(--pending-bg);
      color: var(--pending);
      border: 1px solid var(--pending-border);
    }
    .item-id {
      font-weight: 800;
      color: var(--primary);
      font-size: 13px;
    }
    .item-title-text {
      font-weight: 700;
      font-size: 13.5px;
      color: var(--text);
      flex: 1;
    }

    /* Detalles del item */
    .item-details {
      padding-left: 4px;
      font-size: 12.5px;
      color: #334155;
    }
    .detail-list {
      margin: 6px 0 6px 20px;
    }
    .detail-list li {
      margin-bottom: 4px;
    }
    .detail-p {
      margin: 4px 0;
    }
    .quote-box {
      background: #fffbeb;
      border-left: 3px solid #f59e0b;
      padding: 6px 12px;
      margin: 6px 0;
      font-style: italic;
      color: #78350f;
      font-size: 12px;
      border-radius: 0 4px 4px 0;
    }
    code {
      font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      font-size: 11.5px;
      background: #f1f5f9;
      padding: 1px 4px;
      border-radius: 3px;
      color: #0f172a;
    }

    /* Firmas al pie */
    .signatures-section {
      margin-top: 48px;
      padding-top: 24px;
      border-top: 2px solid var(--border);
      display: grid;
      grid-template-columns: repeat(3, 1fr);
      gap: 24px;
      page-break-inside: avoid;
    }
    .sig-block {
      text-align: center;
      padding: 0 10px;
    }
    .sig-line {
      border-top: 1px solid #475569;
      margin-top: 45px;
      margin-bottom: 6px;
    }
    .sig-role {
      font-weight: 700;
      font-size: 12px;
      color: var(--primary);
    }
    .sig-dept {
      font-size: 11px;
      color: var(--text-muted);
    }

    /* Reglas para Impresión en Hoja A4 */
    @media print {
      body {
        background-color: #ffffff;
        font-size: 11px;
        padding-bottom: 0;
        -webkit-print-color-adjust: exact;
        print-color-adjust: exact;
      }
      .toolbar {
        display: none !important;
      }
      .document-container {
        border: none;
        box-shadow: none;
        max-width: 100%;
        margin: 0;
        padding: 0;
      }
      @page {
        size: A4 portrait;
        margin: 12mm 10mm 12mm 10mm;
      }
      .sprint-section {
        page-break-inside: avoid;
        margin-top: 20px;
      }
      .item-card {
        page-break-inside: avoid;
        margin-bottom: 8px;
        padding: 10px 12px;
      }
      .signatures-section {
        page-break-inside: avoid;
        margin-top: 30px;
      }
      .kpi-container {
        gap: 8px;
      }
      .kpi-card {
        padding: 8px 10px;
      }
      .kpi-val {
        font-size: 20px;
      }
    }
  </style>
</head>
<body>

  <!-- Barra de Herramientas Superior (Solo interactiva) -->
  <div class="toolbar">
    <div class="toolbar-title">
      <span>🏛️</span>
      <span>Informe Oficial de Pedido de Cambios y Feedback</span>
    </div>
    <div class="toolbar-actions">
      <button class="btn btn-secondary" onclick="window.scrollTo({top: document.body.scrollHeight, behavior: 'smooth'})">
        ✍️ Ir a Firmas
      </button>
      <button class="btn btn-primary" onclick="window.print()">
        🖨️ Imprimir / Guardar en PDF
      </button>
    </div>
  </div>

  <div class="document-container">

    <!-- Encabezado Oficial con Logo -->
    <header class="header-official">
      <div>
        ${logoBase64 ? `<img src="${logoBase64}" alt="${institucion}" class="header-logo">` : `<h2 style="color:var(--primary); font-weight:800;">${institucion}</h2>`}
      </div>
      <div class="header-titles">
        <div class="header-gov">${institucion}</div>
        <div class="header-subgov">${areaResponsable}</div>
        <div class="header-dept">${nombreProyecto}</div>
      </div>
    </header>

    <!-- Título y Subtítulo -->
    <div class="report-title-section">
      <h1 class="report-title">${title}</h1>
      <div class="report-subtitle">Informe técnico y ejecutivo del grado de cumplimiento y avance por sprints</div>
    </div>

    <!-- Metadatos del Informe -->
    <div class="meta-grid">
      <div class="meta-item">
        <span class="meta-label">Para:</span>
        <span class="meta-value">${metadata.para}</span>
      </div>
      <div class="meta-item">
        <span class="meta-label">Fecha:</span>
        <span class="meta-value">${metadata.fecha}</span>
      </div>
      <div class="meta-item">
        <span class="meta-label">De:</span>
        <span class="meta-value">${metadata.de}</span>
      </div>
      <div class="meta-item">
        <span class="meta-label">Estado Global:</span>
        <span class="meta-value"><strong>${percentCompleted}% Completado</strong></span>
      </div>
      <div class="meta-item" style="grid-column: span 2;">
        <span class="meta-label">Objetivo:</span>
        <span class="meta-value">${metadata.objetivo}</span>
      </div>
    </div>

    <!-- Dashboard / KPIs -->
    <div class="kpi-container">
      <div class="kpi-card kpi-success">
        <div class="kpi-val">${percentCompleted}%</div>
        <div class="kpi-lbl">Avance Global</div>
      </div>
      <div class="kpi-card kpi-success">
        <div class="kpi-val">${totalCompleted}</div>
        <div class="kpi-lbl">Puntos Resueltos</div>
      </div>
      <div class="kpi-card">
        <div class="kpi-val">${totalPending}</div>
        <div class="kpi-lbl">Pendientes / En Curso</div>
      </div>
      <div class="kpi-card">
        <div class="kpi-val">${totalItems}</div>
        <div class="kpi-lbl">Total Requerimientos</div>
      </div>
    </div>

    <!-- Resumen Ejecutivo por Sprints -->
    <div class="sprint-summary-box">
      <h3>📊 Resumen de Cumplimiento por Sprint</h3>
      ${sprints.map(s => {
        const sTotal = s.items.length;
        const sComp = s.items.filter(i => i.completed).length;
        const sPct = sTotal > 0 ? ((sComp / sTotal) * 100).toFixed(0) : 0;
        const isFull = sPct == 100;
        return `
        <div class="sprint-row">
          <div class="sprint-name">${s.title.split('—')[0].trim()}</div>
          <div class="sprint-bar-bg">
            <div class="sprint-bar-fill ${isFull ? '' : 'partial'}" style="width: ${sPct}%;"></div>
          </div>
          <div class="sprint-count">${sComp}/${sTotal} (${sPct}%)</div>
        </div>
        `;
      }).join('')}
    </div>

    <!-- Desglose Detallado por Sprint -->
    <div class="sprint-details-container">
      ${sprints.map((s, idx) => {
        const sTotal = s.items.length;
        const sComp = s.items.filter(i => i.completed).length;
        const sPct = sTotal > 0 ? ((sComp / sTotal) * 100).toFixed(0) : 0;
        return `
        <div class="sprint-section">
          <div class="sprint-header">
            <span>${s.title}</span>
            <span class="sprint-badge">${sComp} de ${sTotal} resueltos (${sPct}%)</span>
          </div>
          ${s.nota ? `<div class="quote-box" style="margin-bottom: 14px;">${formatMarkdownSimple(s.nota)}</div>` : ''}

          <div class="items-list">
            ${s.items.map(item => `
              <div class="item-card ${item.completed ? 'is-completed' : 'is-pending'}">
                <div class="item-title-row">
                  <span class="status-badge ${item.completed ? 'status-completed' : 'status-pending'}">
                    ${item.completed ? '✓ RESUELTO' : '⏳ PENDIENTE'}
                  </span>
                  <span class="item-id">${item.id}</span>
                  <span class="item-title-text">${item.title}</span>
                </div>
                ${renderItemDetails(item.details)}
              </div>
            `).join('')}
          </div>
        </div>
        `;
      }).join('')}
    </div>

    <!-- Sección de Firmas y Validación Institucional -->
    <div class="signatures-section">
      <div class="sig-block">
        <div class="sig-line"></div>
        <div class="sig-role">Equipo de QA / Auditoría</div>
        <div class="sig-dept">Seguimiento Técnico y Funcional</div>
      </div>
      <div class="sig-block">
        <div class="sig-line"></div>
        <div class="sig-role">Encargado / Jefe / Directivo</div>
        <div class="sig-dept">Implementación de Plataforma</div>
      </div>
      <div class="sig-block">
        <div class="sig-line"></div>
        <div class="sig-role">Responsable / Jefatura</div>
        <div class="sig-dept">${institucion}</div>
      </div>
    </div>

  </div>

</body>
</html>
`;

// Guardar archivo HTML en qa/pedidos/generados/
const outputDir = path.join(__dirname, '..', 'pedidos', 'generados');
if (!fs.existsSync(outputDir)) {
  fs.mkdirSync(outputDir, { recursive: true });
}

const baseName = path.basename(inputFile, path.extname(inputFile));
const outputFile = path.join(outputDir, `${baseName}.html`);

fs.writeFileSync(outputFile, html, 'utf-8');
console.log(`\n======================================================`);
if (autoDetectedInfo) {
  console.log(`📄 Último pedido detectado por fecha de creación:`);
  console.log(`   ${inputFile} (${new Date(autoDetectedInfo.createdMs).toLocaleString('es-AR')})`);
} else {
  console.log(`📄 Archivo de entrada indicado:`);
  console.log(`   ${inputFile}`);
}
console.log(`✅ Informe HTML generado con éxito en:`);
console.log(`   ${outputFile}`);
console.log(`------------------------------------------------------`);
console.log(`Total requerimientos analizados: ${totalItems}`);
console.log(`Resueltos: ${totalCompleted} | Pendientes: ${totalPending} | % Cumplimiento: ${percentCompleted}%`);
console.log(`Logo incorporado en Base64: ${logoBase64 ? 'SÍ' : 'NO'}`);
console.log(`======================================================\n`);
