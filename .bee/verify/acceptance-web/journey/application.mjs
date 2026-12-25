import { randomBytes } from 'node:crypto';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { DatabaseSync } from 'node:sqlite';
import { fileURLToPath } from 'node:url';
import { NotRun, within } from './browser.mjs';
import { launch } from './processes.mjs';

const SERVER = fileURLToPath(new URL('../app/server.py', import.meta.url));

export async function startApplication(dir, fault) {
  const path = join(dir, 'application.sqlite');
  const accounts = {
    employee: { login: 'employee.test', name: 'Lan Test', password: randomBytes(18).toString('base64url') },
    ceo: { login: 'ceo.test', name: 'Minh Test', password: randomBytes(18).toString('base64url') },
  };
  const child = launch('python3', [SERVER, '--db', path, ...(fault ? ['--fault', fault] : [])], {
    stdio: ['ignore', 'pipe', 'pipe'],
    env: {
      ...process.env,
      ACCEPTANCE_WEB_EMPLOYEE_PASSWORD: accounts.employee.password,
      ACCEPTANCE_WEB_CEO_PASSWORD: accounts.ceo.password,
    },
  });
  let stderr = '';
  child.stderr.on('data', (chunk) => (stderr += chunk));
  const firstLine = new Promise((resolve, reject) => {
    createInterface({ input: child.stdout }).once('line', resolve);
    child.on('error', (error) => reject(new NotRun(`the application did not start: ${error.message}`)));
    child.on('exit', (code) => reject(new NotRun(`the application did not start: exit ${code}\n${stderr.trim()}`)));
  });
  firstLine.catch(() => {});
  const { url } = JSON.parse(await within(firstLine, 'the start of the application'));
  return {
    url,
    accounts,
    database: new Database(path),
    running: () => child.exitCode === null && child.signalCode === null,
    log: () => stderr,
  };
}

class Database {
  constructor(path) {
    this.path = path;
  }

  rows(sql, ...values) {
    const db = new DatabaseSync(this.path, { readOnly: true });
    try {
      return db.prepare(sql).all(...values).map((row) => ({ ...row }));
    } finally {
      db.close();
    }
  }

  work(id) {
    const [work] = this.rows(
      `SELECT p.name AS owner, w.version, w.state, v.body FROM works w
       JOIN people p ON p.login = w.owner
       JOIN versions v ON v.work_id = w.id AND v.version = w.version WHERE w.id = ?`,
      id,
    );
    const history = this.rows(
      `SELECT h.action, h.version, p.name AS person, h.note FROM history h
       JOIN people p ON p.login = h.actor WHERE h.work_id = ? ORDER BY h.id`,
      id,
    );
    return { ...work, history };
  }

  notices(id) {
    return this.rows(
      `SELECT p.name AS "to", o.message, o.status FROM outbox o
       JOIN people p ON p.login = o.recipient WHERE o.work_id = ? ORDER BY o.id`,
      id,
    );
  }

  sessions() {
    return this.rows('SELECT count(*) AS count FROM sessions')[0].count;
  }
}
