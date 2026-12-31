# Making it fast

Decide what fast enough means, measure where the time actually goes, change one
thing, measure again.

## Where to look

| Situation / goal | Entry |
|---|---|
| Someone says it is slow, or should be faster | No number, no optimization |
| Deciding how fast is fast enough | The budget comes from the user |
| A profile is in hand and several things look bad | Fix the bottleneck, not the list |
| Choosing what change would help | Do it less, in bulk, or later |
| It is fine now but the data is growing | Growth beats constants |
| A cache is being proposed | A cache is a copy with an owner |
| The average looks fine and users complain | The tail is the product |
| Timings vary wildly between runs | Measuring without lying to yourself |
| Adding threads, workers, or parallelism | Parallelism is not a speed setting |
| Memory or allocation is suspected | Memory is a performance property |
| The interface feels slow but the numbers are fine | Perceived speed is real speed |
| The optimization worked — now what | Know when to stop, and pin it |

## No number, no optimization

When anyone says something is slow → get a measurement before touching code, of
*this* operation, in a realistic shape, that you can repeat after the change. Not
a guess, not a reading of the code, not the profile from a similar system.

Optimization makes code more complex, so make that trade only where the profile
says it matters. Everywhere else, the clear version is the correct version.

## The budget comes from the user

When deciding how fast is fast enough → state a target before starting, derived
from what the person on the other end is doing, not from what the current code
achieves: "this page must respond in under 300 ms at the 95th percentile", not
"faster".

