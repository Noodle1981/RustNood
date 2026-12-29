/**
 * Nueva Pasada de Auditoría QA y Reset de Checklists (2 compuertas)
 *
 * Flujo:
 * 1. Ejecuta análisis de complejidad (qa/scripts/analizar-complejidad.js) si se incluye el Gate 1.
 * 2. Por defecto (o con --reset-total) destilda el 100% de los casilleros de las compuertas elegidas.
 *    - En el Gate 2 también limpia Evidencia y deja Estado: Sin verificar (la evidencia de una
 *      pasada anterior no vale para la nueva). La Severidad se conserva.
 * 3. Con --conservar (o --sin-reset) mantiene las marcas actuales y solo resume/regenera.
 * 4. Regenera las Tarjetas Maestras HTML y el semáforo combinado GO / NO-GO.
 *
 * Uso:
 *   node qa/scripts/nueva-pasada.js                       (reset total de AMBAS compuertas)
 *   node qa/scripts/nueva-pasada.js --gate=blanca         (solo Gate 1: caja blanca)
 *   node qa/scripts/nueva-pasada.js --gate=nfr            (solo Gate 2: NFR / caja negra)
 *   node qa/scripts/nueva-pasada.js --conservar           (conserva marcas, actualiza métricas/tarjetas)
 */

const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');
const { gatesDesdeArgs, parsearChecklist } = require('./gates');

const QA_DIR = path.resolve(__dirname, '..');
const METRICAS_PATH = path.join(QA_DIR, 'informes', 'metricas-complejidad.json');
const ANALIZAR_SCRIPT = path.join(__dirname, 'analizar-complejidad.js');
const TARJETAS_SCRIPT = path.join(__dirname, 'generar-tarjetas-checklists.js');
const SEMAFORO_SCRIPT = path.join(__dirname, 'semaforo.js');

const conservarMarcas = process.argv.includes('--conservar') || process.argv.includes('--sin-reset');
const isResetTotal = !conservarMarcas;
const gates = gatesDesdeArgs(process.argv, 'todas');
const incluyeBlanca = gates.some(g => g.id === 'blanca');

console.log('='.repeat(80));
console.log(`🔄 NUEVA PASADA DE AUDITORÍA QA ${isResetTotal ? '(MODO RESET TOTAL)' : '(CONSERVANDO MARCAS)'} — ${gates.map(g => g.corto).join(' + ')}`);
console.log('='.repeat(80));

// 1. Análisis de complejidad (solo Gate 1)
console.log('\n[1/4] Ejecutando análisis de complejidad y escaneo estático...');
if (incluyeBlanca && fs.existsSync(ANALIZAR_SCRIPT)) {
  try {
    execFileSync(process.execPath, [ANALIZAR_SCRIPT], { stdio: 'pipe' });
    console.log('      ✓ Métricas de líneas de código, controladores y git actualizadas.');
  } catch (e) {
    console.warn('      ⚠ Advertencia al analizar complejidad:', e.message);
  }
} else {
  console.log('      ℹ Omitido (no aplica al/los gate(s) elegidos o no existe el script).');
}

let metricas = null;
if (incluyeBlanca && fs.existsSync(METRICAS_PATH)) {
  try { metricas = JSON.parse(fs.readFileSync(METRICAS_PATH, 'utf-8')); } catch { /* ignorar */ }
}

// 2. Procesar checklists por compuerta
console.log('\n[2/4] Procesando listas de control...');
const resumen = [];

function resetearLinea(line) {
  if (/^- \[[xX]\]/.test(line)) return line.replace(/^- \[[xX]\]/, '- [ ]');
  if (/^(\s+[-*]\s*)Estado:/i.test(line)) return line.replace(/^(\s+[-*]\s*)Estado:.*$/i, '$1Estado: Sin verificar');
  if (/^(\s+[-*]\s*)Evidencia:/i.test(line)) return line.replace(/^(\s+[-*]\s*)Evidencia:.*$/i, '$1Evidencia:');
  return line;
}

for (const gate of gates) {
  let total = 0, checked = 0, unchecked = 0, archivos = 0;
  if (!fs.existsSync(gate.dir)) {
    console.warn(`      ⚠ ${gate.corto}: no existe ${path.relative(QA_DIR, gate.dir)}`);
    continue;
  }
  const files = fs.readdirSync(gate.dir).filter(f => /\.md$/i.test(f) && !/^readme\.md$/i.test(f)).sort();
  for (const file of files) {
    archivos++;
    const filePath = path.join(gate.dir, file);
    const original = fs.readFileSync(filePath, 'utf-8');
    const crlf = original.includes('\r\n');
    let lines = original.split(/\r?\n/);

    parsearChecklist(original).forEach(i => { total++; if (i.checked) checked++; else unchecked++; });

    if (isResetTotal) {
      const nuevas = lines.map(resetearLinea);
      if (nuevas.join('\n') !== lines.join('\n')) {
        fs.writeFileSync(filePath, nuevas.join(crlf ? '\r\n' : '\n'), 'utf-8');
      }
    }
  }
  resumen.push({ gate, archivos, total, checked: isResetTotal ? 0 : checked, unchecked: isResetTotal ? total : unchecked });
  console.log(`      ✓ ${gate.corto}: ${archivos} checklists · ${total} puntos` + (isResetTotal ? ` · destildados a [ ] (estado/evidencia limpios)` : ` · cumplidos ${checked} · pendientes ${unchecked}`));
}

// 3. Tarjetas Maestras
console.log('\n[3/4] Generando Tarjetas Maestras...');
if (fs.existsSync(TARJETAS_SCRIPT)) {
  for (const gate of gates) {
    try {
      execFileSync(process.execPath, [TARJETAS_SCRIPT, `--gate=${gate.id}`, '--sin-metricas'], { stdio: 'inherit' });
    } catch (e) {
      console.error(`      ❌ Error al generar tarjeta ${gate.corto}:`, e.message);
    }
  }
} else {
  console.warn('      ⚠ No se encontró qa/scripts/generar-tarjetas-checklists.js.');
}

// 4. Resumen + semáforo
console.log('\n[4/4] RESUMEN DE LA PASADA:');
console.log('='.repeat(80));
if (isResetTotal) {
  console.log('📋 MODO RESET TOTAL COMPLETADO:');
  resumen.forEach(r => console.log(`   - ${r.gate.corto}: ${r.total} puntos en [ ] (0%).`));
  console.log('   - Abrí las tarjetas en qa/informes/generados/ y auditá punto por punto.');
  console.log('   - Gate 2: un ítem se tilda [x] solo con "Evidencia:" completada (test, log, captura o respuesta del responsable).');
} else {
  resumen.forEach(r => console.log(`📊 ${r.gate.corto}: ${r.total ? ((r.checked / r.total) * 100).toFixed(1) : 0}% (${r.checked}/${r.total})`));
}
if (metricas && metricas.categorias) {
  metricas.categorias.forEach(cat => {
    const sobre = (cat.archivos || []).filter(a => a.lineas > (cat.umbralAdvertencia || 500));
    if (sobre.length) {
      console.log(`\n⚠️  ${cat.nombre || cat.titulo || cat.id}: ${sobre.map(a => `${a.nombre} (${a.lineas} lín)`).join(', ')}`);
    }
  });
}
if (fs.existsSync(SEMAFORO_SCRIPT)) {
  try { execFileSync(process.execPath, [SEMAFORO_SCRIPT], { stdio: 'inherit' }); } catch { /* el semáforo informa por consola */ }
}
console.log('='.repeat(80));
