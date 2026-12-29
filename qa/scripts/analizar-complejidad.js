/**
 * Medición de complejidad, control de versiones y frescura de documentación.
 * Genérico: lee qa/scripts/qa.config.json (rutas, extensiones y umbrales por categoría).
 *
 * Uso (desde la raíz del repositorio):
 *   node qa/scripts/analizar-complejidad.js
 *
 * Salidas:
 *   qa/informes/metricas-complejidad.json   (lo consumen la tarjeta maestra y la IA)
 *   qa/informes/RANKING_COMPLEJIDAD.md      (legible para el equipo)
 */

const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

const QA_DIR = path.resolve(__dirname, '..');
const ROOT = path.resolve(QA_DIR, '..');
const CONFIG_PATH = path.join(__dirname, 'qa.config.json');
const OUT_JSON = path.join(QA_DIR, 'informes', 'metricas-complejidad.json');
const OUT_MD = path.join(QA_DIR, 'informes', 'RANKING_COMPLEJIDAD.md');

if (!fs.existsSync(CONFIG_PATH)) {
  console.error('❌ Falta qa/scripts/qa.config.json. Copiá qa.config.example.json y completalo (SETUP, paso 2).');
  process.exit(1);
}
const config = JSON.parse(fs.readFileSync(CONFIG_PATH, 'utf-8'));
const excluir = new Set(config.excluirGlobal || ['node_modules', 'dist', 'build', 'bin', 'obj', '.git', 'vendor', 'qa']);

function recorrer(dir, extensiones, patron) {
  let out = [];
  if (!fs.existsSync(dir)) return out;
  const stat = fs.statSync(dir);
  if (stat.isFile()) return [dir];
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    if (excluir.has(e.name)) continue;
    const full = path.join(dir, e.name);
    if (e.isDirectory()) out = out.concat(recorrer(full, extensiones, patron));
    else if (extensiones.some(ext => e.name.toLowerCase().endsWith(ext.toLowerCase()))) {
      if (!patron || patron.test(e.name)) out.push(full);
    }
  }
  return out;
}

function estadoDe(lineas, adv, crit) {
  if (lineas > crit) return 'critico';
  if (lineas > adv) return 'sobre-umbral';
  if (lineas > adv * 0.6) return 'moderado';
  return 'optimo';
}

const ETIQUETA = { critico: '🔴 Crítico', 'sobre-umbral': '🟡 Sobre umbral', moderado: '🔵 Moderado', optimo: '🟢 Óptimo' };

