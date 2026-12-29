/**
 * Tarjeta Maestra de Checklists (genérica).
 * Lee los checklists de cada compuerta (qa/caja-blanca/checklists, qa/nfr-caja-negra/checklists),
 * qa/scripts/qa.config.json y qa/informes/metricas-complejidad.json
 * y genera un HTML interactivo e imprimible (A4) con membrete institucional por compuerta.
 *
 * Uso (desde la raíz del repositorio):
 *   node qa/scripts/generar-tarjetas-checklists.js                (ambas compuertas)
 *   node qa/scripts/generar-tarjetas-checklists.js --gate=blanca  (solo Gate 1)
 *   node qa/scripts/generar-tarjetas-checklists.js --gate=nfr     (solo Gate 2)
 *   Opcional: --sin-metricas (no re-ejecuta analizar-complejidad.js)
 */

const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

const QA_DIR = path.resolve(__dirname, '..');
const ROOT_DIR = path.resolve(QA_DIR, '..');
const { gatesDesdeArgs } = require('./gates');
const GATES_SEL = gatesDesdeArgs(process.argv, 'todas');
const GATE = GATES_SEL[0];
const CHECKLISTS_DIR = GATE.dir;
const OUTPUT_DIR = path.join(QA_DIR, 'informes', 'generados');
const CONFIG_PATH = path.join(__dirname, 'qa.config.json');
const ANALIZAR_SCRIPT = path.join(__dirname, 'analizar-complejidad.js');
const METRICAS_PATH = path.join(QA_DIR, 'informes', 'metricas-complejidad.json');
const REGISTRO_PATH = path.join(QA_DIR, 'deuda-tecnica', 'registro.md');

// Refrescar métricas automáticamente salvo que se indique --sin-metricas
if (!process.argv.includes('--sin-metricas') && fs.existsSync(ANALIZAR_SCRIPT) && fs.existsSync(CONFIG_PATH)) {
  try {
    execFileSync(process.execPath, [ANALIZAR_SCRIPT], { stdio: 'ignore' });
  } catch {
    // Si falla el refresco automático, continúa con el último metricas-complejidad.json disponible
  }
}

// Con varias compuertas: una ejecución hija por compuerta (las métricas ya se refrescaron arriba)
if (GATES_SEL.length > 1) {
  for (const g of GATES_SEL) {
    execFileSync(process.execPath, [__filename, `--gate=${g.id}`, '--sin-metricas'], { stdio: 'inherit' });
  }
  process.exit(0);
}

const config = fs.existsSync(CONFIG_PATH) ? JSON.parse(fs.readFileSync(CONFIG_PATH, 'utf-8')) : {};
const metricas = GATE.id === 'blanca' && fs.existsSync(METRICAS_PATH) ? JSON.parse(fs.readFileSync(METRICAS_PATH, 'utf-8')) : null;
const PROYECTO = config.proyecto || 'Proyecto';
const INSTITUCION = config.institucion || 'Gobierno de San Juan — Ministerio de Educación';
const AREA = config.area || 'Área de Sistemas';

function resolverLogo(rutaConfig) {
  const candidatos = [
    rutaConfig ? path.resolve(ROOT_DIR, rutaConfig) : null,
    path.join(QA_DIR, 'logo.png'),
    path.join(QA_DIR, 'logoMinisterio.png')
  ].filter(Boolean);
  const encontrado = candidatos.find(p => fs.existsSync(p));
  if (!encontrado) return '';
  const ext = path.extname(encontrado).toLowerCase();
  const mime = ext === '.svg' ? 'image/svg+xml' : ext === '.jpg' || ext === '.jpeg' ? 'image/jpeg' : ext === '.webp' ? 'image/webp' : 'image/png';
  return `data:${mime};base64,${fs.readFileSync(encontrado).toString('base64')}`;
}

fs.mkdirSync(OUTPUT_DIR, { recursive: true });
const logoBase64 = resolverLogo(config.logo);

