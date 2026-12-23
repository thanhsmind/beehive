# pssd-1t — check of commit 9a485d1cb under CPU contention

## Result

The fix holds. The named test ran 60 times under contention with 0 failures.

That 60-run check alone does not prove the fix: a control binary without the stdin read also had 0 failures in 60 runs. Two stronger checks do tell the two stubs apart.

| Check (all pinned to CPUs 2 and 3) | Without stdin read | With stdin read |
|---|---|---|
| Whole test, 12 loops of 5 (the cell's check) | 0 of 60 failed | 0 of 60 failed |
| Whole test, 40 loops of 10 | 9 of 400 failed | 0 of 400 failed |
| `execFileSync` with input on the stub, 12 loops of 300 | 824 of 3600 EPIPE | 0 of 3600 EPIPE |

All 824 EPIPE errors had exit status 0, as CONTEXT.md states. No run was skipped.

## 1. Test binary

```text
$ cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test pi_paseo_heartbeat_contracts --no-run
    Finished `release` profile [optimized] target(s) in 0.03s
  Executable tests/pi_paseo_heartbeat_contracts.rs (/mnt/data/omarchy/ai-cache/cargo-target/srv__ai-workspaces__goglbe__beehive/release/build/bee/8f4d6f1786179ea6/out/pi_paseo_heartbeat_contracts-8f4d6f1786179ea6)
```

Nothing was compiled, so the binary was inspected: it embeds this worktree's path and the new stub text. Below, `$BIN` is that path.

## 2. The cell's check: 12 loops of 5

```text
$ bash .bee/tmp/pssd-1t-loop.sh $BIN
runs=60
failures=0
logs_with_1_passed=60
logs_with_SKIP=0
seconds=12
```

## 3. Control: the same test without the stdin read

No binary from before the fix was in the build cache. The control is a copy of `$BIN` in which this stub's `cat >/dev/null` is overwritten with `:` and spaces. It is therefore equivalent to the old stub, not a build of the old commit.

```text
$ node .bee/tmp/pssd-1t-control.mjs $BIN .bee/tmp/pssd-1t-control-bin
$ bash .bee/tmp/pssd-1t-loop.sh .bee/tmp/pssd-1t-control-bin
runs=60
failures=0
logs_with_1_passed=60
logs_with_SKIP=0
seconds=11
```

The load was then raised for both binaries. `pssd-1t-loop2.sh` is the same script with the loop and run counts as arguments.

```text
$ bash .bee/tmp/pssd-1t-loop2.sh .bee/tmp/pssd-1t-control-bin 40 10
runs=400
failures=9
logs_with_1_passed=391
logs_with_SKIP=0
seconds=77

$ bash .bee/tmp/pssd-1t-loop2.sh $BIN 40 10
runs=400
failures=0
logs_with_1_passed=400
logs_with_SKIP=0
seconds=77
```

Messages in the logs of the failed control runs:

```text
11 session-close (advisory) did not complete cleanly: no output
 9 AssertionError [ERR_ASSERTION]: subsequent settle with block verdict must inject continuation nudge
```

## 4. EPIPE on the old and the new stub text

The stub texts come from `git show 9a485d1cb~1:` and `git show 9a485d1cb:` of the test file. Node's MaxListenersExceededWarning lines, caused by this script's stderr pipes, are left out.

```text
$ node .bee/tmp/pssd-1t-epipe.mjs
old stub reads stdin: false {"runs":3600,"epipe":824,"epipeStatus0":824,"other":0}
new stub reads stdin: true {"runs":3600,"epipe":0,"epipeStatus0":0,"other":0}
```

## 5. Diff

```text
$ git show --numstat --format=%h 9a485d1cb
9a485d1cb
3	0	packages/bee-rs/crates/bee/tests/pi_paseo_heartbeat_contracts.rs
```

```diff
   printf '{"claimed":0,"notices_sent":0}'
   exit 0
 fi
+if [ "$1" = "hook" ]; then
+  cat >/dev/null
+fi
 if [ "$1" = "hook" ] && [ "$2" = "session-close" ]; then
```

- Only the stub changed: three added lines inside the stub script of the named test.
- The `herding broker tick` branch exits before the new lines, and the new lines need `$1` to be `hook`. The herding branch does not read stdin (D1).
- No product code changed (D2).

## 6. Verify command

```text
$ cargo test --release --manifest-path packages/bee-rs/Cargo.toml --test pi_paseo_heartbeat_contracts
running 28 tests
test test_quiet_heartbeat_settle_with_block_verdict_injects_no_nudge ... ok
test result: ok. 28 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.49s
```

The other 27 `ok` lines are left out.

## Scripts

The scripts are in the git-ignored `.bee/tmp/`, so their text is kept here.

`pssd-1t-loop.sh`:

```bash
#!/bin/bash
bin=$1
name=test_quiet_heartbeat_settle_with_block_verdict_injects_no_nudge
out=$(mktemp -d .bee/tmp/pssd-1t-runs.XXXXXX)
start=$(date +%s)
for loop in $(seq 12); do
  (
    for run in $(seq 5); do
      taskset -c 2,3 "$bin" --exact "$name" --nocapture >"$out/$loop-$run.log" 2>&1
      echo "$loop $run $?" >>"$out/status-$loop.txt"
    done
  ) &
done
wait
end=$(date +%s)
echo "logs=$out"
echo "runs=$(cat "$out"/status-*.txt | wc -l)"
echo "failures=$(cat "$out"/status-*.txt | awk '$3 != 0' | wc -l)"
echo "logs_with_1_passed=$(rg -l '1 passed; 0 failed' "$out" | wc -l)"
echo "logs_with_SKIP=$(rg -l 'SKIP' "$out" | wc -l)"
echo "seconds=$((end - start))"
```

`pssd-1t-control.mjs`:

```js
import fs from "node:fs";

const [source, target] = process.argv.slice(2);
const bytes = fs.readFileSync(source);
const needle = Buffer.from("cat >/dev/null");
const at = bytes.indexOf(needle, bytes.indexOf("phb-settle-nudge-"));
const from = bytes.lastIndexOf("#!/bin/sh", at);
if (at < 0 || at - from > 400) throw new Error("stub not found");
Buffer.from(":".padEnd(needle.length)).copy(bytes, at);
fs.writeFileSync(target, bytes, { mode: 0o755 });
console.log(bytes.subarray(from, at + 60).toString());
```

`pssd-1t-epipe.mjs`:

```js
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const self = fileURLToPath(import.meta.url);
const here = path.dirname(self);
const rel = "packages/bee-rs/crates/bee/tests/pi_paseo_heartbeat_contracts.rs";

if (process.argv[2] === "child") {
  const [stub, count] = [process.argv[3], Number(process.argv[4])];
  const tally = { runs: 0, epipe: 0, epipeStatus0: 0, other: 0 };
  for (let i = 0; i < count; i++) {
    tally.runs++;
    try {
      const text = execFileSync(stub, ["hook", "session-close"], {
        input: JSON.stringify({ session_id: "sess-leader-1", cwd: here }),
        encoding: "utf8",
        stdio: ["pipe", "pipe", "pipe"],
      });
      if (!text.includes("continuation nudge reason")) tally.other++;
    } catch (err) {
      if (err.code === "EPIPE") {
        tally.epipe++;
        if (err.status === 0) tally.epipeStatus0++;
      } else tally.other++;
    }
  }
  console.log(JSON.stringify(tally));
} else {
  const dir = fs.mkdtempSync(path.join(here, "pssd-1t-epipe-"));
  for (const [label, rev] of [["old", "9a485d1cb~1"], ["new", "9a485d1cb"]]) {
    const source = execFileSync("git", ["show", `${rev}:${rel}`], { encoding: "utf8" });
    const from = source.indexOf("#!/bin/sh", source.indexOf('"phb-settle-nudge-"'));
    const text = source.slice(from, source.indexOf("`);", from));
    const stub = path.join(dir, `bee-${label}`);
    fs.writeFileSync(stub, text);
    fs.chmodSync(stub, 0o755);
    const parts = await Promise.all(
      Array.from({ length: 12 }, () => new Promise((resolve, reject) => {
        const child = spawn("taskset", ["-c", "2,3", process.execPath, self, "child", stub, "300"]);
        let out = "";
        child.stdout.on("data", (d) => (out += d));
        child.stderr.pipe(process.stderr);
        child.on("close", (code) => (code === 0 ? resolve(JSON.parse(out)) : reject(new Error(`exit ${code}`))));
      })),
    );
    const sum = parts.reduce((a, p) => Object.fromEntries(Object.keys(a).map((k) => [k, a[k] + p[k]])));
    console.log(label, "stub reads stdin:", text.includes("cat >/dev/null"), JSON.stringify(sum));
  }
}
```
