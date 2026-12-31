# Review, from the author's side

This file is for the person whose work is reviewed. How a reviewer finds, grades
and writes up a finding lives in `review.md`.

## Where to look

| Situation / goal | Entry |
|---|---|
| Handing a change to a reviewer | Asking for a review |
| A finding has landed on your change | Receiving a finding |
| No fresh reviewer available | Reviewing your own work |

## Asking for a review

Hand over four things. **What this must do**, in requirement terms, so the
reviewer reads against the requirement, not against your narrative. **What is in
scope**, so out-of-scope observations stay separate. **Where you are least
confident** — the concurrency, the migration, the edge you could not test. And
**how to run it**: the command and the fixture.

Then make the diff readable: separate a mechanical rename from a behavioral
change rather than shipping both in one review, and say plainly what you did not
do and why.

## Receiving a finding

When a finding lands on your change → the first move is to reproduce it, not to
answer it. Run the scenario; never reply from memory of what you intended.

Then respond in one of exactly three ways, each with what it requires:

- **Fixed** — the change is in, and the reply names how it was verified.
  "Good catch, fixed" without evidence is an assertion.
- **Disputed** — with the reason the scenario cannot occur: the caller
  that guarantees the invariant, the constraint that rejects the input,
  the test that already covers it. A dispute is itself a claim and takes
  the same evidence standard as a finding; "that shouldn't happen" is not
  a dispute.
- **Accepted, not fixed here** — a legitimate answer when the finding is
  real but out of scope or below the bar for this change. It requires a
  named landing place, not "later."

When the disagreement persists after both sides have run the scenario, it is
usually a hidden difference about the *requirement* — surface that instead of
trading fixes.

## Reviewing your own work

In self-review, look for your blind spots: the assumptions you made while
writing.

**Check the assumptions, not only the code.** Write down every "always" and
"never" you relied on — the input is always sorted, the config is always
present, the callback runs at most once — then verify each one against the
actual callers.

Immediate self-review re-reads what you meant, not what you wrote. Two things
break that loop:

- **Distance.** Review after a gap — hours if you can get them, or at
  minimum after context-switching to something unrelated.
- **A different lens.** Read the diff in a different order than you
  wrote it: bottom-up, or caller-first, or tests-first asking "what do
  these tests fail to pin down?" Any order but the one in your head.

When fresh eyes are available, prefer them for anything that matters. When they
are not, distance plus an inverted reading order is the honest substitute, and
"I reviewed it myself, immediately, once" should be reported as what it is:
barely reviewed.
