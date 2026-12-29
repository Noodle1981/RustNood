/**
 * Ejecuta las pruebas automatizadas del Gate 2 y guarda la EVIDENCIA en qa/nfr-caja-negra/evidencia/.
 *
 * Uso: node qa/scripts/correr-pruebas.js [-- <args extra de pytest>]
 * Genera: evidencia/pytest-AAAA-MM-DD.xml (JUnit) y evidencia/pytest-AAAA-MM-DD.log
 * Luego anotá esos archivos en el campo "Evidencia:" de los ítems verificados.
 */
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const QA_DIR = path.resolve(__dirname, '..');
const PY_DIR = path.join(QA_DIR, 'nfr-caja-negra', 'pruebas-automatizadas', 'python');
const EVID_DIR = path.join(QA_DIR, 'nfr-caja-negra', 'evidencia');
const hoy = new Date().toISOString().slice(0, 10);

fs.mkdirSync(EVID_DIR, { recursive: true });

if (!fs.existsSync(PY_DIR) || !fs.readdirSync(PY_DIR).some(f => /^test_.*\.py$/.test(f))) {
  console.log('ℹ No hay pruebas pytest en', path.relative(QA_DIR, PY_DIR));
  process.exit(0);
}

const extra = process.argv.slice(2).filter(a => a !== '--');
const xml = path.join(EVID_DIR, `pytest-${hoy}.xml`);
const log = path.join(EVID_DIR, `pytest-${hoy}.log`);
const py = process.platform === 'win32' ? 'python' : 'python3';

const r = spawnSync(py, ['-m', 'pytest', '-rs', '-v', `--junitxml=${xml}`, ...extra], { cwd: PY_DIR, encoding: 'utf-8' });
const salida = `${r.stdout || ''}${r.stderr || ''}`;
fs.writeFileSync(log, salida, 'utf-8');
process.stdout.write(salida);

const omitidos = (salida.match(/(\d+) skipped/) || [0, 0])[1];
// Aviso de seguridad: la evidencia no debe contener tokens ni credenciales
const sospechoso = /(Bearer\s+[A-Za-z0-9._~+\/=-]{12,}|eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}|(password|passwd|secret|api[_-]?key)\s*[=:]\s*\S{6,})/i.test(salida);
if (sospechoso) console.log('\n🔐 ATENCIÓN: el log parece contener un token o credencial. Revisá y depurá '+ path.basename(log) + ' antes de compartirlo o versionarlo (ver evidencia/README.md).');
console.log('\n' + '='.repeat(70));
console.log(`📎 Evidencia: ${path.relative(path.resolve(QA_DIR, '..'), xml)}`);
console.log(`📎 Log:       ${path.relative(path.resolve(QA_DIR, '..'), log)}`);
if (Number(omitidos) > 0) console.log(`⚠ ${omitidos} prueba(s) omitida(s): un skip NO es evidencia. Completá el .env o adaptá la prueba.`);
console.log('='.repeat(70));
process.exit(r.status === null ? 1 : r.status);