A request budget divides among the work it does. A downstream dependency that
needs more than its share is a design conversation, not a tuning problem. This is
the same arithmetic as the timeout budget in `apis.md` ("Every call out is a call
that hangs"), and the two numbers should agree.

Write the budget down where the work is described, and treat exceeding it as a
defect.

## Fix the bottleneck, not the list

When a profile shows several expensive things → work on the largest one until it
is no longer the largest, then re-measure. The share of total time a change
touches is the ceiling on its gain.

Re-measure after every change, and be willing to conclude that the bottleneck is
not in your code at all — a dependency, a network hop, a store, a serialization
boundary.

## Do it less, in bulk, or later

When choosing what change would help → try these in order. They are ranked by how
much they buy relative to the complexity they add.

1. **Don't do it.** Look for the request made twice, the value computed and
   discarded, the field fetched and never read, the loop that recomputes an
   invariant, the middleware that runs on a path that does not need it.
2. **Do it once.** Reuse a value within the scope where it cannot change —
   one request, one function, one pass. Caching across requests is a much
   bigger commitment.
3. **Do it in bulk.** Replace many small round trips with one larger one
   (`data.md`, "The N+1 is a shape").
4. **Do it later.** Move work out of the path the user is waiting on:
   enqueue it, defer it, run it on a schedule.
5. **Do it faster.** Only now — a better algorithm, a better data
   structure, a tighter implementation.

## Growth beats constants

When performance is acceptable today but the data is growing → look at the
*shape* of the cost, not its current value.

The shapes to spot: a loop inside a loop over the same growing set; a lookup by
scanning a list instead of a keyed structure; a query without an index whose
table keeps growing (`data.md`, "Index the query you actually run"); anything
that loads a whole collection into memory to answer a question about part of it;
a per-item operation that issues a call.

Measure at two sizes, not one. If ten times the data costs ten times the time,
the shape is linear and the constant is the conversation. If it costs a hundred
times, change the approach now.

## A cache is a copy with an owner

When a cache is proposed → it serves data that was true when it was stored. Give
four answers before you build it:

- **What is the staleness contract?** How out of date may this be, stated
  in units the product would accept? "Never stale" is not a cache; it is
  a copy with a synchronous invalidation problem.
- **Who invalidates it, and what happens if that fails?** Invalidation
  belongs with the write that makes the cached value wrong, not spread
  across call sites. Invalidation by expiry alone is honest.
- **What is the key, exactly?** Include everything that varies the answer —
  a user, a tenant, a locale, a permission level. A cached response served
  to the wrong tenant is a data breach.
- **What happens when it is empty?** On a cold start, an eviction, or an
  expiry of a popular entry, every waiting request recomputes the same
  value at once. Decide whether that stampede is survivable, and if not,
  let one request compute while the others wait or serve the stale value.

Cache as close to the consumer as the correctness allows — a value held
for the duration of one request is nearly free of these problems, and a
shared distributed cache has all of them.

## The tail is the product

When the average is fine and users complain → look at the distribution, and judge
latency at a high percentile.

With fan-out, the tail is what a *session* experiences: a page making twenty
calls, each with a 1-in-100 chance of being slow, is slow almost one time in
five.

The usual sources of a bad tail are queueing, a lock, a cold cache, garbage
collection, a retry, a connection pool exhausted by one slow dependency, or a
resource near saturation: waiting time rises far faster than utilization as a
resource nears capacity.

## Measuring without lying to yourself

When timings vary between runs → fix the measurement before drawing conclusions
from it. The common ways a benchmark misleads:

- **Cold versus warm.** Startup latency and steady-state throughput are
  different products. Decide which one you care about, and measure that one
  deliberately.
- **Unrealistic data.** Size and shape both matter: skew, duplicates, and
  hot keys change everything.
- **Measuring the harness.** A value nobody uses can be optimized away, and
  a timer around an asynchronous call that returns immediately measures
  nothing.
- **One run.** Repeat, and look at the spread as well as the middle.
- **Changing two things.** One variable per measurement, or the result is
  unattributable.

Before you run, and before you trust or report any number, apply four moves:

- **Write down the decision threshold and noise floor first.** Name the
  measurement that would change your course and the run-to-run spread on an
  unchanged build. If the spread exceeds the effect, stop rather than fitting a
  story to noise.
- **Ask why the number is not double.** Identify the resource or code path
  capping the result using a profile or runtime counters collected during an
  actual run — never a guess from reading source.
- **List what else the number could be measuring.** Check for dropped errors,
  cached or skipped work, dead code that never ran, an untuned baseline,
  background noise, or an unrepresentative slice, and rule each one out with
  evidence.
- **Keep the context with the number.** Always carry the run count, the spread,
  and the measured limiter alongside any reported figure.

### The benchmark checklist

Run through these seven questions before reporting a speedup, a regression, a
hillclimb baseline, or a choice between implementations. Answer each from run
evidence, not source inspection. When the user explicitly asks for a rough
estimate, one trial is fine as long as you still check items 4 and 7 and mark
the result as a single run. Never treat a comparison between alternatives as a
rough estimate.

1. **What is the limiter?** Profile in a separate, unreported run (tracers and
   profilers add overhead) using CPU, I/O wait, and syscall counters, then map
   hot spots to source. Verify the client driving the test has headroom as well
   — a saturated driver caps throughput before the target does. When a change
   does not move the number, the limiter explains why.
2. **Was every side tuned like production?** Use release builds, production
   flags and environment, batching and pool settings, realistic cache warmth,
   and matching versions and data. Leaving one side on defaults compares
   configurations rather than implementations; tune it and re-measure before
   picking a winner.
3. **Did the result cross a physical or arithmetic limit?** Compare bytes per
   second against disk or network bandwidth, operations per second against core
   capacity, and time saved against the changed component's share of total
   runtime. Numbers past a hard ceiling measured something else, such as a
   cache hit, a no-op, or a bug.
4. **Were errors counted and outputs verified?** Count failures and non-success
   responses, and check that outputs are correct rather than merely present.
   Fast rejections and slow timeouts distort timings; add error counters if the
   script lacks them.
5. **Does it repeat across runs?** Run at least five alternating trials per side
   (`A, B, A, B, ...`) so warmup, lazy init, caches, and machine drift hit both
   equally, and report the median and range. A gap smaller than the run-to-run
   spread is noise.
6. **What share of the end-to-end path does it move?** Pair any microbenchmark
   with a measurement of the full user-facing path under realistic data size
   and concurrency, and state the micro result as a fraction of the whole.
7. **Did the work actually run inside the timed region?** Confirm requests
   reached the target, rows were written, bytes were read, and results were
   consumed rather than discarded by the compiler, skipped by lazy evaluation,
   or cut short by timeouts.

Report one of four verdicts — **faster**, **slower**, **no measurable
difference**, or **inconclusive** — followed by the number with its unit, run
count, range, and limiter. Call the verdict **inconclusive** (and name the
missing evidence) if you claim a difference without a measured limiter, if any
side ran untuned, or if questions 4 and 7 could not be checked.

For anything that must not regress, the durable form is a measurement in
the suite with a threshold, so the regression is caught by a machine and
not by a customer. Keep it stable enough not to flake — a performance
test that fails randomly gets disabled, and then it protects nothing.

## Parallelism is not a speed setting

When adding threads, workers, or concurrent calls → parallelism helps only when
the work is divisible and the resource is idle. Four copies of a query against a
database at its limit produce four slow queries.

Price three costs before the change: coordination (contention can make the
parallel version slower than the serial one), the non-parallelizable remainder,
and correctness under shared state (`data.md`, "The anomalies worth knowing by
name").

The concurrency with the best return is usually overlapping *waiting*: issue
independent calls at once instead of in sequence.

## Memory is a performance property

When memory or allocation is suspected → note that memory shows up as *time*:
collection pauses, cache stalls, swapping, or a killed process.

The shapes to look for: loading an entire collection to process it one
item at a time when a stream would do; accumulating results that are
never released; holding a large object alive because something small
still references it; copying structures at every layer boundary; and
per-item allocation inside a hot loop.

Measure a leak over time and under load, not at one instant. And prefer bounding
to tuning: a structure with an explicit maximum size fails predictably.

## Perceived speed is real speed

When an interface feels slow but the numbers look fine → you are not measuring
what the user experiences: time to something useful, and progress they can see.

The moves belong to the interface (`frontend.md`, "Perceived speed is designed").
The measurement rule belongs here: instrument the moment the user can *act*, not
the moment the last byte arrives.

## Know when to stop, and pin it

When the target is met → stop. Record the number that was achieved and the
conditions it was measured under, and add the check that keeps it — a threshold
in the suite, a dashboard, an alert.

Write down what the speed cost — code that is harder to understand, a cache that
can serve stale data, a copy that can drift — where the next reader will find it.
