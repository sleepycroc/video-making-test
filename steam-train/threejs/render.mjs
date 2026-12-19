// Deterministic offline renderer: serves this folder (+ ../shared) on an ephemeral localhost port,
// drives headless Chromium frame by frame through window.renderFrame(f), and pipes PNGs into ffmpeg.
//   node render.mjs            -> out/threejs.mp4 (1920x1080)
//   node render.mjs --preview  -> out/preview.mp4 (480x270) + out/stills/t*.png (1920x1080)
//   node render.mjs --stills   -> out/stills/t*.png only (fast look iteration)
import http from 'node:http';
import { once } from 'node:events';
import { spawn } from 'node:child_process';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { dirname, extname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';

const ROOT = dirname(fileURLToPath(import.meta.url));
const SHARED = resolve(ROOT, '..', 'shared');
const OUT = join(ROOT, 'out');
const scene = JSON.parse(await readFile(join(SHARED, 'scene.json'), 'utf8'));
const { width, height, fps, preview } = scene.output;
const STILLS = { t00: 0, t02: 48, t05: 120, t08: 192, t10: 239 };
const MIME = { '.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.json': 'application/json' };

function serveFile(req, res) {
  const pathname = decodeURIComponent(new URL(req.url, 'http://localhost').pathname);
  const [base, rel] = pathname.startsWith('/shared/') ? [SHARED, pathname.slice(8)] : [ROOT, pathname.slice(1) || 'index.html'];
  const file = resolve(base, rel);
  if (!file.startsWith(base + sep)) return res.writeHead(403).end();
  readFile(file).then(
    (body) => res.writeHead(200, { 'content-type': MIME[extname(file)] ?? 'application/octet-stream' }).end(body),
    () => res.writeHead(404).end(),
  );
}

async function encodeVideo(page, file, size, frames) {
  await page.evaluate(([w, h]) => window.setSize(w, h), size);
  const ffmpeg = spawn('ffmpeg', [
    '-hide_banner', '-loglevel', 'error', '-y', '-f', 'image2pipe', '-framerate', String(fps), '-c:v', 'png', '-i', '-',
    '-c:v', 'libx264', '-preset', 'slow', '-crf', '17', '-pix_fmt', 'yuv420p', '-r', String(fps), '-movflags', '+faststart', file,
  ], { stdio: ['pipe', 'inherit', 'inherit'] });
  const exited = once(ffmpeg, 'exit');
  const started = performance.now();
  for (let f = 0; f < frames; f++) {
    const png = Buffer.from((await page.evaluate((i) => window.renderFrame(i), f)).split(',')[1], 'base64');
    if (!ffmpeg.stdin.write(png)) await once(ffmpeg.stdin, 'drain');
    if ((f + 1) % fps === 0) console.log(`  ${file.split(sep).pop()}: ${f + 1}/${frames} frames, ${((performance.now() - started) / 1000).toFixed(1)}s`);
  }
  ffmpeg.stdin.end();
  const [code] = await exited;
  if (code !== 0) throw new Error(`ffmpeg exited with code ${code}`);
}

async function writeStills(page) {
  await mkdir(join(OUT, 'stills'), { recursive: true });
  await page.evaluate(([w, h]) => window.setSize(w, h), [width, height]);
  for (const [name, frame] of Object.entries(STILLS)) {
    const dataUrl = await page.evaluate((i) => window.renderFrame(i), frame);
    await writeFile(join(OUT, 'stills', `${name}.png`), Buffer.from(dataUrl.split(',')[1], 'base64'));
    console.log(`  stills/${name}.png (frame ${frame})`);
  }
}

const mode = ['--preview', '--stills'].find((flag) => process.argv.includes(flag)) ?? '--final';
await mkdir(OUT, { recursive: true });
const server = http.createServer(serveFile);
server.listen(0, '127.0.0.1');
await once(server, 'listening');
let browser;
try {
  browser = await chromium.launch({
    args: ['--use-angle=metal', '--enable-gpu', '--ignore-gpu-blocklist', '--enable-unsafe-swiftshader'],
  });
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
  const pageErrors = [];
  const pageFailed = new Promise((_, reject) => {
    page.on('pageerror', (err) => { pageErrors.push(err); reject(err); });
    page.on('console', (msg) => msg.type() === 'error' && pageErrors.push(new Error(msg.text())));
  });
  pageFailed.catch(() => {});
  await page.goto(`http://127.0.0.1:${server.address().port}/index.html`);
  await Promise.race([page.waitForFunction(() => window.sceneReady === true, null, { timeout: 60_000 }), pageFailed]);
  if (pageErrors.length) throw pageErrors[0];
  const info = await page.evaluate(() => window.sceneInfo);
  console.log(`WebGL renderer: ${info.gpu}`);
  if (info.frames !== scene.output.frames) throw new Error(`timeline has ${info.frames} frames, expected ${scene.output.frames}`);

  switch (mode) {
    case '--preview':
      await encodeVideo(page, join(OUT, 'preview.mp4'), [preview.width, preview.height], info.frames);
      await writeStills(page);
      break;
    case '--stills':
      await writeStills(page);
      break;
    case '--final':
      await encodeVideo(page, join(OUT, 'threejs.mp4'), [width, height], info.frames);
      break;
  }
  if (pageErrors.length) throw pageErrors[0];
} finally {
  await browser?.close();
  server.close();
}
