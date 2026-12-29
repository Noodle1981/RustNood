/**
 * Semáforo combinado Pre-Deploy: Gate 1 (Caja Blanca) + Gate 2 (NFR / Caja Negra).
 *
 * Reglas:
 *  - Ítem válido = tildado [x] (en Gate 2, además con "Evidencia:" completa) o Estado "Riesgo aceptado".
 *  - Checklists con "> No aplica: ..." (por proyecto) o listados en qa/alcance-release.md (por release) se excluyen.
 *  - NO-GO: algún ítem de severidad Crítica sin validar (Gate 2), o tildado sin evidencia en una Crítica.
 *  - CONDICIONAL: pendientes de severidad Alta, o cualquier pendiente del Gate 1.
 *  - GO: todo validado salvo advertencias Media/Baja.
 *  - "Reportado" / "Bloqueado" NO cuentan como validados: están a la espera de un responsable.
 *
 * Uso: node qa/scripts/semaforo.js [--estricto]   (con --estricto sale con código 1 si no es GO)
 * Salidas:
 *   qa/README.md                                   (punto de entrada: veredicto + índice de aplicabilidad)
 *   qa/informes/generados/SEMAFORO_PRE_DEPLOY.md   (detalle de pendientes)
 */
const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');
const { GATES, QA_DIR, parsearChecklist } = require('./gates');

const ROOT_DIR = path.resolve(QA_DIR, '..');
const OUT = path.join(QA_DIR, 'informes', 'generados', 'SEMAFORO_PRE_DEPLOY.md');
const README_OUT = path.join(QA_DIR, 'README.md');
const RELEASE_PATH = path.join(QA_DIR, 'alcance-release.md');
const sevNorm = s => (s || '').toLowerCase().replace('í', 'i');
const rel = p => path.relative(ROOT_DIR, p).replace(/\\/g, '/');

