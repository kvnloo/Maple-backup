---
id: "003"
status: planned
depends_on:
  - "002"
blockers: []
os: any
workload: heavy
---

# 003 — Work offers "Rewind to here" on sent prompts

## Outcome

In Work, hovering a prompt you sent shows a rewind button beside Copy.
Clicking it opens a confirmation. Confirming cuts the conversation back to
before that prompt, on this computer or a paired one, reloads the
transcript, and puts the prompt's text in the message box. Refusals show
translated messages. The button is absent wherever the app can tell a rewind
would be refused.

## Scope

Included:

- The button, the confirmation dialog, the call, and what happens on
  success and failure.
- Translated text for the dialog, the button, the notice and the six
  failure codes, in `en`, `es`, `de` and `ko`.
- Rows in `docs/scenario-checklist.md`.

Left out:

- A per-prompt context menu, a slash command, or a keyboard shortcut for
  rewind. The button follows the Copy button's pattern as it is
  ([D-007](../decisions.md#d-007--rewind-is-a-hover-button-beside-copy)).
- Restoring attachments
  ([D-002](../decisions.md#d-002--only-the-prompts-text-comes-back)). Draft
  attachments already in the composer are left alone.
- Keeping the scroll position. The reload lands on the newest rows, which
  is the end of what was kept.
- Any change to how skill prompts are stored. A skill prompt comes back
  expanded.
- A stop-then-rewind action for a running task.
- A new task fact that tells the app where the latest compaction is. The
  app uses the rows it has loaded, and the host refuses the rest.

## Dependencies and decisions

Depends on [002](002-remote-rewind.md), which makes the operation callable
on a paired computer and exposes whether it is supported. Read "What using it
looks like" and "The app" in the [design](../design.md),
[D-001](../decisions.md#d-001--rewind-removes-the-prompt-and-what-follows-and-hands-the-prompt-back),
[D-008](../decisions.md#d-008--a-rewind-stops-at-the-latest-compaction),
`docs/ui-engineering.md` and `docs/localization.md`.

## Implementation plan

Likely files, in `app/`:

- `src/ui/chat/transcript.rs` for the button
- `src/ui/chat/dialogs.rs` for the confirmation
- `src/ui/chat/mod.rs` for state, the call and its result
- `src/ui/chat/composer_policy.rs` if submit needs a disabled reason while
  a rewind is in flight
- `src/ui/host_errors.rs` for the codes
- `src/ui/chat/tests.rs`
- `locales/{en,es,de,ko}/app.ftl` and `translation-revisions/*.txt`
- `docs/scenario-checklist.md`

1. Add a rewind button to the user branch of `render_message`, in the
   footer beside the copy button, built like `copy_message_button`: revealed
   by the row's hover group, with an id, a role, a translated accessibility
   label and tooltip, and a visible focus state. It calls back into
   `ChatScreen` through `TranscriptCtx.chat`, as the speak button does.
2. Show it only when all of these hold: the row has a `persisted`
   identity; no "Context compacted" notice row comes after it in the loaded
   timeline; the task is not an ACP task; the selected computer supports
   rewind (always true locally, the capability from ticket 002 for a paired
   one); the task has no active run, compaction, send in flight, pending
   question, loading or reload in progress, or pending mode change; no
   queued prompt is being edited; and no rewind is already in flight.
   Work out which rows qualify when the timeline changes, not on every
   render.
3. Add a `ConfirmDialog` variant carrying the task, the row's
   `rows_epoch` and `row_seq`, whether the row has attachments, and whether
   the composer has draft text. Give `confirm_copy` its text: a title, a
   body saying this prompt and everything after it will be removed and the
   prompt put back in the message box, a line that file edits and other
   actions already taken stay in effect, a line shown only with attachments
   that they won't come back, and a line shown only with draft text that it
   will be replaced. The confirm label is "Rewind". The dialog's detail
   slot is monospace today; these lines are prose, so render them as body
   text.
4. On confirm, mark the rewind in flight for that task and call
   `rewind_session` through `call_presented` under `call_semantic`, as
   `compact_now` does.
5. On success, if the task is still selected: set the composer text to the
   reply's text through the same path a restored send uses, so the saved
   draft follows; reload the timeline; focus the composer; and show a
   notice. If another task is selected by then, save the text as the
   rewound task's draft and leave the visible composer alone.
6. On failure, show the code's translated message as the notice. For
   `rewind-target-changed`, also reload the timeline. Map the six codes in
   `host_errors.rs`.
7. Add the English messages with translator comments, translate them into
   `es`, `de` and `ko`, and record each with
   `just translations-reviewed <locale>`.
8. Add scenario-checklist rows for: rewind and resend, rewind surviving a
   restart, no rewind above a compaction, and rewind on a paired computer.

## Acceptance criteria

UI tests are in `app/src/ui/chat/tests.rs` and use its existing screen
harness and fake backend.

- [ ] A sent prompt with a saved row identity in an idle desktop task
      renders the rewind button; its accessibility label comes from the
      catalog.
- [ ] The button is not rendered for: a prompt without a saved identity; a
      prompt with a "Context compacted" row after it, while a prompt below
      that row has the button; a task with an active run; a compacting
      task; a task with a pending question; an ACP task; a paired computer
      that doesn't report the rewind capability; and while a queued prompt
      is being edited.
- [ ] Clicking the button opens the dialog and calls nothing. Cancel and
      Escape close it with the composer text and timeline unchanged and no
      backend call made.
- [ ] The dialog shows the attachment line only for a prompt with
      attachments and the draft line only when the composer has text.
- [ ] Confirming calls `rewind_session` once with the selected account,
      the task, and that row's `rows_epoch` and `row_seq`.
- [ ] On success the composer holds the returned text, the task's saved
      draft is that text, the timeline was reloaded, and a notice is shown.
      Draft attachments that were in the composer are still there.
- [ ] When the selected task changes before the reply arrives, the visible
      composer is unchanged and the rewound task's saved draft is the
      returned text.
- [ ] Each of `rewind-busy`, `rewind-target-changed`,
      `rewind-before-compaction`, `rewind-unsupported-task`,
      `remote-rewind-unsupported` and `remote-rewind-unconfirmed` shows its
      own translated notice and leaves the composer text unchanged.
      `rewind-target-changed` also reloads the timeline.
- [ ] A second click while a rewind is in flight makes no second call.
- [ ] The catalog tests pass: every new key exists in all four locales,
      none is unused, and each variable has a translator comment.
- [ ] `docs/scenario-checklist.md` has the four rows.
- [ ] `just ci` passes, and the change reads as one concern per commit.

## Validation plan

From `apps/maple-agent`, inside `nix develop --no-update-lock-file`:

- `cargo test -p maple-agent-app --locked ui::` while working.
- `just translations-reviewed es`, `de` and `ko` after translating.
- `just ci` before finishing.
- From the repository root, `just lane repo` for the doc change.

Then the live runs in [the feature's checks](README.md#checks-for-the-whole-feature),
which need this ticket's button.

## Results

Not started.
