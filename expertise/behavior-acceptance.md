# Behavior acceptance

How to observe a behavior, and which risks deserve that work.

## Where to look

| Situation / goal | Entry |
|---|---|
| Decide if a risk deserves work | Which risks count |
| Find the safe way before you add a rule | Correct operation first |
| Choose the check for DEV, the merge or a release | Three times to verify |
| Observe the result of a change | Observe a behavior |

## Which risks count

Look at three things: the path that can occur inside the scope of the work, the
effect if it occurs, and if you can recover. Put first the locked
requirements, the behavior of the system, the usage data, the incidents and
the evidence that shows a failure again. Do not invent a percentage. A missing
figure does not mean a low probability.

| Situation | What to do | When to stop |
|---|---|---|
| Rare, small effect, easy to recover, not a required criterion, and no real sign of it | Skip it. Add no code, test, retry, guard, ticket or review round for the guess. | Continue the main work. You do not record each guess that you drop. |
| A real path exists, or the project has seen it | Use a simple measure and the mechanism that exists. Check the effect that you must prevent. | When the evidence is sufficient for the requirement, do not go on to variants that are not related. |
| The probability is not clear, and the effect can be lost data, a wrong permission, a leaked secret, a change to a real store or a result that is hard to undo | Check with a safe observation what the failure needs. Enforce the limit where the action runs. If you cannot isolate it yet, stop only the risky action and report the missing condition. | When the safety boundary is proven, or a person with the right decides the open part. |
| A clear request of the user, an approved criterion, CI or a required constraint | Keep it, also when the case is rare. To change it, ask the person who has the right. | Never remove it or lower its proof by yourself. |

**In review.** A request for rework names the criterion that is broken, or a
credible path to a failure with its effect, or a safety boundary that is in
danger. It gives the result that a person can observe. A "what if" question
alone does not open a cell again.

**The stop rule.** A dropped guess opens again only on new evidence, a changed
requirement or a changed scope. When a record is necessary, use a decision or a
trace that exists. Do not add a scoring step to each task.

## Correct operation first

Before you add a rule, find the API, helper or tool that already does the job.
If it exists, tell the agent how to call it and which result to observe. If it
does not exist, first fix the API or the default at its source. Keep business
details in the project.

| Need | Default way | What code must guarantee |
|---|---|---|
| Prove a feature | Use the verification skill of the project. Read the page of the feature in its feature map and drive the product. | Each criterion is compared with the real result. A `green:live` line that the worker wrote is not sufficient. |
| Create, reset and remove test data | Use a scratch area and remove it at the end. | Ownership is checked, writes are limited, and no free path is ever a target of removal. |
| A tool refuses an operation | Give the reason, the allowed scope and the nearest legal way, if one exists. | Each way to call it has the same limit on its effect. |

When a tool refuses, respect the boundary. Do not try other tools one after the
other to get the forbidden effect. If no safe way exists, stop that part, keep
the data unchanged and report the cause.

**The order of fixes for a real fault.** Use the first that is sufficient:

1. Remove the wrong path by design.
2. Reuse or improve the standard operation.
3. Set a safe default.
4. Check by machine.
5. Give guidance in a skill or a prompt, where judgment is necessary.

An easy API does not replace the minimum access right for a dangerous action.

## Three times to verify

This section is the one home of this rule.

**Small scope first.** Start with the smallest scope that keeps the condition
that causes the fault. Widen only by the factor that is missing, when the check
did not prove the required behavior. This chooses how to check; it does not
lower what must be proven.

| Surface | Start with | Widen when |
|---|---|---|
| Installer | a made folder with the files of the case | the fault needs a real upgrade or a real host |
| Worktree | a small repository that also tracks `.bee/cells/` | the fault needs two live checkouts or a merge |
| CLI | the real command on made data, with exit code and output | the fault needs state that other commands write |
| Resume and dispatch | two real callers at the same time | the fault needs a real transport or a restart |
| Parser | a unit test in memory with the real bad input | the fault is in how the text reaches the parser |
| UI | one action in the running app | the fault needs a second view, a size or a slow network |

The caller is part of the condition, so keep the same stdin, environment
variables, ignore rules and parallel threads when the fault can depend on them.

| Time | What |
|---|---|
| DEV, quick | The worker runs the cheapest check that shows the changed part: the real command on sample data, one request, one action in an app that already runs, a contract, the reproduced bug, or a static check for structure and text. |
| Before the merge, affected | `bee test --affected --base <ref>`, one time for each feature. |
| On a schedule that exists and before a release, full | The full drive of the verification skill. |

**The DEV rule.** By default, DEV runs no end-to-end check, stack start, clone,
reinstall, worker start or full suite. A failed quick check or a new edit does
not change this. When only such a check can prove the result, record it as open.
The user can ask for an early run at any time, and a project rule for this step
is binding; then record the reason, the scope and the cost. Existing tests and
mandatory checks stay. A quick pass proves only what it showed, so also look at
the old output.

## Observe a behavior

Prove the result that the user needs, through the real entry of the user.

| Type of change | What to observe |
|---|---|
| Web | Sign in with the correct rights, use the interface, reload and read the stored result. A picture of a "Success" button alone is not sufficient. |
| API, CLI or worker | Call the public interface, or put an event into a test queue. Check the external result, the state after the run and the number of real effects. |
| Bug fix | Repeat the bug on the faulty build if you can, and keep the failure evidence. Run the same scenario on the fixed build. If you cannot repeat the bug, record the limit and the part that you did not prove. |
| Document, research or plan | Verify the delivered document, its sources and its content criteria. |

After a write, take a second, read-only view. Use separate data for each run.
For an external service, use its real sandbox if one exists. Name each
simulated boundary and each entry point that you did not observe.
