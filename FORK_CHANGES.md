# Bilduks fork changes

Bilduks tracks `koeves/dreist` (`upstream`) and keeps fork-only behaviour in upstream files marked
`// FORK(Bilduks): ...`. This ledger is the single list of the fork's deltas: what each one is, who
owns it, what checks it and when it goes away.

## Baselines

| Repository | Adopted upstream release | Base SHA |
|---|---|---|
| app (`upstream` = `koeves/dreist`) | v0.8.0 | `6678e6c750f8dc5666548fd66c953d9bb71c22cc` |
| commons (`origin` = `koeves/dreist-commons`) | v0.11.0 | `5bb80a01442867bafca466a4ae0dcfbe3e08943f` |

- Only these two base SHAs are pinned here. A delta's own commit is not: a squash merge leaves it
  out of main's history. Find the work with `git log --oneline upstream/main..HEAD` and the markers
  below, and compare code and tests rather than ancestry (`git merge-base --is-ancestor` proves
  nothing after a squash).
- Update the table when an upstream release is adopted, and re-verify every `// FORK(Bilduks):`
  marker against its row.
- Shared upstream files the fork touches — expect rebase friction: `pattern.rs`, `patmenu.rs`,
  `editor/dispatch.rs`, `window.rs`, `browser.rs`, `.github/workflows/*`.

## Agent rules (summary — full policy in `AGENTS.md`)

- Minimal diff surface in upstream files; no drive-by formatting or refactors.
- Mark every fork-only block with `// FORK(Bilduks): <reason> — see FORK_CHANGES.md`.
- Every fork delta gets a row below; an upstream equivalent goes in `Source` and `Remove when`.

## Deltas

