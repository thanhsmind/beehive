# Surfaces people use

Judge a user-facing surface by what happens when things go wrong: the empty
list, the failed request, the second click, the keyboard user, and the slow
connection.

The rules hold for a web page, a native app, a terminal interface, or a desktop
window.

## Where to look

| Situation / goal | Entry |
|---|---|
| Building any view that fetches something | Four states, always |
| The same value is tracked in two places | State has exactly one owner |
| A view's contents should survive a refresh or a shared link | The address is state |
| Building any control, input, or interactive element | Use the platform's control |
| Deciding whether accessibility is in scope | Accessibility is correctness |
| Building or changing a form | Forms lose work, or they don't |
| Showing a result before the server confirmed it | Optimistic needs a rollback |
| The list has nothing in it yet | The empty state is a real screen |
| A request failed and the user is looking at it | Errors tell the user what to do |
| The interface feels slow | Perceived speed is designed |
| Content must work on a small screen or a touch device | Design for the input, not the device |
| A long list or a heavy view stutters | Rendering cost lives in the list |
| Writing the words in the interface | The words are the interface |
| Deciding what the client may be trusted with | The client is not a trust boundary |
| Testing a user-facing surface | Test what the user does |

## Four states, always

When building any view that depends on something asynchronous → design all four
states before writing the successful one:

- **Loading** — something is happening.
- **Empty** — the request succeeded and there is nothing.
- **Error** — the request failed. Never render it as an endless load or
  as empty data.
- **Loaded** — the data is here.

*Empty is not one state*: "no results for this filter" and "you have not created
anything yet" need different screens, one offering a way to widen the search and
the other explaining how to start. And *partial* is a fifth state in any view
assembled from several sources — decide deliberately whether one failed section
blocks the page or degrades inside its own box; blocking a whole dashboard for
one widget is usually wrong.

## State has exactly one owner

When the same value exists in two places → decide which one is the truth and
derive the other.

Sort state by where it belongs, and keep the categories apart. **Server state**
is fetched data: a cache of something you do not own, so it needs the cache
thinking from `performance.md` ("A cache is a copy with an owner") — staleness,
invalidation, and what happens on refetch. **Client state** is local: what is
expanded, selected, or dragged. **Address state** survives a reload or a paste
into a chat — see the next entry. **Form state** is uncommitted input, which is
why losing it is so expensive.

When you copy server state to edit it, the copy is stale as soon as the original
changes. Either edit in place, or make the copy explicitly a draft with a defined
moment when it merges back.

## The address is state

When a view has a meaningful configuration — a filter, a tab, a page, a selected
item, a search query → put it in the address, not only in memory, so the view
survives reload, sharing, bookmarks, and the back gesture.

The back gesture must undo the user's last navigation, not leave the application
from the middle of a task, and a pasted link opens the same view. State not worth
navigating to (which panel is expanded, whether a menu is open) stays out of the
address.

## Use the platform's control

When building a control — a button, a checkbox, a select, a dialog, a link → use
the platform's own element before building your own. It brings keyboard
behavior, focus handling, accessibility semantics, input-method support,
high-contrast and zoom behavior, and known conventions.

Watch for an element that *looks* interactive without *being* interactive, such
as a clickable div: no keyboard access, no announcement, no enter key, no new
window for a link. Something that navigates is a link, something that acts is a
button, even when they are styled identically.

When a custom control is genuinely necessary, the cost is the full behavior
contract — keyboard interaction, focus management, state announcement — and
accepting it is a deliberate decision.

## Accessibility is correctness

When deciding whether accessibility is in scope → it is; in many contexts it is
also a legal obligation.

The checks that catch most of it, in order of return:

- **Semantics first.** Use the element that means what you mean —
  heading, list, button, label, table. Assistive technology navigates by
  structure.
- **Everything works from the keyboard.** Tab through the whole surface:
  can you reach every control, is the order sensible, can you see where
  you are, can you escape from anything you can enter, and does focus
  land somewhere useful when content appears or disappears.
- **Every input has a real label**, associated with it, not a placeholder
  standing in for one.
- **Never encode meaning in color alone.** A red border must be
  accompanied by text; a status needs more than a colored dot.
- **Images and icons carry text alternatives** when they mean something,
  and are hidden from assistive technology when they are decoration.
- **Contrast and motion.** Text must be readable at the contrast you
  ship, and animation that moves large regions should respect a stated
  preference for reduced motion.

Test it the way it is used: navigate with only a keyboard, then listen to the
page. Automated checks catch only a minority of real problems.

## Forms lose work, or they don't

When building a form → the user's typing is precious and the system is
responsible for it.

Validate when a field is left and again on submit, not on every keystroke. Put
the error next to its field, in words that say what to do, and never clear what
was typed because part of it was wrong.

