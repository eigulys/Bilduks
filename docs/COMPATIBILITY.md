# Compatibility

Drop-in replacement for the original in FL Studio projects: opening an old project
loads this plugin with every saved preset and DAW automation intact, plus tighter FL
Studio integration.

## What already works

- Opens the original's `.geist` projects, kits and patterns (`dreist-formats`).
- Saves the `.dreist` family in the original's XML.
- Host automation through 128 assignable parameters and host bindings
  (`crates/dreist-plugin/src/lib.rs`, `[re:0ad0c9]`).
- Session state persists the whole document (`Session`, `#[persist = "session"]`).

## Drop-in replacement in FL Studio

FL Studio resolves a saved plugin instance by its VST3 class ID and binds automation
clips to parameter IDs. Three things must match the original:

| Key | Current state | Verify / match |
|---|---|---|
| VST3 class ID | own ID `DreistRsDrumSmp1` (`lib.rs`) | the original's TUID, so FL resolves saved instances to this plugin |
| Parameter IDs | 128 generic `Automation N` slots | the original's parameter count, IDs, names and ranges |
| State chunk | own `Session` (document + sample paths) | the original's `setState` blob decodes into the engine |

A compatibility build presents the original's class ID; the default build keeps its
own ID so both can coexist in the same host.

## Reverse-engineering plan

1. Obtain the original's VST3 binary, factory and user presets, and an FL Studio
   project that uses it.
2. Extract the VST3 TUID, the parameter list (IDs, names, ranges, defaults) and the
   state chunk layout.
3. Confirm whether the 128 host-automation slots already match the original's host
   parameter design before changing the parameter layout.
4. Record evidence by `[re:xxxxxx]` tag (AGENTS.md).

## FL Studio integration

- Parameter naming and layout for FL's wrapper and "Link to controller".
- The 16 sub outputs routed through FL's mixer.
- MIDI, transport and loop sync with the FL playlist.
- Preset browsing and state save/load in FL's format.