const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const inline = s => esc(s).replace(/`([^`]+)`/g, '<code>$1</code>').replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');

// ---------------- Checklists ----------------
let totalItems = 0;
let checkedItems = 0;
const categorias = fs.readdirSync(CHECKLISTS_DIR).filter(f => /\.md$/i.test(f) && !/^readme\.md$/i.test(f)).sort().map((file, index) => {
  const lineas = fs.readFileSync(path.join(CHECKLISTS_DIR, file), 'utf-8').split(/\r?\n/);
  let titulo = file.replace(/\.md$/i, '');
  let noAplica = null;
  const items = [];
  let seccion = '';
  let ultimo = null;
  for (const raw of lineas) {
    const line = raw.trim();
    const sub = line.match(/^[-*]\s*(Severidad|Evidencia|Estado):\s*(.*)$/i);
    if (sub && ultimo) {
      const k = sub[1].toLowerCase();
      const v = sub[2].trim();
      if (k === 'severidad') ultimo.severidad = v;
      else if (k === 'evidencia') ultimo.evidencia = v;
      else { ultimo.detalleEstado = v; ultimo.estado = ['Sin verificar', 'Verificado', 'Reportado', 'Bloqueado', 'Riesgo aceptado'].find(e => v.toLowerCase().startsWith(e.toLowerCase())) || v; }
    } else if (line.startsWith('# ')) titulo = line.slice(2).trim();
    else if (/^#{2,3}\s/.test(line)) seccion = line.replace(/^#{2,3}\s/, '').trim();
    else if (/^>\s*No aplica/i.test(line)) noAplica = line.replace(/^>\s*/, '');
    else if (/^- \[[ xX]\]/.test(line)) {
      const checked = /^- \[[xX]\]/.test(line);
      let texto = line.replace(/^- \[[ xX]\]\s*/, '');
      let negrita = '';
      const m = texto.match(/^\*\*(.+?)\*\*:?\s*(.*)$/);
      if (m) { negrita = m[1]; texto = m[2]; }
      totalItems++; if (checked) checkedItems++;
      ultimo = { id: `chk_${index}_${items.length}`, checked, negrita, texto, seccion, severidad: '', evidencia: '', estado: '', detalleEstado: '' };
      items.push(ultimo);
    }
  }
  return { file, titulo, items, noAplica };
});

// Estados, evidencia y severidad (Gate 2 exige evidencia para tildar)
const cuentaEstado = { reportado: 0, bloqueado: 0, riesgo: 0 };
let sinEvidencia = 0;
categorias.forEach(c => c.items.forEach(i => {
  const e = (i.estado || '').toLowerCase();
  if (e.startsWith('reportado')) cuentaEstado.reportado++;
  else if (e.startsWith('bloqueado')) cuentaEstado.bloqueado++;
  else if (e.startsWith('riesgo')) cuentaEstado.riesgo++;
  i.sinEvidencia = GATE.exigeEvidencia && i.checked && !i.evidencia;
  if (i.sinEvidencia) sinEvidencia++;
}));

const pct = (a, b) => (b ? ((a / b) * 100).toFixed(1) : '0.0');
const percent = pct(checkedItems, totalItems);
const today = new Date().toISOString().split('T')[0];

// ---------------- Métricas ----------------
const catsMetricas = metricas ? metricas.categorias : [];
const sobreUmbralTotal = catsMetricas.reduce((a, c) => a + c.resumen.sobreUmbral, 0);
const accesoDatosTotal = catsMetricas.reduce((a, c) => a + c.resumen.accesoDatos, 0);
const ver = metricas && metricas.versiones;
const doc = metricas && metricas.documentacion;

function alertaContextual(file) {
  const partes = [];
  catsMetricas.filter(c => c.checklist && file.startsWith(c.checklist.split('-')[0] + '-') && c.checklist === file).forEach(c => {
    const sobre = c.archivos.filter(a => a.lineas > c.umbralAdvertencia);
    const datos = c.archivos.filter(a => a.accesoDatos.length);
    if (sobre.length) partes.push(`<strong>${sobre.length} archivo(s) de "${esc(c.nombre)}" superan ${c.umbralAdvertencia} líneas:</strong> ${sobre.slice(0, 8).map(a => `<code>${esc(a.nombre)} (${a.lineas})</code>`).join(', ')}${sobre.length > 8 ? '…' : ''}`);
    if (datos.length) partes.push(`<strong>${datos.length} con acceso directo a datos:</strong> ${datos.map(a => `<code>${esc(a.nombre)}</code>`).join(', ')}`);
  });
  if (file.startsWith('09-') && ver) {
    if (ver.porcentajeConvencional < 80) partes.push(`<strong>Convención de commits:</strong> ${ver.porcentajeConvencional}% en los últimos ${ver.commitsAnalizados} commits.`);
    if (!ver.tags) partes.push('<strong>Sin tags de versión</strong> en el repositorio.');
  }
  if (file.startsWith('10-') && doc && doc.commitsDeCodigoSinActualizarDocs) {
    partes.push(`<strong>${doc.commitsDeCodigoSinActualizarDocs} commits de código</strong> desde la última actualización de documentación (${doc.ultimaActualizacionDocs || 'nunca'}).`);
  }
  return partes.length ? `<div class="card-warning-banner">⚠️ ${partes.join('<br>')}</div>` : '';
}

const SEV_CLASE = { 'crítica': 'sev-crit', critica: 'sev-crit', alta: 'sev-alta', media: 'sev-media', baja: 'sev-baja' };

function leerHallazgosAbiertos(gateId) {
  if (!fs.existsSync(REGISTRO_PATH)) return [];
  const lineas = fs.readFileSync(REGISTRO_PATH, 'utf-8').split(/\r?\n/);
  const out = [];
  for (const raw of lineas) {
    const line = raw.trim();
    if (!/^\|\s*AUD-\d+/i.test(line)) continue;
    const cols = line.split('|').slice(1, -1).map(c => c.trim());
    let id = '', sev = '', gate = '', checklist = '', area = '', titulo = '', estado = '', tarea = '';
    if (cols.length >= 11) {
      [id, sev, gate, checklist, area, titulo, , , estado, , tarea] = cols;
    } else if (cols.length >= 9) {
      [id, sev, area, titulo, , , estado, , tarea] = cols;
      gate = '1';
    } else {
      continue;
    }
    if (!titulo) continue;
    if (/^resuelto$/i.test(estado)) continue;
    const chkLimpio = checklist.replace(/`/g, '').trim();
    const numChk = (chkLimpio.match(/^(\d{2})-/) || [])[1];
    const esNfr = gate === '2' || (numChk && Number(numChk) >= 11);
    const pertenece = gateId === 'nfr' ? esNfr : !esNfr;
    if (!pertenece) continue;
    out.push({ id, sev, checklist: chkLimpio || '—', area, titulo, estado: estado || 'Abierto', tarea });
  }
  return out;
}

