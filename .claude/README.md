# `.claude/` — instructions for Claude Code

> **Purpose:** What Claude Code reads when it works in this project. `CLAUDE.md` here is loaded
> at the start of every session.
> **Edit here to:** change what a session is told first, or add a rule file for Claude Code.
> **Not here:** the rules themselves, in [`../CONTRIBUTING.md`](../CONTRIBUTING.md), which is for
> people too, and where the project stands, in `../notes.md`, the owner's local tracking file. Both
> stay at the root, and `CLAUDE.md` imports them.

| File | Job |
| --- | --- |
| `CLAUDE.md` | The project's instructions for Claude Code: read the code of conduct, the notes and the README first; work on a branch, never on `main`, merged by the owner in GitHub's UI; the checks in order; and the rules for the local notes: `notes.md` holds only what is open and is never mentioned in published files. It imports `../CONTRIBUTING.md` and `../notes.md` with `@` lines, so both are in every session in full. |

## Adding a file here

A rule meant for Claude Code alone (a step-by-step procedure, a checklist for one kind of change)
goes in its own Markdown file here, imported from `CLAUDE.md` with an `@` line so sessions load it.
A rule for everyone belongs in `CONTRIBUTING.md` instead. Paths in `@` lines are relative to the
file that holds them.
