# Fix handoff — audito rekomendacijos 1 ir 2 (2026-12-01)

**Perskaityk kartu su `AUDIT_REPORT_V2.md`** (įrodymai, acceptance, rollback) ir
`AUDIT_HANDOFF.md` (aplinkos gotcha). Vartotojas **patvirtino rekomendacijas 1 ir 2**
(2026-12-01): `e_songAddPart` RT alloc fix + Windows check gate. **F7 (late metrika /
WASAPI) NETVIRTINTA — neliesti.** Recommit'ai 3 (compatibility) irgi ne šiam etapui.

---

## 1. Būsena ir fork'as (atlikta)

- Root: `D:\Documents\AI projektai\Bilduks`, branch `main`, HEAD `dd9f126`;
  origin `eigulys/Bilduks`, upstream `koeves/dreist`. Dirty tik docs + audit failai.
- **commons fork'as sukurtas: `eigulys/dreist-commons`** (https://github.com/eigulys/dreist-commons,
  default branch `main`). Submodule `commons` turi remote `fork` (fetch'intas, tag'ai vietoje);
  `origin` vis dar upstream. **`.gitmodules` nekeistas** — keičiamas įgyvendinimo metu.
- commons dabar detached ties `8b20b86` = **v0.7.0** (tag objektas `23570ca`).
  **Šakotis nuo v0.7.0 commit'o (`8b20b86`), ne nuo fork/main** (fork/main gali būti
  toliau už audito bazės).
- Naudotojo fork workflow (ne upstream dev/PR): feature branch → merge į `main` lokaliai →
  push į origin (fork). Conventional Commits (`CONTRIBUTING.md`).
- AuditDir (įrodymai): `%TEMP%\dreist-audit-dd9f126-20261201-151533`; ataskaitos kopija
  repo šaknyje `AUDIT_REPORT_V2.md`.

## 2. Aplinkos gotcha (privaloma)

- `LIBCLANG_PATH` inline kiekvienoje komandoje:
  `set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin"`
- Sudėtingus PowerShell skriptus — į `.ps1` failą; cmd `for` blokuose `%ERRORLEVEL%`
  expand'uojamas parse metu (naudoti atskiras eilutes / `EnableDelayedExpansion`).
- `DREIST_CONTENT` — **tik taikiniam realtime.rs** (žr. §5); pilnam workspace run'ui
  content'o nenaudoti.
- Goldens nekeisti; `UPDATE_GOLDEN=1` nenaudoti.
- `gh` neįdiegtas; GitHub API veikia per stored credential (CredReadW, žr.
  `%TEMP%\dreist-fork-commons2.ps1` — tokeno nespausdinti).

## 3. Fix 1 — `e_songAddPart` be alokacijų (E2, F1)

Mechanizmas: `Song::from_node` surenka track'ų `Vec` be rezervo (`capacity == len`),
`Song::add_part` (`commons/crates/dreist-engine/src/song.rs:294-299`) `push` → realloc
audio gijoje. Redaktorius realiai siunčia `SONG_ADD_PART` ties single-click insert
(`crates/dreist-editor/src/song.rs:752`); drag'ai jau eina per `Command::SongTracks`
swap (`commit`, song.rs:364-378 → `replace_song_tracks` → `swap_track`, zero-alloc).

### 3a. commons — headroom (minimalus, engine pusė)

`commons/crates/dreist-engine/src/song.rs`, `Song::from_node`, po `parts.sort_by(...)`
ir prieš `song.tracks[i] = parts;`:

```rust
// Room for timeline inserts without growing on the audio thread; past it,
// raw messages grow like the original (the editor swaps prepared tracks).
parts.reserve(64);
```

(~20 KB visiems 8 track'ams; `swap_track` įneša editoriaus talpą — overflow
dokumentuotas, žr. žemiau.)

### 3b. root — editoriaus insert per prepared swap (pilnas RT saugumas pagrindiniam keliui)

