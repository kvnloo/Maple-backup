# Rewind to prompt in Maple Work

Work gets a "Rewind to here" action on prompts you've sent in a task. It cuts
the conversation back to just before that prompt and puts the prompt's text
back in the message box, so you can fix it and send it again.

Status: accepted direction. Every choice here is in
[the decision log](decisions.md). Nothing is built yet.

Paths in this document are relative to `apps/maple-agent/` unless they start
with `docs/designs/`.

## The problem

A task goes wrong three turns in: the prompt was ambiguous, the model went
down the wrong path, and every later turn builds on the mistake. Today the
only ways out are to argue the model back on course, which leaves the bad
turns in its context, or to start a new task and lose the good turns too.

Other tools let you go back to a prompt and try again from there. Work has
none of this in the app. The engine under it (Pi, in `crates/pi-coding-agent`)
can move a conversation back to an earlier point, but nothing in Work calls
it, and by itself the move would not survive a restart.

## What using it looks like

A task has gone A → B → C, each a prompt with its replies. You hover over B
and click the rewind button beside Copy. A dialog asks you to confirm and
says what will happen:

- B and everything after it leave the conversation.
- B's text goes back into the message box, replacing any draft text there.
- File edits, shell commands and other actions the removed turns already took
  stay as they are.
- If B had attachments, they don't come back. Add them again before sending.

Cancel leaves everything alone. Confirm, and the transcript now ends after
A's replies, the message box holds B's text, and the model's context is what
it was when you first sent B. Edit and send, send it unchanged, or clear it
and type something else. Quit and reopen Work first if you like: the task is
still rewound.

It works the same on a task that runs on a paired computer. A paired computer
on an older Work build doesn't offer the button.

