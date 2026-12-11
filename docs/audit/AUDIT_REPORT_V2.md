# Dreist CPU ir realaus laiko audito ataskaita (V2)

Pagal `AUDIT_PLAN_V2.md`; būsena ir sutikimai — `AUDIT_HANDOFF.md`.
Identifikatoriai, komandos ir log laukai palikti originalo kalba.

## 1. Audit scope ir reproducibility

| Faktas | Reikšmė |
|---|---|
| Main SHA | `dd9f126554898c7861e2c51b6a65f0f132fbc9ca` (`dd9f126`), branch `main` |
| Commons SHA | `8b20b868dfaef55cf00840b73ac0edb366674352` (tag `v0.7.0`), submodule švarus |
| Dirty būsena | tik dokumentai: `M docs/COMPATIBILITY.md` (16+/29-), `?? AUDIT_HANDOFF.md`, `?? AUDIT_PLAN_V2.md`, `?? docs/FEATURE_REVIEW.md`; šaltiniai/manifestai/golden nepakeisti |
| Toolchain | rustc/cargo 1.100.1 (`20ddd0171` / `3acc79c0c`), LLVM 23.1.5, target `x86_64-pc-windows-msvc` |
| Build flags | `.cargo/config.toml`: `-C target-feature=+crt-static` (Windows MSVC); `DREIST_UI=assets/ui`, `DREIST_RESOURCES=assets/factory` (relative); profiling: `inherits='release'`, `debug=true`, `strip='none'` (per `--config`, be Cargo.toml pakeitimų); `LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin` |
| OS/CPU/RAM | Windows 11 Pro 26300, i5-1145G7 4C/8T, 16 GB; maitinimo planas „Didelis efektyvumas" (`8c5e7fda-…`) |
| Audio | Realtek Audio + Intel SST USB Audio; standalone backend priverstinai `wasapi` (`crates/dreist-plugin/src/main.rs:31-37`) |
| Profiler | samply 0.13.1 (įdiegta šio audito metu, `cargo install --locked samply`, vartotojo sutikimas) |
| Saugumo alertai | `gh` neįdiegtas → code-scanning/Dependabot patikra neįmanoma; scope neplėstas (spraga, žr. §6) |
| AuditDir | `C:\Users\eigulys\AppData\Local\Temp\dreist-audit-dd9f126-20261201-151533` |

### Apkrova

| Failas | SHA-256 | Pastabos |
|---|---|---|
| `User\Artist Presets\Armin Van Buuren\Trance Construction.geist` (sunki) | `3A8BEFD5CBA90D3576042AC70A7574CFFAB608B02F5243CE94B6C1DD9D10E51F` | 8 varikliai, 81 unikalus sample, 139 layer nuorodos; `[RELATIVE]` nuimtas vietoje (autorizuota); 0 missing |
| `User\Artist Presets\Portion Control\Guided By Fear.geist` (lengva) | `9BC18B964EEAA5A28A548C7171BDF127874E5B0C8C205CC50C289DD31CED2CC3` | 15 sample; 0 missing |
| `User\AuditContent\Geist2 Demo Factory\Presets` (realtime.rs įvestis) | 12 artist presetų kopijų + `<Name>.samples` junctions | 0 missing; `DREIST_CONTENT` tik taikiniam realtime.rs paleidimui |

Nukrypimas: pilna Geist2 versija neturi „Geist2 Demo Factory" paketo → `realtime.rs` maitinamas
artist presetais per `AuditContent` (sutarta). „Full Presets" iš `User\Geist Factory` nenaudoti
(`borg64\Lounge DnB` — 7 missing, atmestas). Mona projektai (59 vnt.) netinka: absoliutūs
`D:\Geist` medžiai neegzistuoja.

### Host / plugin provenance

- Įkeltas `C:\Program Files\Common Files\VST3\Dreist.vst3\Contents\x86_64-win\Dreist.vst3`:
  8 231 936 B, 2026-11-30 15:05:42, SHA-256
  `8C83330E7CC705B8A7A88E303BDA74545CA6FAEDBF27D4ACC79C41754E91D793`.
