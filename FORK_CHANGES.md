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
| Pattern View colour-label row wash | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/tests.rs` | The stock track right-click "Set colour label... ▸" still stores `PadColour` on the right-clicked row's pad (no new state; persistence/undo unchanged). The grid lane and the full name/control header read that same pad through the row's logical track: a tone-mapped label wash (linear-light ×0.55, hue/saturation preserved so bright and dark menu colours both read on the light panel) at 30% over the lane's beat shading and 42% over the row fill; header wash lifted to relative luminance ≥ 0.28 (dark text/controls ≥ 4.5:1 contrast). A passive `TrackColourTint` child sits below the silent-zone hover cue, controls and `TrackDivider`; lane tint sits under play column, steps, overlays and grid lines so fourth-column accents stay visible. Outline, layout and hit-testing unchanged; no label = no wash; clearing restores stock; vertical scrolling updates the child's track so the colour follows the logical row. | `// FORK(Bilduks): colour-label row wash — see FORK_CHANGES.md` |
| Pattern View colour-label grid contrast | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/tests.rs` | On colour-labelled rows the vertical step separators and every-fourth-column beat accents are precomposited opaque theme colours derived from `colGridBar` towards `colStep` to contrast ≥ 1.7:1 (ordinary) and ≥ 2.6:1 (beat) against the row's darkest washed cell; beat accents are 2 px and all lines snap to whole-pixel left edges, clipped to the row. Grid lines sit above the tint and under the play column, steps and semantic overlays (shared layering fix: unlabelled rows keep stock line colours, only overlapping lines/steps/playhead order changes). Selected steps on labelled rows get a 1 px theme-ink outline so the light `colSelected` stays readable on every tint; velocity alpha and unselected step drawing stay unchanged. | `// FORK(Bilduks): colour-label grid contrast — see FORK_CHANGES.md` |
| Pattern track right-click note | `crates/dreist-editor/src/patmenu.rs` | No functional fork delta: `PatMenu` keeps the stock track right-click menu (including "Set colour label... ▸" storing `PadColour` on the right-clicked row's pad); a comment notes that the pad-name tab audition lives in `PatternPanel`. | `// FORK(Bilduks): audition lives in PatternPanel — see FORK_CHANGES.md` |

## Pending

- `crates/dreist-editor/tests/golden/screens.txt` is stale for the Pattern View screens changed by the
  audition/divider work. Regenerate on a machine with the demo content
  (`$HOME/Documents/FXpansion/Geist2/Content/Geist2 Demo Factory/Presets/Hollow.geist`):

      UPDATE_GOLDEN=1 cargo test -p dreist-editor --lib screens_match_fingerprints

  Affected frames: `main`, `editor-tab-0`, `size-*-tab-0`, `resized-tab-0` and the modal/options-menu
  frames that show Pattern View. The hover cue adds no pixels in the at-rest golden captures;
  the divider/zone relocation is what changes those frames.
- The colour-label row wash draws only when a pad has `PadColour`; the demo golden project has
  none, so it adds no pixels to the screen goldens (none were regenerated for it).
- The shared grid-line layering fix moves stock separators under the play column, steps and
  overlays on every row, so golden frames that show overlapping steps or the play column can
  change even without labels; regenerate with the command above on a machine with the demo
  content (no goldens were regenerated here).

## Verification notes

- `crates/dreist-editor/src/pattern.rs` (`pattern::colour_label_tests`): stored `PadColour`
  parsing/targeting, every menu colour's header contrast and lane beat-shading/step contrast,
  the luminance tone's hue and brightness order, per-row line contrast targets and beat >
  ordinary hierarchy, active-step ink contrast across every tint, and pixel-aligned line
  rectangles.
- `crates/dreist-editor/src/tests.rs` (`pattern_track_colour_label_tints_the_whole_row_and_header`):
  track-menu targeting, unchanged geometry/layout, complete immediate repaint, tint confined to
  that row's header and lane, uncoloured rows untouched, selected/unselected distinction,
  labelled-row separators/beat accents redrawn while unlabelled row lines stay stock,
  scroll-followed logical row, and clearing back to stock.
- Visual check (2026-12-14, `Relapse.geist`): dark/bright/saturated/muted labels, selected and
  unselected rows, active steps at several velocities, selected steps, long clipped name,
  fourth-column accents, normal 1x and HiDPI 2x renders, before/after comparison, and the
  silent-zone hover/divider on a coloured row.

## Dropped from this ledger (now tracked in `HANDOFF.md`)

- Session state, bundle rebuild / install status, uncommitted working-tree notes — these are
  machine-local and volatile, so they live in `HANDOFF.md` only. `FORK_CHANGES.md` stays
  rebase-safe by describing code deltas and test baselines only.