In a long task, the button is on the prompts below the last "Context
compacted" line. Prompts above it can't be rewound to
([D-008](decisions.md#d-008--a-rewind-stops-at-the-latest-compaction)).

## Boundaries and trust

The request comes from the signed-in account's own desktop, or from a
computer that account has paired, through the same authenticated dispatch
every other task operation uses. Both already have full authority over the
task: they can send to it, stop it and delete it. Rewind adds no new
authority and defends against no one new. What the host does check is what it
checks everywhere: the task belongs to the calling account, and the prompt
named in the request belongs to that task and is still part of its
conversation. A request that names another account's task, another task's
row, or a row that is no longer in the conversation is refused and changes
nothing.

Prompt text is user content. It travels in the reply to the caller and goes
nowhere else: not into logs, error strings or events.

Left out on purpose:

- **Undoing actions.** File edits, commands, created tasks and anything else
  the removed turns did stay done. Work has no checkpoints, and this feature
  doesn't add them.
- **Restoring attachments.** Only text comes back
  ([D-002](decisions.md#d-002--only-the-prompts-text-comes-back)).
- **Erasing removed turns.** They stay in the encrypted local store, out of
  the transcript and the model's context, until the task is deleted
  ([D-003](decisions.md#d-003--removed-turns-stay-in-the-store-hidden)).
- **Undoing a rewind, or browsing removed turns.** Nothing in the app reads
  them back.
- **Rewinding past a compaction**
  ([D-008](decisions.md#d-008--a-rewind-stops-at-the-latest-compaction)).
- **Rewinding a busy task.** A task that is running, compacting, or has a
  background agent still working refuses the rewind. Stop it first
  ([D-004](decisions.md#d-004--only-an-idle-task-can-be-rewound)).
- **Tasks an editor started over ACP.** The editor keeps its own copy of the
  transcript, which Work can't rewind, so those tasks don't offer the action.
  ACP itself gets no rewind command
  ([D-006](decisions.md#d-006--tasks-started-over-acp-dont-offer-rewind)).
- **Cleaning up after agents.** A background agent started by a removed turn
  becomes unreachable from the conversation. Its hidden child task stays
  until the task is deleted
  ([D-009](decisions.md#d-009--agents-started-by-removed-turns-are-left-in-place)).
- **Forking a task from a message.** Pi can do that too, and Work doesn't
  use it. It is its own feature, for after this one.

## Current behavior

**Where a conversation's position lives.** The store keeps each task as an
append-only list of Pi entries (`crates/maple-agent/src/store/session.rs`).
Every entry names its parent, so the entries form a tree, and the
conversation is the path from the root to the newest entry. "Newest" is the
only record of where the conversation is: `store/schema.rs` says "Pi's leaf is
the highest seq", and both session loading and the transcript builder start
from the last entry and walk parents.

**What Pi's own rewind does.** `AgentSession::navigate_tree` moves an
in-memory pointer to before a user message, rebuilds the model's context
from the shorter path, and hands back the message's text. It refuses while
the session is busy. It writes nothing unless asked to summarize or label,
so unloading the task or restarting Work loses the move.

**What happens when an entry arrives with an unexpected parent.** This part
already works. `SqliteSessionStore::append_one` sees that the new entry's
parent isn't the previous entry, rereads the whole tree, and recounts
messages and context size along the new path. In the same transaction the
transcript projector (`store/projector.rs`) rebuilds the visible rows from
the new path, inline for small tasks and as a background rebuild into a new
row epoch for large ones. The app reloads its transcript when the epoch
changes. `branch_move_rebuilds_without_rewriting_source_entries` covers the
rows. No test covers reopening a task after such a move.

**What compaction does to loading.** When Work summarizes older messages, it
records where the model's context now starts (`tasks.context_start_seq` and
`tasks.context_base`) and from then on loads a task only from that point.
The transcript still shows the older prompts, above a "Context compacted"
line. That record only moves forward, which is why a rewind stops at the
latest compaction: as long as the compaction stays on the conversation's
path, the record is still right.

**Task operations.** `compact_session` is the closest existing operation and
the template for wiring: the runtime method in
`crates/maple-agent/src/agent/tasks.rs`, an `operations!` entry in
`app/src/backend.rs`, the local backend method in `app/src/backend/local.rs`,
a `Method` in `app/src/remote/wire.rs`, and the UI call in
`app/src/ui/chat/mod.rs`. Compact predates remote capabilities;
`docs/remote-access.md#adding-task-features` requires a capability and a
translated refusal for anything new.

One mismatch found along the way and left alone: `docs/remote-access.md`
says `/compact` during a run answers `compacting-busy`, but nothing produces
that code. Rewind's own refusals are coded from the start and don't depend
on it.

## The approach

### Pi moves the conversation, and one saved entry makes it last

To rewind to prompt T, the host asks the task's loaded Pi session to move to
T with `navigate_tree`, without a summary. The session now stands on T's
parent, and its context is rebuilt from the shorter path.

Then the host appends one hidden entry through the session, the way the
"Stopped" notice is appended (`extension_context().append_entry`). Pi gives
it the session's current position as its parent, so it lands on T's parent
and becomes the newest entry. From the store's side that is an entry with an
unexpected parent, and everything under "Current behavior" follows: the
recount, the context-size caches, and the transcript rebuild into a new row
epoch. T and the later turns are still in the tree, on a branch nothing
points at.

The entry is a Pi `Custom` entry, which Pi keeps out of the model's context
by definition, with the type `maple.rewind`. The projector gives it no
transcript row. Its data records the prompt it rewound to and the entry that
was newest before, for diagnosis:

```json
{ "target": "<entry id of T>", "from": "<entry id that was newest>" }
```

This needs no change to how the store writes, no schema change, and no
change to `crates/pi-*`.

### Where a rewind may land

T has to be a user message on the conversation's current path with no
compaction between it and the newest entry. Then the latest compaction, if
there is one, is still on the path after the move, the store's record of
where context starts is still right, and T is certain to be in the loaded
session.

The rule that makes this checkable: after a rewind, shutting the runtime
down and opening the task again gives the model the same messages the
loaded session had right after the move.

### Your settings stay put

Model and thinking level follow a conversation's path in Pi, and the store
caches them from that path, so a rewind would quietly put the task back on
whatever model it used three turns ago. The host reads both before the move
and, when either differs afterward, sets it again through the path a model
or thinking-level change already takes, which saves an ordinary entry
([D-005](decisions.md#d-005--a-rewind-keeps-the-tasks-current-model-and-thinking-level)).

### The task operation

A new runtime operation, `rewind_session`, takes the task and the transcript
row of the prompt, as the row's epoch and sequence number
(`AgentPersistedRowIdentity`'s `rows_epoch` and `row_seq`). It answers with
the prompt's text. In order:

1. Refuse an ACP task, and a task with a run, a compaction or a working
   background agent.
2. Hold the task in the run scheduler for the rest of the operation, the
   way a manual compaction does, so a send, a delete, an unload or a second
   rewind can't start in the middle.
3. Resolve the row to an entry with a read-only store lookup. The row's
   epoch must be the task's current one with no rebuild pending, and the
   row must be visible.
4. Get the task's session, loading it if needed, and check the entry: a
   user message, on the current path, after the latest compaction.
5. Move with `navigate_tree`, append the `maple.rewind` entry, and confirm
   it was saved. Restore the model and thinking level if they changed.
6. If the task was too large to rebuild its transcript inline, finish the
   rebuild the way opening a task does, so the reply means "the transcript
   is ready".
7. Emit `HistoryReplaced` with the new row epoch and `SessionUpdated` with
   the refreshed summary. Other windows and paired viewers reload from these.
8. Return the text: the typed part of the prompt, with Work's attachment
   listing and image hint split off the way `split_attachment_prompt` already
   does for the transcript.

Queued prompt chips are left alone. They are shown, they are the user's, and
they still go out ahead of the next send.

Refusals are coded `HostFailure`s, mapped to translated text in
`app/src/ui/host_errors.rs`:

| Code | When |
| --- | --- |
| `rewind-busy` | A run, compaction or background agent is active |
| `rewind-target-changed` | The row is stale, hidden, not a user prompt, or no longer in the conversation |
| `rewind-before-compaction` | The prompt is from before the latest compaction |
| `rewind-unsupported-task` | The task was started over ACP |
| `remote-rewind-unsupported` | The paired computer's build has no rewind |
| `remote-rewind-unconfirmed` | The paired computer's capabilities couldn't be confirmed |

### Paired computers

`rewind_session` joins `Method` in `app/src/remote/wire.rs` with a new
capability, `task_rewind_v1`, in `app/src/remote/update.rs`. The controller
checks the capability before sending, through the coded gate in
`app/src/remote/streams.rs`, because a released host drops the stream when it
sees a method it doesn't know. The reply is JSON and passes through
unchanged.

Putting text in the message box is the viewing desktop's business and stays
local, as `docs/remote-access.md` already says of composer drafts. Only the
cut and the prompt's text cross the wire.

### The app

A rewind button sits in the footer of a sent prompt, beside Copy, revealed
on hover and built the same way
([D-007](decisions.md#d-007--rewind-is-a-hover-button-beside-copy)). It
appears on a prompt that has a saved row identity, in a desktop task that is
idle, on a computer that supports rewind, with no "Context compacted" row
after it in the loaded transcript. It is absent while the task runs,
compacts, sends, waits on a question, loads, changes mode, or while a queued
prompt is being edited.

The app only holds a window of a long transcript, so it can't always see a
later compaction. The host is the authority, and `rewind-before-compaction`
has its own message for that case.

Clicking opens a new `ConfirmDialog` variant, in the existing dialog
(`app/src/ui/chat/dialogs.rs`): Escape cancels, focus returns to the
composer. Its text covers the four points under "What using it looks like";
the attachment line and the draft line appear only when they apply.

On confirm the app calls `rewind_session`. On success it puts the returned
text in the composer, reloads the transcript, which lands on the newest rows
(the end of what was kept), and shows a short notice. If you switched tasks
while it ran, the text is saved as that task's draft instead. On a refusal it
shows the translated message, and for `rewind-target-changed` it also
reloads.

For a prompt sent through a skill, the text that comes back is the expanded
prompt, because that is what the conversation holds.

All new text is in the Fluent catalogs for `en`, `es`, `de` and `ko`.

## Tradeoffs

**Stopping at the latest compaction.** See
[D-008](decisions.md#d-008--a-rewind-stops-at-the-latest-compaction). The
feature rides on Pi's move and the store's existing handling, at the cost of
older prompts, and of a prompt whose own turn compacted partway through.

**A marker entry, over a saved pointer.** A `leaf` column on the task would
say the same thing, but everything that reads a conversation assumes the
newest entry is its end: session loading, the projector, the rebuild
prepass, Pi's own index. The marker costs one tiny entry per rewind and
changes none of them.

**Keep removed turns, over erasing them.** See
[D-003](decisions.md#d-003--removed-turns-stay-in-the-store-hidden). The
store, its integrity checks and its sequence numbers are built on entries
never going away.

**Text only.** See
[D-002](decisions.md#d-002--only-the-prompts-text-comes-back). A sent
prompt's files exist as ids in the host's store; the composer holds local
staged copies. Bridging them touches the upload flow and is later work.

## Open questions

None.

## Later work

- Forking a task from a message.
- Rewinding past a compaction. The store would reset where context starts
  for the kept path and the session would be reopened instead of moved.
- Restoring attachments with the text, by letting the composer hold files
  that are already in the task's store.
- Undoing a rewind, which the kept entries make possible.

## Supporting documents

- [Decision log](decisions.md)
- `apps/maple-agent/docs/local-store.md`, which gains the rewind entry and
  is the lasting contract once this directory is removed.
- `apps/maple-agent/docs/remote-access.md#adding-task-features`
- `apps/maple-agent/docs/ui-engineering.md` and
  `apps/maple-agent/docs/localization.md`

`docs/designs/rewind-to-prompt/` is removed in the last commit before the
pull request.
