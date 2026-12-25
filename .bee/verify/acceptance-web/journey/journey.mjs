import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { isAbsolute, join, relative, resolve } from 'node:path';
import { setTimeout as pause } from 'node:timers/promises';
import { isDeepStrictEqual, parseArgs } from 'node:util';
import { startApplication } from './application.mjs';
import { NotRun, PageMismatch, startBrowser } from './browser.mjs';
import { stopAll } from './processes.mjs';
import { selfCheck } from './self-check.mjs';
import { walk } from './walk.mjs';

const COMMAND = 'bash .bee/verify/acceptance-web/run-web-journey';
const USAGE = `usage: run-web-journey --out <dir> [--fault <name>] [--browser <path>]
       run-web-journey --self-check --out <dir>
faults: approve-old-version, employee-can-approve, state-lost-after-reload
exit: 0 all cases pass, 1 a case failed, 2 usage, 3 the journey did not run to its end`;

const EXPECTED = {
  'wrong-password-refused': 'A wrong password is refused and opens no session.',
  'employee-submits': 'After a reload the work of the employee is version 1 and submitted.',
  'ceo-returns': 'After a reload version 1 is returned by the CEO with the note.',
  'employee-resubmits': 'After a reload the work is version 2 and submitted, with the new text.',
  'employee-cannot-approve': 'The employee sees no approve button, a forged approval gets 403 and the work stays submitted.',
  'approval-on-current-version': 'The one approval is by the CEO and on version 2.',
  'state-survives-reload': 'The state is approved before the reload, after it, for the employee and in the database.',
  'approval-history': 'The history shows submitted, returned, submitted, approved, each with its person and note.',
  'notices-held': 'Four notices are stored for the right persons and each one is held.',
  'no-outside-request': 'The browser reached the application, no page asked for another machine and no connection went to one.',
};

const plan = JSON.parse(readFileSync(new URL('../plan.json', import.meta.url), 'utf8'));
const plannedCases = plan.criteria.flatMap((criterion) => criterion.cases);

function readArguments() {
  try {
    const { values } = parseArgs({
      options: {
        out: { type: 'string' },
        fault: { type: 'string' },
        browser: { type: 'string', default: '/usr/bin/google-chrome-stable' },
        'self-check': { type: 'boolean', default: false },
      },
    });
    const faults = ['approve-old-version', 'employee-can-approve', 'state-lost-after-reload'];
    if (!values.out) throw new Error('--out is missing');
    if (values.fault !== undefined && !faults.includes(values.fault)) throw new Error(`unknown fault ${values.fault}`);
    if (values.fault && values['self-check']) throw new Error('--self-check runs every fault itself');
    return { ...values, out: resolve(values.out) };
  } catch (error) {
    console.error(`${error.message}\n${USAGE}`);
    process.exit(2);
  }
}

function evidenceNames(out) {
  const root = process.env.BEE_ACCEPTANCE_EVIDENCE;
  if (!root) return (name) => name;
  const inside = relative(resolve(root), out);
  if (inside.startsWith('..') || isAbsolute(inside)) {
    console.error(`--out ${out} is not inside BEE_ACCEPTANCE_EVIDENCE ${root}`);
    process.exit(2);
  }
  return (name) => join(inside, name);
}

async function removeWorkFolder(dir) {
  for (let round = 0, quiet = 0; round < 100 && quiet < 4; round += 1) {
    quiet = existsSync(dir) ? 0 : quiet + 1;
    rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 50 });
    await pause(50);
  }
}