// ---------------- 1. Tamaños por categoría ----------------
const categorias = (config.categorias || []).map(cat => {
  const patron = cat.patronArchivo ? new RegExp(cat.patronArchivo) : null;
  const patronesDatos = (cat.patronesAccesoDatos || []).map(p => new RegExp(p));
  const adv = cat.umbralAdvertencia || 500;
  const crit = cat.umbralCritico || Math.round(adv * 1.6);
  const vistos = new Set();

  const archivos = (cat.rutas || [])
    .flatMap(r => recorrer(path.join(ROOT, r), cat.extensiones || [], patron))
    .filter(f => (vistos.has(f) ? false : vistos.add(f)))
    .map(full => {
      const contenido = fs.readFileSync(full, 'utf-8');
      const lineasArr = contenido.split(/\r?\n/);
      const accesoDatos = [];
      patronesDatos.forEach(rx => {
        const idx = lineasArr.findIndex(l => rx.test(l) && !/^\s*(\/\/|#|\*|using\s)/.test(l));
        if (idx >= 0) accesoDatos.push({ patron: rx.source, linea: idx + 1 });
      });
      return {
        ruta: path.relative(ROOT, full).split(path.sep).join('/'),
        nombre: path.basename(full),
        lineas: lineasArr.length,
        estado: estadoDe(lineasArr.length, adv, crit),
        accesoDatos
      };
    })
    .sort((a, b) => b.lineas - a.lineas);

  return {
    id: cat.id,
    nombre: cat.nombre,
    checklist: cat.checklist,
    umbralAdvertencia: adv,
    umbralCritico: crit,
    accion: cat.accion || '',
    archivos,
    resumen: {
      total: archivos.length,
      sobreUmbral: archivos.filter(a => a.lineas > adv).length,
      criticos: archivos.filter(a => a.estado === 'critico').length,
      accesoDatos: archivos.filter(a => a.accesoDatos.length).length
    }
  };
});

// ---------------- 2. Control de versiones y documentación ----------------
function git(cmd) {
  try { return execSync(`git ${cmd}`, { cwd: ROOT, encoding: 'utf-8', stdio: ['ignore', 'pipe', 'ignore'] }).trim(); }
  catch { return null; }
}
const rutasExistentes = lista => (lista || []).filter(r => fs.existsSync(path.join(ROOT, r)));

let versiones = null;
let documentacion = null;
if (git('rev-parse --is-inside-work-tree') === 'true') {
  const asuntos = (git('log -n 50 --no-merges --format=%s') || '').split('\n').filter(Boolean);
  const rxConv = /^(feat|fix|docs|chore|refactor|test|style|perf|build|ci|revert)(\([^)]+\))?!?:\s/i;
  const convencionales = asuntos.filter(s => rxConv.test(s)).length;
  const tags = (git('tag --list') || '').split('\n').filter(Boolean);
  versiones = {
    commitsTotales: Number(git('rev-list --count HEAD') || 0),
    commitsAnalizados: asuntos.length,
    porcentajeConvencional: asuntos.length ? Math.round((convencionales / asuntos.length) * 100) : 0,
    noConvencionalesEjemplo: asuntos.filter(s => !rxConv.test(s)).slice(0, 5),
    tags: tags.length,
    ultimoTag: git('describe --tags --abbrev=0') || null,
    ramaActual: git('rev-parse --abbrev-ref HEAD'),
    commitActual: git('rev-parse --short HEAD')
  };

  const docs = rutasExistentes(config.documentacion || ['README.md', 'docs']);
  const codigo = rutasExistentes(config.codigo || []);
  if (docs.length && codigo.length) {
    const q = l => l.map(r => `"${r}"`).join(' ');
    const ultimoDoc = git(`log -1 "--format=%h::%cs" -- ${q(docs)}`);
    const ultimoCod = git(`log -1 "--format=%h::%cs" -- ${q(codigo)}`);
    const [docSha, docFecha] = (ultimoDoc || '::').split('::');
    const [, codFecha] = (ultimoCod || '::').split('::');
    const pendientes = docSha ? Number(git(`rev-list --count ${docSha}..HEAD -- ${q(codigo)}`) || 0) : null;
    documentacion = {
      rutasDocs: docs,
      rutasCodigo: codigo,
      ultimaActualizacionDocs: docFecha || null,
      ultimoCambioCodigo: codFecha || null,
      commitsDeCodigoSinActualizarDocs: pendientes,
      desactualizada: pendientes !== null && pendientes > 10
    };
  }
}

// ---------------- 3. Salidas ----------------
const resultado = {
  generado: new Date().toISOString(),
  proyecto: config.proyecto,
  categorias,
  versiones,
  documentacion
};
fs.mkdirSync(path.dirname(OUT_JSON), { recursive: true });
fs.writeFileSync(OUT_JSON, JSON.stringify(resultado, null, 2), 'utf-8');

let md = `# Ranking de complejidad — ${config.proyecto}\n\n`;
md += `> Generado: ${resultado.generado.slice(0, 10)}${versiones ? ` · commit \`${versiones.commitActual}\` · rama \`${versiones.ramaActual}\`` : ''}\n\n`;
categorias.forEach(cat => {
  md += `## ${cat.nombre} (umbral ${cat.umbralAdvertencia} lín · crítico ${cat.umbralCritico} lín)\n\n`;
  md += `Archivos: ${cat.resumen.total} · sobre umbral: **${cat.resumen.sobreUmbral}** · críticos: **${cat.resumen.criticos}**`;
  md += cat.resumen.accesoDatos ? ` · con acceso directo a datos: **${cat.resumen.accesoDatos}**` : '';
  md += `\n\n| Líneas | Estado | Archivo | Acceso a datos |\n|---:|---|---|---|\n`;
  cat.archivos.slice(0, 30).forEach(a => {
    const datos = a.accesoDatos.length ? a.accesoDatos.map(d => `\`${d.patron}\` (L${d.linea})`).join(', ') : '—';
    md += `| ${a.lineas} | ${ETIQUETA[a.estado]} | \`${a.ruta}\` | ${datos} |\n`;
  });
  if (cat.resumen.sobreUmbral) md += `\n**Acción sugerida:** ${cat.accion}\n`;
  md += '\n';
});
if (versiones) {
  md += `## Control de versiones\n\n`;
  md += `- Commits totales: ${versiones.commitsTotales}\n`;
  md += `- Convención de commits (últimos ${versiones.commitsAnalizados}): **${versiones.porcentajeConvencional}%**\n`;
  md += `- Tags: ${versiones.tags}${versiones.ultimoTag ? ` (último: \`${versiones.ultimoTag}\`)` : ' — **sin tags de versión**'}\n`;
  if (versiones.noConvencionalesEjemplo.length) {
    md += `- Ejemplos sin convención:\n${versiones.noConvencionalesEjemplo.map(s => `  - "${s}"`).join('\n')}\n`;
  }
  md += '\n';
}
if (documentacion) {
  md += `## Documentación\n\n`;
  md += `- Última actualización de docs (${documentacion.rutasDocs.join(', ')}): ${documentacion.ultimaActualizacionDocs || 'nunca'}\n`;
  md += `- Último cambio de código: ${documentacion.ultimoCambioCodigo || '—'}\n`;
  md += `- Commits de código desde la última actualización de docs: **${documentacion.commitsDeCodigoSinActualizarDocs ?? '—'}**`;
  md += documentacion.desactualizada ? ' ⚠️ documentación probablemente desactualizada\n' : '\n';
}
fs.writeFileSync(OUT_MD, md, 'utf-8');

