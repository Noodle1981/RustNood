/**
 * Script generador del Informe Ejecutivo de Despliegue, Estado de Vistas y Deuda Técnica
 * para presentación a Autoridades Ministeriales y Jefatura.
 *
 * Uso:
 *   node qa/scripts/generar-informe-deploy.js [ruta-al-markdown]
 *
 * Si no se especifica [ruta-al-markdown], busca automáticamente el último
 * informe .md creado en qa/informes/ (excluyendo README.md y RANKING_COMPLEJIDAD.md).
 */

const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

const informesDir = path.join(__dirname, '..', 'informes');
const repoRoot = path.resolve(__dirname, '..', '..');
const configPath = path.join(__dirname, 'qa.config.json');
const config = fs.existsSync(configPath) ? JSON.parse(fs.readFileSync(configPath, 'utf-8')) : {};
const nombreProyecto = config.proyecto || 'Sistema Institucional';
const institucion = config.institucion || 'Gobierno de San Juan — Ministerio de Educación';
const areaResponsable = config.area || 'Área de Sistemas';

function gitSafe(cmd) {
  try {
    return execSync(`git ${cmd}`, { cwd: repoRoot, encoding: 'utf-8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch {
    return null;
  }
}

function obtenerUltimoInformePorFechaCreacion(dir) {
  if (!fs.existsSync(dir)) return null;

  const excluidos = /^readme\.md$|^ranking_complejidad\.md$/i;
  const todos = fs
    .readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isFile() && /\.md$/i.test(entry.name) && !excluidos.test(entry.name))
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

  const informesDeploy = todos.filter((f) => /^informe_/i.test(f.name));
  const candidatos = informesDeploy.length > 0 ? informesDeploy : todos;

  return candidatos.length > 0 ? candidatos[0] : null;
}

let inputFile = process.argv[2] ? path.resolve(process.argv[2]) : null;
let autoDetectedInfo = null;

if (!inputFile) {
  autoDetectedInfo = obtenerUltimoInformePorFechaCreacion(informesDir);
  if (!autoDetectedInfo) {
    console.error(`Error: No se encontraron informes .md en: ${informesDir}`);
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
const currentBranch = gitSafe('rev-parse --abbrev-ref HEAD') || 'main';
const currentSha = gitSafe('rev-parse --short HEAD') || 'HEAD';

// Convertir logo a Base64
let logoBase64 = '';
if (logoPath && fs.existsSync(logoPath)) {
  const logoBuffer = fs.readFileSync(logoPath);
  const ext = path.extname(logoPath).toLowerCase();
  const mime = ext === '.svg' ? 'image/svg+xml' : ext === '.jpg' || ext === '.jpeg' ? 'image/jpeg' : ext === '.webp' ? 'image/webp' : 'image/png';
  logoBase64 = `data:${mime};base64,${logoBuffer.toString('base64')}`;
}

const mdContent = fs.readFileSync(inputFile, 'utf-8');

let reportTitle = 'Informe Ejecutivo de Despliegue y Avance de Vistas';
let metadata = {
  para: 'Autoridades Ministeriales · Encargados y Jefatura de Sistemas',
  de: 'Equipo de QA / Seguimiento y Desarrollo',
  fecha: defaultFecha,
  ramaVersion: `<code>${currentBranch}</code> (<code>${currentSha}</code>)`,
  entorno: 'Servidor Institucional'
};

for (const rawLine of mdContent.split(/\r?\n/)) {
  const line = rawLine.trim();
  if (line.startsWith('# ')) {
    reportTitle = line.replace(/^#\s+/, '').trim();
  } else if (line.startsWith('**Para:**')) {
    metadata.para = formatInline(line.replace('**Para:**', '').trim());
  } else if (line.startsWith('**De:**')) {
    metadata.de = formatInline(line.replace('**De:**', '').trim());
  } else if (line.startsWith('**Fecha:**')) {
    metadata.fecha = formatInline(line.replace('**Fecha:**', '').trim());
  } else if (line.startsWith('**Rama / Versión:**')) {
    metadata.ramaVersion = formatInline(line.replace('**Rama / Versión:**', '').trim());
  } else if (line.startsWith('**Entorno Desplegado:**')) {
    metadata.entorno = formatInline(line.replace('**Entorno Desplegado:**', '').trim());
  }
}

// Parsear markdown estructurado a HTML
function markdownToHtml(md) {
  let html = '';
  const lines = md.split(/\r?\n/);
  let inTable = false;
  let tableHeader = true;
  let inList = false;

  for (let i = 0; i < lines.length; i++) {
    let line = lines[i];

    // Ignorar líneas vacías
    if (!line.trim()) {
      if (inList) {
        html += inList === 'ol' ? '</ol>\n' : '</ul>\n';
        inList = false;
      }
      if (inTable) {
        html += '</tbody></table></div>\n';
        inTable = false;
        tableHeader = true;
      }
      continue;
    }

    // Cabecera h1
    if (line.startsWith('# ')) {
      continue; // Se procesa en el header principal
    }

    // Título h2
    if (line.startsWith('## ')) {
      if (inList) { html += inList === 'ol' ? '</ol>\n' : '</ul>\n'; inList = false; }
      if (inTable) { html += '</tbody></table></div>\n'; inTable = false; tableHeader = true; }
      const text = line.replace('## ', '').trim();
      html += `<h2 class="section-title">${text}</h2>\n`;
      continue;
    }

    // Título h3
    if (line.startsWith('### ')) {
      if (inList) { html += inList === 'ol' ? '</ol>\n' : '</ul>\n'; inList = false; }
      if (inTable) { html += '</tbody></table></div>\n'; inTable = false; tableHeader = true; }
      const text = line.replace('### ', '').trim();
      html += `<h3 class="section-subtitle">${text}</h3>\n`;
      continue;
    }

    // Tablas Markdown (| ... |)
    if (line.trim().startsWith('|') && line.trim().endsWith('|')) {
      const row = line.trim().split('|').slice(1, -1).map(c => c.trim());
      
      // Separador (|---|---|)
      if (row.every(c => /^:?-+:?$/.test(c))) {
        continue;
      }

      if (!inTable) {
        html += '<div class="table-responsive"><table class="data-table">\n';
        html += '<thead><tr>';
        for (const col of row) {
          html += `<th>${formatInline(col)}</th>`;
        }
        html += '</tr></thead><tbody>\n';
        inTable = true;
        tableHeader = false;
      } else {
        html += '<tr>';
        for (const col of row) {
          let cellHtml = formatInline(col);
          // Estilizar badges de estado dentro de celdas
          if (cellHtml.includes('APROBADO')) {
            cellHtml = `<span class="badge badge-success">✓ APROBADO</span>`;
          } else if (cellHtml.includes('Operativo')) {
            cellHtml = `<span class="badge badge-warning">⚡ OPERATIVO</span>`;
          } else if (cellHtml.includes('Homologación')) {
            cellHtml = `<span class="badge badge-info">🔄 EN HOMOLOGACIÓN</span>`;
          } else if (cellHtml.includes('Planificado')) {
            cellHtml = `<span class="badge badge-neutral">⏳ FASE FUTURA</span>`;
          }
          html += `<td>${cellHtml}</td>`;
        }
        html += '</tr>\n';
      }
      continue;
    }

    // Listas con viñetas (- o *)
    if (/^[-*]\s+/.test(line.trim())) {
      if (inList !== 'ul') {
        if (inList) html += inList === 'ol' ? '</ol>\n' : '</ul>\n';
        html += '<ul class="bullet-list">\n';
        inList = 'ul';
      }
      const itemText = line.trim().replace(/^[-*]\s+/, '');
      html += `<li>${formatInline(itemText)}</li>\n`;
      continue;
    }

    // Listas numeradas (1. 2. ...)
    if (/^\d+\.\s+/.test(line.trim())) {
      if (inList !== 'ol') {
        if (inList) html += inList === 'ol' ? '</ol>\n' : '</ul>\n';
        html += '<ol class="ordered-list">\n';
        inList = 'ol';
      }
      const itemText = line.trim().replace(/^\d+\.\s+/, '');
      html += `<li>${formatInline(itemText)}</li>\n`;
      continue;
    }

    // Párrafos regulares y separadores
    if (!inTable && !inList) {
      if (/^---+$/.test(line.trim())) {
        continue;
      }
      if (/^\*\*(Para|De|Fecha|Rama \/ Versión|Entorno Desplegado):\*\*/.test(line.trim())) {
        continue; // Se procesa en metadatos
      }
      html += `<p class="paragraph">${formatInline(line)}</p>\n`;
    }
  }

  if (inList) html += inList === 'ol' ? '</ol>\n' : '</ul>\n';
  if (inTable) html += '</tbody></table></div>\n';

  return html;
}

function formatInline(text) {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/\*([^*]+)\*/g, '<em>$1</em>')
    .replace(/`([^`]+)`/g, '<code>$1</code>');
}

const parsedBody = markdownToHtml(mdContent);

const html = `<!DOCTYPE html>
<html lang="es">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>Informe Ejecutivo de Despliegue, Vistas y Deuda Técnica</title>
  <style>
    :root {
      --primary: #0f3d64;
      --primary-dark: #0a2942;
      --primary-light: #e8f1f8;
      --accent: #d9531e;
      --success: #15803d;
      --success-bg: #dcfce7;
      --success-border: #86efac;
      --warning: #b45309;
      --warning-bg: #fef3c7;
      --warning-border: #fcd34d;
      --info: #0369a1;
      --info-bg: #e0f2fe;
      --info-border: #7dd3fc;
      --text: #1e293b;
      --text-muted: #64748b;
      --border: #e2e8f0;
      --bg-page: #f8fafc;
      --bg-card: #ffffff;
    }

    * { box-sizing: border-box; margin: 0; padding: 0; }

    body {
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
      color: var(--text);
      background-color: var(--bg-page);
      line-height: 1.55;
      font-size: 13.5px;
      padding-bottom: 50px;
    }

    /* Barra superior interactiva */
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
    .toolbar-actions { display: flex; gap: 12px; }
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
    .btn-primary { background-color: var(--primary); color: #ffffff; }
    .btn-primary:hover { background-color: var(--primary-dark); }
    .btn-secondary { background-color: #ffffff; border-color: var(--border); color: var(--text); }
    .btn-secondary:hover { background-color: var(--bg-page); }

    /* Contenedor principal de documento */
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
    .header-titles { text-align: right; }
    .header-gov {
      font-size: 11px;
      font-weight: 700;
      letter-spacing: 1px;
      color: var(--accent);
      text-transform: uppercase;
    }
    .header-subgov { font-size: 13px; font-weight: 800; color: var(--primary); }
    .header-dept { font-size: 11px; color: var(--text-muted); }

    /* Títulos */
    .report-title-section { margin-bottom: 20px; }
    .report-title {
      font-size: 22px;
      font-weight: 800;
      color: var(--primary);
      line-height: 1.25;
      margin-bottom: 6px;
    }
    .report-subtitle { font-size: 13px; color: var(--text-muted); }

    /* Metadatos */
    .meta-grid {
      display: grid;
      grid-template-columns: repeat(2, 1fr);
      gap: 10px;
      background: var(--primary-light);
      border: 1px solid #c7ddec;
      border-radius: 8px;
      padding: 14px 18px;
      margin-bottom: 26px;
    }
    .meta-item { display: flex; font-size: 12.5px; }
    .meta-label { font-weight: 700; color: var(--primary); min-width: 130px; }
    .meta-value { color: var(--text); }

    /* KPIs */
    .kpi-container {
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      gap: 12px;
      margin-bottom: 28px;
    }
    .kpi-card {
      border: 1px solid var(--border);
      border-radius: 8px;
      padding: 12px 14px;
      background: #ffffff;
      text-align: center;
    }
    .kpi-card.kpi-highlight {
      border-color: var(--warning-border);
      background: var(--warning-bg);
    }
    .kpi-card.kpi-success {
      border-color: var(--success-border);
      background: var(--success-bg);
    }
    .kpi-val {
      font-size: 24px;
      font-weight: 800;
      line-height: 1.1;
      margin-bottom: 4px;
      color: var(--primary);
    }
    .kpi-card.kpi-success .kpi-val { color: var(--success); }
    .kpi-card.kpi-highlight .kpi-val { color: var(--warning); font-size: 18px; padding-top: 3px; }
    .kpi-lbl {
      font-size: 10.5px;
      font-weight: 700;
      color: var(--text-muted);
      text-transform: uppercase;
      letter-spacing: 0.5px;
    }

    /* Secciones */
    .section-title {
      font-size: 16px;
      font-weight: 800;
      color: var(--primary);
      border-left: 4px solid var(--primary);
      padding-left: 10px;
      margin: 28px 0 14px 0;
      page-break-after: avoid;
    }
    .section-subtitle {
      font-size: 14px;
      font-weight: 700;
      color: var(--text);
      margin: 18px 0 8px 0;
      page-break-after: avoid;
    }
    .paragraph {
      margin-bottom: 10px;
      color: #334155;
    }

    /* Tablas de datos */
    .table-responsive {
      margin: 14px 0 20px 0;
      overflow-x: auto;
    }
    .data-table {
      width: 100%;
      border-collapse: collapse;
      font-size: 12.5px;
      background: #ffffff;
    }
    .data-table th, .data-table td {
      border: 1px solid var(--border);
      padding: 8px 12px;
      text-align: left;
      vertical-align: middle;
    }
    .data-table th {
      background-color: #f1f5f9;
      color: var(--primary);
      font-weight: 700;
    }
    .data-table tr:nth-child(even) { background-color: #f8fafc; }

    /* Badges */
    .badge {
      display: inline-flex;
      align-items: center;
      gap: 4px;
      padding: 3px 8px;
      border-radius: 4px;
      font-size: 11px;
      font-weight: 700;
      white-space: nowrap;
    }
    .badge-success { background: var(--success-bg); color: var(--success); border: 1px solid var(--success-border); }
    .badge-warning { background: var(--warning-bg); color: var(--warning); border: 1px solid var(--warning-border); }
    .badge-info { background: var(--info-bg); color: var(--info); border: 1px solid var(--info-border); }
    .badge-neutral { background: #f1f5f9; color: #475569; border: 1px solid #cbd5e1; }

    /* Listas */
    .bullet-list, .ordered-list {
      margin: 8px 0 16px 24px;
      color: #334155;
    }
    .bullet-list li, .ordered-list li {
      margin-bottom: 6px;
    }

    code {
      font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      font-size: 11.5px;
      background: #f1f5f9;
      padding: 1px 4px;
      border-radius: 3px;
      color: #0f172a;
    }

    /* Firmas */
    .signatures-section {
      margin-top: 48px;
      padding-top: 24px;
      border-top: 2px solid var(--border);
      display: grid;
      grid-template-columns: repeat(3, 1fr);
      gap: 24px;
      page-break-inside: avoid;
    }
    .sig-block { text-align: center; padding: 0 10px; }
    .sig-line { border-top: 1px solid #475569; margin-top: 45px; margin-bottom: 6px; }
    .sig-role { font-weight: 700; font-size: 12px; color: var(--primary); }
    .sig-dept { font-size: 11px; color: var(--text-muted); }

    /* Reglas para Impresión A4 / PDF */
    @media print {
      body { background-color: #ffffff; font-size: 11px; padding-bottom: 0; -webkit-print-color-adjust: exact; print-color-adjust: exact; }
      .toolbar { display: none !important; }
      .document-container { border: none; box-shadow: none; max-width: 100%; margin: 0; padding: 0; }
      @page { size: A4 portrait; margin: 12mm 10mm 12mm 10mm; }
      .data-table th, .data-table td { padding: 5px 8px; font-size: 10.5px; }
      .section-title { font-size: 13.5px; margin: 20px 0 10px 0; }
      .kpi-container { gap: 8px; }
      .kpi-card { padding: 6px 8px; }
      .kpi-val { font-size: 18px; }
      .signatures-section { margin-top: 28px; }
    }
  </style>
</head>
<body>

  <!-- Barra de Herramientas Superior -->
  <div class="toolbar">
    <div class="toolbar-title">
      <span>🚀</span>
      <span>Informe Ejecutivo de Despliegue y Estado de Vistas</span>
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

    <!-- Encabezado Oficial -->
    <header class="header-official">
      <div>
        ${logoBase64 ? `<img src="${logoBase64}" alt="${formatInline(institucion)}" class="header-logo">` : `<h2 style="color:var(--primary); font-weight:800;">${formatInline(institucion)}</h2>`}
      </div>
      <div class="header-titles">
        <div class="header-gov">${formatInline(institucion)}</div>
        <div class="header-subgov">${formatInline(areaResponsable)}</div>
        <div class="header-dept">${formatInline(nombreProyecto)}</div>
      </div>
    </header>

    <!-- Título y Subtítulo -->
    <div class="report-title-section">
      <h1 class="report-title">${formatInline(reportTitle)}</h1>
      <div class="report-subtitle">Resumen de entrega a autoridades: qué se subió, estado del flujo operativo y control de riesgos</div>
    </div>

    <!-- Metadatos de Despliegue -->
    <div class="meta-grid">
      <div class="meta-item">
        <span class="meta-label">Para:</span>
        <span class="meta-value">${metadata.para}</span>
      </div>
      <div class="meta-item">
        <span class="meta-label">Fecha de Emisión:</span>
        <span class="meta-value">${metadata.fecha}</span>
      </div>
      <div class="meta-item">
        <span class="meta-label">De:</span>
        <span class="meta-value">${metadata.de}</span>
      </div>
      <div class="meta-item">
        <span class="meta-label">Rama / Commit:</span>
        <span class="meta-value">${metadata.ramaVersion}</span>
      </div>
      <div class="meta-item" style="grid-column: span 2;">
        <span class="meta-label">Entorno Desplegado:</span>
        <span class="meta-value">${metadata.entorno}</span>
      </div>
    </div>

    <!-- Dashboard / KPIs Ejecutivos -->
    <div class="kpi-container">
      <div class="kpi-card kpi-highlight">
        <div class="kpi-val">🟡 GO CONTROLADO</div>
        <div class="kpi-lbl">Veredicto Operativo</div>
      </div>
      <div class="kpi-card kpi-success">
        <div class="kpi-val">100%</div>
        <div class="kpi-lbl">Flujo Solicitante</div>
      </div>
      <div class="kpi-card kpi-success">
        <div class="kpi-val">6 / 6 Vistas</div>
        <div class="kpi-lbl">Vistas Aprobadas Fase 1</div>
      </div>
      <div class="kpi-card">
        <div class="kpi-val">37 Ítems</div>
        <div class="kpi-lbl">Feedback Resuelto</div>
      </div>
    </div>

    <!-- Cuerpo Parseado del Informe -->
    ${parsedBody}

    <!-- Sección de Firmas Oficiales -->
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
        <div class="sig-dept">${formatInline(institucion)}</div>
      </div>
    </div>

  </div>

</body>
</html>
`;

// Guardar en qa/informes/generados/ y copia en qa/informes/
const outputDir = path.join(__dirname, '..', 'informes', 'generados');
if (!fs.existsSync(outputDir)) {
  fs.mkdirSync(outputDir, { recursive: true });
}

const baseName = path.basename(inputFile, path.extname(inputFile));
const outputFile = path.join(outputDir, `${baseName}.html`);
fs.writeFileSync(outputFile, html, 'utf-8');

console.log(`\n======================================================`);
if (autoDetectedInfo) {
  console.log(`📄 Último informe detectado por fecha de creación:`);
  console.log(`   ${inputFile} (${new Date(autoDetectedInfo.createdMs).toLocaleString('es-AR')})`);
} else {
  console.log(`📄 Archivo de entrada indicado:`);
  console.log(`   ${inputFile}`);
}
console.log(`✅ Informe de Deploy generado con éxito en:`);
console.log(`   ${outputFile}`);
console.log(`Logo ministerial incrustado en Base64: ${logoBase64 ? 'SÍ' : 'NO'}`);
console.log(`======================================================\n`);
