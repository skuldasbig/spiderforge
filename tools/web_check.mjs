// Öffnet die Web-Version in einem unsichtbaren Browser und prüft, was zu sehen ist.
//   node tools/web_check.mjs [BROWSER]      ohne Angabe: SPIDER_BROWSER, sonst Edge, Chrome oder Chromium
// Vorher bauen: cd crates/spider-app && trunk build --release
// und die Testdatei schreiben: cargo run -p spider-testkit --example write_test_program -- target/web_check/spider.exe
// Bilder davon liegen danach in target/web_check.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';

const root = path.join(import.meta.dirname, '..');
const dist = path.join(root, 'dist');
const pictures = path.join(root, 'target', 'web_check');
const browser = [process.argv[2], process.env.SPIDER_BROWSER,
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe', 'C:/Program Files/Google/Chrome/Application/chrome.exe',
  '/usr/bin/google-chrome', '/usr/bin/chromium'].find((file) => file && fs.existsSync(file));
if (!browser) throw new Error('Kein Browser gefunden: node tools/web_check.mjs BROWSER');
if (!fs.existsSync(path.join(dist, 'index.html'))) throw new Error('dist fehlt: erst trunk build --release');
const program = path.join(pictures, 'spider.exe');
if (!fs.existsSync(program)) throw new Error('target/web_check/spider.exe fehlt: siehe oben');

