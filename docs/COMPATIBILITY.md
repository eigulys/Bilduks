# Compatibility

Old projects keep working: the original's `.geist` projects, kits and patterns load directly, and
presets saved inside FL Studio projects migrate out as standalone documents.

## What already works

- Opens the original's `.geist` projects, kits and patterns (`dreist-formats`).
- Saves the `.dreist` family in the original's XML.
- Host automation through 128 assignable parameters and host bindings
  (`crates/dreist-plugin/src/lib.rs`, `[re:0ad0c9]`).
- Session state persists the whole document (`Session`, `#[persist = "session"]`).

## Migrating old FL Studio projects

FL Studio resolves a saved instance by the original's unique ID, so another plugin cannot take
over the saved slot. The supported path is extraction plus manual load:

- `dreist-flp <file.flp|dir> [out_dir]` lifts the legacy instrument's saved state out of FL Studio
  projects as standalone `.geist` documents (`crates/dreist-cli/src/flp.rs`).
- A file writes `<project>_geist_<n>.geist` into `out_dir` (default: beside the `.flp`); a directory
  walks recursively, writes beside each project and skips projects without the instrument.
- The state chunk is the original's plain XML project document, lifted verbatim; sample references
  are untouched and resolve through the original content paths or `DREIST_CONTENT`.
- DAW automation bound to the original instance is not migrated; the extracted document carries
  the instrument state.

## Save formats

- The original's `.geist` family stays readable; new features may add a new save format, with the
  old format kept readable or an importer provided.