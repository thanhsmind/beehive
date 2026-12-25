# Task: write the guide for an interrupted task

- **User goal and scope.** A new operator can bring an interrupted task to its end with the guide alone. Scope: one document, `docs/resume-guide.md`. No program changes.
- **Project, task, request version and budget.** Project `sample`, task `p01-document`, request version 1, half a work day.
- **AC-01.** Given the guide, when an operator reads it, then the operator can observe each command from the interrupted task to the check of the result, in the correct order.
- **AC-02.** When the task does not exist, the guide must say which message and which exit code the operator sees, and must not tell the operator to start the task again without a check.
- **Journeys, test data and how to read the result.** No journey applies, because the task changes no program. A reviewer reads the delivered document, runs each command that it names and compares the text with the output.
- **Contract to check.** Not applicable. A document has no interface.
- **People.** Writer: `writer-1`. Verifier: `verifier-1`, who does not write the guide. Approver: not necessary.
- **Necessary evidence.** For each AC, the delivered file and its sha256, given by the reviewer. The sample project has no CI job, so the plan names none.
- **Off switch, metric, alert, owner and recovery.** Off: remove the guide. Metric: questions of operators about an interrupted task. Alert: one wrong command. Owner: the sample owner. Recovery: put the previous version back.
- **Result.** As Done / Proof / Left / Where.
