---
id: "001"
status: planned
depends_on: []
blockers: []
os: any
workload: heavy
---

# 001 — The host rewinds an idle local task and hands back the prompt

## Outcome

The local host has a `rewind_session` operation. Called for an idle desktop
task with the transcript row of a prompt sent after the task's latest
compaction, it cuts the conversation back to before that prompt, saves the
cut, tells every listener the history changed, and returns the prompt's
typed text. The next send continues from the cut, and so does the task after
a restart. A busy task, an ACP task, a stale row and a prompt from before
the latest compaction are refused with codes. Nothing in the app calls it
yet; ticket 003 does.

## Scope

Included:

- The runtime operation, beside `compact_session`.
- A read-only store lookup from a transcript row to its entry id.
- Its `operations!` entry and local backend method, with coded failures.
- The events that make other windows reload.
- A "Rewinding a task" section in `docs/local-store.md`.

Left out:

- The remote method and capability (ticket 002). Until then the operation is
  reachable only on the local computer, which is what an operation missing
  from `Method` already means.
- Any UI, and the translated text for the codes (ticket 003).
- Rewinding past a compaction
  ([D-008](../decisions.md#d-008--a-rewind-stops-at-the-latest-compaction)).
  No write to `context_start_seq` or `context_base`.
- Restoring attachments
  ([D-002](../decisions.md#d-002--only-the-prompts-text-comes-back)).
- Stopping a busy task on the user's behalf
  ([D-004](../decisions.md#d-004--only-an-idle-task-can-be-rewound)).
- Clearing queued prompt chips, or cleaning up agents and child tasks that
  removed turns started
  ([D-009](../decisions.md#d-009--agents-started-by-removed-turns-are-left-in-place)).
- An ACP command for rewind.
- A schema migration, a `TIMELINE_FORMAT` bump, or any change to
  `crates/pi-*`.

## Dependencies and decisions

None before it. Read "Current behavior" and "The approach" through "The task
operation" in the [design](../design.md), and
[D-001](../decisions.md#d-001--rewind-removes-the-prompt-and-what-follows-and-hands-the-prompt-back),
[D-003](../decisions.md#d-003--removed-turns-stay-in-the-store-hidden) and
[D-005](../decisions.md#d-005--a-rewind-keeps-the-tasks-current-model-and-thinking-level).

## Implementation plan

Likely files:

- `crates/maple-agent/src/agent/tasks.rs`, `runs.rs`, `store.rs`,
  `types.rs`, and `agent/tests.rs`
- `crates/maple-agent/src/store/paging.rs` or `session.rs` for the lookup,
  with its test
- `app/src/backend.rs`
- `app/src/backend/local.rs`
- `docs/local-store.md`

The proposed shape, to adapt to what the code wants:

```rust
// Proposed. agent/types.rs, serialized camelCase like its neighbors.
pub struct AgentRewound { pub text: String }

// Proposed. agent/tasks.rs, beside compact_session.
pub async fn rewind_session(
    &self, session_id: String, rows_epoch: i64, row_seq: i64,
) -> Result<AgentRewound, String>;
```

```text
// Proposed. app/src/backend.rs, in operations!.
[dispatch_only] rewind_session(user_id: (&str), session_id: (&str), rows_epoch: i64, row_seq: i64) -> AgentRewound;
```

1. In `rewind_session`: `ensure_accepting_new_work`, get the runtime and
   the task row. Refuse an ACP task.
2. Refuse when a background agent is still working
   (`external_agents.while_session_idle`). Then hold the task in the run
   scheduler until the operation ends, the way `begin_manual_compaction`
   and its guard do, refusing when a run or compaction is active. Sends,
   deletes, unloads and a second rewind must be shut out for the whole
   operation. A rewind must not appear in `RuntimeStatus` as a compaction,
   so extend the scheduler state instead of borrowing the compaction slot
   as it is.
3. Add a read-only store lookup that takes the task and
   `(rows_epoch, row_seq)` and returns the entry id behind that row. It
   fails when the epoch isn't the task's `rows_epoch`, when `rebuild_epoch`
   is set, or when no visible row has that sequence number. It lives in
   `crates/maple-agent/src/store/`, in a short read transaction.
4. Get the session as `compact_session` does: the loaded one, or
   `task_session`. With `with_session`, check the entry is in the session,
   is a `Message::User`, is on `branch()`, and has no `Compaction` entry
   after it on the branch. Note the current leaf id, model and thinking
   level.
5. Call `session.navigate_tree(entry_id, TreeNavigation::default())`. Then
   append the marker with `session.extension_context().append_entry`, as
   the Stop notice in `runs.rs` does, with type `maple.rewind` and the data
   in the design. Confirm it reached the store before going on, the way
   `unload_task` confirms a flush. If it didn't, fail the operation; never
   report success for a rewind that isn't saved.
6. If the task's model or thinking level is now different from what step 4
   noted, set it back through the path a model switch or thinking change
   already takes, so the change is saved as an ordinary entry.
7. Finish a pending transcript rebuild with the preparation
   `ensure_task_history_ready` does. Emit
   `AgentServiceEvent::HistoryReplaced` with the task's new `rows_epoch`
   unless that preparation already did, and `SessionUpdated` with the
   refreshed summary. A store change outside a run announces nothing by
   itself.
8. Split Work's attachment listing and image hint off the text
   `navigate_tree` returned with `split_attachment_prompt` and return the
   typed part. A prompt that was only attachments returns an empty string.
9. Give the refusals stable strings as constants, the way
   `ALREADY_COMPACTING_ERROR` is one, and map them to `HostFailure` codes in
   `app/src/backend/local.rs` the way `compaction_failure` does:
   `rewind-busy` for step 2 and for Pi's `Busy`;
   `rewind-unsupported-task` for step 1; `rewind-target-changed` for a
   failed lookup and for an entry that is missing, not a user message or off
   the branch; `rewind-before-compaction` for an entry with a compaction
   after it. Anything else stays `unknown`.
10. Add a "Rewinding a task" section to `docs/local-store.md`: the entry
    type and data, that removed entries stay until the task is deleted, and
    that a rewind never crosses the latest compaction.

Leave the task's queued chips as they are.

## Acceptance criteria

Runtime tests use the existing harness in
`crates/maple-agent/src/agent/tests.rs`, whose fake model records each
request it receives (`harness.faux.requests()`).

- [ ] After three finished prompts, `rewind_session` for the second
      prompt's row returns that prompt's text, and the task's page of rows
      ends with the first prompt's reply.
- [ ] The next send's request to the model contains the first turn and the
      new prompt, and no message from the second or third turn.
- [ ] The same holds after the runtime is shut down and started again on
      the same store between the rewind and the send.
- [ ] After a manual compaction, two more prompts, a rewind to the first of
      those, and a runtime restart, the next send's request contains the
      compaction summary and no message from the two removed turns.
- [ ] After a manual compaction and one more prompt, a rewind to a prompt
      from before the compaction is refused, and the task's `last_seq` in
      the store is unchanged.
- [ ] A second rewind on an already rewound task works like the first.
- [ ] Rewinding to a task's first prompt leaves no user or assistant
      message rows, and the task still opens and accepts a send.
- [ ] A prompt sent with a file attached returns only the typed text, with
      no attachment listing in it.
- [ ] After the model was switched mid-task and the task is rewound to
      before the switch, the task's summary still shows the later model,
      and the next send uses it, including after a runtime restart.
- [ ] The call is refused, with `last_seq` unchanged, when the task has an
      active run, when it is compacting, when a background agent is still
      working, and when the task's kind is ACP.
- [ ] A call with a `rows_epoch` that is no longer current, and a call with
      the row of an assistant reply, are refused and change nothing.
- [ ] While a rewind holds the task, a send to it is refused, and
      `RuntimeStatus` does not list the task as compacting.
- [ ] A successful call emits one `HistoryReplaced` for the task carrying
      the `rows_epoch` its next page reports, and one `SessionUpdated`.
- [ ] A chip queued before the rewind is still in the task's queue after
      it.
- [ ] A store test shows the lookup returns the entry id for a visible
      row, and fails for a stale epoch, a task with a rebuild pending, a
      missing row, and a row of another task or account.
- [ ] A dispatch test in `app/src/backend/local.rs`, beside the compaction
      one, shows each refusal reaches the caller as `rewind-busy`,
      `rewind-target-changed`, `rewind-before-compaction` or
      `rewind-unsupported-task`, and that a caller presenting another
      account is refused before the operation runs.
- [ ] No log line, error string or event built by this ticket contains
      prompt text.
- [ ] `git diff` shows no change under `crates/pi-*`, `store/schema.rs` or
      the migrations, and `TIMELINE_FORMAT` is unchanged.
- [ ] `just ci-lint` passes, and the change reads as one concern per commit.

If the restart criteria fail because of how the store reloads a task after
an entry with an unexpected parent, that is a store bug this ticket fixes.
Say so in the results, with the failing case.

## Validation plan

From `apps/maple-agent`, inside `nix develop --no-update-lock-file`:

- `cargo test -p maple-agent --locked agent::`,
  `cargo test -p maple-agent --locked store::` and
  `cargo test -p maple-agent-app --locked backend::` while working.
- `just ci-lint` and `just ci-test` before finishing.
- From the repository root, `just lane repo` for the doc change.

## Results

Not started.