// Consola
console.log('================================================================================');
console.log(`🔎 MEDICIÓN DE COMPLEJIDAD — ${config.proyecto}`);
console.log('================================================================================');
categorias.forEach(cat => {
  console.log(`\n📌 ${cat.nombre}: ${cat.resumen.total} archivos · sobre umbral ${cat.resumen.sobreUmbral} · críticos ${cat.resumen.criticos}${cat.resumen.accesoDatos ? ` · acceso a datos ${cat.resumen.accesoDatos}` : ''}`);
  if (!cat.resumen.total) console.log('   ⚠️  0 archivos: revisá "rutas"/"extensiones" en qa.config.json');
  cat.archivos.slice(0, 10).forEach(a => {
    const datos = a.accesoDatos.length ? `  ❌ datos: ${a.accesoDatos.map(d => `${d.patron}@L${d.linea}`).join(', ')}` : '';
    console.log(`   ${String(a.lineas).padStart(6)}  ${ETIQUETA[a.estado].padEnd(16)} ${a.ruta}${datos}`);
  });
});
if (versiones) console.log(`\n🗂️  Versiones: ${versiones.porcentajeConvencional}% commits convencionales · ${versiones.tags} tags`);
if (documentacion) console.log(`📚 Docs: ${documentacion.commitsDeCodigoSinActualizarDocs ?? '—'} commits de código desde la última actualización de docs`);
console.log(`\n📄 ${path.relative(ROOT, OUT_JSON)}\n📄 ${path.relative(ROOT, OUT_MD)}`);
console.log('================================================================================');
