# Rewind to prompt decisions

Significant accepted choices for [rewind to prompt](design.md). Proposals stay
in the design's open questions until accepted.

## D-001 — Rewind removes the prompt and what follows, and hands the prompt back

Accepted: by 2026-12-24

**Choice:** Rewinding to a prompt keeps everything before it, removes that
prompt and every later turn from the conversation and the model's context,
and puts the prompt's text in the message box. It takes effect as soon as it
is confirmed, without waiting for a resend, and survives reopening the task.
It always asks for confirmation first. The confirmation says that file edits
and other actions already taken stay in effect.

**Why:** This is how rewind works in the other tools the owner uses, and it
separates "go back" from "send again": after rewinding you can edit the
prompt, send it unchanged, or write something else. The first proposal was an
"edit and resend" action where the rewind only became real on the next send.

**Tradeoff:** Because the rewind is real before anything is sent, it has to
be saved by itself, which is what the marker entry in the design is for. A
misclick costs a conversation's tail, so the confirmation is not optional.

## D-002 — Only the prompt's text comes back

Accepted: 2026-12-27

**Choice:** A rewind restores the prompt's text. Files and images that were
attached to it are not put back in the message box. The confirmation says so
when the prompt had attachments.

**Why:** A sent prompt keeps its files as ids in the host's store, and the
composer holds locally staged copies with their own upload bookkeeping.
Nothing converts one into the other today. The alternative considered,
letting the composer hold files already in the task's store and resend them
by id, touches the upload and commit flow and was left for later.

**Tradeoff:** Rewinding to a prompt with attachments means attaching them
again by hand.

## D-003 — Removed turns stay in the store, hidden

Accepted: 2026-12-27

**Choice:** The turns a rewind removes stay in the encrypted local store.
They are out of the transcript and out of the model's context, nothing in the
app reads them back, and they are deleted when the task is.

**Why:** The store is append-only by design: sequence numbers, write
receipts and the integrity checks all assume entries are never removed. The
alternative considered, physically deleting the removed entries and their
attachments, breaks those assumptions and is a much larger and riskier
change. Keeping the entries also leaves room for undoing a rewind later.

**Tradeoff:** "Removed from the conversation" is not "erased from disk". A
user who wants the content gone has to delete the task.

## D-004 — Only an idle task can be rewound

Accepted: 2026-12-27

**Choice:** A task that is running, compacting, or has a background agent
still working refuses a rewind. The user stops it first.

**Why:** Nothing has to be cancelled or reconciled mid-rewind, and the user
decides what gets interrupted. The alternative considered was a single
stop-then-rewind action.

**Tradeoff:** Rewinding a running task takes two steps.

## D-005 — A rewind keeps the task's current model and thinking level

Accepted: 2026-12-27

**Choice:** After a rewind the task is on the model and thinking level it had
just before, not the ones the earlier turn used.

**Why:** A rewind is about the conversation. Quietly switching models because
the conversation moved back would surprise the user.

**Tradeoff:** Model and thinking level follow the conversation's path in Pi,
so keeping them takes an explicit step after the move.

## D-006 — Tasks started over ACP don't offer rewind

Accepted: 2026-12-27

**Choice:** A task an editor started over ACP has no rewind action, and ACP
gets no rewind command.

**Why:** The editor keeps its own copy of the transcript, which Work can't
rewind, so the two would disagree.

**Tradeoff:** Those tasks can't be rewound from Work at all.

## D-007 — Rewind is a hover button beside Copy

Accepted: 2026-12-27

**Choice:** The action is a button in a sent prompt's footer, beside Copy,
shown on hover.

**Why:** The transcript has no per-prompt menu today, and the footer already
holds the prompt's other action. The alternative considered was adding a
per-prompt context menu.

**Tradeoff:** It is as discoverable, and as keyboard-reachable, as the Copy
button is.

## D-008 — A rewind stops at the latest compaction

Accepted: 2026-12-28

**Choice:** Only prompts sent after the task's latest compaction can be
rewound to. Prompts above the last "Context compacted" line don't offer the
action, and the host refuses them.

**Why:** After a compaction the task loads only from where the model's
context now starts, and the store's record of that point only moves forward.
Rewinding past it means resetting that record and reopening the engine
session, in the part of the store where a mistake silently gives the model
the wrong context. Stopping at the compaction needs no change to how the
store writes: Pi's own move works on the loaded session and one saved entry
makes it last.

**Tradeoff:** Older prompts can't be rewound to. That includes the prompt of
a turn that compacted partway through a long tool loop, even when it is the
most recent prompt. Rewinding past a compaction stays possible later.

## D-009 — Agents started by removed turns are left in place

Accepted: 2026-12-28

**Choice:** A rewind doesn't clean up after agents that removed turns
started. They become unreachable from the conversation. Work's hidden child
tasks for them stay in the store and go when the task is deleted.

**Why:** Deleting a task already marks every child task under it deleted,
whether or not the conversation still points at it, and the collector
removes the rest. So nothing is left behind for good, and this matches
D-003: a removed agent's transcript is part of the removed turns. The
alternative considered was deleting those child tasks at rewind time.

**Tradeoff:** The data stays on disk for the life of the task. Sessions that
Codex, Claude or another outside agent keep for themselves are theirs, and
Work doesn't remove them.
