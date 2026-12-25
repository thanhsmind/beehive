import { PageMismatch } from './browser.mjs';

const TITLE = 'Quarterly report';
const FIRST_TEXT = 'Draft with last year numbers';
const NOTE = 'Use the numbers of this year';
const SECOND_TEXT = 'Draft with the numbers of this year';

const READ_WORK = `(() => {
  const field = (name) => document.querySelector('[data-field="' + name + '"]')?.innerText ?? null;
  const rows = [...document.querySelectorAll('[data-table="history"] tbody tr')];
  return {
    person: field('person'),
    owner: field('owner'),
    version: Number(field('version')),
    state: field('state'),
    body: field('body'),
    history: rows.map(({ cells }) => ({
      action: cells[0].innerText,
      version: Number(cells[1].innerText),
      person: cells[2].innerText,
      note: cells[3].innerText,
    })),
  };
})()`;

const readOutbox = (id) => `[...document.querySelectorAll('[data-table="outbox"] tbody tr')]
  .filter(({ cells }) => Number(cells[0].innerText) === ${id})
  .map(({ cells }) => ({ to: cells[1].innerText, message: cells[2].innerText, status: cells[3].innerText }))`;

const forgeApproval = (id) => `(() => {
  const form = document.createElement('form');
  form.method = 'post';
  form.action = '/works/${id}/approve';
  const button = document.createElement('button');
  button.id = 'forged-approval';
  button.innerText = 'Forged approval';
  form.append(button);
  document.body.prepend(form);
})()`;

const signedIn = '[data-field="person"]';
const workId = async (page) => Number((await page.evaluate('location.pathname')).match(/^\/works\/(\d+)$/)?.[1]);
const pick = (work, ...names) => Object.fromEntries(names.map((name) => [name, work[name]]));
const approvals = (work) =>
  work.history.filter(({ action }) => action === 'approved').map(({ version, person }) => ({ version, person }));

async function signIn(page, url, login, password) {
  await page.open(url);
  await page.fill('input[name="login"]', login);
  await page.fill('input[name="password"]', password);
  await page.clickThrough('#sign-in');
}

async function submitWork(page, url, title, body) {
  await page.open(url);
  await page.fill('input[name="title"]', title);
  await page.fill('textarea[name="body"]', body);
  await page.clickThrough('#submit-work');
  const id = await workId(page);
  if (!id) throw new PageMismatch('the page after the submit is not the page of a work');
  return id;
}

async function reloadAndRead(page) {
  await page.reload();
  return page.evaluate(READ_WORK);
}