`crates/dreist-editor/src/song.rs:748-756` (tuščios vietos `MouseKind::Down` šaka):
vietoj `out.push(msg(id::SONG_ADD_PART, ...))` suformuoti naują track'o sąrašą
editoriaus pusėje ir siųsti `Command::SongTracks`:

```rust
let mut parts = song_of(model).tracks.get(track).cloned().unwrap_or_default();
let part = dreist_engine::song::SongPart { start, length: len.max(0.25), pattern: self.insert_pattern, phase: 0.0, mute: false };
parts.retain(|p| p.end() <= part.start || p.start >= part.end());
parts.push(part);
parts.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
out.push(Command::SongTracks(Box::new(vec![(track, parts)])));
```

Semantika identiška `Song::add_part` (overlap replace + sort). `start`/`len` jau
apskaičiuoti toje šakoje. Selection logika nesikeičia.

### 3c. commons — regresijos testas

`commons/crates/dreist-engine/tests/realtime.rs` — naujas testas šalia
`pattern_edits_do_not_touch_the_heap`: warm engine iš pirmo preset'o, 40
`SONG_ADD_PART` žinučių skirtingomis pozicijomis track 0 (telpa į 64 headroom),
po kiekvienos — blokas; `CountingAlloc::count` == 0; `drain` tarp iteracijų.

### Overflow elgsena (dokumentuoti commit'e)

Žinutės už headroom ribų (bindings/MIDI learn, ne editorius) augina `Vec` kaip
originalas — amortizuotas realloc; editoriaus kelias (3b) niekada nealokuoja.
`audio_path` testas ir toliau žalias.

## 4. Fix 2 — Windows check gate (E2, F2/F3/F6)

Visi commons'e, tikslūs patch'ai:

1. **clippy `unused_mut`** — `crates/dreist-engine/src/diag/mod.rs:193`:
   ```rust
   #[cfg_attr(not(unix), allow(unused_mut))]
   let mut s = Stats::default();
   ```
