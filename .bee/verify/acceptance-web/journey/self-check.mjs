import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isDeepStrictEqual } from 'node:util';

const JOURNEY = fileURLToPath(new URL('./journey.mjs', import.meta.url));

const BUILDS = [
  { name: 'good', args: [], exit: 0, failing: [] },
  { name: 'approve-old-version', exit: 1, failing: ['approval-on-current-version'] },
  { name: 'employee-can-approve', exit: 1, failing: ['employee-cannot-approve'] },
  { name: 'state-lost-after-reload', exit: 1, failing: ['state-survives-reload'] },
  { name: 'no-browser', args: ['--browser', '/bin/false'], exit: 3, notRun: true },
];

export async function selfCheck({ out, browser }, plannedCases) {
  mkdirSync(out, { recursive: true });
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('BEE_ACCEPTANCE_')));
  const report = [];
  for (const { name, args = ['--fault', name], exit, failing, notRun } of BUILDS) {
    const dir = join(out, name);
    const chosen = args.includes('--browser') ? args : [...args, '--browser', browser];
    const child = spawn(process.execPath, [JOURNEY, '--out', dir, ...chosen], { env, stdio: ['ignore', 'pipe', 'pipe'] });
    let output = '';
    child.stdout.on('data', (chunk) => (output += chunk));
    child.stderr.on('data', (chunk) => (output += chunk));
    const [exitCode] = await once(child, 'close');
    const { cases } = JSON.parse(readFileSync(join(dir, 'web-results.json'), 'utf8'));
    const got = Object.fromEntries(cases.map((line) => [line.case, line.outcome]));
    const want = Object.fromEntries(
      plannedCases.map((id) => [id, notRun ? 'not_run' : failing.includes(id) ? 'fail' : 'pass']),
    );
    const ok = exitCode === exit && isDeepStrictEqual(got, want);
    report.push({ build: name, ok, exit_code: exitCode, wanted_exit_code: exit, wanted: want, got });
    const seen = notRun ? 'every case is not run' : failing.length ? `only ${failing.join(', ')} fails` : 'every case passes';
    console.log(`${ok ? 'ok    ' : 'NOT OK'} ${name}: exit ${exitCode}, wanted: ${seen}`);
    if (!ok) console.log(output);
  }
  writeFileSync(join(out, 'self-check.json'), `${JSON.stringify(report, null, 2)}\n`);
  const passed = report.filter(({ ok }) => ok).length;
  console.log(`${passed} of ${report.length} builds gave the wanted result, evidence in ${out}`);
  return passed === report.length ? 0 : 1;
}