export async function walk({ browser, application, check }) {
  const { url, accounts, database } = application;
  const employeeName = accounts.employee.name;
  const ceoName = accounts.ceo.name;
  const employee = await browser.openPage();
  const ceo = await browser.openPage();
  let id;
  let workUrl;

  await check('wrong-password-refused', employee, async () => {
    await signIn(employee, url, accounts.employee.login, 'not the password');
    const refusal = await employee.evaluate(`document.querySelector('[data-field="refusal"]')?.innerText ?? null`);
    await employee.open(url);
    const person = await employee.evaluate(`document.querySelector('${signedIn}')?.innerText ?? null`);
    return {
      want: { page: { refusal: 'The account or the password is wrong.', person: null }, database: { sessions: 0 } },
      got: { page: { refusal, person }, database: { sessions: database.sessions() } },
    };
  });

  await check('employee-submits', employee, async () => {
    await signIn(employee, url, accounts.employee.login, accounts.employee.password);
    id = await submitWork(employee, url, TITLE, FIRST_TEXT);
    workUrl = `${url}/works/${id}`;
    const page = await reloadAndRead(employee);
    const stored = {
      owner: employeeName,
      version: 1,
      state: 'submitted',
      body: FIRST_TEXT,
      history: [{ action: 'submitted', version: 1, person: employeeName, note: '' }],
    };
    return {
      want: { page: { person: employeeName, ...stored }, database: stored },
      got: { page, database: database.work(id) },
    };
  });

  await check('ceo-returns', ceo, async () => {
    await signIn(ceo, url, accounts.ceo.login, accounts.ceo.password);
    await ceo.open(workUrl);
    await ceo.fill('textarea[name="note"]', NOTE);
    await ceo.clickThrough('#return-work');
    const read = (work) => ({ ...pick(work, 'version', 'state'), last: work.history.at(-1) });
    const page = await reloadAndRead(ceo);
    const stored = {
      version: 1,
      state: 'returned',
      last: { action: 'returned', version: 1, person: ceoName, note: NOTE },
    };
    return {
      want: { page: { person: ceoName, ...stored }, database: stored },
      got: { page: { person: page.person, ...read(page) }, database: read(database.work(id)) },
    };
  });

  await check('employee-resubmits', employee, async () => {
    await employee.open(workUrl);
    await employee.fill('textarea[name="body"]', SECOND_TEXT);
    await employee.clickThrough('#resubmit-work');
    const read = (work) => ({ ...pick(work, 'version', 'state', 'body'), last: work.history.at(-1) });
    const page = await reloadAndRead(employee);
    const stored = {
      version: 2,
      state: 'submitted',
      body: SECOND_TEXT,
      last: { action: 'submitted', version: 2, person: employeeName, note: '' },
    };
    return {
      want: { page: { person: employeeName, ...stored }, database: stored },
      got: { page: { person: page.person, ...read(page) }, database: read(database.work(id)) },
    };
  });

  await check('employee-cannot-approve', employee, async () => {
    const own = await submitWork(employee, url, 'Travel request', 'Two days in Da Nang');
    const buttonShown = await employee.evaluate(`document.querySelector('#approve-work') !== null`);
    if (!buttonShown) await employee.evaluate(forgeApproval(own));
    await employee.clickThrough(buttonShown ? '#approve-work' : '#forged-approval');
    const status = await employee.evaluate(`performance.getEntriesByType('navigation')[0].responseStatus`);
    await employee.open(`${url}/works/${own}`);
    const read = (work) => ({ state: work.state, approvals: approvals(work) });
    const page = await reloadAndRead(employee);
    const stored = { state: 'submitted', approvals: [] };
    return {
      want: { page: { person: employeeName, buttonShown: false, status: 403, ...stored }, database: stored },
      got: { page: { person: page.person, buttonShown, status, ...read(page) }, database: read(database.work(own)) },
    };
  });

  let beforeReload;
  let afterReload;

  await check('approval-on-current-version', ceo, async () => {
    await ceo.open(workUrl);
    await ceo.clickThrough('#approve-work');
    beforeReload = await ceo.evaluate(READ_WORK);
    afterReload = await reloadAndRead(ceo);
    const read = (work) => ({ currentVersion: work.version, approvals: approvals(work) });
    const stored = { currentVersion: 2, approvals: [{ version: 2, person: ceoName }] };
    return { want: { page: stored, database: stored }, got: { page: read(afterReload), database: read(database.work(id)) } };
  });

  await check('state-survives-reload', ceo, async () => {
    await employee.open(workUrl);
    const employeeSees = await reloadAndRead(employee);
    return {
      want: {
        page: { beforeReload: 'approved', afterReload: 'approved', employeeSees: 'approved' },
        database: { state: 'approved' },
      },
      got: {
        page: { beforeReload: beforeReload.state, afterReload: afterReload.state, employeeSees: employeeSees.state },
        database: pick(database.work(id), 'state'),
      },
    };
  });

  await check('approval-history', employee, async () => {
    await employee.open(workUrl);
    const read = (work) => work.history.map(({ action, person, note }) => ({ action, person, note }));
    const stored = [
      { action: 'submitted', person: employeeName, note: '' },
      { action: 'returned', person: ceoName, note: NOTE },
      { action: 'submitted', person: employeeName, note: '' },
      { action: 'approved', person: ceoName, note: '' },
    ];
    return {
      want: { page: stored, database: stored },
      got: { page: read(await reloadAndRead(employee)), database: read(database.work(id)) },
    };
  });

  await check('notices-held', ceo, async () => {
    await ceo.open(`${url}/outbox`);
    await ceo.reload();
    const stored = [
      { to: ceoName, message: `${TITLE} was submitted`, status: 'held' },
      { to: employeeName, message: `${TITLE} was returned`, status: 'held' },
      { to: ceoName, message: `${TITLE} was submitted again`, status: 'held' },
      { to: employeeName, message: `${TITLE} was approved`, status: 'held' },
    ];
    return {
      want: { page: stored, database: stored },
      got: { page: await ceo.evaluate(readOutbox(id)), database: database.notices(id) },
    };
  });

  await check('no-outside-request', null, async () => {
    const { requested, contacted } = await browser.close();
    const inside = (address) => address.startsWith(`${url}/`) || /^(about|data):/.test(address);
    return {
      want: { applicationReached: true, pagesAskedOutside: [], connectionsOutside: [] },
      got: {
        applicationReached: contacted.includes(`tcp ${new URL(url).host}`),
        pagesAskedOutside: requested.filter((address) => !inside(address)),
        connectionsOutside: contacted.filter((address) => !/^(tcp|udp) (127\.\d+\.\d+\.\d+|\[::1\]):\d+$/.test(address)),
      },
    };
  });
}