const types = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };
// in einem Unterordner, wie auf GitHub Pages: Verweise auf die Wurzel gehen dann ins Leere
const FOLDER = '/spiderforge/';
const server = http.createServer((request, response) => {
  const address = new URL(request.url, 'http://x').pathname;
  const name = address === FOLDER ? 'index.html' : address.slice(FOLDER.length);
  const file = path.join(dist, path.basename(name));
  if (!address.startsWith(FOLDER) || name.includes('/') || !fs.existsSync(file)) return response.writeHead(404).end();
  response.writeHead(200, { 'Content-Type': types[path.extname(name)] ?? 'application/octet-stream' }).end(fs.readFileSync(file));
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const page = `http://127.0.0.1:${server.address().port}${FOLDER}`;

const profile = fs.mkdtempSync(path.join(os.tmpdir(), 'spider-web-'));
const child = spawn(browser, ['--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--no-first-run',
  '--mute-audio', '--enable-unsafe-swiftshader', ...(process.env.CI ? ['--no-sandbox'] : []), 'about:blank'], { stdio: 'ignore' });
const wait = (ms) => new Promise((done) => setTimeout(done, ms));
let failed = 0;
const check = (name, good, detail = '') => {
  console.log(`${good ? 'PASS' : 'FAIL'}  ${name} ${detail}`);
  if (!good) failed++;
};
const until = async (test, ms = 15000) => {
  for (const end = Date.now() + ms; Date.now() < end; await wait(100)) {
    const result = await test();
    if (result) return result;
  }
  return null;
};

try {
  const portFile = path.join(profile, 'DevToolsActivePort');
  const port = await until(() => fs.existsSync(portFile) && fs.readFileSync(portFile, 'utf8').split('\n')[0]);
  const target = await until(async () => (await (await fetch(`http://127.0.0.1:${port}/json`)).json()).find((t) => t.type === 'page'));
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done) => (socket.onopen = done));
  let number = 0;
  const open = new Map();
  let chooser = null;
  const errors = [];
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (message.id) open.get(message.id)(message.result ?? message.error);
    if (message.method === 'Page.fileChooserOpened') chooser = message.params;
    if (message.method === 'Runtime.exceptionThrown') errors.push(message.params.exceptionDetails.exception?.description);
    if (message.method === 'Runtime.consoleAPICalled' && message.params.type === 'error') errors.push(JSON.stringify(message.params.args));
  };
  const call = (method, params = {}) => new Promise((done) => {
    open.set(++number, done);
    socket.send(JSON.stringify({ id: number, method, params }));
  });
  const evaluate = async (expression) => (await call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true })).result?.value;
  const shot = async (name) => {
    const { data } = await call('Page.captureScreenshot', { format: 'png' });
    fs.writeFileSync(path.join(pictures, `${name.replaceAll(' ', '_')}.png`), Buffer.from(data, 'base64'));
    return data;
  };
  // Größe des Bildes und die Farbe an einer Stelle, von links oben oder mit negativen Zahlen von rechts unten
  const colorAt = (data, x, y) => evaluate(`(async () => {
    const bytes = Uint8Array.from(atob('${data}'), (c) => c.charCodeAt(0));
    const image = await createImageBitmap(new Blob([bytes]), { colorSpaceConversion: 'none' });
    const context = new OffscreenCanvas(image.width, image.height).getContext('2d');
    context.drawImage(image, 0, 0);
    const color = context.getImageData((${x} + image.width) % image.width, (${y} + image.height) % image.height, 1, 1).data;
    return image.width + 'x' + image.height + ' ' + [...color.slice(0, 3)].join(',');
  })()`);
  const resize = (width, height, deviceScaleFactor = 1) =>
    call('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor, mobile: false });
  const click = async (x, y) => {
    for (const [type, buttons] of [['mouseMoved', 0], ['mousePressed', 1], ['mouseReleased', 0]]) {
      await call('Input.dispatchMouseEvent', { type, x, y, button: type === 'mouseMoved' ? 'none' : 'left', buttons, clickCount: 1 });
      await wait(40);
    }
  };
  // wie beim Ziehen einer Datei ins Fenster
  const drop = (bytes) => evaluate(`(async () => {
    const data = new DataTransfer();
    data.items.add(new File([Uint8Array.from(atob('${Buffer.from(bytes).toString('base64')}'), (c) => c.charCodeAt(0))], 'spider.exe'));
    const canvas = document.getElementById('table');
    for (const type of ['dragover', 'drop']) canvas.dispatchEvent(new DragEvent(type, { dataTransfer: data, bubbles: true, cancelable: true }));
  })()`);
  // Die Startseite hat unten rechts ihren Grund. Das Bild des Filzes ist aus zufälligen Farben, der Tisch also nie so.
  const PAGE = '236,233,216';
  // Wartet, bis die Ecke unten rechts so aussieht. Die Webseite selbst bekommt vorher eine andere Farbe.
  const shows = async (name, page, width = 800, height = 600, scale = 1) => {
    await resize(width, height, scale);
    await evaluate(`document.body.style.background = document.documentElement.style.background = '#f0f'`);
    let got;
    const good = await until(async () => {
      got = await colorAt(await shot(name), -3, -3);
      const [size, color] = got.split(' ');
      return size === `${width * scale}x${height * scale}` && color !== '255,0,255' && (color === PAGE) === page;
    });
    check(name, good, good ? '' : got);
  };
  const load = async () => {
    await call('Page.navigate', { url: page });
    await until(() => evaluate(`document.readyState === 'complete'`));
  };
  const stored = (key) => evaluate(`localStorage.getItem('spiderforge:${key}')`);
  const setting = async (name) => (await stored('settings.ini'))?.match(new RegExp(`^${name}=(.*)$`, 'm'))?.[1];
  const key = async (name, code) => {
    for (const type of ['rawKeyDown', 'keyUp']) await call('Input.dispatchKeyEvent', { type, key: name, code: name, windowsVirtualKeyCode: code });
    await wait(200);
  };

  await call('Page.addScriptToEvaluateOnNewDocument', { source: `
    window.tones = [];
    const start = AudioBufferSourceNode.prototype.start;
    AudioBufferSourceNode.prototype.start = function (...a) { tones.push([this.buffer.length, this.context.state]); return start.apply(this, a); };` });
  await call('Runtime.enable');
  await call('Page.enable');
  const { userAgent } = await call('Browser.getVersion');
  await call('Emulation.setUserAgentOverride', { userAgent, acceptLanguage: 'de-DE' });
  await resize(800, 600);
  await load();
  await shows('Startseite', true);

  // Sprache: die rechte der beiden Auswahlen oben links, also von rechts suchen
  const german = await shot('Startseite');
  for (let x = 160; x > 60 && !(await setting('Language')); x -= 10) await click(x, 16);
  check('Sprache ist gespeichert', (await setting('Language')) === 'en');
  await wait(200);
  const english = await shot('Startseite englisch');
  check('Sprache wechselt sofort', german !== english);

  // 2.3: eine falsche Datei wird erklärt, nichts wird gespeichert
  await drop('MZ');
  await wait(400);
  check('falsche Datei wird gemeldet', english !== (await shot('Startseite falsche Datei')) && !(await stored('original.bin')));

  // 2.5: ablegen, neu laden
  const bytes = fs.readFileSync(program);
  await drop(bytes);
  await shows('Datei abgelegt', false);
  check('Datei ist gespeichert', (await stored('original.bin'))?.length === 2 * bytes.length);
  await load();
  await shows('nach dem Neuladen', false);
  for (const [width, height, scale] of [[1200, 700, 1], [500, 300, 1], [600, 400, 2]]) {
    await shows(`Tisch ${width} x ${height} mal ${scale}`, false, width, height, scale);
  }

  // 8.1: austeilen, eine Reihe geben, Seite neu laden: Es geht genau dort weiter
  const seeded = async () => {
    await call('Page.navigate', { url: page + '?seed=11' });
    await until(() => evaluate(`document.readyState === 'complete'`));
    await wait(1200);
  };
  await evaluate(`localStorage.removeItem('spiderforge:running.sav')`);
  await seeded();
  const question = await shot('Frage nach der Schwierigkeit');
  await key('Enter', 13);
  await wait(300);
  const flying = await shot('Karten fliegen');
  const running = await until(() => stored('running.sav'));
  check('nach dem Austeilen ist das Spiel gesichert', running && question !== flying);
  await key('d', 68);
  const row = await until(async () => { const now = await stored('running.sav'); return now !== running && now; });
  check('neue Reihe ist gesichert', row);
  // Beim Fortsetzen wird alles neu gezeichnet, die runden Ecken sehen dann etwas anders aus als mitten im Spiel. Deshalb
  // zählt der Spielstand, und dass jedes Neuladen dasselbe Bild gibt.
  const reloaded = async () => {
    await load();
    await wait(1200);
    return shot('nach dem Neuladen');
  };
  const [first, second] = [await reloaded(), await reloaded()];
  check('Spiel geht nach dem Neuladen genau so weiter', (await stored('running.sav')) === row && first === second && first !== question);
  check('nichts gilt als verloren', (await setting('Losses_Easy')) === '0');

  // 7.6: zehn Karten, zehn Töne, und der Browser spielt sie wirklich
  await evaluate(`localStorage.removeItem('spiderforge:running.sav')`);
  await seeded();
  await key('Enter', 13);
  await wait(1500);
  const tones = await evaluate('window.tones');
  check('Töne beim Austeilen', tones.length >= 8 && tones.every(([length]) => length === 500) && tones.at(-1)[1] === 'running', JSON.stringify(tones.at(-1)));

  // Der Tab liegt im Hintergrund, während Karten fliegen: Danach ist alles da.
  const dealt = await until(() => stored('running.sav'));
  await key('d', 68);
  const { targetId } = await call('Target.createTarget', { url: 'about:blank' });
  await wait(1500);
  await call('Target.closeTarget', { targetId });
  await call('Page.bringToFront');
  check('Reihe ist nach einer Pause fertig', await until(async () => (await stored('running.sav')) !== dealt));

  // 4.5: Was der Browser zeigt, ist Punkt für Punkt das aufgezeichnete Bild des Originals.
  const recorded = JSON.parse(fs.readFileSync(path.join(root, 'tests', 'golden', 'games', 'one_suit.jsonl'), 'utf8').split('\n')[1]);
  const settings = (await stored('settings.ini')).replace(/AnimDeal=1/, 'AnimDeal=0');
  await evaluate(`localStorage.setItem('spiderforge:settings.ini', ${JSON.stringify(settings)}); localStorage.removeItem('spiderforge:running.sav')`);
  await resize(784, 601);
  await seeded();
  await key('Enter', 13);
  await wait(300);
  const sum = await evaluate(`(async () => {
    const bytes = Uint8Array.from(atob('${await shot('Vergleich mit dem Original')}'), (c) => c.charCodeAt(0));
    const image = await createImageBitmap(new Blob([bytes]), { colorSpaceConversion: 'none' });
    const [width, height] = [image.width, image.height - 20];
    const context = new OffscreenCanvas(width, height).getContext('2d');
    context.drawImage(image, 0, -20);
    const data = context.getImageData(0, 0, width, height).data;
    let sum = 0xCBF29CE484222325n;
    const add = (value) => { sum = BigInt.asUintN(64, (sum ^ BigInt(value)) * 0x9E3779B97F4A7C15n); sum ^= sum >> 32n; };
    add(width); add(height);
    const [left, top] = [(width - 200) / 2, height - 106];
    for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
      const text = x >= left + 10 && x < left + 200 && y >= top + 30 && y < top + 80;
      const i = (y * width + x) * 4;
      add(text ? 0 : data[i] << 16 | data[i + 1] << 8 | data[i + 2]);
    }
    return sum.toString(16).padStart(16, '0');
  })()`);
  check('Bild gleich dem Original', sum === recorded.picture, `${sum} ${recorded.picture}`);

  // 8.4: ein echter Finger zieht die Karten des ersten aufgezeichneten Zugs
  const moves = async () => parseInt((await stored('running.sav')).slice(32, 34), 16);
  const finger = (type, x, y) => call('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x, y }] });
  await call('Emulation.setTouchEmulationEnabled', { enabled: true });
  const untouched = await moves();
  await finger('touchStart', 428, 61);
  await wait(60);
  for (const x of [450, 480, 505]) { await finger('touchMove', x, 75); await wait(40); }
  await finger('touchEnd');
  check('ein Finger zieht Karten', untouched === 0 && await until(async () => (await moves()) === 1, 3000));
  await call('Emulation.setTouchEmulationEnabled', { enabled: false });

  // 2.6: dasselbe über den Auswahldialog. Der Knopf liegt unter den Verweisen, also von unten suchen.
  await evaluate(`localStorage.clear()`);
  await call('Emulation.setUserAgentOverride', { userAgent, acceptLanguage: 'de-DE' });
  await call('Page.setInterceptFileChooserDialog', { enabled: true });
  await load();
  await shows('Startseite ohne Datei', true);
  for (let y = 400; y > 230 && !chooser; y -= 8) await click(400, y);
  check('Auswahldialog öffnet sich', chooser);
  if (chooser) await call('DOM.setFileInputFiles', { files: [program], backendNodeId: chooser.backendNodeId });
  await shows('Datei ausgewählt', false);
  check('keine Fehler im Browser', errors.length === 0, errors.join('\n').slice(0, 600));
  await call('Browser.close');
} finally {
  await wait(300);
  child.kill();
  server.close();
  try {
    fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  } catch { /* der Browser räumt noch auf */ }
}
process.exit(failed ? 1 : 0);