| Area | Owner | Files | Delta | Test | Source | Remove when |
|---|---|---|---|---|---|---|
| MultiTrack viewport | `dreist-editor` | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/editor/dispatch.rs` | Cumulative pixel heights, partial rows and a bottom anchor keep drawing, hit tests and the scrollbar aligned. | `multitrack_bottom_includes_the_last_lane_even_on_a_tall_track`, `multitrack_scrollbar_and_wheel_share_coordinates` | fork E1 | upstream handles taller-than-window tracks |
| Automation controls | `dreist-editor` | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/editor/dispatch.rs`, `crates/dreist-editor/tests/golden/automation.txt`, `crates/dreist-editor/tests/golden/automation-linux.txt` | Adjacent graphs share one divider, both panels use the track label, transforms start at centre and variance follows the bound lane. | `multitrack_synthetic_frames`, `graph_knob_mouse_starts_at_the_visible_value` | fork E1 | upstream covers both views and lane colours |
| Pattern lane views | `dreist-editor` | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/patmenu.rs` | Each optional `BilduksLanesN` attribute on a pattern stores a disclosure bit followed by ordered parameter names. Whole-pattern copies, moves and history preserve empty lanes. | `multitrack_pattern_views_copy_and_roundtrip`, `multitrack_pattern_menu_and_drag_keep_the_view` | fork E1 | upstream preserves the same metadata and reads stored views |
| Short tracks and editor costs | `dreist-editor` | `crates/dreist-editor/src/tests.rs`, `crates/dreist-editor/src/browser.rs`, `crates/dreist-editor/src/pattern.rs` | MIDI and playhead trace for a 5-step track in a 16-step pattern, plus opt-in browser and modulation timing probes. | `e1_short_track_trace`, `e1_browser_cost`, `e1_live_cost` | fork E1 | upstream covers the traces and timings |
| Pad-name tab audition | `dreist-editor` | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/tests.rs` | A track's pad-name header selects the pad on its left part and previews it on its right: one `PadHit` with the press velocity (1..127), `PadRelease` on release, no replay while dragging. The divider follows the label's left edge; a 4 px buffer keeps the gain knob out. | `pattern_track_name_tab_previews_at_the_press_velocity`; the divider, missing-label, narrow-tab and velocity cases in `pattern.rs` | fork | upstream adds a header audition, or the feature is dropped |
| Silent-zone hover cue | `dreist-editor` | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/editor/dispatch.rs`, `crates/dreist-editor/src/window.rs`, `crates/dreist-editor/src/tests.rs` | Hover-only tint and hand pointer over the silent zone, divider brightening, cue kept through a silent-zone drag and reconciled on every frame. No at-rest pixels. | `pattern_track_silent_zone_hover_cue` | fork | upstream adds the cue, or the audition goes |
| Colour-label row wash | `dreist-editor` | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/tests.rs` | The pad's stored `PadColour` washes the row's step lane (30%) and its name/control header (42%), tone-mapped in linear light, header luminance ≥ 0.28; the tint follows the logical row on scroll. No label, no pixels. | `pattern_track_colour_label_tints_the_whole_row_and_header`; `pattern::colour_label_tests` | fork | upstream draws the label on the row |
| Colour-label grid contrast | `dreist-editor` | `crates/dreist-editor/src/pattern.rs`, `crates/dreist-editor/src/tests.rs` | Labelled rows get precomposited line colours (ordinary ≥ 1.7:1, beat ≥ 2.6:1 against the darkest washed cell), 2 px beat accents, whole-pixel snapping, clipped to the row. Grid lines sit under the play column, steps and overlays on every row; selected steps on labelled rows get a 1 px ink outline. | `pattern::colour_label_tests`; the labelled/unlabelled line pixels in `tests.rs` | fork | upstream strengthens the grid contrast |
| Track right-click note | `dreist-editor` | `crates/dreist-editor/src/patmenu.rs` | Comment only: the stock track menu is unchanged and the audition lives in `PatternPanel`. | none (no behaviour) | fork | the audition moves or goes |
| Playback and choke on a fresh editor | `dreist-editor` | `crates/dreist-editor/src/behave_tests.rs` | The editor regression test for the layer-mode pick: sent, stored and shown without another control creating the layer first. The production fix is upstream's (below). | `playback_and_choke_menus_work_on_a_fresh_editor` | fork test for `koeves/dreist#248` | upstream's `ui_regress` case covers the same path |
| Windows network drives | `dreist-editor` | `crates/dreist-editor/src/browser.rs` | `drives()` lists a mapped network drive through `GetDriveTypeW` without asking the share, so an unreachable mapping does not hold the first frame; two `cfg` variants of `drives()`, `mounts()` and the Linux test. | `drives_do_not_wait_for_unreachable_network_drives` (Windows); `drives_list_the_linux_mounts` (elsewhere) | fork | upstream lists drives without waiting for the share |
| FL Studio preset extraction | `dreist-cli` | `crates/dreist-cli/Cargo.toml`, `crates/dreist-cli/src/flp.rs` | `dreist-flp`: one project or a recursive folder scan, extracts the legacy project documents from the FL chunk and validates them through `Project::from_node`. | `flp::tests`: plain document, the app's own escaped state, several instances, recursive case-insensitive scan | fork | upstream ships an extractor |
| Python tool pins | `scripts` | `scripts/requirements.txt`, `.github/workflows/ci.yml` | `skia-python`, `fonttools` and `pillow` pinned in one file; CI installs that file instead of naming versions. | `uigen.py --check` in CI | fork | upstream pins the same file |
| Dependency lock | workspace | `Cargo.lock` | `simd_cesu8` 1.2.1 where upstream locks 1.2.0. | `cargo deny --locked check`; `cargo test --locked` | fork | upstream bumps it |
| Submodule source | repository | `.gitmodules`, `commons` | `commons` comes from `eigulys/dreist-commons`, the fork that carries this app's fixes, and points at a release tag of it. | a clean recursive clone builds; `git -C commons rev-parse HEAD` equals `git ls-tree HEAD commons` and the tag's commit | fork | never — the fork's commons |
| Check and release flow | `.github` | `.github/workflows/ci.yml`, `.github/workflows/commits.yml`, `.github/workflows/platforms.yml`, `.github/workflows/release-on-main.yml`, `.github/workflows/dependabot-automerge.yml`, `.github/dependabot.yml` | `main` takes squash pull requests; the conventional check reads every PR title; `release-version`, the issue closing and the dev sync stay upstream's; a person releases by hand with a dry run; fork PRs run Windows, the Macs run in the release; Dependabot targets `main`. | a trial PR keeps its title and merges without a release; a dry run tags and publishes nothing | fork | never — the fork's flow |
| Fork documentation | docs | `AGENTS.md`, `CONTRIBUTING.md`, `docs/COMPATIBILITY.md`, `docs/FEATURE_REVIEW.md`, `docs/audit/*` | The fork's flow, the compatibility plan, the feature checklist and the audit records. | docs only | fork | upstream text supersedes a section |
| Commons regression tests | commons `dreist-engine` | `commons/crates/dreist-engine/src/engine.rs`, `commons/crates/dreist-engine/src/engine/messages.rs` | The host-loop turn-over cases (44.1 kHz / 128 BPM over 8 QN, 48 kHz / 120 BPM over 4 QN, reporting the loop range as the plugin does) and the layer modes reaching a loaded layer's live template and the document through the engine. | `cargo test -p dreist-engine --lib` | fork | upstream covers the same cases |
| Repository hygiene | `xtask` | `xtask/src/main.rs`, `xtask/src/hygiene.rs`, `.github/workflows/ci.yml` | `cargo xtask hygiene [--base <rev>]`: conflict copies, same-content duplicates, temporary and personal files, attachments over 1 MiB, fork deltas without a ledger row or a marker. Generated and bundled trees are explained exceptions; unclear cases go to review. Reports only. | `hygiene::tests` (6 cases); the `checks` job runs it on every pull request | fork | never — the fork's own check |
| Upstream watch | `scripts` | `scripts/upstream_report.py`, `.github/workflows/upstream-report.yml` | Weekly and by hand: releases, dev, branches, pull requests and issues of both originals against the ledger baselines, each linked to a ledger area, adopted changes marked, access errors listed. Read-only. | a trial run recognises `koeves/dreist#234` / `#248` and marks `57e9976` adopted; a repeat run adds no duplicates | fork | never — the fork's own report |