On submit, three things must hold. The control prevents a second submission while
the first is in flight. The request is safe to repeat anyway (`apis.md`, "Every
unsafe operation needs a retry story"). And a failure returns the user to their
filled-in form with an explanation, never to an empty one.

For anything long, preserve progress as it is entered so a reload, navigation, or
crash is survivable. Validate on the trusted side whatever the form checks
(`security.md`, "Validate at the boundary, allow-list first").

## Optimistic needs a rollback

When showing a result before the server has confirmed it → say what happens when
it fails. Optimistic updates need three pieces: the previous state is kept so it
can be restored, the failure path visibly restores it and explains why, and the
operation is idempotent so a retry does not double it.

Be selective. Reversing a toggle is fine; silently un-sending what the user
believes they sent, or un-deleting what they watched disappear, is not. Use
optimism where failure is rare and the reversal is comprehensible.

## The empty state is a real screen

When a list, a table, or a dashboard has nothing in it → design that screen with
the same care as the full one; every new user sees it first.

A good empty state says what belongs here, why it is empty, and offers the one
action that fills it. Use different words for nothing yet, nothing matching this
filter, nothing you have permission to see, and nothing because loading failed —
the last is an error, never shown as empty.

## Errors tell the user what to do

When a request fails and the user is looking at the result → the message says in
their language what did not happen, why, and what they can do. It never shows a
code, a stack trace, an internal identifier alone, or a description of your
architecture.

A failure in one widget belongs in that widget, not in a modal; a failure that
lost work is loud and has preserved the work. Offer retry only when it can
succeed.

Keep a correlation identifier available for support, quietly, so a user
who reports the problem can be matched to the log entry (`operations.md`,
"Logs are evidence, not narration").

## Perceived speed is designed

When an interface feels slow → what people experience is the time until something
useful appears and whether the wait is legible. Design for it:

- **Respond to input immediately**, even before the work is done — a
  pressed state, a disabled control, a spinner in the right place.
- **Show what is ready** rather than holding everything for the slowest
  part.
- **Reserve the space** that loading content will occupy, so nothing
  jumps.
- **Prefer a shape that resembles the coming content** over an
  indeterminate spinner, and give any wait over a few seconds a real
  sense of progress or an explanation.
- **Start likely work early** — prefetch the next page, warm the request
  on intent rather than on click — where the cost of being wrong is low.

The corresponding measurement discipline is in `performance.md`
("Perceived speed is real speed"): instrument the moment the user can
act, not the moment the last byte lands.

## Design for the input, not the device

When content must work across screen sizes → let the content decide where the
layout changes, not a list of device dimensions.

The input method matters more than the width. Touch needs large targets and
forgiving spacing, hover-only content needs a non-hover path, and precise
dragging and right-click are unavailable. A small screen may have a keyboard; a
large one may be touch.

Before calling a layout done, try text longer than the mockup's, enlarged text, a
right-to-left language, and a very long unbroken string.

## Rendering cost lives in the list

When a view stutters → suspect quantity before complexity: a long list, a large
table, a view that re-renders everything when one row changes.

Three moves, in order: render only what is visible when the collection is large;
keep a change to one item from rebuilding the rest, with stable identity per item
and state close to where it is used; move expensive work off the responsive
path — a 200 ms input block is felt.

Measure before rebuilding (`performance.md`, "No number, no optimization"), with
realistic data volumes.

## The words are the interface

When writing the text in a surface — labels, buttons, errors, empty states,
confirmations → treat it as part of the engineering.

Prefer the user's vocabulary over the system's. Say what a button will do rather
than "OK", especially on a destructive confirmation. State errors as the user's
situation — their change was not saved, and whether they can try again. Keep one
word for one concept.

## The client is not a trust boundary

When deciding what the client may be trusted with → nothing that matters for
correctness or access. Code on the user's device can be read, modified,
replayed, or replaced. A hidden field, a disabled control, a client-side role
check, and form validation are usability features (`security.md`, "Draw the
boundary first").

Anything embedded in the client is public — a key, an endpoint, a rule, a
comment — so a secret in client code is a published secret. Take what the user
may do from the server on every request, not from a permission list cached at
login.

## Test what the user does

When testing a user-facing surface → assert on what a person can perceive and do:
find a control by its visible text, label, or role, never by internal
identifiers, class names, or component internals.

A surface that is hard to test this way is usually hard to use: if a test cannot
find the submit control by its accessible name, neither can a screen reader.

Cover the four states rather than only the loaded one, and prefer a small
number of tests that walk a real task end to end over many that assert
individual renders — the bugs in this layer live in the transitions
between states, not inside them (`tests.md`, "Pick the cheapest level
that can fail").
