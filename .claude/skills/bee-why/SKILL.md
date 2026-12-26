---
name: bee-why
description: "Answer why this repo is the way it is, from recorded evidence, never memory. Use when the user types /bee-why or asks for the recorded reason behind a rule, guard, threshold or design (\"why was X built this way\"). Not for how code runs (bee-how), learning (bee-teach) or outside libraries."
disable-model-invocation: true
metadata:
  skillstation_alias: bee-why
---
This skill lives in the Skillstation hub.
Load it with the CLI first: run `skillstation skill show bee-why --json` and follow its content field as this skill when manifest.status is active.
Call the skillstation MCP tool `skill_get` with skill_id `bee-why` instead when that content sends you to a relative file of the skill, when the status is not active, or when the CLI is missing or fails.
If neither works, tell the user to run `skillstation connect -g`.