- Identiski dar trys: įkeltas `Geist2.vst3`, `target/bundled/Dreist.vst3`, `target/bundled/Geist2.vst3`
  (Geist2-compat build'as; tapatybė „Geist2", audio variklis nepakeistas).
- Paskutinis commit, lietęs engine/plugin/commons — `c63b747` (2026-11-30 01:43, commons v0.7.0);
  vėlesni (`c02269b` docs, `3aa8a3d`/`dd9f126` CLI) audio kelio nekeičia → įkelto binaro audio
  išvados galioja `dd9f126`.
- FL Studio 2026, `FL64.exe` FileVersion 26.1.7.5654.
- CLAP host'o nėra → „not tested".

## 2. Aprėpties ir neigiamų rezultatų matrica

| Patikra | Režimas / blokai | Rezultatas | Įrodymas | Neapimta |
|---|---|---|---|---|
| `cargo fmt --all --check` | root + commons | pass | `fmt-root.log`, `fmt-commons.log` | — |
| root clippy `-D warnings` | workspace, all-targets | pass (exit 0) | `stage1.log` | commons crates kaip path deps: įspėjimai ne draudžiami |
| root test | workspace | pass: 210+9+2+1+4; 1 ignored (`resize_tests::stage_view`) | `stage1.log` | — |
| commons clippy `-D warnings` | workspace, all-targets | **FAIL (exit 101)**: `unused_mut` `diag/mod.rs:193` | `stage1.log` | Windows-only; žr. F2 |
| commons test | workspace | **FAIL (exit 101)**: `effects_match_fingerprints` (137 mismatch); fail-fast nukirpo likusias crates | `stage1.log` | — |
| commons test `--no-fail-fast` | workspace | **6 fail / 3 binarai**, visa kita žalia: dsp lib 75 ok (1 ign), fx_harness 3 ok/1 fail, fx_realtime 1 ok, editor-core 10 ok, engine lib 118 ok/4 fail, harness 6 ok, realtime 7 ok (vacuous be content), render_demo 6 ok (vacuous), save 3 ok, formats lib 13 ok/1 fail, demo_content 4 ok, gui 127 ok, skins 3 ok, host 4 ok | `stage1b.log` | Windows-specific fail'ai — žr. F3/F6 |
| `fx_realtime.rs` | 47 tipai × 44.1/96 kHz × 32/7/4096/512 | pass (exit 0) | `stage1.log` | wrapper/allocator kitose gijose |
| `realtime.rs` be content | — | vacuous pass (`presets()` tuščias) | harness.rs:13 | ne skip, o tuščias ciklas |
| `realtime.rs` su `AuditContent` | 12 preset × 8 scenarijai × 512/33/4096 | **6 pass / 1 FAIL** (416.78 s): `audio_path_does_not_touch_the_heap` **pass visiems**; `every_message_kind…` fail (`e_songAddPart`); engine_swap, pattern_edits, bindings, swapped_in_values, extreme_arguments — pass | `stage1.log` | wrapper/GUI/worker gijos |
| Offline render | 48 kHz, 64/128/512, 60 s, ×5 | RTF mediana 0.129/0.123/0.123; 0 missing; peak 0.807 | `stage3.log`, `render-b*.log` | 44.1/96 kHz, kiti blokai, idle/tail (neprireikė pagal matricą) |
| samply CPU profilis | offline b64, 1 ms | 7 982 samples; efektai ~46 %, BReverb ~16.5 % | `profile-analysis.txt`, `render-b64-syms.json` | before/after (E4 ne šiame etape), kitos apkrovos |
| Standalone | 48 kHz, 64/128/512, 300 s | late 29 768 / 29 787 / 4; slow 26/11/1; dsp ~6.5–9 %; exit 3/3/0 | `standalone-b*.log`, `standalone-analysis.txt`, `exitcheck.txt` | girdimumas (muted); aux išvestys (backend nepalaiko); VST3 host atskirai |
| VST3 host (FL) | compat binaras, FL 2026, 44.1 kHz, buferis 512 | dsp avg 12.55 % / max 24 %; late 28 037 (chunk'inimo artefaktas); slow 2; FL meter ~20 % / >30 % pikai | `fl-logs/`, `fl-analysis.txt` | girdimumas formaliai (vartotojas glitch'ų nepastebėjo); kitokie buferiai/rate |
| CLAP | — | not tested (nėra host'o) | — | viskas |

### Artefaktai (AuditDir)

`cargo-metadata.json`, `fmt-root.log`, `fmt-commons.log`, `stage1.log`,
`stage1b.log`, `stage3-build.log`, `stage3.log`, `render-b512-smoke.log`,
`render-b{64,128,512}-i{1..5}.log`, `render-b{64,128,512}.wav`,
`nulltest-build.log`, `nulltest-b512-b64.log`, `samply-b64.log`, `samply-b64-syms.log`,
`render-b64.json`, `render-b64-syms.json`, `render-b64-syms.syms.json`,
`profile-b64.wav`, `profile-b64-syms.wav`, `profile-analysis.txt`,
`stage4-build.log`, `stage4.log`, `standalone-b{64,128,512}.log`,
`standalone-analysis.txt`, `standalone-exitcheck.log`, `exitcheck.txt`,
`session-logs/` (standalone diag), `fl-logs/` (FL sesijos diag), `fl-analysis.txt`,
`ATASKAITA.md`. Helper skriptai: `%TEMP%\dreist-audit-*.ps1/.bat/.py`.

## 3. Hot-path žemėlapis

### Plugin (VST3 / CLAP)

1. Host → vendored wrapper: `commons/vendor/nih-plug/src/wrapper/vst3/wrapper.rs:933`
   (`process`), `process_wrapper` kvietimas :938; CLAP: `clap/wrapper.rs:1969`.
2. `process_wrapper` `wrapper/util.rs:208` → `ScopedFtz::enable()` :223 — **tik FTZ** (MXCSR
   bit 15), ne DAZ; `assert_process_allocs` tik debug + feature (šiuose build'uose neįjungtas).
3. Plugin lock: `vst3/wrapper.rs:1395` `permit_alloc(|| self.inner.plugin.lock())` —
   `parking_lot::Mutex<P>` (`vst3/inner.rs:32`); komentaras: parking_lot TLS gali alokuoti.
4. `DreistPlugin::process` `crates/dreist-plugin/src/lib.rs:411`:
   - `bridge.load.scope` / `diag::monitor_for` / `m.block` — atomics;
   - `swap_in_rebuilt` :217 — senas engine → `retiring` → `bridge.retired` (`try_lock`,
     bounded); **nedropinamas audio gijoje**; naikina rebuild worker;
   - editor commands `try_lock` :455+, `hand_over` :205 — bounded append; overflow `clear()`
     dropina elementus, bet jų tipai ne heap (`Message.name` dažniausiai tuščias `String`,
     `StepData` = `bool` + `[f32; LANES]`, `RetroEvent` — paprasti);
   - state snapshot `try_lock` :487+; `SamplerView::of` (`editor-core/sampling.rs:92`) —
     skaliarai; `LiveTake::poll` :39 — bounded;
   - MIDI in → `engine.push_midi`; automation → `set_host_parameter`;
   - scratch buferiai sized `initialize` pagal `max_buffer_size` (lib.rs:400-404).
5. `engine.process_with_input` kvietimas lib.rs:586 →
   `commons/crates/dreist-engine/src/engine.rs:1477`:
   - `FlushDenormals::new()` :1479 — **FTZ + DAZ** (`dreist-dsp/src/denormal.rs:16,38`),
     atstatoma drop;
   - `apply_messages`, `bindings.update`, `echo_automation`;
   - sub-block'ai ≤ `SUB_BLOCK = 32` (engine.rs:37); `ENGINES = 8` (:45);
   - `process_engine` `sequencer.rs:237`; `note_on` engine.rs:2108 — fiksuoti masyvai,
     `Arc<SampleData>` clone (atomic, ne heap);
   - `process_voices` engine.rs:2237 — buferių `resize` iki sub-block (po warm-up talpa
     nusistovi), `voice_order` reuse + `sort_unstable_by_key` (be merge buferio);
   - layer/pad/engine FX, aux, master: `fx.rs:138`; metrai.
6. MIDI out → `context.send_event` lib.rs:589+; aux copy į host buferius.

### Standalone

- `crates/dreist-plugin/src/main.rs`: `args()` :12 — Windows backend priverstinai `wasapi`
  (:31-37); `hand_over` :108 — sesijos JSON į temp; `diag::start_run`;
  `nih_export_standalone_with_args`.
- Vendored `wrapper/standalone/wrapper.rs:503` `run_audio_thread` → cpal (vendored, WASAPI)
  callback → `process_wrapper` :513 → **`self.plugin.lock()` :520 (blocking
  `parking_lot::Mutex`)** → tas pats `DreistPlugin::process` kelias.
- GUI gija lockina tą patį mutex (:291, :648); `execute` :155-157 — `task_executor.lock()`.
- Diag: `Monitor::block` / `BlockScope` drop `diag/mod.rs:131-167` — tik atomics į fiksuotą
  `events` masyvą; `late` = `load.rs:96` (tarpas tarp blokų pradžų > 1.5 periodo + 2 ms,
  po warm-up); `SLOW = 0.8` (`mod.rs:36`); log'us rašo Recorder gija, ne audio.
  **Windows: `thread::Stats` visi `None`** (`mod.rs:193` — `cfg(unix)`/`cfg(linux)`) →
  `late`/`slow` įrašuose nėra thread CPU / page faults / context switches.

### Offline

- `crates/dreist-cli/src/render.rs`: `Dreist::load` → `render_multi`
  (`commons/crates/dreist-engine/src/lib.rs:81`) → `render_multi_progress` :87.
- Timer (`Instant`) apima **tik `render_multi`** (ne load, ne WAV write).
- `render_multi_progress` per bloką `collect()` į `views: Vec<[&mut [f32]; 2]>` — alokuoja
  tik kai `subs > 0`; mūsų matrica su `subs = 0` (tuščias collect be alokacijos).
- Toliau — tas pats `process_with_input` su `FlushDenormals`; wrapper/GUI/MIDI/host čia nėra.

### Ką matuoja RT testai

- `CountingAlloc` (`dreist-testkit/src/lib.rs:146+`) — thread-local tracking: alloc/realloc/free
  tik toje gijoje, kur `count()`; `ALLOC_TRACE=1` renka call sites (ne benchmark).
- `realtime.rs`: warm-up 4 s + matuojami 4 s + stop/start/panic + 2 s; `drain()` kaip plugin;
  blokai 512/33/4096; SR 44.1 kHz; 8 scenarijai (`harness.rs:53`).
- `fx_realtime.rs`: efektai nuo pirmo bloko po konstrukcijos, sweeps + panic, 32/7/4096/512.
- **Neapimta:** wrapper (`process_wrapper`, plugin lock, cpal callback), GUI/worker gijos,
  C/C++ allocatoriai, `assert_process_allocs` (neįjungtas). Testų pass nėra wrapper
  zero-alloc įrodymas.

## 4. Matavimai

### Offline throughput (E3)

Build: `profiling` (`inherits=release`, `debug=true`, `strip=none`, `+crt-static`),
`dreist-render`, sunki apkrova („Trance Construction", 132 BPM, song on), 60 s audio,
48 kHz, **0 missing samples**, peak 0.807 (-1.9 dBFS) visuose run'uose (identiškas —
deterministinis renderis). Timer apima tik `render_multi` (be load/WAV write).
Pirmas 512 run — warm-up (atskirtas). RTF = wall / 60.

| Block | Runs (wall s) | Mediana s | Min–max s | RTF mediana | RTF min–max |
|---:|---|---:|---|---:|---|
| 512 (smoke) | 7.42 | — | — | 0.124 | — |
| 64 | 7.65, 8.25, 8.17, 7.73, 7.37 | 7.73 | 7.37–8.25 | 0.129 | 0.123–0.138 |
| 128 | 7.55, 7.38, 7.38, 7.24, 7.37 | 7.38 | 7.24–7.55 | 0.123 | 0.121–0.126 |
| 512 | 7.41, 7.34, 7.44, 7.39, 7.30 | 7.39 | 7.30–7.44 | 0.123 | 0.122–0.124 |

Išvados:
- Offline render ~8× greitesnis už realų laiką (RTF ≈ 0.12–0.13); didelė CPU marža.
- Bloko dydis (64/128/512) throughput beveik nekeičia (64 vs 512 mediana +4.6 %,
  64 dispersija didesnė) — nuoseklu su vidiniu `SUB_BLOCK = 32` (engine.rs:37):
  darbas vyksta ≤32 frame sub-blockais nepriklausomai nuo host bloko.
- **RTF nėra CPU % ir ne deadline įrodymas**; tai offline throughput.
- Raw log'ai: `render-b{64,128,512}-i{1..5}.log`, `render-b512-smoke.log`, `stage3.log`.

### Bloko dydžio elgsenos ekvivalentiškumas (E3)

`dreist-nulltest render-b512.wav render-b64.wav` (`nulltest-b512-b64.log`):
lag 0 samples, gain 1.0000 (+0.00 dB), **overall null depth -75.0 dB**; per-second
residual daugiausia -130…-200 dB, viena sekundė -73.1 dB (sec 29). Skirtumai —
block-rate efektų/parametrų atnaujinimai (kaip dokumentuota `render_demo.rs`
`block_size_does_not_change_the_output`, rel < 0.05); elgsena ekvivalentiška,
skirtumas girdimumo ribų toli.

### CPU profilis (samply, E3)

`samply record --save-only --unstable-presymbolicate`, 1 ms sampling, **atskiras
diagnostinis run** (ne acceptance matrica): block 64, 60 s audio, render wall 8.06 s,
7 982 samples pagrindinėje gijoje (antra gija — 2 samples). WPT/xperf įdiegė vartotojas.
Simboliai: samply presymbolicate davė bevardžius `fun_…` → galutinė analizė per
`llvm-symbolizer` (MSVC LLVM 23.1.5) + `dreist_render.pdb`, image base 0x140000000,
3 129/3 129 RVA išspręsti, inline depth įskaitytas. Raw: `render-b64-syms.json`,
`render-b64-syms.syms.json`, `profile-analysis.txt`.

Inclusive (dalis viso renderio):

| Funkcija | Vieta | Inclusive % |
|---|---|---:|
| `render_multi` | engine/lib.rs:82 | 96.5 |
| `Dreist::load` / `load_cached` (už timerio ribų, bet profilyje) | engine.rs:863/869 | ~2.6 |
| `FxChain::process` → `EffectChain::process_block` → `Effect::process_block` | engine/fx.rs:139, dsp/fx/mod.rs:335/259 | **45.8 / 44.5 / 43.7** |
| `breverb::Public::run_block` | dsp/fx/nodes/breverb/mod.rs:183 | **16.5** |
| `pad_stage` | engine.rs:2472 | 27.4 |
| `run_voice` | engine.rs:2405/2383 | 19.0 + 8.1 |
| `Voice::render` / `Voice::process` | dsp/voice.rs:795/947/942 | 10.6 / 6.9 + 6.6 |
| `VoiceFilter::process` | dsp/filter.rs:108 | 6.7 |
| `urei1176::Comp::process` | dsp/fx/nodes/urei1176.rs:227/229 | ~3.9 |
| `Svf::process` | dsp/svf.rs:172/176 | 4.1 + 1.8 |
| `sequencer::read_and_play_step` | sequencer.rs:415/416 | 3.7 |
| `Voice::read_source` (+ catmull_rom) | dsp/voice.rs:870, interp.rs:14 | 2.2 (+2.5 self) |
| `process_voices` sort (ipnsort) | core sort | 1.9 |
| `mix_strip` | engine.rs:2540 | 1.8 |

Self top: `slice::iter::all` 5.19 % (kvietėjai: `voice::env_params` voice.rs:567 —
192 samples, `engine::send` engine.rs:2570 — 62, `mix_strip` any — 56,
`process_voices` — 27, `Voice::update_parameters` — 60, layer/pad/engine_stage — 55);
`breverb DelayItem::pick_add` 4.27 % (blocks.rs:129), `read_and_play_step` 3.65 %,
`catmull_rom` 2.46 %, `analog::lut_int` 1.95 %, `read_source::closure$2` 1.87 %,
breverb `basic`/`Biquad::run`/`allpass`/`Bilin` ~4.6 %, `solve_1176a` ~3.5 %,
`powf` 2.3 %.

Išvados:
- **Efektai — didžiausia renderio dalis (~46 %)**; vienas efektas (BReverb) ~16.5 %
  inclusive (~9.6 % self per blokus). 1176 kompresorius ~4 %. Tai šios apkrovos
  (su FX/aux) portretas, ne universalus.
- Voice kelias (render + process + filter + read_source + interp) ~30 %.
- Dažni maži iteratorių tikrinimai (`all`/`any` per voice/stage) ~6.3 % self —
  kandidatas vėlesniam optimizavimui, bet RTF 0.12 reiškia, kad CPU nėra skubus.
- `load` ~2.6 % — profilerio run'e load patenka į bendrą vaizdą; acceptance timer
  jo neapima (nuoseklu).
- Vienas profilio run (antras, nesimbolizuotas, adresų pasiskirstymas panašus) —
  dalys indikatyvios; before/after claim'ams reikės ≥5 pakartojimų.
- samply nėra alokacijų įrodymas (planas §1); alloc/free — tik CountingAlloc testai.

### Standalone deadline (E3)

Profiling build, `--debug-json --play <sunki> --duration 300 --fail-on-late 0
--sample-rate 48000 --period-size <B>`, wasapi (priverstinis), vartotojas pritildė
sistemos garsą. Faktinė konfigūracija (`audio` įrašas): `rate 48000, max_block B`
visiems trims. Biudžetas = 1000·B/48000 ms. WASAPI backend nepalaiko aux išvesčių
(WARN log'e) — sub'ai skaičiuojami engine, bet backend jų neišveda.

| Block | Biudžetas ms | late | slow | worst_second % (at) | worst_block % (at) | peak RSS MB | Exit |
|---:|---:|---:|---:|---|---|---:|---|
| 64 | 1.333 | 29 768 | 26 | 22.78 (41.1) | 244.0 (121.1) | 651.8 | 3* |
| 128 | 2.667 | 29 787 | 11 | 26.93 (74.4) | 2565.7 (74.4) | 647.4 | 3* |
| 512 | 10.667 | 4 | 1 | 24.04 (83.1) | 95.16 (87.4) | 647.3 | 0 |

*Exit 3 patvirtintas atskiru 10 s b64 run'u (`exitcheck.txt`, `standalone-exitcheck.log`);
pagrindinių run'ų bat'e `%ERRORLEVEL%` buvo expand'uotas parse metu (cmd `for` bloko
 artefaktas) — ten užfiksuotas 0 nėra tikrasis exit code.

`late` pasiskirstymas (`standalone-analysis.txt`):
- b64: tarpai tarp `late` įvykių min 6 / max 22 / **avg 10.0 ms**; 29 741 iš 29 767
  tarpų — 5–12 ms. `late` blokų wall avg 0.282 ms, max 2.824 ms.
- b128: avg 10.0 ms; 29 751 iš 29 786 — 5–12 ms; wall avg 0.423 ms, **max 68.4 ms**
  (vienas didelis stall ties 74.4 s — worst_block 2565 %).
- b512: 4 `late` išsibarstę (43.6/99.0/104.8/155.9 s), wall 1.7–2.8 ms; 1 `slow`
  (10.15 ms / 480 frames, 126 voices).
- `dsp` (audio gijos apkrova): b64 ~6.5–9 % (peak 57–64 %), b128 ~6.6 % (peak 12–22 %),
  b512 ~6.5 % (peak 9–11 %). Voices iki 128. RSS 340→650 MB per 300 s (žr. §6).

**Mechanizmas (kodas):** vendored cpal WASAPI output stream
(`commons/vendor/cpal/src/host/wasapi/device.rs:698`) — `Initialize(AUDCLNT_SHAREMODE_SHARED,
EVENTCALLBACK, buffer_duration, 0, …)`: **periodicity = 0**, shared mode → audio variklis
naudoja savo ~10 ms periodą, ne prašytą 64/128 frame (1.33/2.67 ms). Event'ai ateina
~10 ms cadence; cpal viename callback'e įrašo visą prieinamą kiekį (~480 frames),
nih-plug wrapper suskaido į ≤max_block blokus → burst'ai. `late` detektorius
(`load.rs:96`, tarpas > 1.5 periodo + 2 ms) pažymi kiekvieno burst'o pirmą bloką:
b64/b128 → ~100 late/s; b512 (10.67 ms ≈ variklio periodas) → 4 per 300 s.
Faktiniai frame'ai kintami (pastebėti 480, 96, 64…).

Išvada: maži `--period-size` standalone WASAPI shared mode **nesumažina realaus
periodo/latencijos**; projekto `late` metrika šioje konfigūracijoje rodo ~30k
„dropout'ų", kurie yra planavimo artefaktas, ne DSP perkrova (dsp ~7–9 %, `late`
blokų wall < 3 ms). Girdimumas nepatikrintas (garsas pritildytas) — shared mode
buferis gali sušvelninti burst'us be underrun'ų. Žr. F7.

### VST3 host — FL Studio 2026 (E3)

Naudotas **įkeltas compat binaras** (provenance §1: `8C83330E…`, 2026-11-30 15:05,
„Geist2" tapatybė; audio variklis ≡ dd9f126). FL Studio 2026, 26.1.7.5654.
Vartotojas atidarė sunkųjį projektą per plugin GUI ir grojo; pastabos:
**FL meteris ~20 % CPU vid., pikai >30 %; Task Manager bendras FL CPU ~6 % vid.,
pikai >9 %**; glitch'ų nepranešta.

Diag (`fl-logs/dreist.log`, `fl-analysis.txt`):
- `audio format=VST3 host=FL64 instance=1 rate=44100 max_block=512` — faktinė
  konfigūracija: **44.1 kHz**, FL buferis 512 (ne 48 kHz kaip standalone).
  Du `audio` įrašai (+0 s ir +63.6 s) — FL perinitialize'intavo audio.
- Faktiniai process chunk'ai: **daugiausia 128 frames** (9 808 late įrašuose) +
  įvairūs mažesni/likutiniai (212, 93, 49, 8, 2…) — FL skaido buferį, pilnų 512
  chunk'ų pasiskirstyme nematyti.
- Grojimo segmentai (stats `playing=yes`, at=202.6…686.8 s, su restartais):
  **dsp avg 12.55 %, max 24.04 %**; peak (blogiausias blokas per sekundę)
  avg 27.19 %, max 145.49 %; RSS 647→976 MB.
- `late` grojimo lange: **28 037**; `slow`: 2 (2.51 / 2.84 ms). late wall
  avg 0.267 ms, max 2.831 ms; tarpų avg 17.3 ms.
- **Mechanizmas:** `DspLoad::end` (`load.rs:95`) periodą ima kaip **ilgiausią
  stebėtą bloką** (`fetch_max`), ne host callback periodą. FL chunk'ai ≤128–212
  frames → periodas ~2.9–4.8 ms → late slenkstis ~6–9 ms, o FL callback cadence
  512/44100 = 11.6 ms → kiekvieno callback'o pirmas chunk'as pažymimas late.
  Tai tas pats metrikos artefaktas kaip standalone WASAPI (F7), ne DSP perkrova
  (dsp 12.5 %, late blokų wall < 3 ms) ir ne girdimi dropout'ai (vartotojas
  glitch'ų nepastebėjo).

Išvada: VST3 kelias FL'e veikia, CPU vidutinis (~12.5 % audio gijos, FL meteris
~20 %), sunki apkrova nekelia DSP perkrovos; `late` skaitiklis host'e su chunk'inimu
yra klaidinantis — F7 apimtis plečiasi į VST3.

## 5. Prioritetiniai findings

#### [Severity: Medium | Confidence: High | E2] `e_songAddPart` alokuoja audio gijoje
- **Vieta:** `commons/crates/dreist-engine/src/engine/messages.rs:421-424` →
  `Song::add_part` `commons/crates/dreist-engine/src/song.rs:294-299` (`t.push(part)` be
  rezervuotos talpos).
- **Režimas:** VST3 / CLAP / standalone (visur, kur editorius siunčia message); offline ne.
- **Mechanizmas:** dainos dalies įterpimas per `Vec<SongPart>::push` — kai `len == cap`,
  realloc audio gijoje po warm-up. Redaktorius tai siunčia realiai:
  `crates/dreist-editor/src/song.rs:752` (`SONG_ADD_PART` iš song timeline).
- **Įrodymas:** `DREIST_CONTENT=User\AuditContent cargo test --locked --manifest-path
  commons/Cargo.toml -p dreist-engine --test realtime` →
  `every_message_kind_leaves_the_heap_alone ... FAILED`:
  `0x119 e_songAddPart [1, 2, 1, 3, 4, 5] [1.0, 0.0, 1.0, 0.0]: 1` (1 allocator call).
  `audio_path_does_not_touch_the_heap` su tais pačiais 12 presetų × 8 scenarijai × 3 blokais
  **pass** (0 alloc) → defektas apribotas song redagavimo message, ne per-blokiniu keliu.
  Call sites su `ALLOC_TRACE=1` (`stage1b.log`):
  `alloc: RawVec::grow_one <- Vec<dreist_engine::song::SongPart>::push_mut <- Vec::push`.
- **Poveikis:** vienas mažas realloc retai (vartotojo veiksmas), ne per bloką; pažeidžia
  projekto zero-alloc invariantą; allocator lock contention metu gali prisidėti prie late.
- **Minimalus pasiūlymas:** (A) rezervuoti talpą song track'ams build/warm-up metu kaip
  kitoms eilėms (`QUEUE`/`EVENT_QUEUE` modelis) ir overflow atmesti; arba (B) editoriaus
  pusėje paruošti naują `Vec` ir keisti per jau esamą `swap_track` / `replace_song_tracks`
  (`engine.rs:1097`, `command.rs:102`) — senas `Vec` atlaisvinamas ne audio gijoje.
- **Validavimas:** `realtime.rs` `every_message_kind…` žalias su content; root+commons
  clippy/test; golden be pokyčių; song timeline elgsena identiška (insert/overlap replace).
- **Rizika ir rollback:** (A) keičia overflow elgseną (dalys nebeišsiteks?) — reikia
  elgsenos palyginimo; (B) keičia editoriaus kelią. Rollback: bet koks naujas RT alloc
  `realtime.rs`, song fingerprint pokytis, padidėję `late`.

#### [Severity: Medium | Confidence: High | E2] commons clippy `-D warnings` lūžta Windows
- **Vieta:** `commons/crates/dreist-engine/src/diag/mod.rs:193` — `let mut s = Stats::default();`
  `mut` naudojamas tik `#[cfg(unix)]` / `#[cfg(target_os = "linux")]` blokuose.
- **Režimas:** build/test gate Windows; ne audio kelias.
- **Mechanizmas:** Windows `unused_mut` įspėjimas; `-D warnings` → `-D unused-mut` →
  `error: could not compile dreist-engine (lib)` ir `(lib test)`.
- **Įrodymas:** `cargo clippy --locked --manifest-path commons/Cargo.toml --workspace
  --all-targets -- -D warnings` → exit 101 (`stage1.log`). Root clippy žalias, nes
  dreist-engine ten — path dependency (įspėjimai ne draudžiami).
- **Poveikis:** Windows contributoriai negali praeiti projekto clippy gate; CI Windows
  (jei vykdytų commons clippy) lūžtų.
- **Minimalus pasiūlymas:** `#[cfg_attr(not(unix), allow(unused_mut))]` ant `let s`, arba
  `let s` + `cfg(unix)` viduje `let mut s`. Commons'e → reikia commons fork'o.
- **Validavimas:** commons clippy Windows exit 0; macOS/Linux clippy be regresijos.
- **Rizika ir rollback:** minimali; rollback jei kitose platformose atsiranda įspėjimų.

#### [Severity: Medium | Confidence: Medium | E2] `effects_match_fingerprints` lūžta Windows, nors deklaruota „macOS only"
- **Vieta:** `commons/crates/dreist-dsp/tests/fx_harness.rs:154-163` — `Golden::open("fx")`
  (ne `open_macos`); golden `tests/golden/fx.txt` (142 įrašai, atnaujinti 2026-11-10,
  `dbc3c39`).
- **Režimas:** test gate Windows.
- **Mechanizmas:** fingerprint'ai priklausomi nuo platformos math library (`sin`/`exp`/`pow`
  rounding — testkit dokumentacija); AGENTS.md: „`effects_match_fingerprints` matches only
  on macOS". Testas nėra platform-gated → Windows 137 neatitikimai → fail.
- **Įrodymas:** commons `cargo test` → `effects_match_fingerprints ... FAILED`,
  `137 fingerprint mismatches in …/fx.txt` (`stage1.log`, pvz. `kind01-default
  5f9c7e23d9daf862 ≠ stored 12694161dee124bd`).
- **Poveikis:** Windows test gate lūžta; Windows DSP atitikimas originalui golden'ais
  nepatvirtintas (ar tai tik math rounding, ar ir Windows DSP skirtumas — iš hash'ų
  nesprendžiama; macOS palyginimo čia nėra).
- **Minimalus pasiūlymas:** gate'inti kaip `open_macos` (arba `#[cfg]`), arba įrašyti
  atskirus Windows golden'us po elgsenos palyginimo. Sprendimas — vartotojo.
- **Validavimas:** commons test Windows žalias; macOS golden'ai nepakeisti.
- **Rizika ir rollback:** gate'inti = mažiau aprėpties Windows; rollback jei paaiškėja,
  kad skirtumai ne math, o DSP.

#### [Severity: High (compatibility track) | Confidence: High | E1] `[RELATIVE]` markeris neatpažįstamas — factory preset'ai render'inasi tyliai
- **Vieta:** `commons/crates/dreist-formats/src/model.rs:212` (`normalize_path` — tik
  `\`→`/`), :173 (`AudioFileName`), :225 (`resolve_sample` — literalus join);
  `engine.rs:2789` (`load_layer`, `sample=None`).
- **Režimas:** visi (load/offline/plugin).
- **Mechanizmas:** Geist2 factory preset'ai žymi reliatyvius kelius `[RELATIVE]samples/…`;
  readeris markerio nenuima → visi sample missing → tylus renderis.
- **Įrodymas:** rankinis patikrinimas 2026-12-01 sesijoje (12 presetų tylūs iki strip'inimo,
  0 missing po); šio audito apkrova paruošta nuimant markerius vietoje.
- **Poveikis:** compatibility defektas, ne CPU/RT; blokuoja factory turinio naudojamumą.
- **Minimalus pasiūlymas:** `normalize_path` (arba atskiras žingsnis) nuima `[RELATIVE]`
  prefiksą; commons fork'as.
- **Validavimas:** originalūs (nestrip'inti) preset'ai render'inasi su garsu; golden'ai
  be pokyčių; `resolve_tests` papildymas.
- **Rizika ir rollback:** kelio interpretacijos pokytis kitiems formatams; rollback jei
  golden/fingerprint regresija.

#### [Severity: Low (compatibility) | Confidence: High | E1] `AudioFileManager` tekstiniai įrašai ignoruojami
- **Vieta:** `commons/crates/dreist-formats/src/model.rs:102` —
  `.filter_map(|c| c.attr("string"))`; factory preset'ai kelią laiko elemento tekste
  (`>…<`), ne `string=` atribute.
- **Mechanizmas:** `Project.audio_files` lieka tuščias tiems įrašams; antrinė spraga
  šalia `[RELATIVE]`.
- **Įrodymas:** kodo patikra + factory presetų XML struktūra (2026-12-01 sesija).
- **Minimalus pasiūlymas:** skaityti ir elemento tekstą, kai nėra `string=`.
- **Validavimas:** `audio_files` užpildyti factory preset'uose; testas.
- **Rizika ir rollback:** minimali.

#### [Severity: Medium | Confidence: High | E2] commons unit testai lūžta Windows (5 testai, ne RT)
- **Vieta ir mechanizmai:**
  1. `engine/messages.rs:1251`, `engine/export.rs:365,381` —
     `std::env::var("HOME").unwrap()`; Windows `HOME` nėra → panic `NotPresent` dar prieš
     content-skip (`let Ok(proj) = … else { return }`). Testai:
     `song_recording_reports_user_pattern_changes`, `mixdown_includes_sub_outputs`,
     `exports_the_current_pattern_looped`.
  2. `formats/paths.rs:133` — `xdg_dirs_take_absolute_values_only`: XDG logika Unix-only,
     Windows `xdg_dir` grąžina `None`; testas ne platform-gated.
  3. `engine/diag/mod.rs:990` — `two_writers_of_one_log_follow_its_rotation`: `moved()`
     (:594-604) Windows yra no-op (dev/ino palyginimas tik `cfg(unix)`); po rotacijos
     antras rašytojas toliau rašo į pervardintą failą, naujas `app.log` nesukuriamas →
     `read_to_string(&path).unwrap()` NotFound. Vieno rašytojo rotacija Windows veikia
     (`the_log_rotates_and_keeps_its_lines` pass; std atidaro su FILE_SHARE_DELETE).
     Funkcinė pastaba: kelių procesų bendras log'as Windows po rotacijos nesuseka
     failo (diag only, ne audio).
- **Režimas:** test gate Windows.
- **Įrodymas:** `cargo test --locked --manifest-path commons/Cargo.toml --workspace
  --no-fail-fast` → engine lib 118/4 fail, formats lib 13/1 fail (`stage1b.log`).
- **Minimalus pasiūlymas:** (1) `var_os("HOME")` + early-return arba
  `dreist_formats::legacy::content_dir()`; (2) `#[cfg(unix)]` ant XDG testo; (3) Windows
  `moved()` per file ID (`GetFileInformationByHandle`) arba testą gate'inti + dokumentuoti
  cross-writer ribą.
- **Validavimas:** commons test Windows žalias; Unix/macOS be regresijos; diag rotacijos
  elgsena patikrinta abiejose platformose.
- **Rizika ir rollback:** testų pakeitimai nekeičia audio; rollback jei macOS testai lūžta.

#### [Severity: High | Confidence: High | E3] `late` metrika klaidina, kai host/backend'as tiekia chunk'us mažesnius už callback periodą (standalone WASAPI + FL VST3)
- **Vieta:** `commons/crates/dreist-engine/src/load.rs:95-96` — `period =
  fetch_max(audio)` (**ilgiausias stebėtas blokas**), `late` = tarpas > 1.5 periodo
  + 2 ms; `commons/vendor/cpal/src/host/wasapi/device.rs:698` (`Initialize`, shared,
  periodicity 0); `commons/vendor/nih-plug/src/wrapper/standalone/backend/cpal.rs`.
- **Režimas:** standalone Windows (wasapi) **ir VST3 host'ai su chunk'inimu (FL)**;
  CLAP netikrintas.
- **Mechanizmas:** kai visi process chunk'ai mažesni už tikrąjį callback intervalą
  (WASAPI shared ~10 ms variklio periodas su prašytu 64/128; FL 512 buferis
  skaidomas į ≤128 frame chunk'us), `period` užsirakina ties mažu chunk'u →
  slenkstis mažesnis už callback cadence → kiekvieno callback'o pirmas chunk'as
  žymimas `late`. DSP neperkrautas.
- **Įrodymas:**
  - Standalone 300 s × 64/128/512 (`standalone-b*.log`, `standalone-analysis.txt`):
    29 768 / 29 787 / 4 late; tarpų avg 10.0 ms; 5–12 ms bucket'e 29 741/29 767 ir
    29 751/29 786; late wall avg 0.28/0.42 ms; dsp ~6.5–9 %. Exit 3 (`exitcheck.txt`).
    b128 worst_block 2565 % (68.4 ms stall, 74.4 s) — atskiras OS/GUI hiccup.
  - FL VST3 (`fl-analysis.txt`): 44.1 kHz, max_block 512, chunk'ai daugiausia 128;
    late 28 037 grojimo lange, tarpų avg 17.3 ms, late wall avg 0.267 ms;
    dsp avg 12.55 %; vartotojas glitch'ų nepastebėjo, FL meter ~20 %.
- **Poveikis:** (1) diag/`--fail-on-late` ir editoriaus „late" rodmuo Windows
  standalone mažais buferiais ir FL'e praktiškai visada „raudonas" — klaidina
  vartotoją ir auditą; (2) standalone 64/128 buferiai realios latencijos nemažina
  (WASAPI shared variklio periodas); (3) tikrų dropout'ų atskyrimas nuo artefaktų
  pagal dabartinę metriką neįmanomas.
- **Minimalus pasiūlymas:** kryptys (reikia sprendimo):
  (A) `late` vertinti prieš faktinį callback cadence (pvz., sliding window
  medianą ar ilgiausią *intervalą*, ne bloką) — diag pokytis, mažas, taikomas
  ir host'ams;
  (B) standalone Windows: įspėjimas/default 512, dokumentuoti shared mode
  periodo ribą;
  (C) exclusive mode / tikras periodo prašymas — didesnis vendored cpal pokytis,
  rizikingas, tik po atskiro matavimo.
- **Validavimas:** tie patys 300 s run'ai 64/128/512 prieš/po (≥5 pakartojimai);
  FL sesija prieš/po; `late` turi atspindėti realius tarpus (b512 ~4/300 s lieka,
  b64 nebe ~30k, FL nebe ~28k); offline matrica ir golden'ai be pokyčių;
  macOS/Linux be regresijos; girdimumo patikra su garsu (vartotojas).
- **Rizika ir rollback:** (A) gali paslėpti tikrus dropout'us — rollback jei
  palyginimas su žinomais trukdžiais rodo praleistus įvykius; (C) exclusive mode
  konfliktai — rollback jei device unavailable dažnas.

## 6. Atviri klausimai ir aprėpties spragos

- **E1 lead — wrapper plugin mutex:** audio gija blokuojasi ant `parking_lot::Mutex<P>`
  (VST3 `vst3/wrapper.rs:1395`, standalone `standalone/wrapper.rs:520`); GUI gija lockina
  tą patį (:291, :648). Contention trukmė neišmatuota; parking_lot TLS alokacija galima
  (todėl `permit_alloc`). Reikia koreliuoti `late` įvykius su UI aktyvumu (standalone diag
  `ui` laukas) prieš darant išvadą.
- **Windows diag be thread CPU:** `late`/`slow` įrašuose `cpu_ns/minflt/…` = 0
  (`diag/mod.rs:193` `cfg(unix)`); Windows priežasties atribucija ribota.
- **`realtime.rs` be content — vacuous pass**, ne skip (`harness.rs:13`); šiame audite
  mitiguota per `AuditContent`, bet standartinis CI be content'o RT alloc netikrina.
- **`gh` neįdiegtas** → code-scanning/Dependabot alertų patikra neatlikta (AGENTS.md
  reikalavimas); scope neplėstas.
- **CLAP — not tested** (nėra host'o).
- **VST3 host pass naudoja compat binarą** (ne šviežią HEAD build'ą); audio variklis
  identiškas (žr. §1), bet tapatybė „Geist2".
- **Antivirus/indexing triukšmas** neišjungtas (Windows Defender real-time scan gali
  pridėti wall time offline render'iams ir standalone late); nefiksuotas kaip confounder
  be atskiro matavimo.
- **`render_multi_progress` per-bloką `views` Vec** (`lib.rs:95`) — alokuoja tik su
  `--multi-out`/`subs>0`; offline-only, mūsų matricoje subs=0.
- **Demo Factory paketas neegzistuoja** (pilna Geist2 versija) — nukrypimas dokumentuotas.
- **RSS augimas:** standalone 340→650 MB per 300 s visuose trijuose run'uose;
  FL sesijoje 647→976 MB. RSS nėra RT alloc įrodymas; augimo šaltinis neištirtas
  (editoriaus dokumento sinchronizacija / undo / diag kaupimas?) — atskiras
  tyrimas, ne šio audito finding'as.
- **Standalone scenario aprėptis:** steady-state 300 s; start/stop/loop, dense MIDI,
  editor open/close, engine rebuild automatiškai nepatikrinti (CLI to neautomatizuoja)
  — spraga, ne imitacija.

## 7. Rekomenduojami 1–3 veiksmai

Visi trys reikalauja **commons fork'o** (commons URL = upstream `koeves/dreist-commons`;
fork'inti pirmiau — žr. bilduks-fork-goals). Eiliškumas pagal RT pavojų, įrodymų
stiprumą ir pakeitimo riziką:

### 1. Pašalinti `e_songAddPart` alokaciją audio gijoje (F1, E2)

- **Kodėl pirmas:** vienintelis patvirtintas heap veiksmas audio gijoje po warm-up
  visame turinyje; projekto invariantas („once warmed up, the audio path does not
  allocate or free") pažeidžiamas realaus vartotojo veiksmo (song timeline insert).
- **Mažiausias pakeitimas:** rezervuoti `Song.tracks` talpą build metu (kaip
  `QUEUE`/`EVENT_QUEUE` eilėms) ir overflow elgseną apibrėžti; arba editoriaus
  insert'ą vesti per esamą `swap_track`/`replace_song_tracks` kelią (senas Vec
  atlaisvinamas ne audio gijoje). Pasirinkti po elgsenos palyginimo su originalu.
- **Acceptance:** `realtime.rs` `every_message_kind_leaves_the_heap_alone` žalias su
  `AuditContent` (12 preset); `audio_path…` ir toliau žalias; root+commons clippy/test;
  golden/fingerprint be pokyčių; song insert/overlap elgsena identiška (testas).
- **Rollback:** bet koks naujas alloc `realtime.rs`, song fingerprint pokytis,
  padidėję `late` standalone palyginime.

### 2. Atblokuoti Windows check gate (F2 + F3 + F6, E2)

- **Kodėl antras:** be jo joks pakeitimas (įskaitant #1) negali būti validuotas šioje
  mašinoje pagal projekto taisykles; dabar commons clippy ir test Windows lūžta.
- **Mažiausias pakeitimas:** `diag/mod.rs:193` `cfg_attr(not(unix), allow(unused_mut))`;
  trijuose testuose `var_os("HOME")` + early-return (arba `content_dir()`); XDG testą
  `#[cfg(unix)]`; diag rotation testą gate'inti arba Windows `moved()` per file ID;
  `effects_match_fingerprints` — `open_macos`/`#[cfg]` gate (arba atskiri Windows
  golden'ai po elgsenos palyginimo — sprendimas vartotojo).
- **Acceptance:** commons clippy `-D warnings` Windows exit 0; commons test
  `--no-fail-fast` Windows žalias (arba aiškiai dokumentuoti skip'ai); macOS/Linux
  clippy/test be regresijos; golden'ai nepakeisti.
- **Rollback:** jei macOS testai/clippy lūžta arba Windows DSP skirtumai pasirodo
  esą ne math library (tada fx golden gate'inti negalima — tirti).

### 3. `late` metikos / WASAPI periodo sprendimas (F7, E3)

- **Kodėl trečias:** išmatuota ~100 late/s standalone prie 64/128 ir ~28k FL
  sesijoje — metrika klaidina ir vartotoją, ir auditą; latencija mažais buferiais
  nemažėja. Bet tai vendored backend + diag klausimas su didesne rizika; reikia
  krypties sprendimo, ne aklo perrašymo.
- **Mažiausias pakeitimas (pradžiai A+B):** `late` vertinti prieš faktinį callback
  cadence (sliding window mediana / ilgiausias intervalas), ne ilgiausią bloką —
  galioja ir host'ams (FL chunk'inimas); standalone Windows įspėjimas/default 512,
  dokumentuoti shared mode periodo ribą. (C — exclusive mode / tikras periodo
  prašymas — tik po atskiro matavimo ir sutikimo.)
- **Acceptance:** tie patys 300 s run'ai 64/128/512 prieš/po (≥5 pakartojimai) +
  FL sesija prieš/po; `late` turi atspindėti realius tarpus (b512 ~4/300 s lieka,
  b64 nebe ~30k, FL nebe ~28k); offline matrica ir golden'ai be pokyčių;
  macOS/Linux be regresijos; girdimumo patikra su garsu (vartotojas).
- **Rollback:** jei nauja metika paslepia tikrus dropout'us (palyginimas su žinomais
  trukdžiais), arba exclusive mode dažnai nepasiekiamas.

### Compatibility track (atskirai, ne CPU/RT)

F4 (`[RELATIVE]`) ir F5 (`AudioFileManager` tekstas) — vartotojo fork'o tikslo
(old-project compatibility) dalis; tas pats commons fork'as kaip #1/#2. Siūlomas
kitas žingsnis po gate atblokavimo: `normalize_path` markerio nuėmimas + teksto
skaitymas, acceptance — originalūs nestrip'inti factory preset'ai render'inasi su
garsu, `resolve_tests` papildymas, golden'ai be pokyčių.

**STOP** — čia sustoti ir laukti vartotojo patvirtinimo. Jokių kodo, manifesto,
golden ar dependency pakeitimų be atskiro sutikimo.
