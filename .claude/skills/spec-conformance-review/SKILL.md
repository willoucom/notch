---
name: spec-conformance-review
description: Review the current branch against the specs it delivers, by an agent that did not write the code - every acceptance criterion and design decision the branch adds or changes is matched with the code that implements it. Use before opening a pull request (AGENTS.md, workflow step 9), or when asked to check a branch for drift between spec and code.
---

# Spec conformance review

`scripts/check-spec.ps1` checks what the spec documents announce (files, tests, texts, features). This review checks what they mean: that the code does what each criterion and each design decision says. It is done by a subagent that did not write the code, so that the author's reading of the spec is not taken for granted.

## Steps

1. `git fetch origin`, then list the spec folders the branch changes: `git diff --name-only origin/main...HEAD -- specs/` (`specs/_template/` excluded). None: say so and stop.
2. Start one subagent per changed spec folder, in parallel, with the Agent tool (`general-purpose`). Never review yourself the code you wrote in this session: always delegate. Each prompt is self-contained and gives:
   - the repository path, the branch, the base `origin/main` and the spec folder;
   - the task: read `spec.md`, `design.md` and `tasks.md` of the folder at `HEAD`, and `git diff origin/main...HEAD`. For every acceptance criterion and every design decision the branch adds or changes (all of them for a folder new on the branch), find the code that implements it and say whether it does what the text says. Also check that every entry the branch adds to "Impact on existing specs" is applied in the spec it names;
   - the rules: read only, change nothing; cite `file:line` for every verdict; a verdict is "conforms", "gap" (the code does something else than the text says: say what each one says) or "not found" (no code implements it);
   - the expected answer: a table `| Item | Where | Verdict | Note |`, one row per criterion or decision (`GLB AC10`, `GLB D7`), gaps first.
3. Read the cited lines of every "gap" and "not found" before reporting them. One that turns out to conform is marked as such, with the reason; never drop it silently. One you are not sure of stays a gap.
4. Report to the user, in their language:
   - the gaps, each with what the spec says, what the code does, `file:line`, and the two ways out of AGENTS.md: update `spec.md` (and `design.md`) with the user's approval, or fix the code;
   - the number of items reviewed per spec folder;
   - a short English summary for the pull request description ("Spec conformance review: N items, no gap" or the list of gaps and how each was settled).
5. Change nothing: each gap waits for the user's decision.
