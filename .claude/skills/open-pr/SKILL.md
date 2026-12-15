---
name: open-pr
description: Prepare and open the pull request of the current branch as AGENTS.md requires - rebase on origin/main, clippy, tests, script tests, the spec conformance script and review, then the title and description. Use when the user asks to open, create or prepare the pull request of a branch.
---

# Open a pull request

Follows AGENTS.md, sections "Spec-driven workflow" (step 9) and "Branches and pull requests". Stop at the first step that fails and report it: never work around a failure to get the pull request open.

## Steps

1. **Branch**: the current branch is not `main`, and the working tree is clean (otherwise ask what to do with the changes). Every `tasks.md` the branch touches has no unchecked task: AGENTS.md forbids opening the pull request otherwise.
2. **Base**: `git fetch origin`, then `git rebase origin/main`. A conflict: stop and ask.
3. **Checks**, as the CI runs them (spec REL):
   - `cargo clippy --all-targets -- -D warnings`, in `app/`;
   - `cargo test`, in `app/`;
   - `Invoke-Pester scripts` (Pester 5, `docs/installation.md`, "Script tests").
4. **Spec conformance**: `./scripts/check-spec.ps1`. Each failure is fixed in the documents or the code; a fix that changes the expected behavior needs the user's approval of `spec.md` first (AGENTS.md).
5. **Conformance review**: run the skill `spec-conformance-review`. Each gap waits for the user's decision; once settled, go back to step 3.
6. **History**: each file appears in its final state in the commit that introduces it; fixes made at steps 4 and 5 are folded into the branch's commits (`git commit --amend`, or a non-interactive rebase), not added as new commits. Commit messages follow Conventional Commits with the spec code as scope, and carry no AI attribution (`.claude/rules/attribution.md`).
7. **Title and description**, shown to the user before anything is sent:
   - title: a commit subject in the same format (`feat(WTH): weather component`);
   - description: the issue it closes, what it delivers, the acceptance criteria covered, a link to the spec folder and to the "Verification results" of `tasks.md` for a feature, the summary of the conformance review, and measured values with their date. No AI attribution.
8. **Send**, once the user confirms: `git push -u origin <branch>`. If the branch is already on `origin`, the rebase requires `git push --force-with-lease`, which overwrites the remote history: the confirmation must name it. Then `gh pr create --title … --body-file …`.
9. **Report** the pull request's URL and the state of its CI run (`gh pr checks`).
