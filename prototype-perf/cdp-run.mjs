// Launch headless Chrome, optionally apply CDP Emulation.setCPUThrottlingRate, run one page, wait for its report.
// usage: node cdp-run.mjs <tag> <rate> <query>   (server.mjs must be running on :8064)
import { spawn } from 'node:child_process';
import { existsSync, rmSync } from 'node:fs';
const [tag, rate = '1', query = ''] = process.argv.slice(2);
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const port = 9300 + Math.floor(Math.random() * 500);
const profile = new URL(`./target/chrome-profile-${port}`, import.meta.url).pathname;
const ch = spawn(CHROME, ['--headless=new', '--autoplay-policy=no-user-gesture-required', '--no-first-run',
  `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, 'about:blank'], { stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const report = new URL(`./results/report-${tag}.json`, import.meta.url).pathname;
rmSync(report, { force: true });
try {
  let page;
  for (let i = 0; i < 50 && !page; i++) {
    await sleep(200);
    try { page = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === 'page'); } catch {}
  }
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((r) => ws.addEventListener('open', r, { once: true }));
  let id = 0;
  const send = (method, params = {}) => new Promise((res) => {
    const my = ++id;
    const h = (ev) => { const m = JSON.parse(ev.data); if (m.id === my) { ws.removeEventListener('message', h); res(m); } };
    ws.addEventListener('message', h);
    ws.send(JSON.stringify({ id: my, method, params }));
  });
  if (Number(rate) > 1) console.log(tag, 'throttle', rate, JSON.stringify(await send('Emulation.setCPUThrottlingRate', { rate: Number(rate) })));
  await send('Page.navigate', { url: `http://localhost:8064/?tag=${tag}&auto=1&${query}` });
  for (let i = 0; i < 600 && !existsSync(report); i++) await sleep(500);
  ws.close();
} finally {
  ch.kill();
  await sleep(300);
  rmSync(profile, { recursive: true, force: true });
}