## Adopted from upstream (no fork production delta)

| Upstream change | What it fixes | Fork commit it replaces |
|---|---|---|
| commons `57e9976` (#176, `koeves/dreist#234`) | `host_loop_wrap` plays the first step when the host loop goes round | `f0dd6cc` (closed sequencer window) — dropped, the two designs place the same edge step in different windows |
| commons `adaef76` (`feature/layer-mode-new-layer`, `koeves/dreist#248`) | the document mirror creates the layer node for a playback or choke pick | `f2e85e1` — identical production change, upstream's kept |
| app v0.8.0 (`4c0aafc` merge) | song insert, CLI sample resolution, envelope overlays, Drag Edits, the bottom-up grid, relative sample paths, Windows RT fixes | `b587aae`, `4689394`, `288bb75`, `28688eb`, `527a95c`, `f650906`, `2fbf67f` |

## Known gaps

- **A host loop the engine is not told about.** `host_loop_wrap` runs only when `song.host_loop` is
  set; `dreist-plugin` sets it from the host transport while playing. A host that jumps without
  reporting its loop range still loses the step at the turn-over. Measured on commons v0.11.0 +
  #176: the fork's engine test without `set_host_loop` counts 5 hits where 6 are due, and the pure
  sequencer window loses the same step. The fork's closed-window fix covered it but conflicts with
  #176 (both together: 1 pass of 4). Remove this row when upstream covers the unreported jump.
- **The envelope handle test.** `envelope_curve_passes_through_its_handles` (attack, decay, hold,
  release) went with the v0.8.0 merge; upstream's tests cover attack and `ui_regress` covers the
  attack pixels. The decay/hold/release ends are still held in code (`corners`) without a test.

## Pending

- `crates/dreist-editor/tests/golden/screens.txt` is stale for the Pattern View screens the
  audition/divider work changed. Regenerate on a machine with the demo content
  (`$HOME/Documents/FXpansion/Geist2/Content/Geist2 Demo Factory/Presets/Hollow.geist`):

      UPDATE_GOLDEN=1 cargo test -p dreist-editor --lib screens_match_fingerprints

  Affected frames: `main`, `editor-tab-0`, `size-*-tab-0`, `resized-tab-0` and the modal/options-menu
  frames that show Pattern View. The hover cue adds no at-rest pixels; the divider/zone relocation
  is what changes those frames.
- The colour-label wash draws only when a pad has `PadColour`; the demo golden project has none, so
  it adds no pixels to the screen goldens.
- The shared grid-line layering fix moves stock separators under the play column, steps and overlays
  on every row, so golden frames with overlapping steps or the play column can change without labels.

## Verification notes

- `pattern::colour_label_tests`: stored `PadColour` parsing and targeting, every menu colour's header
  contrast and lane beat-shading/step contrast, the luminance tone's hue and brightness order,
  per-row line contrast targets and beat > ordinary hierarchy, active-step ink contrast across every
  tint, pixel-aligned line rectangles.
- `pattern_track_colour_label_tints_the_whole_row_and_header`: track-menu targeting, unchanged
  geometry, complete immediate repaint, tint confined to that row, uncoloured rows untouched,
  selected/unselected distinction, labelled-row separators redrawn while unlabelled lines stay stock,
  scroll-followed logical row, clearing back to stock.
- `behave_tests::playback_and_choke_menus_work_on_a_fresh_editor`: the pick is sent, stored and shown
  on a fresh document without another control creating the layer first.
- Visual check (2026-12-14, `Relapse.geist`): dark/bright/saturated/muted labels, selected and
  unselected rows, active steps at several velocities, long clipped names, fourth-column accents,
  1x and HiDPI 2x renders, before/after comparison, silent-zone hover/divider on a coloured row.

## Dropped from this ledger (tracked in `HANDOFF.md`)

- Session state, bundle rebuild / install status, uncommitted working-tree notes — machine-local and
  volatile, so they live in `HANDOFF.md` only. This ledger stays rebase-safe: code deltas and test
  baselines.
