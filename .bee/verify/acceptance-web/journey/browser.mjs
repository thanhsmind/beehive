import { once } from 'node:events';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { launch } from './processes.mjs';

const WAIT_MS = 20000;

export class NotRun extends Error {}
export class PageMismatch extends Error {}

export function within(promise, what, ms = WAIT_MS) {
  let timer;
  const limit = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new NotRun(`${what} took longer than ${ms / 1000} s`)), ms);
  });
  return Promise.race([promise, limit]).finally(() => clearTimeout(timer));
}

export async function startBrowser(binary, dir) {
  const config = join(dir, 'config');
  const netLog = join(dir, 'net-log.json');
  mkdirSync(config, { recursive: true });
  const child = launch(
    binary,
    [
      '--headless=new',
      '--remote-debugging-address=127.0.0.1',
      '--remote-debugging-port=0',
      `--user-data-dir=${join(dir, 'profile')}`,
      `--log-net-log=${netLog}`,
      '--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1',
      '--no-proxy-server',
      '--no-first-run',
      '--no-default-browser-check',
      '--disable-background-networking',
      '--disable-component-update',
      '--disable-default-apps',
      '--disable-extensions',
      '--disable-sync',
      '--disable-breakpad',
      '--window-size=1000,1000',
      'about:blank',
    ],
    { stdio: ['ignore', 'ignore', 'pipe'], env: { ...process.env, XDG_CONFIG_HOME: config } },
  );
  let stderr = '';
  const address = new Promise((resolve, reject) => {
    child.on('error', (error) => reject(new NotRun(`the browser did not start: ${error.message}`)));
    child.on('exit', (code, signal) =>
      reject(new NotRun(`the browser did not start: ${binary} ended with ${signal ?? code}`)),
    );
    child.stderr.on('data', (chunk) => {
      stderr += chunk;
      const found = stderr.match(/DevTools listening on (ws:\/\/\S+)/);
      if (found) resolve(found[1]);
    });
  });
  try {
    const connection = await connect(await within(address, 'the start of the browser'));
    return new Browser(child, connection, netLog);
  } catch (error) {
    throw error instanceof NotRun ? new NotRun(`${error.message}\n${stderr.trim()}`.trim()) : error;
  }
}

async function connect(url) {
  const socket = new WebSocket(url);
  await within(
    new Promise((resolve, reject) => {
      socket.addEventListener('open', resolve);
      socket.addEventListener('error', () => reject(new NotRun(`the debugging port ${url} refused the connection`)));
    }),
    'the connection to the debugging port',
  );
  return new Connection(socket);
}

class Connection {
  constructor(socket) {
    this.socket = socket;
    this.lastId = 0;
    this.pending = new Map();
    this.waiting = new Set();
    this.requested = new Set();
    socket.addEventListener('message', ({ data }) => this.receive(JSON.parse(data)));
    socket.addEventListener('close', () => {
      const lost = new NotRun('the browser closed its debugging port');
      for (const { reject } of [...this.pending.values(), ...this.waiting]) reject(lost);
      this.pending.clear();
      this.waiting.clear();
    });
  }

  receive(message) {
    if (message.id) {
      const { resolve, reject, method } = this.pending.get(message.id);
      this.pending.delete(message.id);
      if (message.error) reject(new NotRun(`${method}: ${message.error.message}`));
      else resolve(message.result);
      return;
    }
    if (message.method === 'Network.requestWillBeSent') this.requested.add(message.params.request.url);
    for (const waiter of this.waiting) {
      if (waiter.sessionId === message.sessionId && waiter.event === message.method) {
        this.waiting.delete(waiter);
        waiter.resolve(message.params);
      }
    }
  }

  send(method, params = {}, sessionId) {
    const id = ++this.lastId;
    const reply = new Promise((resolve, reject) => this.pending.set(id, { resolve, reject, method }));
    this.socket.send(JSON.stringify({ id, method, params, sessionId }));
    return within(reply, method);
  }

  next(event, sessionId) {
    const seen = new Promise((resolve, reject) => this.waiting.add({ event, sessionId, resolve, reject }));
    seen.catch(() => {});
    return within(seen, event);
  }
}

class Browser {
  constructor(child, connection, netLog) {
    this.child = child;
    this.connection = connection;
    this.netLog = netLog;
  }

