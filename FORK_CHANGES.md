# Bilduks fork changes

Bilduks tracks `koeves/dreist` (`upstream`) and keeps fork-only behaviour in upstream files
marked `// FORK(Bilduks): ...`. This ledger lists those deltas and what is still pending.

- Branch: `main` (fork commits on top of the `v0.8.0` merge, `4c0aafc`).
  **Update this line on every upstream rebase.**
- Check before a session: `git log --oneline upstream/main..HEAD` and the markers below.
- **Shared upstream files touched by the fork** — expect rebase friction, re-verify each
  `// FORK(Bilduks):` marker against the ledger row: `pattern.rs`, `patmenu.rs`,
  `editor/dispatch.rs`, `window.rs`.
- Commit hashes are not pinned here — use `git log --oneline upstream/main..HEAD`.

## Agent rules (summary — full policy in `AGENTS.md`)

- Minimal diff surface in upstream files; no drive-by formatting or refactors.
- Mark every fork-only block with `// FORK(Bilduks): <reason> — see FORK_CHANGES.md`.
- Every fork delta gets a row in the table below; add an upstream-equivalent note when one exists.

| Area | Files | What | Marker |
|---|---|---|---|
| Pattern View pad-name tab audition | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/tests.rs` | Left click on a track's pad-name header selects its pad; the silent zone (`[tab_left, divider]`) never previews, the active zone (`[divider, safety]`) sends one `PadHit` (0x3b) with velocity 1..127 on the press and `PadRelease` (0x3d) on the release. Divider derived from the label's left edge; `TrackHeader`/`TrackDivider` overloads; no `pads.rs` change. | `// FORK(Bilduks): velocity-sensitive pad preview — see FORK_CHANGES.md` |
| Silent-zone hover cue | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/editor/dispatch.rs`, `crates/dreist-editor/src/window.rs`, `crates/dreist-editor/src/tests.rs` | Hover-only tint over `[tab_left, divider]`, pointer hand on the silent zone, existing `Cursor::LeftRight` on the active zone, divider brightening on the silent cue, tint kept through a silent-zone drag, pointer reconciliation on every frame. No at-rest change. | `// FORK(Bilduks): hover cue for silent zone — see FORK_CHANGES.md` |
| Pattern track right-click note | `crates/dreist-editor/src/patmenu.rs` | **REPLACE WITH VERIFIED CONTENT FROM STEP 1.** | |

## Pending

- `crates/dreist-editor/tests/golden/screens.txt` is stale for the Pattern View screens changed by the
  audition/divider work. Regenerate on a machine with the demo content
  (`$HOME/Documents/FXpansion/Geist2/Content/Geist2 Demo Factory/Presets/Hollow.geist`):

      UPDATE_GOLDEN=1 cargo test -p dreist-editor --lib screens_match_fingerprints

  Affected frames: `main`, `editor-tab-0`, `size-*-tab-0`, `resized-tab-0` and the modal/options-menu
  frames that show Pattern View. The hover cue adds no pixels in the at-rest golden captures;
  the divider/zone relocation is what changes those frames.

## Dropped from this ledger (now tracked in `HANDOFF.md`)

- Session state, bundle rebuild / install status, uncommitted working-tree notes — these are
  machine-local and volatile, so they live in `HANDOFF.md` only. `FORK_CHANGES.md` stays
  rebase-safe by describing code deltas and test baselines only.