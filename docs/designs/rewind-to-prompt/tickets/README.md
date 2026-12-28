# Rewind to prompt: tickets

The ticket plan for the [design](../design.md). Each file's frontmatter is
canonical over this list. Hamster starts every available ticket once the user
approves the plan.

Expected size: about 2000 changed lines for the whole feature, tests included.

1. [001 — The host rewinds an idle local task and hands back the prompt](001-host-rewind-operation.md) — planned.
2. [002 — A paired computer rewinds a task, and an older one refuses cleanly](002-remote-rewind.md) — planned; depends on 001.
3. [003 — Work offers "Rewind to here" on sent prompts](003-rewind-ui.md) — planned; depends on 002.

The tickets run one after another. Each builds on the one before, and they
share `app/src/backend.rs`, `app/src/ui/host_errors.rs` and the remote
capability.

## What every ticket shares

Read the repository guides before starting: the root `AGENTS.md`,
`apps/maple-agent/AGENTS.md`, and the `develop-maple-agent` skill under
`.agents/skills/`. They win over anything here that disagrees. If the
workspace you start in has its own guide that assigns ports, services or
generated files, or says how to run Cargo tests, follow it.

Paths in the tickets are relative to `apps/maple-agent/`. Run commands from
there, inside `nix develop --no-update-lock-file`.

Nothing in `crates/pi-*` changes. The feature uses Pi's public
`navigate_tree` and entry append, and the store's existing handling of an
entry whose parent isn't the previous entry. If a ticket seems to need a Pi
change, stop and say why in the ticket's results instead of making it.

No ticket adds a schema migration, bumps `TIMELINE_FORMAT`, or changes how
the store writes entries. The rewind entry is an ordinary `custom` entry and
produces no transcript row.

These names are fixed, because tickets on both sides of them are written
against them:

- The entry type `maple.rewind`, with data
  `{ "target": "<entry id>", "from": "<entry id>" }`.
- The operation and wire method `rewind_session`.
- The capability `task_rewind_v1`.
- The failure codes `rewind-busy`, `rewind-target-changed`,
  `rewind-before-compaction`, `rewind-unsupported-task`,
  `remote-rewind-unsupported` and `remote-rewind-unconfirmed`.

Prompt text is user content. It appears in the operation's reply and nowhere
else: not in logs, error strings, events or test output that reaches a log.

Who the build holds up against is in "Boundaries and trust" in the design. A
hardening idea aimed at someone that section trusts, or at something it
leaves out, is a note for the pull request and not a change to make.

## Checks for the whole feature

Once all three tickets have merged, the feature branch should pass, from
`apps/maple-agent`:

- `just ci`

and from the repository root:

- `just lane repo`

One live run on Linux and one on macOS, with a debug build started on a fresh
temporary profile as `apps/maple-agent/README.md` describes, against whichever
backend the workspace guide provides:

1. In a new task, send three short prompts and let each finish. Rewind to the
   second. The dialog appears; Cancel changes nothing. Rewind again and
   confirm: the transcript ends after the first prompt's reply, and the
   message box holds the second prompt's text.
2. Quit Work and start it again on the same profile. The task still ends
   after the first prompt's reply.
3. Send the restored prompt. The reply shows the model has the first turn and
   not the removed ones (ask it what the conversation has covered).
4. In a task with several turns, run `/compact`, then send two more prompts.
   The prompts above the "Context compacted" line have no rewind button.
   Rewind to the first prompt below it, restart, send, and confirm the reply
   still knows what the compacted turns covered.
5. While a run is active, the rewind button is absent.

One paired run with two isolated profiles, as
`apps/maple-agent/docs/remote-access.md` describes: from the viewing desktop,
repeat step 1 on a task that runs on the other computer.

These runs don't cover a paired computer on an older released build. The
controller tests in ticket 002 stand in for that.

## Before the pull request

`docs/designs/rewind-to-prompt/` is removed in the last commit before the
pull request. The lasting contract is the rewind section ticket 001 adds to
`apps/maple-agent/docs/local-store.md`, with the capability and codes ticket
002 adds to `apps/maple-agent/docs/remote-access.md`.