2. **`HOME` unwrap ×3** — `crates/dreist-engine/src/engine/messages.rs:1251`,
   `crates/dreist-engine/src/export.rs:365` ir `:381`: eilutę
   `let p = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(dreist_formats::legacy::CONTENT_DIR).join(dreist_formats::legacy::DEMO_FACTORY).join("Presets/Hollow.geist");`
   keisti į
   ```rust
   let p = dreist_formats::legacy::content_dir().join(dreist_formats::legacy::DEMO_FACTORY).join("Presets/Hollow.geist");
   ```
   (`content_dir()` = `DREIST_CONTENT` arba `paths::home()` su `USERPROFILE` Windows;
   be content'o testai skip'ina kaip anksčiau Unix'e.)
3. **XDG testas** — `crates/dreist-formats/src/paths.rs:~127`
   `xdg_dirs_take_absolute_values_only`: pridėti `#[cfg(unix)]` (XDG semantika
   Unix-only; `settings_base` Windows naudoja `APPDATA`).
4. **diag cross-writer rotation** — `crates/dreist-engine/src/diag/mod.rs:~979`
   `two_writers_of_one_log_follow_its_rotation`: pridėti `#[cfg(unix)]` + trumpas
   komentaras kodėl (Windows `moved()` no-op, :594; single-writer rotaciją dengia
   `the_log_rotates_and_keeps_its_lines` visose platformose). Cross-process log
   follow Windows lieka ribotas — dokumentuoti, ne taisyti šiame etape.
5. **fx goldens** — `crates/dreist-dsp/tests/fx_harness.rs:155`:
   `Golden::open("fx")` → `Golden::open_macos("fx")` (atitinka AGENTS.md
   „matches only on macOS" ir engine `check_scenarios` konvenciją; Windows
   spausdina neatitikimus, bet ne fail'ina).

## 5. Acceptance (cmd.exe; po kiekvieno etapo)

```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && set "DREIST_BACKGROUND_GUI=1" && cargo fmt --all --check && cargo fmt --manifest-path commons/Cargo.toml --all --check
```
```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && set "DREIST_BACKGROUND_GUI=1" && cargo clippy --locked --workspace --all-targets -- -D warnings && cargo test --locked --workspace
```
```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && set "DREIST_BACKGROUND_GUI=1" && cargo clippy --locked --manifest-path commons/Cargo.toml --workspace --all-targets -- -D warnings && cargo test --locked --manifest-path commons/Cargo.toml --workspace --no-fail-fast
```
Taikinis RT (su content'u; tik šis run'as su `DREIST_CONTENT`):
```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && set "DREIST_BACKGROUND_GUI=1" && set "DREIST_CONTENT=D:\Documents\AI projektai\Bilduks\User\AuditContent" && cargo test --locked --manifest-path commons/Cargo.toml -p dreist-engine --test realtime -- --nocapture
```

Lūkesčiai: commons clippy **exit 0**; commons test žalias (fx_harness spausdina
137 mismatch, bet ne fail'ina); realtime **7/7 + naujas testas žali** (416 s klasės
run'as); root clippy/test žali; `git status` — golden failai nepakeisti.
Song elgsena: insert/overlap identiški (3b semantika = `add_part`).

## 6. Workflow ir commit'ai

1. commons: `git -C commons checkout -b feature/windows-rt-fixes 8b20b86` (nuo v0.7.0).
2. Patch'ai §3a/3c + §4; commit'ai Conventional, pvz.:
   - `fix(engine): reserve song track headroom for audio-thread inserts`
   - `test(engine): cover repeated song part inserts without heap`
   - `fix(engine): allow unused mut in non-unix thread stats`
   - `test(engine): read demo content via content_dir, not HOME`
   - `test(formats): gate the XDG test to unix`
   - `test(engine): gate cross-writer log rotation to unix`
   - `test(dsp): compare fx fingerprints on macOS only`
3. commons: merge į `main` lokaliai, push į `fork` (`git -C commons push fork main`).
   Tag'o/release sprendimas — vartotojo (AGENTS: commons prie release tag'o; fork
   flow gali naudoti SHA bump'ą).
4. Root: `.gitmodules` URL → `https://github.com/eigulys/dreist-commons`;
   submodule pointer → naujas commons SHA; editoriaus patch'as §3b.
   Commit'ai: `fix(editor): insert song parts through the prepared track swap`,
   `build: point commons at the eigulys fork`, `build: dreist-commons <sha>`.
5. Root branch `feature/...` → merge į main lokaliai → push origin (fork flow).
6. **Po kodo pakeitimų — rebuild + reinstall VST3** (AGENTS.md): Windows
   `scripts/build-windows.sh` (Git Bash) arba `cargo run --locked -p xtask --release
   -- bundle dreist-plugin --release` (sintaksę patikrinti vietoje); įkeltas
   `C:\Program Files\Common Files\VST3\Dreist.vst3` — vartotojas (admin) pakeičia;
   pasakyti, kuris commit įkeltas. Dabartinis įkeltas binaras — compat („Geist2"),
   jo audio variklis ≡ bazė; naujas build'as bus normalus „Dreist".

## 7. Rollback sąlygos

- Bet koks naujas alloc/free `realtime.rs` (su content'u) → atmesti 3a/3b.
- Song fingerprint / golden pokytis be pateisinimo → atmesti.
- Padidėję `late` standalone palyginime (b512 run'as prieš/po) → atmesti.
- macOS/Linux clippy/test regresija (jei prieinama; čia Windows-only) → taisyti
  cfg gates, ne aukoti kitų platformų.
- fx golden gate'inti galima tik jei skirtumai math library (testkit dokumentacija);
  jei paaiškėtų Windows DSP defektas — gate'inti negalima, tirti atskirai.

## 8. Neapimta / rizikos

- macOS/Linux check'ai šioje mašinoje nevykdomi — cfg-gated pakeitimai maži, bet
  prieš release verta praleisti per CI / kitą mašiną.
- F7 (late metrika, WASAPI periodas) — **neliesti** (netvirtinta).
- RSS augimas (650→976 MB) — atskiras tyrimas, ne šis etapas.
- `gh` nėra — alertų patikra per API neįmanoma be tokeno scope; fiksuota audite.
