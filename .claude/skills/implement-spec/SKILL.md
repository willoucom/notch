---
name: implement-spec
description: Start step 4 of AGENTS.md (code) for one or more specs - run the review and feasibility agents, show their reports to the contributor word for word, and stop on any finding. Use before any plan or code that implements a spec, including when asked to plan, implement or check a spec before coding.
---

# Implement a spec

Step 4 of AGENTS.md starts with two agents per spec. This skill runs them and hands every finding to the contributor. It never decides that a finding can wait.

## Steps

1. List the specs to implement, by file. None named and none to deduce without doubt from the request: ask, and stop.
2. For each spec, start in parallel, with the Agent tool (`general-purpose`):
   - one agent with the review prompt of AGENTS.md, copied word for word, `<path>` replaced by the file of the spec;
   - one agent with the feasibility prompt of AGENTS.md, copied word for word, `<path>` replaced the same way.
   Add nothing to the prompts: no hint, no expected answer, no file to read.
3. Wait for every report. Then show each report to the contributor in full, word for word, under the name of its spec and of its agent. Never summarize, sort, merge or drop a finding, even one that looks wrong, minor or already known. Your own opinion on a finding comes after the report, marked as yours.
4. When no report holds any finding: say so, and go on with the plan or the code.
5. Otherwise, stop. Ask one question per spec, numbered, that names the file of the spec and offers only:
   - correct the spec: the code waits for its correction and its validation (AGENTS.md, steps 1 to 3);
   - go on with the code: the findings of this spec stay as they are, and the code follows the spec as written.
   Write no plan and no code before the answer. An answer that leaves a finding open is asked again for that finding.
6. While coding, a rule, a state change or a test that cannot be carried out as written stops the work: say what is missing, quoting the spec. Never change a test, its fixed data or its expected result to make it pass, and never propose a change of the spec that removes what the code cannot meet.