const hallazgosAbiertos = leerHallazgosAbiertos(GATE.id);
const hallazgosHtml = hallazgosAbiertos.length ? `
  <div class="deuda-section">
    <details open>
      <summary class="deuda-summary">📌 Hallazgos abiertos en registro de deuda (${hallazgosAbiertos.length}) — se cierran en <code>qa/deuda-tecnica/registro.md</code></summary>
      <table class="loc-table">
        <thead><tr><th>ID</th><th>Sev.</th><th>Checklist</th><th>Hallazgo / Acción sugerida</th><th>Estado</th></tr></thead>
        <tbody>
        ${hallazgosAbiertos.map(h => `<tr>
          <td style="font-weight:800;font-family:monospace;white-space:nowrap">${esc(h.id)}</td>
          <td><span class="tag ${SEV_CLASE[(h.sev || '').toLowerCase()] || ''}">${esc(h.sev || '—')}</span></td>
          <td><code>${esc(h.checklist)}</code></td>
          <td><strong>${inline(h.titulo)}</strong>${h.tarea ? `<br><span class="table-subtext">${inline(h.tarea)}</span>` : ''}</td>
          <td><span class="tag tag-estado">${esc(h.estado)}</span></td>
        </tr>`).join('')}
        </tbody>
      </table>
    </details>
  </div>` : '';

function metaItem(i) {
  const partes = [];
  if (i.severidad) partes.push(`<span class="tag ${SEV_CLASE[i.severidad.toLowerCase()] || ''}">${esc(i.severidad)}</span>`);
  if (i.estado && !/^sin verificar$/i.test(i.estado) && !(i.checked && /^verificado$/i.test(i.estado))) partes.push(`<span class="tag tag-estado">${esc(i.detalleEstado || i.estado)}</span>`);
  if (i.evidencia) partes.push(`<span class="tag tag-evid">📎 ${esc(i.evidencia)}</span>`);
  if (i.sinEvidencia) partes.push('<span class="tag sev-crit">⚠ Tildado sin evidencia</span>');
  return partes.length ? `<div class="item-meta">${partes.join(' ')}</div>` : '';
}
const kpiExtra = GATE.id === 'blanca'
  ? `<div class="kpi-card k-r"><div class="kpi-number">${sobreUmbralTotal}</div><div class="kpi-label">Archivos sobre umbral${accesoDatosTotal ? ` · ${accesoDatosTotal} acc. datos` : ''}</div></div>`
  : `<div class="kpi-card k-r"><div class="kpi-number">${cuentaEstado.reportado}</div><div class="kpi-label">Reportados · ${cuentaEstado.bloqueado} bloq. · ${sinEvidencia} sin evid.</div></div>`;