async function runJourney({ out, fault, browser: binary }) {
  const nameEvidence = evidenceNames(out);
  mkdirSync(out, { recursive: true });
  for (const name of readdirSync(out)) if (/^web-.*\.(png|txt|json|log)$/.test(name)) rmSync(join(out, name));

  const startedAt = new Date().toISOString();
  const dir = mkdtempSync(join(tmpdir(), 'web-journey-'));
  const results = new Map();
  let application;
  let error = null;
  let brokenAt = null;

  const cleanUp = async () => {
    await stopAll();
    await removeWorkFolder(dir);
  };
  for (const signal of ['SIGINT', 'SIGTERM', 'SIGHUP']) {
    process.once(signal, async () => {
      await cleanUp();
      process.exit(3);
    });
  }

  const check = async (id, page, read) => {
    if (!plannedCases.includes(id)) throw new Error(`the plan does not name the case ${id}`);
    const base = {
      case: id,
      expected: EXPECTED[id],
      evidence: [],
      reproduce: `${COMMAND} --out <dir>${fault ? ` --fault ${fault}` : ''}`,
    };
    if (brokenAt && page) {
      results.set(id, { ...base, outcome: 'skip', actual: `not reached, because ${brokenAt} stopped the journey` });
      return;
    }
    let outcome;
    let actual;
    let lines;
    try {
      const { want, got } = await read();
      if (!application.running()) throw new NotRun(`the application ended during ${id}`);
      outcome = isDeepStrictEqual(got, want) ? 'pass' : 'fail';
      actual = JSON.stringify(got);
      lines = [`wanted: ${JSON.stringify(want, null, 2)}`, `read back: ${JSON.stringify(got, null, 2)}`];
    } catch (problem) {
      if (!(problem instanceof PageMismatch) || !application.running()) throw problem;
      outcome = 'fail';
      actual = problem.message;
      lines = [`read back: ${problem.message}`];
      brokenAt = id;
    }
    const evidence = [`web-${id}.txt`];
    if (page) {
      lines.push(`page text:\n${await page.evaluate('location.pathname + "\\n" + document.body.innerText')}`);
      await page.screenshot(join(out, `web-${id}.png`));
      evidence.push(`web-${id}.png`);
    }
    const head = [`case: ${id}`, `outcome: ${outcome}`, `expected: ${base.expected}`];
    writeFileSync(join(out, evidence[0]), `${[...head, ...lines].join('\n\n')}\n`);
    results.set(id, { ...base, outcome, actual, evidence: evidence.map(nameEvidence) });
  };

  try {
    application = await startApplication(dir, fault);
    const browser = await startBrowser(binary, dir);
    await walk({ browser, application, check });
  } catch (problem) {
    error = problem instanceof NotRun ? problem.message : problem.stack;
  } finally {
    if (application) writeFileSync(join(out, 'web-application.log'), application.log());
    await cleanUp();
  }

  const cases = plannedCases.map((id) => results.get(id) ?? { case: id, outcome: 'not_run', expected: EXPECTED[id] });
  const outcomes = cases.map(({ outcome }) => outcome);
  const exitCode = error || outcomes.includes('not_run') ? 3 : outcomes.every((outcome) => outcome === 'pass') ? 0 : 1;
  const summary = { fault: fault ?? null, started_at: startedAt, exit_code: exitCode, error, cases };
  writeFileSync(join(out, 'web-results.json'), `${JSON.stringify(summary, null, 2)}\n`);
  if (process.env.BEE_ACCEPTANCE_RESULTS) {
    const reported = cases.filter(({ outcome }) => outcome !== 'not_run');
    appendFileSync(process.env.BEE_ACCEPTANCE_RESULTS, reported.map((line) => `${JSON.stringify(line)}\n`).join(''));
  }
  for (const { case: id, outcome, actual } of cases) {
    console.log(`${outcome.padEnd(7)} ${id}${outcome === 'fail' || outcome === 'skip' ? `: ${actual}` : ''}`);
  }
  if (error) console.error(`the journey did not run to its end: ${error}`);
  console.log(`${outcomes.filter((outcome) => outcome === 'pass').length} of ${cases.length} cases pass, evidence in ${out}`);
  return exitCode;
}

const options = readArguments();
process.exitCode = options['self-check'] ? await selfCheck(options, plannedCases) : await runJourney(options);
