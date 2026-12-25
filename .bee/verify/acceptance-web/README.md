# Web trial sample

Read this when you prepare the web wave of behavior acceptance (decision D13), or when you want to copy its journey to a real application.

This folder holds a small approval application and a journey that drives it in a real Chrome. An employee submits work, the CEO returns it, the employee submits it again and the CEO approves it.

**This sample is no proof about any real application project.** It shows that the journey works and that it finds three known faults in this sample. It says nothing about the screens, the data or the rights of another application.

## Run it

```bash
bash .bee/verify/acceptance-web/run-web-journey --out <dir>
bash .bee/verify/acceptance-web/run-web-journey --out <dir> --fault approve-old-version
bash .bee/verify/acceptance-web/run-web-journey --self-check --out <dir>
```

It needs Python 3, Node with `node:sqlite` and a built-in `WebSocket` (run so far with Node 26.13 only), and `/usr/bin/google-chrome-stable` (`--browser <path>` names another Chrome). It installs nothing.

| Exit | Meaning |
|---|---|
| 0 | All cases pass |
| 1 | A case failed |
| 2 | Wrong use |
| 3 | The journey did not run to its end, for example because the browser did not start. The cases it did not reach are `not_run`, never `pass` |

Each case leaves `web-<case>.txt` with the text that was read back, and a screenshot. `web-results.json` holds all outcomes. A new run replaces the `web-*` files in the same folder.

`--self-check` runs the good build, the three faults, and a browser that cannot start. It ends 0 only when each fault fails its own case and no other. It never writes to `BEE_ACCEPTANCE_RESULTS`, because its faults fail on purpose.

| Fault | What goes wrong | Case that must fail |
|---|---|---|
| `approve-old-version` | The approval lands on the version before the current one | `approval-on-current-version` |
| `employee-can-approve` | The employee sees the button and the server accepts the approval | `employee-cannot-approve` |
| `state-lost-after-reload` | The page shows approved once, but the state is not stored | `state-survives-reload` |

## Run it through bee

`plan.json` is a plan in the form `bee-acceptance-plan/1`. Its `harness` holds the journey but not `app/`, because the application is the build under test: a locked copy of it would hide the fault of a new build. `plan.json` names no `feature`, so no merge door takes this sample for the plan of a feature.

`--out` must be inside `BEE_ACCEPTANCE_EVIDENCE` when that variable is set, because the result lines name their evidence relative to it.

## Limits of the network case

- Chrome runs with a rule that blocks every address except 127.0.0.1. `no-outside-request` then reads two sources: what the pages asked for, and the network log of Chrome.
- Chrome itself still tries to reach Google. The rule stops that, and the case fails when one lookup or connection gets through.
- The case watches the browser, not the Python process. The application has no code that sends anything: it stores each notice in the outbox as `held`, and the database accepts no other status.

## What a real application project must supply

1. **Test accounts.** One for each role in the journey, with the same rights as real users of that role and no access to real data. The passwords come from the environment of the run, never from a file in git. This sample makes new ones for each run.
2. **A test address.** A copy of the application with its own database, started from the exact build under test. It is not the production address.
3. **Blocked notices.** Mail, chat and push must end in a store that the journey can read. The project shows how they are blocked before the first run, because a journey cannot take a sent message back.
4. **A way to read the stored state.** A read-only database account or an API for the person, the version, the state and the history. A page alone can show a state that was never stored.
5. **The owner who approves.** A named person who confirms the criteria before the code and decides on acceptance after the run. An agent cannot take this part.

The project then writes its own plan and its own journey, and shows that the journey fails on a build with a known fault. Until that is done, the web trial of that project is `not measured`.