  async openPage() {
    const { browserContextId } = await this.connection.send('Target.createBrowserContext');
    const { targetId } = await this.connection.send('Target.createTarget', { url: 'about:blank', browserContextId });
    const { sessionId } = await this.connection.send('Target.attachToTarget', { targetId, flatten: true });
    const page = new Page(this.connection, sessionId);
    await page.send('Page.enable');
    await page.send('Network.enable');
    return page;
  }

  async close() {
    const ended = this.child.exitCode === null ? once(this.child, 'exit') : null;
    await this.connection.send('Browser.close');
    await within(Promise.resolve(ended), 'the end of the browser');
    return { requested: [...this.connection.requested].sort(), contacted: readNetLog(this.netLog) };
  }
}

class Page {
  constructor(connection, sessionId) {
    this.connection = connection;
    this.sessionId = sessionId;
  }

  send(method, params) {
    return this.connection.send(method, params, this.sessionId);
  }

  async loadAfter(action) {
    const loaded = this.connection.next('Page.loadEventFired', this.sessionId);
    loaded.catch(() => {});
    await action();
    await loaded;
  }

  async open(url) {
    await this.loadAfter(async () => {
      const { errorText } = await this.send('Page.navigate', { url });
      if (errorText) throw new NotRun(`${url} did not open: ${errorText}`);
    });
  }

  async reload() {
    await this.loadAfter(() => this.send('Page.reload', { ignoreCache: true }));
  }

  async evaluate(expression) {
    const { result, exceptionDetails } = await this.send('Runtime.evaluate', {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (exceptionDetails) {
      throw new NotRun(`the page script failed: ${exceptionDetails.exception?.description ?? exceptionDetails.text}`);
    }
    return result.value;
  }

  async click(selector) {
    const point = await this.evaluate(`(() => {
      const element = document.querySelector(${JSON.stringify(selector)});
      if (!element) return null;
      element.scrollIntoView({ block: 'center', behavior: 'instant' });
      const box = element.getBoundingClientRect();
      const x = box.x + box.width / 2, y = box.y + box.height / 2;
      return element.contains(document.elementFromPoint(x, y)) ? { x, y } : null;
    })()`);
    if (!point) {
      const heading = await this.evaluate('location.pathname + " " + (document.querySelector("h1")?.innerText ?? "")');
      throw new PageMismatch(`the page ${heading} shows nothing to click at ${selector}`);
    }
    for (const type of ['mousePressed', 'mouseReleased']) {
      await this.send('Input.dispatchMouseEvent', { type, ...point, button: 'left', clickCount: 1 });
    }
  }

  async fill(selector, value) {
    await this.click(selector);
    await this.send('Input.insertText', { text: value });
  }

  async clickThrough(selector) {
    await this.loadAfter(() => this.click(selector));
  }

  async screenshot(path) {
    const { data } = await this.send('Page.captureScreenshot', { format: 'png' });
    writeFileSync(path, Buffer.from(data, 'base64'));
  }
}

function readNetLog(path) {
  const { constants, events } = JSON.parse(readFileSync(path, 'utf8'));
  const { TCP_CONNECT_ATTEMPT, UDP_CONNECT, UDP_BYTES_SENT, HOST_RESOLVER_SYSTEM_TASK, HOST_RESOLVER_DNS_TASK } =
    constants.logEventTypes;
  const lookups = [HOST_RESOLVER_SYSTEM_TASK, HOST_RESOLVER_DNS_TASK];
  if ([TCP_CONNECT_ATTEMPT, UDP_CONNECT, UDP_BYTES_SENT, ...lookups].includes(undefined)) {
    throw new NotRun('this browser writes a network log with other event names');
  }
  const udpAddress = new Map();
  const contacted = new Set();
  for (const { type, source, params } of events) {
    if (type === TCP_CONNECT_ATTEMPT && params?.address) contacted.add(`tcp ${params.address}`);
    if (lookups.includes(type)) contacted.add('a name lookup');
    if (type === UDP_CONNECT && params?.address) udpAddress.set(source.id, params.address);
    if (type === UDP_BYTES_SENT) contacted.add(`udp ${params?.address ?? udpAddress.get(source.id) ?? 'unknown'}`);
  }
  return [...contacted].sort();
}