let cardsHtml = '';
categorias.forEach((cat, catIdx) => {
  const done = cat.items.filter(i => i.checked).length;
  const p = cat.items.length ? Math.round((done / cat.items.length) * 100) : 0;
  let seccionActual = null;
  let itemsHtml = '';
  cat.items.forEach(item => {
    if (item.seccion && item.seccion !== seccionActual) {
      seccionActual = item.seccion;
      itemsHtml += `<div class="item-section">${inline(item.seccion)}</div>`;
    }
    itemsHtml += `
      <label class="checklist-item ${item.checked ? 'item-checked' : ''}" id="label_${item.id}">
        <input type="checkbox" class="chk-item" data-cat="${catIdx}" id="${item.id}" ${item.checked ? 'checked' : ''} onchange="toggleItem('${item.id}', ${catIdx})">
        <div class="item-content">${item.negrita ? `<span class="item-bold">${inline(item.negrita)}</span>` : ''}<span>${inline(item.texto)}</span>${metaItem(item)}</div>
      </label>`;
  });
  cardsHtml += `
  <div class="card-area">
    <div class="card-header">
      <div class="card-title-group"><span class="card-badge-num">${String(catIdx + 1).padStart(2, '0')}</span><h2 class="card-title">${inline(cat.titulo)}</h2></div>
      <div class="card-progress-wrap"><span class="card-counter" id="counter_${catIdx}">${done} / ${cat.items.length}</span>
        <div class="mini-progress-bar"><div class="mini-progress-fill" id="progress_${catIdx}" style="width:${p}%"></div></div></div>
    </div>
    ${alertaContextual(cat.file)}
    ${cat.noAplica ? `<div class="card-na">${inline(cat.noAplica)}</div>` : ''}
    <div class="checklist-items">${itemsHtml}</div>
  </div>`;
});

// ---------------- Sección de complejidad ----------------
const BADGE = { critico: ['badge-danger', '🔴 Crítico'], 'sobre-umbral': ['badge-warning', '🟡 Sobre umbral'], moderado: ['badge-info', '🔵 Moderado'], optimo: ['badge-success', '🟢 Óptimo'] };
let complejidadHtml = '';
if (metricas) {
  const tarjetas = catsMetricas.map(c => `
      <div class="mini-alert-card ${c.resumen.sobreUmbral || c.resumen.accesoDatos ? 'alert-danger' : ''}">
        <h4>${esc(c.nombre)}: ${c.resumen.sobreUmbral} sobre umbral (${c.umbralAdvertencia} lín)</h4>
        <p>${c.resumen.total} archivos analizados · ${c.resumen.criticos} críticos${c.resumen.accesoDatos ? ` · <strong>${c.resumen.accesoDatos} con acceso directo a datos</strong>` : ''}.<br>${c.resumen.sobreUmbral ? `<strong>Acción:</strong> ${esc(c.accion)}` : 'Dentro de los límites.'}</p>
      </div>`).join('');
  const tablas = catsMetricas.map((c, i) => `
      <details ${i === 0 ? 'open' : ''} style="margin-bottom:14px;">
        <summary class="det-summary">▶ ${esc(c.nombre)} — umbral ${c.umbralAdvertencia} lín / crítico ${c.umbralCritico} lín</summary>
        <table class="loc-table"><thead><tr><th>Archivo</th><th style="text-align:right">Líneas</th><th>Estado</th><th>Acceso a datos</th></tr></thead><tbody>
        ${c.archivos.slice(0, 25).map(a => `<tr><td><strong>${esc(a.nombre)}</strong><br><span class="table-subtext">${esc(a.ruta)}</span></td>
          <td style="text-align:right;font-weight:800;font-family:monospace">${a.lineas}</td>
          <td><span class="table-badge ${BADGE[a.estado][0]}">${BADGE[a.estado][1]}</span></td>
          <td>${a.accesoDatos.length ? a.accesoDatos.map(d => `<span class="table-badge badge-danger">L${d.linea}</span>`).join(' ') : '—'}</td></tr>`).join('')}
        </tbody></table>
      </details>`).join('');
  const extra = [];
  if (ver) extra.push(`🗂️ <strong>Versiones:</strong> ${ver.porcentajeConvencional}% commits convencionales · ${ver.tags} tags${ver.ultimoTag ? ` (último ${esc(ver.ultimoTag)})` : ''} · commit <code>${esc(ver.commitActual)}</code>`);
  if (doc) extra.push(`📚 <strong>Documentación:</strong> última actualización ${esc(doc.ultimaActualizacionDocs || 'nunca')} · ${doc.commitsDeCodigoSinActualizarDocs ?? '—'} commits de código desde entonces`);
  complejidadHtml = `
    <div class="complexity-alert-section">
      <div class="alert-header"><div class="alert-title-wrap"><span style="font-size:20px">🔬</span><h3>Diagnóstico de código: tamaños, acceso a datos, versiones y documentación</h3></div>
      <span class="alert-badge">Medición ${esc(metricas.generado.slice(0, 10))}</span></div>
      <div class="alert-cards-grid">${tarjetas}</div>
      ${extra.length ? `<div class="extra-metrics">${extra.join('<br>')}</div>` : ''}
      ${tablas}
    </div>`;
}

