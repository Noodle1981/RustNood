/**
 * Asistente mecánico del SETUP de QA.
 *
 * Uso (desde la raíz del repositorio, con la plantilla ya copiada en qa/):
 *   node qa/scripts/setup-helper.js ignorar       Agrega los archivos privados a .git/info/exclude
 *   node qa/scripts/setup-helper.js snapshot      Foto de skills y lockfiles ANTES de instalar skills
 *   node qa/scripts/setup-helper.js mover-skills  Mueve SOLO las skills nuevas a qa/skills y limpia
 *   node qa/scripts/setup-helper.js verificar     Comprueba ignorados y que lo visible no mencione skills
 */

const fs = require('fs');
const path = require('path');
const { execSync } = require('child_process');

const QA_DIR = path.resolve(__dirname, '..');
const ROOT = path.resolve(QA_DIR, '..');
const STATE_FILE = path.join(__dirname, '.setup-state.json');
const LOCK_FILE = path.join(ROOT, 'skills-lock.json');
const PRIMARY_SKILLS_DIR = path.join(ROOT, '.agents', 'skills');

const PRIVADOS = ['plantillas/', 'scripts/', 'skills/', 'alcance.md', 'protocolo-pre-deploy.md'];
const MARCA_INICIO = '# >>> qa (privado del auditor) >>>';
const MARCA_FIN = '# <<< qa (privado del auditor) <<<';

