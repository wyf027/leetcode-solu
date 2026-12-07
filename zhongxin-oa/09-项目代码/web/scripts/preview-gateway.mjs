import { createReadStream } from 'node:fs';
import { stat } from 'node:fs/promises';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const defaultMobile = fileURLToPath(new URL('../../mobile/build/web/', import.meta.url));
const mobile = path.resolve(process.env.OAI_MOBILE_ROOT || defaultMobile);
const webPort = Number(process.env.OAI_WEB_PORT || 18974);
const apiPort = Number(process.env.OAI_API_PORT || 18975);
const listenPort = Number(process.env.OAI_PREVIEW_PORT || 18973);
const listenHost = process.env.OAI_PREVIEW_HOST || '127.0.0.1';
const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.woff2': 'font/woff2',
  '.ttf': 'font/ttf',
  '.wasm': 'application/wasm',
};

function send(response, status, body) {
  response.writeHead(status, { 'Content-Type': 'text/plain; charset=utf-8' });
  response.end(body);
}

function forward(req, res, port) {
  const upstream = http.request({
    host: '127.0.0.1',
    port,
    method: req.method,
    path: req.url,
    headers: { ...req.headers, 'x-forwarded-host': req.headers.host, 'x-forwarded-proto': 'http' },
  }, reply => {
    res.writeHead(reply.statusCode || 502, reply.headers);
    reply.pipe(res);
  });
  upstream.on('error', () => {
    if (!res.headersSent) send(res, 502, '预览进程暂未就绪，请稍后刷新');
    else res.destroy();
  });
  req.on('aborted', () => upstream.destroy());
  res.on('close', () => upstream.destroy());
  req.pipe(upstream);
}

async function phone(req, res, pathname) {
  if (req.method !== 'GET' && req.method !== 'HEAD') return send(res, 405, '请求方法不可用');
  let target = path.resolve(mobile, pathname.slice('/mobile/'.length) || 'index.html');
  if (!target.startsWith(mobile + path.sep)) return send(res, 404, '路径不存在');
  let entry = await stat(target).catch(() => undefined);
  if (!entry?.isFile() && !path.extname(target)) {
    target = path.join(mobile, 'index.html');
    entry = await stat(target).catch(() => undefined);
  }
  if (!entry?.isFile()) return send(res, 404, '手机端资源未找到');
  res.writeHead(200, {
    'Content-Type': types[path.extname(target)] || 'application/octet-stream',
    'Content-Length': entry.size,
    'Cache-Control': 'no-cache',
    'X-Content-Type-Options': 'nosniff',
  });
  if (req.method === 'HEAD') return res.end();
  const file = createReadStream(target);
  file.on('error', () => res.destroy());
  file.pipe(res);
}

http.createServer((req, res) => {
  let pathname;
  try {
    pathname = decodeURIComponent(new URL(req.url, 'http://localhost').pathname);
  } catch {
    return send(res, 400, '无效路径');
  }
  if (pathname === '/mobile') {
    res.writeHead(302, { Location: '/mobile/' });
    return res.end();
  }
  if (pathname.startsWith('/mobile/')) {
    return phone(req, res, pathname).catch(() => {
      if (res.headersSent) res.destroy();
      else send(res, 500, '无法读取手机端资源');
    });
  }
  forward(req, res, pathname === '/api' || pathname.startsWith('/api/') ? apiPort : webPort);
}).listen(listenPort, listenHost, () => {
  process.stdout.write(`OAI preview listening at http://${listenHost}:${listenPort}\n`);
});
