---
id: "002"
status: planned
depends_on:
  - "001"
blockers: []
os: any
workload: heavy
---

# 002 — A paired computer rewinds a task, and an older one refuses cleanly

## Outcome

`rewind_session` works for a task that runs on a paired computer. The
controller sends it only to a host that advertises `task_rewind_v1`. For a
host that doesn't, or whose capabilities can't be confirmed, the caller gets
a coded refusal without anything reaching the wire, so an older host's
stream is never dropped by a method it can't decode.

## Scope

Included:

- The `Method`, the capability, and the controller's gate.
- Controller and host-dispatch tests.
- The capability and codes in `docs/remote-access.md`.

Left out:

- Any UI, including hiding the button for older hosts and the translated
  text for the codes (ticket 003).
- A wire version bump. A capability covers this, as
  `docs/remote-access.md#adding-task-features` prefers.
- Anything about the composer. Putting text in the message box stays on the
  viewing desktop.

## Dependencies and decisions

Depends on [001](001-host-rewind-operation.md) for the operation and its
`operations!` entry. Read "Paired computers" in the [design](../design.md)
and `docs/remote-access.md#adding-task-features`. Permission modes
(`permission_modes_v1`) and task settings (`task_settings_v1`) are the worked
examples to follow file by file.

## Implementation plan

Likely files, in `app/src/`:

- `remote/wire.rs`
- `remote/update.rs`
- `remote/streams.rs`, and `remote/streams/rewind_tests.rs` (proposed)
- `backend.rs`, only if host-side remote dispatch needs a line
- `docs/remote-access.md`

1. Add `RewindSession` to `Method` in `remote/wire.rs` with the wire name
   `rewind_session`, and extend the method-name tests there. The released
   `wire_v*.json` fixtures stay as they are.
2. In `remote/update.rs` add `TASK_REWIND_CAPABILITY = "task_rewind_v1"`,
   include it in `ProtocolInfo::current()`, and add
   `PeerInfo::supports_task_rewind`.
3. In `remote/streams.rs` give `Client` a discovery cell for it and a
   `CodedGate` entry in `coded_gate()` for `Method::RewindSession`, with
   `remote-rewind-unsupported` and `remote-rewind-unconfirmed`.
4. Confirm a remote `rewind_session` request reaches
   `LocalBackend::rewind_session` through `dispatch_remote_inner_presented`
   with the account check every remote request gets, and that the
   `AgentRewound` reply and the host's coded failures come back unchanged.
5. Expose whether the connected computer supports rewind to the UI layer
   the way `remote_supports_task_settings()` reads its capability, so ticket
   003 has something to call.
6. Add the capability and the two codes to `docs/remote-access.md`, where
   the other task capabilities are described.

## Acceptance criteria

- [ ] `Method::parse("rewind_session")` gives `RewindSession`, and it
      serializes back to the same name.
- [ ] `ProtocolInfo::current()` lists `task_rewind_v1`, and the capability
      count stays within the limit `validate` enforces.
- [ ] Controller tests, modeled on `remote/streams/permission_tests.rs`,
      show: against a host with the capability the request is sent and the
      reply's text is returned; against a host without it the call fails
      with `remote-rewind-unsupported` and no request frame is written;
      when the capability probe fails the call fails with
      `remote-rewind-unconfirmed` and no request frame is written; and when
      the host's authority changes after discovery the call is not sent on
      the stale answer.
- [ ] A host-side test shows a remote `rewind_session` request for a task
      of the paired account runs the operation and returns its reply, a
      request naming another account's task is refused, and a `rewind-busy`
      refusal reaches the controller with its code intact.
- [ ] `docs/remote-access.md` names `task_rewind_v1`,
      `remote-rewind-unsupported` and `remote-rewind-unconfirmed`.
- [ ] `just ci-lint` passes, and the change reads as one concern per commit.

## Validation plan

From `apps/maple-agent`, inside `nix develop --no-update-lock-file`:

- `cargo test -p maple-agent-app --locked remote::` while working.
- `just ci-lint`, `just ci-test` and `just ci-extra` before finishing.
- From the repository root, `just lane repo` for the doc change.

The live two-profile check is in the feature's checks, after ticket 003,
when there is a button to press.

## Results

Not started.
