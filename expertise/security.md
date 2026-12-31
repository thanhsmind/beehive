# Building it secure

Security is a property of where you put the checks.

Two boundaries on the work itself. Testing that probes a running system —
scanning, fuzzing, attempting an exploit — is done only against systems
you are authorized to test, and the authorization is confirmed before the
first request, not assumed from the fact that you have access. And a
vulnerability found in someone else's system is reported to them, never
demonstrated at their expense.

## Where to look

| Situation / goal | Entry |
|---|---|
| Starting any security thinking at all | Draw the boundary first |
| Deciding what a request is allowed to do | Authentication is not authorization |
| Writing a permission check | Check the object, every time |
| Choosing what to allow through an input | Validate at the boundary, allow-list first |
| Building a query, command, path, or markup from input | Injection is data mistaken for code |
| Rendering anything a user supplied | Encode for the destination |
| Storing or comparing a password | Passwords are hashed, never encrypted |
| Reaching for encryption, tokens, or randomness | Use the boring primitive |
| Issuing sessions or tokens | Trust nothing the client hands back |
| A credential, key, or token is needed by code | Secrets live outside the code |
| Granting access to a service, job, or database user | Least privilege applies to machines |
| Adding or updating a dependency | The supply chain is part of your code |
| Writing a log line or an error message | Log the event, never the secret |
| Deciding what to defend at all | Threat modeling in one sitting |
| Reviewing a change for security | Where to look first in a review |
| A vulnerability has been found in your system | Handling a live vulnerability |

## Draw the boundary first

When beginning any security reasoning → identify the trust boundaries before
anything else: any line where data or control passes between parties with
different privileges — the network edge, the browser and the server, one service
and another, your process and a subprocess, your code and a third-party library,
the user's row and another user's row.

Everything arriving from across a boundary is attacker-controlled until
proven otherwise, and "everything" is broader than it feels: request
bodies and headers, URL parameters and paths, cookies, file uploads and
their names and declared types, values you previously wrote to the client
and are receiving back, records another team wrote to a shared store,
webhook payloads, environment configuration on a shared host, and the
contents of any file whose path was influenced by input.

Ask of every check: *which side of the boundary is it on?* A check the client
performs is a usability feature. Only the check on the trusted side is a control.

## Authentication is not authorization

When handling a request → keep the two questions separate. Authentication answers
*who is this*. Authorization answers *may this actor do this particular thing to
this particular object*. A valid session proves the first and says nothing about
the second.

Build **deny by default**: the absence of an explicit permission is a denial,
never a gap. A new endpoint, field, or record type is unreachable until someone
grants access deliberately.

Enforce on the trusted side, always: a hidden menu item, a disabled button, and a
client-side role check are presentation. Keep the permission model small enough
that someone can state it in a paragraph.

## Check the object, every time

When a request names a resource — an id in a path, a key in a body, a filename →
verify that *this* actor may access *that* object, on every request, at the point
of use. A login check at the front door does not do this: the caller changes the
number in the URL and receives someone else's record.

Scope the *query*, not the result — fetch "this record belonging to this owner"
in one operation instead of fetching by id and then comparing owners. And apply
it to every operation on the object, including list, count, export, sub-resource,
bulk endpoint, and the "check if this exists" call whose response reveals
existence.

In a system with tenants, this check is the tenant boundary.

## Validate at the boundary, allow-list first

When accepting input → validate as it enters the trusted side, and define what is
*acceptable* rather than what is *forbidden*.

Validate the shape completely: type, length, range, format, and membership in a
permitted set. Check length before doing expensive work with a value, and cap
sizes explicitly, including upload sizes, array lengths, and pagination limits.

**Normalize before validating, then use exactly what you validated** — a value
decoded, unescaped, or canonicalized *after* the check is a different string.
And **validation is not sanitization**: rejecting a bad value is a boundary
decision; making a value safe to *use* is a destination decision, and it belongs
at the destination, which is the next two entries.

## Injection is data mistaken for code