function git(cmd) {
  try { return execSync(`git ${cmd}`, { cwd: ROOT_DIR, encoding: 'utf-8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); } catch { return ''; }
}

/** Checklists excluidos en este release: líneas "- 13-reglas-de-negocio-criticas.md: motivo" (se ignoran bloques ``` y <!-- -->). */
function leerExclusionesRelease() {
  const mapa = {};
  if (!fs.existsSync(RELEASE_PATH)) return mapa;
  const txt = fs.readFileSync(RELEASE_PATH, 'utf-8').replace(/<!--[\s\S]*?-->/g, '').replace(/```[\s\S]*?```/g, '');
  for (const l of txt.split(/\r?\n/)) {
    const m = l.match(/^\s*[-*]\s*`?(\d{2}-[\w.-]+?\.md)`?\s*[:—–-]\s*(.+)$/);
    if (m && m[2].trim()) mapa[m[1]] = m[2].trim();
  }
  return mapa;
}
const exclRelease = leerExclusionesRelease();

function evaluarGate(gate) {
  const r = { gate, total: 0, validos: 0, indice: [], criticos: [], altos: [], menores: [], sinEvidencia: [], reportados: 0, bloqueados: 0 };
  if (!fs.existsSync(gate.dir)) return r;
  for (const file of fs.readdirSync(gate.dir).filter(f => /\.md$/i.test(f) && !/^readme\.md$/i.test(f)).sort()) {
    const texto = fs.readFileSync(path.join(gate.dir, file), 'utf-8');
    const items = parsearChecklist(texto);
    const fila = { file, aplica: true, motivo: '', total: 0, validos: 0 };
    r.indice.push(fila);

    const mNA = texto.match(/^>\s*No aplica:\s*(.+)$/im);
    if (exclRelease[file]) { fila.aplica = false; fila.motivo = `Release: ${exclRelease[file]}`; continue; }
    if (mNA && !items.length) { fila.aplica = false; fila.motivo = `Proyecto: ${mNA[1].trim()}`; continue; }

    for (const it of items) {
      r.total++; fila.total++;
      const cuerpo = it.linea.replace(/^- \[[ xX]\]\s*/, '');
      const titulo = (cuerpo.match(/^\*\*(.+?)\*\*/) || [null, cuerpo.slice(0, 60)])[1];
      const ref = `${file} → ${titulo}`;
      const e = (it.estado || '').toLowerCase();
      if (e.startsWith('reportado')) r.reportados++;
      if (e.startsWith('bloqueado')) r.bloqueados++;
      const aceptado = e.startsWith('riesgo aceptado');
      const conEvidencia = !gate.exigeEvidencia || !!it.evidencia;
      if ((it.checked && conEvidencia) || aceptado) { r.validos++; fila.validos++; continue; }
      if (it.checked && !conEvidencia) r.sinEvidencia.push(ref);
      const sev = sevNorm(it.severidad) || (gate.id === 'blanca' ? 'alta' : 'media');
      if (sev === 'critica' && gate.exigeEvidencia) r.criticos.push(ref);
      else if (sev === 'critica' || sev === 'alta') r.altos.push(ref);
      else r.menores.push(ref);
    }
  }
  return r;
}

const res = Object.values(GATES).map(evaluarGate);
const hayNoGo = res.some(r => r.criticos.length);
const hayCond = res.some(r => r.altos.length);
const hayVacio = res.every(r => r.total === 0);
const estado = hayVacio ? 'SIN DATOS' : hayNoGo ? 'NO-GO' : hayCond ? 'CONDICIONAL' : 'GO';
const icono = { 'NO-GO': '🔴', CONDICIONAL: '🟡', GO: '🟢', 'SIN DATOS': '⚪' }[estado];
const fecha = new Date().toISOString().slice(0, 10);
const commit = git('rev-parse --short HEAD') || '—';

const lista = (t, arr) => arr.length ? `\n**${t} (${arr.length}):**\n${arr.map(x => `- ${x}`).join('\n')}\n` : '';

// ---- Detalle: SEMAFORO_PRE_DEPLOY.md ----
let md = `# Semáforo Pre-Deploy — ${icono} ${estado}\n\n_Generado: ${fecha} · commit ${commit}_\n\n`;
md += '| Compuerta | Puntos | Validados | Reportados | Bloqueados | Críticos pend. | Altos / Gate 1 pend. |\n|---|---|---|---|---|---|---|\n';
res.forEach(r => { md += `| ${r.gate.nombre} | ${r.total} | ${r.validos} | ${r.reportados} | ${r.bloqueados} | ${r.criticos.length} | ${r.altos.length} |\n`; });
res.forEach(r => {
  md += `\n## ${r.gate.nombre}\n`;
  const na = r.indice.filter(f => !f.aplica);
  if (na.length) md += `\n_No aplica:_ ${na.map(f => f.file).join(', ')}\n`;
  md += lista('🔴 Críticos sin validar (NO-GO)', r.criticos);
  md += lista(r.gate.id === 'blanca' ? '🟡 Pendientes Gate 1 (CONDICIONAL)' : '🟡 Pendientes de severidad Alta (CONDICIONAL)', r.altos);
  md += lista('⚠ Tildados SIN evidencia (no cuentan)', r.sinEvidencia);
  md += lista('ℹ Advertencias Media/Baja', r.menores);
});
fs.mkdirSync(path.dirname(OUT), { recursive: true });
fs.writeFileSync(OUT, md, 'utf-8');

// ---- Punto de entrada: qa/README.md ----
let cfg = {};
try { cfg = JSON.parse(fs.readFileSync(path.join(__dirname, 'qa.config.json'), 'utf-8')); } catch { /* sin config */ }
const existe = p => fs.existsSync(path.join(QA_DIR, p));
const enlace = (txt, p) => existe(p) ? `[${txt}](${p})` : `${txt} _(aún no generado)_`;

let rd = `# QA — ${cfg.proyecto || 'Proyecto'}\n\n`;
rd += `> Archivo **generado automáticamente** por \`qa/scripts/semaforo.js\` en cada pasada. No lo edites a mano.\n\n`;
rd += `## Veredicto: ${icono} ${estado}\n\n`;
rd += `_Fecha: ${fecha} · commit \`${commit}\`_\n\n`;
rd += '| Compuerta | Validados | Reportados | Bloqueados | Críticos pend. | Altos / Gate 1 pend. |\n|---|---|---|---|---|---|\n';
res.forEach(r => { rd += `| ${r.gate.nombre} | ${r.validos}/${r.total} | ${r.reportados} | ${r.bloqueados} | ${r.criticos.length} | ${r.altos.length} |\n`; });
rd += `\nRegla: **GO** solo si pasan ambas compuertas. Crítico del Gate 2 sin validar o sin evidencia = **NO-GO**. Reportado/Bloqueado no cuentan como validados. Detalle: ${enlace('SEMAFORO_PRE_DEPLOY.md', 'informes/generados/SEMAFORO_PRE_DEPLOY.md')}.\n`;

rd += '\n## Índice de aplicabilidad\n\n| Gate | Checklist | Aplica | Validados | Motivo N/A |\n|---|---|---|---|---|\n';
res.forEach(r => r.indice.forEach(f => {
  rd += `| ${r.gate.corto} | \`${f.file}\` | ${f.aplica ? 'Sí' : '**N/A**'} | ${f.aplica ? `${f.validos}/${f.total}` : '—'} | ${f.motivo || ''} |\n`;
}));
rd += `\n_N/A por proyecto: \`> No aplica: motivo\` dentro del checklist. N/A por release: listarlo en \`alcance-release.md\`._\n`;

rd += '\n## Dónde está cada cosa\n\n';
rd += `- Tarjetas: ${enlace('Gate 1 (Caja Blanca)', 'informes/generados/TARJETA_MAESTRA_CAJA_BLANCA.html')} · ${enlace('Gate 2 (NFR)', 'informes/generados/TARJETA_MAESTRA_NFR.html')}\n`;
rd += '- Hallazgos: [deuda-tecnica/registro.md](deuda-tecnica/registro.md) (campo "Checklist" indica el origen, p. ej. `14-autorizacion`)\n';
rd += '- Reportes a responsables: [pedidos/](pedidos/) · Pedido de evidencia: [plantillas/plantilla-pedido-evidencia.md](plantillas/plantilla-pedido-evidencia.md)\n';
rd += '- Evidencia del Gate 2: [nfr-caja-negra/evidencia/](nfr-caja-negra/evidencia/)\n';
rd += '- Alcance: [alcance.md](alcance.md) · Alcance del release: [alcance-release.md](alcance-release.md)\n';
rd += '- Acta de decisión: [plantillas/plantilla-acta-go-no-go.md](plantillas/plantilla-acta-go-no-go.md)\n';
fs.writeFileSync(README_OUT, rd, 'utf-8');

console.log(`\n${icono} SEMÁFORO PRE-DEPLOY: ${estado}`);
res.forEach(r => {
  if (r.gate.id === 'blanca') {
    console.log(`   ${r.gate.corto}: ${r.validos}/${r.total} validados · ${r.total - r.validos} pendientes`);
  } else {
    console.log(`   ${r.gate.corto}: ${r.validos}/${r.total} validados · ${r.criticos.length} críticos · ${r.altos.length} altos · ${r.reportados} reportados · ${r.bloqueados} bloqueados`);
  }
});
console.log(`   Detalle: ${rel(OUT)}  ·  Resumen: ${rel(README_OUT)}`);
if (process.argv.includes('--estricto') && estado !== 'GO') process.exit(1);
