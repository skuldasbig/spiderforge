// Prüft alles, was sich auf diesem Rechner prüfen lässt.
//   node tools/check.mjs            alles
//   node tools/check.mjs web wasm   nur diese Spuren
// Die Spuren hängen nicht voneinander ab und laufen gleichzeitig, jede mit eigenem Bauordner.
import { spawn, spawnSync } from 'node:child_process';
import os from 'node:os';
import path from 'node:path';

const root = path.join(import.meta.dirname, '..');
const app = path.join(root, 'crates', 'spider-app');
const CORE = '-p spider-engine -p spider-assets';
const WASM = '--target wasm32-unknown-unknown';
const python = [process.env.SPIDER_PYTHON, 'python3', 'python'].find((name) => name && spawnSync(name, ['--version']).status === 0);
if (!python) console.log('AUSGELASSEN: Foto des Fensters, denn es gibt kein Python (SPIDER_PYTHON=PFAD)');
const LANES = {
  tests: [
    'cargo test --workspace --locked',
    // das echte Fenster; braucht Python
    ...(python ? [`"${python}" tools/window_check.py target/tests/debug/examples/photo${process.platform === 'win32' ? '.exe' : ''}`] : []),
  ],
  style: ['cargo fmt --all --check', 'cargo clippy --workspace --all-targets --locked -- -D warnings'],
  wasm: [`cargo clippy --workspace --locked ${WASM} -- -D warnings`, `cargo test ${CORE} -p spider-testkit --locked ${WASM}`],
  others: [
    // ganz ohne Betriebssystem, und Linux, soweit es ohne Linux geht
    'cargo check -p spider-engine --locked --target thumbv7em-none-eabihf',
    `cargo check ${CORE} --locked --target x86_64-unknown-linux-gnu`,
  ],
  web: [
    ['trunk build --release --locked', app],
    'cargo run -q -p spider-testkit --example write_test_program --locked -- target/web_check/spider.exe',
    'node tools/web_check.mjs',
  ],
};

const chosen = process.argv.slice(2);
const unknown = chosen.filter((name) => !LANES[name]);
if (unknown.length) throw new Error(`Unbekannt: ${unknown}. Es gibt: ${Object.keys(LANES)}`);
const names = chosen.length ? chosen : Object.keys(LANES);
// zusammen nicht mehr Übersetzer, als der Rechner Kerne hat; "others" ist nach Sekunden fertig und zählt nicht
const heavy = Math.max(1, names.filter((name) => name !== 'others').length);
const jobs = Math.max(1, Math.floor(os.availableParallelism() / heavy));

// Tests mit der echten spider.exe brauchen ihren Ordner
if (process.env.SPIDER_ASSETS) process.env.SPIDER_ASSETS = path.resolve(process.env.SPIDER_ASSETS);
else console.log('AUSGELASSEN: Tests mit der echten spider.exe, denn SPIDER_ASSETS ist nicht gesetzt');

const run = (command, cwd, lane) => new Promise((done) => {
  const env = { ...process.env, CARGO_TARGET_DIR: path.join(root, 'target', lane), CARGO_BUILD_JOBS: String(jobs) };
  delete env.NO_COLOR; // trunk versteht den üblichen Wert "1" nicht
  const child = spawn(command, { cwd, env, shell: true, windowsHide: true });
  let output = '';
  for (const stream of [child.stdout, child.stderr]) stream.on('data', (data) => (output += data));
  child.on('error', (error) => done({ good: false, output: String(error) }));
  child.on('close', (code) => done({ good: code === 0, output }));
});

const results = await Promise.all(names.map(async (lane) => {
  for (const step of LANES[lane]) {
    const [command, cwd] = Array.isArray(step) ? step : [step, root];
    const start = Date.now();
    const { good, output } = await run(command, cwd, lane);
    console.log(`${good ? 'PASS' : 'FAIL'}  ${lane.padEnd(6)} ${((Date.now() - start) / 1000).toFixed(0).padStart(4)} s  ${command}`);
    if (!good) {
      console.log(output.trimEnd().split('\n').slice(-60).join('\n'));
      return false;
    }
  }
  return true;
}));
const passed = results.every(Boolean);
console.log(passed ? 'ALLES PASS' : 'FEHLER');
process.exit(passed ? 0 : 1);