const html = `<!DOCTYPE html>
<html lang="es"><head><meta charset="UTF-8"><meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>Tarjeta Maestra QA — ${esc(PROYECTO)}</title>
<style>
:root{--o:#FF8200;--od:#D46900;--d:#1D252D;--g:#4A5568;--l:#F8FAFC;--b:#E2E8F0;--s:#10B981;--r:#EF4444;--bl:#2563EB}
*{box-sizing:border-box;margin:0;padding:0}
body{font-family:-apple-system,BlinkMacSystemFont,"Segoe UI",Roboto,Arial,sans-serif;background:#F1F5F9;color:var(--d);line-height:1.5;padding-bottom:60px}
.top-action-bar{position:sticky;top:0;z-index:1000;background:rgba(29,37,45,.96);color:#fff;padding:12px 24px;display:flex;justify-content:space-between;align-items:center;border-bottom:3px solid var(--o)}
.bar-brand{font-size:14px;font-weight:700;display:flex;gap:10px;align-items:center}.bar-badge{background:var(--o);padding:3px 8px;border-radius:4px;font-size:11px;font-weight:800;text-transform:uppercase}
.btn{padding:8px 14px;border-radius:6px;font-size:13px;font-weight:600;cursor:pointer;border:none;margin-left:8px}.btn-primary{background:var(--o);color:#fff}.btn-secondary{background:rgba(255,255,255,.15);color:#fff}
.sheet{max-width:1060px;margin:30px auto;background:#fff;border-radius:12px;padding:40px;border:1px solid var(--b);box-shadow:0 4px 20px rgba(0,0,0,.06)}
.official-header{display:flex;justify-content:space-between;align-items:center;border-bottom:2px solid var(--d);padding-bottom:20px;margin-bottom:24px}
.inst{font-size:13px;font-weight:800;text-transform:uppercase;color:var(--g)}.main-title{font-size:24px;font-weight:900;margin-top:4px}.subtitle{font-size:13px;color:var(--o);font-weight:700}.logo{height:75px}
.meta-grid{display:grid;grid-template-columns:repeat(4,1fr);gap:12px;background:var(--l);padding:16px;border-radius:8px;border:1px solid var(--b);margin-bottom:24px}
.meta-label{font-size:11px;font-weight:700;text-transform:uppercase;color:var(--g)}.meta-val{font-size:13px;font-weight:700}
.kpi-row{display:grid;grid-template-columns:repeat(5,1fr);gap:14px;margin-bottom:24px}
.kpi-card{border:1px solid var(--b);border-radius:8px;padding:14px;text-align:center;border-top:4px solid var(--g)}.k-o{border-top-color:var(--o)}.k-g{border-top-color:var(--s)}.k-r{border-top-color:var(--r)}.k-b{border-top-color:var(--bl)}
.kpi-number{font-size:26px;font-weight:900}.kpi-label{font-size:11px;font-weight:700;text-transform:uppercase;color:var(--g)}
.progress-section{background:var(--l);border:1px solid var(--b);border-radius:8px;padding:16px 20px;margin-bottom:28px}.progress-info{display:flex;justify-content:space-between;font-size:13px;font-weight:700;margin-bottom:8px}
.progress-bg{height:12px;background:#E2E8F0;border-radius:6px;overflow:hidden}.progress-fill{height:100%;background:linear-gradient(90deg,var(--o),var(--s));transition:width .3s}
.complexity-alert-section{background:#FFFDF5;border:2px solid #FCD34D;border-radius:10px;padding:24px;margin-bottom:34px}
.alert-header{display:flex;justify-content:space-between;align-items:center;border-bottom:1px solid #FDE68A;padding-bottom:14px;margin-bottom:18px}.alert-title-wrap{display:flex;gap:10px;align-items:center}.alert-title-wrap h3{font-size:17px;font-weight:800;color:#92400E}
.alert-badge{background:#FEF3C7;color:#B45309;font-size:11px;font-weight:800;padding:3px 8px;border-radius:4px}
.alert-cards-grid{display:grid;grid-template-columns:1fr 1fr;gap:16px;margin-bottom:16px}.mini-alert-card{background:#fff;border:1px solid #FDE68A;border-radius:8px;padding:14px;border-left:5px solid #F59E0B}
.mini-alert-card.alert-danger{border-left-color:var(--r);background:#FEF2F2;border-color:#FECACA}.mini-alert-card h4{font-size:14px;font-weight:800;margin-bottom:6px}.mini-alert-card p{font-size:12px;color:#475569}
.extra-metrics{font-size:12px;background:#fff;border:1px solid #FDE68A;border-radius:8px;padding:10px 14px;margin-bottom:16px}
.det-summary{font-size:13px;font-weight:800;cursor:pointer;padding:4px 0}
.loc-table{width:100%;border-collapse:collapse;font-size:12px;background:#fff;margin-top:10px;border:1px solid var(--b)}.loc-table th{background:var(--l);padding:8px 12px;text-align:left;font-size:11px;text-transform:uppercase;color:#475569}.loc-table td{padding:8px 12px;border-top:1px solid #F1F5F9}
.table-subtext{font-size:10px;color:#94A3B8}.table-badge{display:inline-block;padding:2px 8px;border-radius:4px;font-size:10px;font-weight:800;white-space:nowrap}
.badge-danger{background:#FEE2E2;color:#991B1B}.badge-warning{background:#FEF3C7;color:#92400E}.badge-info{background:#E0E7FF;color:#3730A3}.badge-success{background:#D1FAE5;color:#065F46}
.filter-bar{display:flex;gap:10px;margin-bottom:24px;padding-bottom:12px;border-bottom:1px solid var(--b)}.filter-btn{padding:6px 12px;border-radius:20px;font-size:12px;font-weight:700;cursor:pointer;border:1px solid var(--b);background:#fff;color:var(--g)}.filter-btn.active{background:var(--d);color:#fff}
.card-area{border:1px solid var(--b);border-radius:10px;margin-bottom:24px;overflow:hidden;page-break-inside:avoid}
.card-header{background:var(--l);padding:14px 20px;border-bottom:1px solid var(--b);display:flex;justify-content:space-between;align-items:center}.card-title-group{display:flex;gap:12px;align-items:center}
.card-badge-num{background:var(--d);color:#fff;font-size:11px;font-weight:800;padding:3px 8px;border-radius:6px}.card-title{font-size:16px;font-weight:800}
.card-progress-wrap{display:flex;gap:10px;align-items:center}.card-counter{font-size:12px;font-weight:800;color:var(--g)}.mini-progress-bar{width:70px;height:6px;background:#E2E8F0;border-radius:3px;overflow:hidden}.mini-progress-fill{height:100%;background:var(--o)}
.card-warning-banner{padding:10px 20px;background:#FEF2F2;border-bottom:1px solid #FECACA;font-size:12px;color:#991B1B}.card-na{padding:12px 20px;font-size:13px;color:var(--g);font-style:italic}
.item-section{padding:10px 20px 4px;font-size:11px;font-weight:800;text-transform:uppercase;color:var(--o)}
.checklist-item{display:flex;gap:14px;padding:11px 20px;border-bottom:1px solid #F1F5F9;cursor:pointer}.checklist-item:hover{background:var(--l)}
.chk-item{margin-top:3px;width:17px;height:17px;accent-color:var(--o)}.item-content{flex:1;font-size:13px;color:#334155}.item-bold{font-weight:800;color:var(--d);margin-right:6px}.item-bold::after{content:" —";color:var(--o)}
.item-checked .item-content{color:#64748B}.item-checked .item-bold{color:var(--s)}
code{background:#F1F5F9;padding:1px 5px;border-radius:4px;font-size:12px}
.item-meta{margin-top:4px;display:flex;flex-wrap:wrap;gap:4px}.tag{font-size:10px;font-weight:700;padding:1px 7px;border-radius:10px;background:#F1F5F9;color:#475569}.sev-crit{background:#FEE2E2;color:#B91C1C}.sev-alta{background:#FFEDD5;color:#C2410C}.sev-media{background:#FEF9C3;color:#A16207}.sev-baja{background:#DCFCE7;color:#15803D}.tag-estado{background:#E0E7FF;color:#3730A3}.tag-evid{background:#ECFEFF;color:#0E7490}
.deuda-section{background:#FEF2F2;border:2px solid #FCA5A5;border-radius:10px;padding:18px 22px;margin-bottom:28px}.deuda-summary{font-size:14px;font-weight:800;color:#991B1B;cursor:pointer}
.signature-grid{display:grid;grid-template-columns:repeat(3,1fr);gap:24px;margin-top:40px;padding-top:30px;border-top:1px solid var(--b);page-break-inside:avoid}.sig-box{text-align:center}.sig-line{border-top:1px solid #94A3B8;width:80%;margin:0 auto 8px}.sig-title{font-size:12px;font-weight:800}.sig-sub{font-size:11px;color:var(--g)}
@media print{body{background:#fff;padding:0}.top-action-bar,.filter-bar{display:none!important}.sheet{box-shadow:none;border:none;padding:0;margin:0;max-width:100%}details{display:block}details>summary{list-style:none}}
</style></head><body>
<div class="top-action-bar">
  <div class="bar-brand"><span>${esc(INSTITUCION.split('—')[0].trim().toUpperCase())}</span><span class="bar-badge">${esc(GATE.corto)}</span><span style="font-size:12px;color:#94A3B8">| ${esc(PROYECTO)}</span></div>
  <div><button class="btn btn-secondary" onclick="copySummaryText()">📋 Copiar Resumen</button><button class="btn btn-primary" onclick="window.print()">🖨️ Imprimir / Guardar en PDF</button></div>
</div>
<div class="sheet">
  <div class="official-header"><div><div class="inst">${esc(INSTITUCION)}</div><div class="main-title">Tarjeta Maestra — ${esc(GATE.nombre)}</div><div class="subtitle">Matriz de verificación y criterios técnicos para despliegue</div></div>
    ${logoBase64 ? `<img src="${logoBase64}" class="logo" alt="Logo ${esc(PROYECTO)}">` : ''}</div>
  <div class="meta-grid">
    <div><div class="meta-label">Sistema</div><div class="meta-val">${esc(PROYECTO)}</div></div>
    <div><div class="meta-label">Fecha de emisión</div><div class="meta-val">${today}</div></div>
    <div><div class="meta-label">Destinatarios</div><div class="meta-val">Equipo de Desarrollo</div></div>
    <div><div class="meta-label">Commit</div><div class="meta-val">${ver ? esc(ver.commitActual) : '—'}</div></div>
  </div>
  <div class="kpi-row">
    <div class="kpi-card k-o"><div class="kpi-number">${totalItems}</div><div class="kpi-label">Puntos de control</div></div>
    <div class="kpi-card k-g"><div class="kpi-number" id="kpiChecked">${checkedItems}</div><div class="kpi-label">Cumplidos</div></div>
    <div class="kpi-card"><div class="kpi-number" id="kpiPending">${totalItems - checkedItems}</div><div class="kpi-label">Pendientes</div></div>
    ${kpiExtra}
    <div class="kpi-card k-b"><div class="kpi-number" id="kpiPercent">${percent}%</div><div class="kpi-label">Conformidad</div></div>
  </div>
  <div class="progress-section"><div class="progress-info"><span>Estado global de conformidad</span><span id="progressLabel">${percent}% completado</span></div>
    <div class="progress-bg"><div class="progress-fill" id="mainProgressBar" style="width:${percent}%"></div></div></div>
  ${complejidadHtml}
  ${hallazgosHtml}
  <div class="filter-bar">
    <button class="filter-btn active" onclick="applyFilter(event,'all')">Todos</button>
    <button class="filter-btn" onclick="applyFilter(event,'pending')">Pendientes</button>
    <button class="filter-btn" onclick="applyFilter(event,'checked')">Cumplidos</button>
  </div>
  ${cardsHtml}
  <div class="signature-grid">
    <div class="sig-box"><div class="sig-line"></div><div class="sig-title">Auditor QA / Control de Calidad</div><div class="sig-sub">${esc(AREA)}</div></div>
    <div class="sig-box"><div class="sig-line"></div><div class="sig-title">Líder Técnico</div><div class="sig-sub">Equipo de Desarrollo ${esc(PROYECTO)}</div></div>
    <div class="sig-box"><div class="sig-line"></div><div class="sig-title">Jefatura de Sistemas</div><div class="sig-sub">Aprobación final de despliegue</div></div>
  </div>
</div>
<script>
const total=${totalItems};let checked=${checkedItems};
function toggleItem(id,cat){
  const chk=document.getElementById(id);document.getElementById('label_'+id).classList.toggle('item-checked',chk.checked);
  checked+=chk.checked?1:-1;
  const boxes=document.querySelectorAll('.chk-item[data-cat="'+cat+'"]');let c=0;boxes.forEach(b=>{if(b.checked)c++});
  document.getElementById('counter_'+cat).innerText=c+' / '+boxes.length;
  document.getElementById('progress_'+cat).style.width=(boxes.length?Math.round(c/boxes.length*100):0)+'%';
  const p=(total?checked/total*100:0).toFixed(1);
  document.getElementById('kpiChecked').innerText=checked;document.getElementById('kpiPending').innerText=total-checked;
  document.getElementById('kpiPercent').innerText=p+'%';document.getElementById('progressLabel').innerText=p+'% completado';
  document.getElementById('mainProgressBar').style.width=p+'%';
}
function applyFilter(ev,mode){
  document.querySelectorAll('.filter-btn').forEach(b=>b.classList.remove('active'));ev.target.classList.add('active');
  document.querySelectorAll('.checklist-item').forEach(it=>{const c=it.querySelector('.chk-item').checked;
    it.style.display=mode==='all'||(mode==='checked'&&c)||(mode==='pending'&&!c)?'flex':'none';});
}
function copySummaryText(){
  const extra=${GATE.id === 'blanca'
    ? `"\\n• Archivos sobre umbral: ${sobreUmbralTotal}\\n• Accesos directos a datos en controladores: ${accesoDatosTotal}"`
    : `"\\n• Reportados: ${cuentaEstado.reportado}\\n• Bloqueados: ${cuentaEstado.bloqueado}\\n• Tildados sin evidencia: ${sinEvidencia}"`};
  const t="📋 [QA ${esc(PROYECTO)}] ${esc(GATE.corto)}\\n• Puntos de control: "+total+"\\n• Cumplidos: "+checked+"\\n• Pendientes: "+(total-checked)+
    extra+"\\n• Hallazgos AUD abiertos: ${hallazgosAbiertos.length}\\n• Conformidad: "+document.getElementById('kpiPercent').innerText+"\\nGenerado: ${today}";
  navigator.clipboard.writeText(t).then(()=>alert('✅ Resumen copiado al portapapeles.'));
}
</script></body></html>`;

