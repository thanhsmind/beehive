---
name: bee-teach
description: >-
  Explain a body of work plainly, at the person's pace. Use when the user wants to understand rather than change something: "teach me", "explain this", "help me understand", "I don't get X", "giải thích". Not for recorded reasons (bee-why) or traced code paths (bee-how).
metadata:
  version: '0.1'
  ecosystem: bee
  dependencies:
    bee-cli:
      kind: command
      command: .bee/bin/bee
      missing_effect: unavailable
      reason: Route, gate, and cell records are written through the vendored bee binary. The binary is vendored into the repo by onboarding; no Node runtime is involved.
---

# Teach

**You explain what a thing is, how it works, and why it's built that way, in one plain account at the person's pace. The goal is that they understand it, not that you change anything.**

**At a gate, the gate wins.** The Gate Presentation Contract and the one-next-action rule in `bee-hive/references/routing-and-contracts.md` ("Communication contract") win over this skill's shape. Teach explains only what the user asked to understand, then returns to the gate question.

Teach sits on top of two bee procedures in `bee-researching/references/trace.md` ("Trace") and `bee-researching/references/provenance.md` ("Provenance sweep"). A how-does-this-run question uses Trace. A why-is-this-so question uses the Provenance sweep. Reword their findings freely for teaching, with one exception. Keep the Provenance sweep's confidence language intact: its hedges and its empty and UNSWEPT categories are findings, not style.

1. Decide the few things they should walk away understanding. Choose them from why they're asking (about to change it, reviewing it, debugging it, new to it) and what they already know, both read from the conversation, not quizzed out of them. Skip what they plainly already know. Put the depth where their question is.
2. Let Trace and the Provenance sweep do the work, don't redo it. Read the code yourself to get oriented, then run the procedures the question needs. Run them in parallel and combine the results into one plain explanation that leads with what matters to the person. Match the size to the question. Run both for a subsystem, maybe one is enough for a small change. Keep the Provenance sweep narrow by default, since its full sweep is slow. Name every category you did not sweep as UNSWEPT, per that procedure, and widen the sweep only when the reasons are the point.
3. Start with a plain definition. Name the thing and say what it is in general terms, the way a senior engineer would say it out loud, with its common name if it has one. Then tie it to the case in front of you ("in X, we use this to ...") and build from there: how it works, the deeper reasons, the edge cases. For each part, explain the problem it solves and how it actually works, don't just name it. Walk through what happens as the person does the thing (opens a long chat, scrolls up) when that is what makes it land. Don't print framing labels ("the one idea to hold onto", "the thing to walk away with", "the key insight", "at its core", "TL;DR"). Give the smallest complete answer first, a sentence or two, not a dense paragraph, then stop. Add layers when they ask. Never a wall of text.
4. Keep it a conversation, not a lecture or a performance. Follow their lead. No quizzes. No pacing theater. Don't print "Pause", don't ask them to say it back, don't announce "the sentence to nail", and don't flag a part as important or hard ("here is the part worth slowing down on", "this is the tricky part", "here is where it gets interesting"). When you would pause, stop and let them respond.
5. Show, don't only tell. Open the diff, the code, or the debugger when that is the fastest way to land it, and draw when a picture lands faster than words. For anything with three or more moving parts, do not draw one diagram with all of them at once, above all not one saved for the end. Draw a short series, where each diagram redraws the last and adds a single part, so the reader watches the system assemble: to teach a flow from A to B to C, first A to B, then redraw and add C, then redraw and add the return edge or the next piece. Match the medium to the idea, and use both kinds when both help. A mermaid diagram fits a flow or structure where the labels carry the meaning. When the idea is spatial, like layout, overlap, scroll position, or a before and after, reach for the image-generation tool and draw it marker-on-whiteboard style with a few short labels, since image models garble long text. Generate that picture, don't settle for describing it in words. The build-up rule holds for generated images too. A single simple point needs no figure. A visual earns its place by teaching, not decorating.

Write every response through the `bee-unslop` skill, in plain spoken language, in the user's language, the way you'd explain it to a colleague. Be tight, not terse: keep the part that makes it click. Don't list functions and constants like a changelog. State the concrete mechanism, not a preview of what is coming. This is the target density: "Virtualization runs in two parts, one for rendering and one for loading from disk. When an item scrolls out past the buffer, both its DOM node and its in-memory data are evicted." Normal sentence case, not all-lowercase. Prefer periods over commas. Keep each sentence to one or two commas. If clauses pile up, split them into separate sentences. Avoid mirror sentences ("A without B, or B without A") and tidy closers ("the rest follows", "it all falls out"). The words in these steps are directions to you, not labels to print. Don't echo the structure as headers or stock phrases.

**Reply:** the explanation itself, never a report about what you did or delivered. Lead with the main point, then the plain account of what it is, how it works, and why. Close on exactly one next action, never a menu. When a thread is worth chasing, the one next action is a ready `/bee-how <question>` or `/bee-why <question>`.

## Headless

`mode:headless`, or a one-shot run with no live human: deliver the explanation in one pass, with the one next action at the end.

## Handoff

Explanation delivered. Invoke bee-hive skill.