When building a query, command, path, or document out of values you did not write
→ keep the data out of the instruction entirely. Escaping only patches a string
that mixes instructions with data.

- **Database queries** — pass values as parameters, never concatenate
  them into the statement. This holds for every query language, not only
  SQL, and it holds for the "safe-looking" case: an integer id from your
  own UI is still a value from across the boundary.
- **Shell commands** — prefer invoking the program directly with an
  argument list over composing a command line for a shell to parse. When
  a shell is genuinely required, the quoting rules are subtle enough that
  a single missed case is a full compromise.
- **File paths** — resolve the final path and verify it is inside the
  directory you intended; never assume that stripping `..` was enough.
  Path traversal is the same bug with a different parser.
- **Templates and markup** — see the next entry.
- **Deserialization** — never deserialize untrusted input into a format
  that can construct arbitrary objects or invoke code. Prefer a plain
  data format parsed into known shapes.
- **Anything that takes an expression** — a search DSL, a filter
  language, a spreadsheet formula, a URL you fetch on the caller's behalf.
  If a value can steer *what the system does* rather than *what it
  computes with*, it belongs in the same family.

The unifying question: *can this value change the structure of what gets
executed, rather than only its parameters?* When the answer is yes,
change the mechanism, do not add escaping.

## Encode for the destination

When placing user-supplied data into an output → encode it for the exact context
it lands in — HTML text, an attribute, a URL, a script, a style, a header, a
generated document — at the moment it lands there. No single "sanitized" form is
safe everywhere.

Prefer mechanisms that encode automatically by construction, and treat
every escape hatch that inserts raw markup as a place a reviewer must
stop and justify. When rich content genuinely must be accepted, run it
through a real parser-based sanitizer with an allow-list of elements and
attributes — never a regular expression, which cannot parse the format it
is trying to filter.

Two adjacent leaks belong to the same rule. **Never reflect input into a
redirect, a header, or a filename without validating it against a known
set** — an open redirect and a header injection are both this mistake.
And do not let generated output reveal internals: a stack trace, a query,
or an internal hostname in an error page is an information leak that
makes every other attack cheaper.

## Passwords are hashed, never encrypted

When storing a password → use a purpose-built password hash with a work factor
and a per-password salt, and nothing else: not encryption, not a fast
general-purpose digest, not your own construction.

Insist on a hash that is deliberately slow and memory-hard, salted per password,
and tunable so the cost can be raised. Verify with the library's own comparison
function, which is constant-time.

The same applies to anything password-shaped: recovery codes, API tokens you
store, and any secret you only ever need to *check*, never to *read back*. Store
the hash.

## Use the boring primitive

When reaching for encryption, signing, tokens, or randomness → use the
well-reviewed implementation your platform or ecosystem already provides, at its
documented defaults. Broken cryptography passes every test you would think to
write.

Use the platform's *cryptographic* random source for anything security-bearing —
tokens, ids, salts, nonces. Never reuse a nonce or an initialization vector with
the same key. And prefer an authenticated construction, so tampering is detected.

The same rule holds for authentication protocols, session management, and
permission frameworks.

## Trust nothing the client hands back

When issuing a session or token → trust a value the client returns only if you
can verify it: signed by you and checked on every use, or a meaningless handle
whose meaning lives in your own store.

Be deliberate about: an expiry short enough that a stolen credential has a limited
life; a revocation path that works before the expiry; transport that cannot be
observed; and storage on the client that is not readable by injected script.
Rotate the session identifier when privilege changes, especially at login.

Verify the claims you rely on, not the ones that are convenient: issued for *your*
system, for *this* audience, and still within its window. Check all of it, with
the library's verification path rather than by decoding and reading fields.

## Secrets live outside the code

When code needs a credential, key, or token → it comes from the
environment or a secret store at run time. Never from the source, never
from a config file that is committed, never from a comment, a fixture, a
test file, or a sample script that "will be cleaned up later."

**Assume any secret that has ever been committed is compromised** — rewriting
history does not un-copy it, and rotation is the only real remediation. **Give
each environment and each service its own credential.** And **make the leak
detectable**: a check that refuses to commit secret-shaped strings.