function git(cmd) {
  return execSync(`git ${cmd}`, { cwd: ROOT, encoding: 'utf-8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
}

function relQa() {
  // Ruta de qa/ relativa a la raíz git (por si el repo no está en ROOT).
  const top = git('rev-parse --show-toplevel');
  return path.relative(top, QA_DIR).split(path.sep).join('/');
}

/** Lista carpetas ".<agente>/skills" en la raíz y sus subcarpetas. */
function escanearSkills() {
  const resultado = {};
  for (const entry of fs.readdirSync(ROOT, { withFileTypes: true })) {
    if (!entry.isDirectory() || !entry.name.startsWith('.') || entry.name === '.git') continue;
    const dir = path.join(ROOT, entry.name, 'skills');
    if (fs.existsSync(dir) && fs.statSync(dir).isDirectory()) {
      resultado[entry.name] = fs.readdirSync(dir, { withFileTypes: true })
        .filter(e => e.isDirectory() || e.isSymbolicLink())
        .map(e => e.name);
    }
  }
  return resultado;
}

function dotDirs() {
  return fs.readdirSync(ROOT, { withFileTypes: true })
    .filter(e => e.isDirectory() && e.name.startsWith('.'))
    .map(e => e.name);
}

function borrar(p) {
  if (!fs.existsSync(p) && !isLink(p)) return;
  fs.rmSync(p, { recursive: true, force: true });
}

function isLink(p) {
  try { return fs.lstatSync(p).isSymbolicLink(); } catch { return false; }
}

function copiarDir(origen, destino) {
  const real = isLink(origen) ? fs.realpathSync(origen) : origen;
  fs.cpSync(real, destino, { recursive: true, force: true, dereference: true });
}

function vacia(dir) {
  return fs.existsSync(dir) && fs.readdirSync(dir).length === 0;
}

// ---------------------------------------------------------------------------

function ignorar() {
  const top = git('rev-parse --show-toplevel');
  const excludePath = path.join(top, '.git', 'info', 'exclude');
  fs.mkdirSync(path.dirname(excludePath), { recursive: true });
  const base = relQa();
  const lineas = PRIVADOS.map(p => `${base}/${p}`);

  let contenido = fs.existsSync(excludePath) ? fs.readFileSync(excludePath, 'utf-8') : '';
  const bloqueRegex = new RegExp(`${MARCA_INICIO}[\\s\\S]*?${MARCA_FIN}\\r?\\n?`, 'g');
  contenido = contenido.replace(bloqueRegex, '').replace(/\s*$/, '\n');
  contenido += `\n${MARCA_INICIO}\n${lineas.join('\n')}\n${MARCA_FIN}\n`;
  fs.writeFileSync(excludePath, contenido, 'utf-8');

  console.log('✅ Privados agregados a .git/info/exclude (local, no se sube al repo):');
  lineas.forEach(l => console.log(`   - ${l}`));

  const versionados = git(`ls-files -- ${lineas.map(l => `"${l}"`).join(' ')}`);
  if (versionados) {
    console.log('\n⚠️  Estos archivos YA están versionados; el exclude no los oculta. Para dejar de versionarlos:');
    console.log(`   git rm -r --cached ${lineas.join(' ')}`);
    console.log('   (consultá al auditor antes de commitear ese cambio)');
  }

  const gi = path.join(top, '.gitignore');
  if (fs.existsSync(gi) && /qa\/(skills|scripts|plantillas)/.test(fs.readFileSync(gi, 'utf-8'))) {
    console.log('\n⚠️  El .gitignore del repo menciona carpetas privadas de qa/. Eso es visible para el equipo;');
    console.log('   conviene quitar esas líneas y dejar solo .git/info/exclude.');
  }
}

function snapshot() {
  const estado = {
    fecha: new Date().toISOString(),
    skills: escanearSkills(),
    dotDirs: dotDirs(),
    lockExistia: fs.existsSync(LOCK_FILE),
    lockContenido: fs.existsSync(LOCK_FILE) ? fs.readFileSync(LOCK_FILE, 'utf-8') : null
  };
  fs.writeFileSync(STATE_FILE, JSON.stringify(estado, null, 2), 'utf-8');
  console.log('✅ Snapshot guardado (qa/scripts/.setup-state.json).');
  const total = Object.values(estado.skills).reduce((a, b) => a + b.length, 0);
  console.log(`   Skills preexistentes detectadas: ${total}`);
  for (const [dir, lista] of Object.entries(estado.skills)) {
    console.log(`   - ${dir}/skills: ${lista.length ? lista.join(', ') : '(vacía)'}`);
  }
  console.log(`   skills-lock.json preexistente: ${estado.lockExistia ? 'SÍ' : 'NO'}`);
}

const PATRON_SKILL_QA = /(qa|test|sec|owasp|sql|postgres|mysql|mongo|api|rest|graphql|fastapi|django|flask|nest|express|spring|dotnet|laravel|vue|react|next|angular|svelte|python|typescript|docker|k6|playwright|cypress|perf|load|audit)/i;
const SKILLS_GENERICAS_IGNORAR_SCAN = new Set(['brand', 'design', 'slides', 'fastapi', 'python', 'vue', 'react', 'next', 'angular', 'svelte', 'docker', 'django', 'flask', 'express', 'spring', 'laravel', 'postgres', 'mysql', 'sql', 'api', 'rest', 'testing', 'test', 'security']);

function escapeRegex(s) {
  return String(s).replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function moverSkills() {
  if (!fs.existsSync(STATE_FILE)) {
    console.error('❌ No hay snapshot. Ejecutá primero: node qa/scripts/setup-helper.js snapshot');
    process.exit(1);
  }
  const incluirTodas = process.argv.includes('--incluir-todas');
  const antes = JSON.parse(fs.readFileSync(STATE_FILE, 'utf-8'));
  const ahora = escanearSkills();
  const destino = path.join(QA_DIR, 'skills');
  fs.mkdirSync(destino, { recursive: true });

  const movidas = [];
  const omitidas = [];
  const eliminadas = [];
  const intactas = [];

  // Primero la carpeta principal (.agents/skills), luego el resto.
  const ordenDirs = Object.keys(ahora).sort((a, b) => (a === '.agents' ? -1 : b === '.agents' ? 1 : 0));

  for (const dir of ordenDirs) {
    const previas = new Set((antes.skills[dir]) || []);
    for (const nombre of ahora[dir]) {
      const origen = path.join(ROOT, dir, 'skills', nombre);
      const dest = path.join(destino, nombre);

      if (previas.has(nombre)) {
        intactas.push(`${dir}/skills/${nombre}`);
        // Solo reutilizar skills preexistentes relacionadas con QA / ingeniería (o todas con --incluir-todas)
        if (!incluirTodas && !PATRON_SKILL_QA.test(nombre)) {
          omitidas.push(nombre);
          continue;
        }
        if (!fs.existsSync(dest)) {
          copiarDir(origen, dest);
          movidas.push(`${nombre} (reutilizada desde ${dir}/skills)`);
        }
        continue;
      }

      if (!fs.existsSync(dest)) {
        copiarDir(origen, dest);
        movidas.push(nombre);
      }
      borrar(origen);
      eliminadas.push(`${dir}/skills/${nombre}`);
    }
    // Limpiar carpetas creadas por el setup
    const skillsDir = path.join(ROOT, dir, 'skills');
    const existiaSkills = antes.skills[dir] !== undefined;
    if (!existiaSkills && vacia(skillsDir)) borrar(skillsDir);
    const dotDir = path.join(ROOT, dir);
    if (!antes.dotDirs.includes(dir) && vacia(dotDir)) borrar(dotDir);
  }

  // skills-lock.json
  if (antes.lockExistia) {
    fs.writeFileSync(LOCK_FILE, antes.lockContenido, 'utf-8');
    console.log('↩️  skills-lock.json restaurado a su contenido original.');
  } else if (fs.existsSync(LOCK_FILE)) {
    borrar(LOCK_FILE);
    console.log('🧹 skills-lock.json (creado por el setup) eliminado.');
  }

  console.log(`\n✅ Skills movidas a qa/skills/: ${movidas.length ? movidas.join(', ') : '(ninguna nueva)'}`);
  if (omitidas.length) console.log(`⏭️  Skills preexistentes omitidas (no son de QA/arquitectura): ${omitidas.join(', ')}`);
  if (eliminadas.length) console.log(`🧹 Copias eliminadas de carpetas de agentes:\n   - ${eliminadas.join('\n   - ')}`);
  console.log(`🔒 Skills preexistentes intactas: ${intactas.length ? intactas.join(', ') : '(ninguna)'}`);
  if (!movidas.length) console.log('\n⚠️  No se detectaron skills nuevas. ¿Se ejecutó "npx skills add" después del snapshot?');
}

function listarVisibles(dir, base = '') {
  let out = [];
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const rel = base ? `${base}/${e.name}` : e.name;
    if (PRIVADOS.some(p => (p.endsWith('/') ? rel === p.slice(0, -1) || rel.startsWith(p) : rel === p))) continue;
    const full = path.join(dir, e.name);
    if (e.isDirectory()) out = out.concat(listarVisibles(full, rel));
    else if (/\.(md|html|csv|txt|json)$/i.test(e.name)) out.push({ rel, full });
  }
  return out;
}

function verificar() {
  const modoAbierto = process.argv.includes('--abierto') || process.argv.includes('--propio');
  let ok = true;
  const base = relQa();

  if (modoAbierto) {
    console.log('ℹ️  Modo proyecto propio/abierto: no se exige ocultar skills ni ignorar privados.\n');
  }

  console.log('🔒 Privados ignorados:');
  for (const p of PRIVADOS) {
    const ruta = `${base}/${p}`;
    let ignorado = false;
    try { git(`check-ignore -q "${ruta}"`); ignorado = true; } catch { ignorado = false; }
    const existe = fs.existsSync(path.join(QA_DIR, p));
    console.log(`   ${ignorado ? '✅' : (modoAbierto ? '⚪ (permitido)' : '❌')} ${ruta}${existe ? '' : ' (no existe)'}`);
    if (!ignorado && existe && !modoAbierto) ok = false;
  }

  const skillsDir = path.join(QA_DIR, 'skills');
  const nombres = fs.existsSync(skillsDir)
    ? fs.readdirSync(skillsDir, { withFileTypes: true })
        .filter(e => e.isDirectory() && e.name !== 'qa-pre-deploy')
        .map(e => e.name)
        .filter(n => !SKILLS_GENERICAS_IGNORAR_SCAN.has(n.toLowerCase()) && (n.includes('-') || n.length >= 10))
    : [];
  const frasesFijas = ['skills.sh', 'npx skills', 'skill de apoyo', 'skills de apoyo', 'skill asociada'];
  const regexes = [
    ...nombres.map(p => ({ p, rx: new RegExp(`(?<![a-z0-9_.-])${escapeRegex(p)}(?![a-z0-9_.-])`, 'i') })),
    ...frasesFijas.map(p => ({ p, rx: new RegExp(escapeRegex(p), 'i') })),
  ];

  console.log('\n🔎 Menciones a skills en archivos visibles:');
  let hallazgos = 0;
  for (const f of listarVisibles(QA_DIR)) {
    const lineas = fs.readFileSync(f.full, 'utf-8').split(/\r?\n/);
    lineas.forEach((l, i) => {
      const m = regexes.find(x => x.rx.test(l));
      if (m) { hallazgos++; console.log(`   ${modoAbierto ? 'ℹ️' : '❌'} qa/${f.rel}:${i + 1} → "${m.p}"`); }
    });
  }
  if (!hallazgos) console.log('   ✅ Ninguna.');
  else if (!modoAbierto) ok = false;

  const sobrantes = ['SETUP.md', 'USAR_ESTA_PLANTILLA.md'].filter(f => fs.existsSync(path.join(QA_DIR, f)));
  if (sobrantes.length) {
    ok = false;
    console.log(`\n❌ Mover a qa/plantillas/: ${sobrantes.join(', ')}`);
  }

  console.log(ok ? '\n✅ VERIFICACIÓN OK' : '\n❌ VERIFICACIÓN CON OBSERVACIONES: corregir y volver a ejecutar.');
  process.exit(ok ? 0 : 1);
}

const comando = process.argv[2];
const acciones = { ignorar, snapshot, 'mover-skills': moverSkills, verificar };
if (!acciones[comando]) {
  console.log('Uso: node qa/scripts/setup-helper.js <ignorar|snapshot|mover-skills|verificar>');
  process.exit(1);
}
acciones[comando]();