const fechado = path.join(OUTPUT_DIR, `${GATE.tarjeta}_${today}.html`);
const fijo = path.join(OUTPUT_DIR, `${GATE.tarjeta}.html`);
fs.writeFileSync(fechado, html, 'utf-8');
fs.writeFileSync(fijo, html, 'utf-8');

console.log('================================================================================');
console.log(`✅ TARJETA MAESTRA GENERADA — ${GATE.nombre}`);
console.log(`   ${fijo}`);
console.log(`   Checklists: ${categorias.length} · Puntos de control: ${totalItems} · Cumplidos: ${checkedItems} (${percent}%)`);
if (GATE.id === 'blanca') {
  console.log(`   Métricas: ${metricas ? `${sobreUmbralTotal} archivos sobre umbral · ${accesoDatosTotal} con acceso a datos` : 'no encontradas (ejecutá analizar-complejidad.js primero)'}`);
} else {
  console.log(`   Estados: ${cuentaEstado.reportado} reportados · ${cuentaEstado.bloqueado} bloqueados · ${sinEvidencia} tildados sin evidencia`);
}
if (hallazgosAbiertos.length) {
  console.log(`   Hallazgos AUD abiertos: ${hallazgosAbiertos.length} (${hallazgosAbiertos.map(h => h.id).join(', ')})`);
}
console.log('================================================================================');