Secrets also leak sideways: an error message, a log line, a crash report, a debug
endpoint, a URL query string that lands in access logs and browser history, an
environment dump on a status page.

## Least privilege applies to machines

When granting access to a service, a job, a build, or a database user → grant
exactly what that component needs to do its work, and nothing else: a job that
reads one table cannot drop it, and a build that publishes one artifact holds no
other credentials.

Scope network reach, filesystem access, and the lifetime of the credential the
same way.

Periodically, name for each credential what would happen if it leaked today. Any
answer longer than a sentence is a scope that needs narrowing.

## The supply chain is part of your code

When adding or updating a dependency → you are adding code you did not write,
that runs with your privileges and will change under you. Before adopting, judge:
is it maintained, is it widely used, how much does it pull in transitively, and
what would it need permission to do — a formatting helper that reads the network
is a question.

Then pin versions with a lockfile, keep something watching for known
vulnerabilities, and review updates rather than accepting them automatically.

Build and deployment inputs are part of the same chain. A pipeline that
fetches a script from the internet and executes it, a base image that
floats to whatever is newest, or a tool installed from an unverified
source is an untrusted party inside your trusted process.

## Log the event, never the secret

When writing a log line → aim for a record that lets you reconstruct what
happened without becoming a second copy of the data you are protecting.
Log the actor, the action, the object, the outcome, and the time.
Do not log credentials, tokens, keys, session identifiers, full payment
details, or personal data that has no business being in a searchable
store with a long retention and a wide audience.

Record the security-relevant events: authentication success and failure,
permission denials, privilege changes, changes to access rules themselves, and
administrative actions.

Assume logs are read by more people and kept for longer than anyone
intends, and make them tamper-evident where the record matters.

## Threat modeling in one sitting

When deciding what to defend → spend twenty minutes on four questions
before spending a week on controls. *What are we protecting* — name the
data and the capabilities that would actually hurt to lose. *Who would
want it* — an opportunistic scanner, a logged-in customer poking at ids,
an insider, a competitor, someone who compromised a dependency. *What
could they try* — walk each trust boundary and ask what crossing it
unauthorized would let someone do: pretend to be someone else, change
something they shouldn't, read something they shouldn't, deny service to
others, or do something with no record left behind. *What would we do
about it* — for each plausible one, mitigate, monitor, or accept out loud.

The output is a short list of specific risks with named dispositions, not a
document. Do not skip the second question, *who would want it*.

## Where to look first in a review

When reviewing a change for security → the highest-yield places are the
same every time, so start there rather than reading linearly:

- **Anything that crosses a boundary** — new endpoints, new parameters,
  new file reads, new outbound calls, new event consumers.
- **Every permission check the change touches**, and every one it should
  have touched. A new handler beside an existing one is the classic place
  where the authorization line was not copied.
- **String construction** feeding a query, a command, a path, or markup.
- **Changes to authentication, session handling, or crypto** — these get
  a slower read than anything else in the diff.
- **New dependencies**, and any change to how dependencies are resolved.
- **Anything that writes to a log, an error, or a response** that now
  carries data it did not carry before.
- **What the change made *reachable*** — a route registered, a flag
  defaulted on, a guard relaxed "temporarily."

A finding needs the same evidence standard as any other: name the input,
the path it takes, and the consequence. "This looks unsafe" is a place to
investigate, not a finding to file.

## Handling a live vulnerability

When a real vulnerability is found in a running system → stop the bleeding first:
reduce exposure with whatever is fastest and reversible — disable the path, block
the pattern, revoke the credential — then work out the fix.

Then, in order: determine whether it was exploited and what was reached,
using the logs you hopefully have; rotate every credential the flaw could
have exposed, on the assumption that it did; fix the class, not only the
instance, by searching for the same shape everywhere else; and honor the
disclosure obligations you have to the people whose data it was. Write
down what let it ship — the missing check, the missing test, the boundary
nobody drew — because that answer, not the patch, is what prevents the
next one.
