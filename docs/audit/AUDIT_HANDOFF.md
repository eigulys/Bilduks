# Audito handoff — 2026-12-01 sesija

**Perskaityk kartu su `AUDIT_PLAN_V2.md`** (planas = metodika ir taisyklės; šis failas = konkreti
šios mašinos būsena, sutikimai ir paruošta apkrova). Nauja sesija gali iškart vykdyti Etapą 0.
Visi sprendimai su vartotoju sutarti; papildomų klausimų nėra. Vykdyti iki **stop gate** (§7),
jokių šaltinių/manifestų/golden/submodule pakeitimų.

---

## 1. Audito pagrindas (patikrinta vietoje)

- Root `HEAD = dd9f126554898c7861e2c51b6a65f0f132fbc9ca` (`dd9f126`), branch `main`.
- `commons` submodule = `8b20b868dfaef55cf00840b73ac0edb366674352` (`v0.7.0`) — tiksliai plano
  prikabinta versija. Submodule inicializuotas, vendored failai vietoje, **švarus**.
- Dirty tik dokumentai: `M docs/COMPATIBILITY.md`, `?? AUDIT_PLAN_V2.md`, `?? docs/FEATURE_REVIEW.md`,
  `?? AUDIT_HANDOFF.md`. Šaltiniai švarūs. `User/` git-excluded (`.git/info/exclude:13`).
- Toolchain: `rustc/cargo 1.100.1`, `x86_64-pc-windows-msvc`, LLVM 23.1.5.
- OS/CPU: Win11 Pro 26300, i5-1145G7 4C/8T, 16 GB RAM, maitinimo planas „Didelis efektyvumas".
- Audio: Realtek Audio + Intel SST USB Audio; standalone backend priverstinai `wasapi` (`main.rs`).
- `.cargo/config.toml`: Windows `+crt-static`; `DREIST_UI`/`DREIST_RESOURCES` reliatyvūs į `assets/`.
- Plano prielaidos patikrintos: `render.rs` CLI sintaksė teisinga; standalone `--debug-json` pats
  įjungia `--debug` (`diag/mod.rs` split: „Any of them implies --debug"); `--duration/--play/
  --fail-on-late/--sample-rate/--period-size` egzistuoja.

## 2. Aplinkos gotcha (privaloma prieš build)

- **`LIBCLANG_PATH`** būtinas `signalsmith-stretch` bindgen'ui (build/clippy/check). Nustatyti
  kiekvienoje komandoje inline (cmd env neišlieka tarp kvietimų):
  `set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin"`
  (dll vietoje patikrinta). MSVC randamas per vswhere (custom path, ne Program Files).
- **cmd.exe quoting**: sudėtingus PowerShell skriptus rašyti į `.ps1` failą ir leisti
  `powershell -NoProfile -ExecutionPolicy Bypass -File ...` (inline `-Command` su kabutėmis lūžta).
  Cargo `--config` TOML snippet'ams naudoti vienines kabutes viduje:
  `--config "profile.profiling.inherits='release'"`.
- **`samply` neįdiegtas** — vartotojas leido: `cargo install --locked samply`.
- **`gh` neįdiegtas** → AGENTS.md code-scanning/Dependabot alertų patikra neįmanoma; užfiksuoti
  kaip spragą ataskaitoje, scope neplėsti (gh nediegti).
- `target/` turi **pasenusius 2026-11-30 bundle'us** (žr. §6 finding 4) — profiling build daryti
  iš naujo; host pass naudoja jau įkeltą VST3 (šviežias release neprivalomas).

## 3. Paruošta apkrova (autorizuota, atlikta šioje sesijoje)

Vartotojas įkėlė Geist factory turinį į `User/` ir davė laisvę jį modifikuoti („kopija, daryk ką
reikia auditui"). Atlikta:

- **Offline/standalone apkrova** (originalai, `[RELATIVE]` nuimtas vietoje, `samples/` prefiksas
  paliktas → `resolve_sample` parent fallback randa `<artist>/samples/`):
  - Sunki: `User\Artist Presets\Armin Van Buuren\Trance Construction.geist`
    (8 varikliai, 81 unikalūs sample, 139 layer nuorodos, FX/aux/swing; 940 KB).
  - Lengva: `User\Artist Presets\Portion Control\Guided By Fear.geist` (15 sample; 185 KB).
  - Abu patikrinti: **0 missing**. Kiti 10 artist presetų irgi 0 missing.
- **`realtime.rs` įvestis** (švari demo struktūra, nes pilna Geist2 versija neturi „Geist2 Demo
  Factory" paketo — nukrypimas dokumentuotas):
  - `User\AuditContent\Geist2 Demo Factory\Presets\` — 12 artist presetų **kopijų** su bare
    failų vardais (nuimtas `[RELATIVE]samples/`) + `<Name>.samples` **junction** → atitinkamo
    atlikėjo `samples/` aplanką. Patikrinta: 12 presetų, **0 missing** per griežtą
    `samples_dir().join(name)`.
  - `DREIST_CONTENT` nukreipti **tik taikiniam `realtime.rs` paleidimui** (žr. §5 Etapas 1).
- `User\Geist Factory\` — pilnas gamyklinis paketas (Hits/Loops/Presets), **neliestas**; jame 23
  „Full Presets" projektai (22 be missing; `borg64\Lounge DnB` — 7 missing, atmestas). Galima
  naudoti kaip alternatyvią apkrovą jei reikia.
- `User\Fl studio test preset\test_geist_0.geist` — senas ekstraktuotas preset'as, 39 missing
  (absoliutūs `D:\Geist` keliai), **ne apkrova**, ignoruoti.
- Mona projektai (`D:\Sample lib\Mona\...`, 59 vnt.) — visi su trūkstamais `D:\Geist` medžiais,
  auditui netinka.

## 4. Sutikimai (visi gauti)

| Klausimas | Sutikimas |
|---|---|
| Presetų modifikavimas vietoje | ✔ „daryk ką nori, kopija" |
| `samply` diegimas | ✔ `cargo install --locked samply` |
| Standalone realaus audio testai | ✔ vartotojas **pats pritildo** sistemos garsą prieš run'us |
| Host (VST3) | ✔ `Dreist.vst3` jau įkeltas system aplanke, FL nuskenavo ir atidaro; host pass naudoja **jį** (provenance užfiksuotas §6), šviežias build neprivalomas |
| Apimtis/autonomija/ataskaita | ✔ V2 Etapai 0–5 autonomiškai iki stop gate; ataskaita LT į `%TEMP%\dreist-audit-dd9f126-<ts>` + santrauka; UI/FL-glitch temos atskirai |
| `realtime.rs` su artist preset'ais vietoj demo | ✔ (demo paketo nėra; nukrypimas dokumentuoti ataskaitoje) |

## 5. Turnkey komandos (cmd.exe; LIBCLANG_PATH inline)

Prieš viską sukurti AuditDir (powershell):
```powershell
$AuditDir = Join-Path $env:TEMP ("dreist-audit-" + (git rev-parse --short HEAD) + "-" + (Get-Date -Format "yyyyMMdd-HHmmss"))
New-Item -ItemType Directory -Path $AuditDir -Force | Out-Null; $AuditDir
```

**Etapas 1 — baseline (BE `DREIST_CONTENT`; content testai naudoja tik `assets/factory` resources):**
```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && set "DREIST_BACKGROUND_GUI=1" && cargo fmt --all --check && cargo clippy --locked --workspace --all-targets -- -D warnings && cargo test --locked --workspace
```
```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && set "DREIST_BACKGROUND_GUI=1" && cargo clippy --locked --manifest-path commons/Cargo.toml --workspace --all-targets -- -D warnings && cargo test --locked --manifest-path commons/Cargo.toml --workspace
```
FX RT (pilnas, nuo content'o nepriklauso):
```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && cargo test --locked --manifest-path commons/Cargo.toml -p dreist-dsp --test fx_realtime -- --nocapture
```
Engine RT alloc/free — **taikinis, SU content'u** (12 artist presetų × scenarijai × blokai 512/33/4096):
```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && set "DREIST_BACKGROUND_GUI=1" && set "DREIST_CONTENT=D:\Documents\AI projektai\Bilduks\User\AuditContent" && cargo test --locked --manifest-path commons/Cargo.toml -p dreist-engine --test realtime -- --nocapture
```
> Pastaba: pilno workspace run'o su `DREIST_CONTENT=User\AuditContent` nedaryti — `demo_content.rs`
> vaikšto per visą content šaknį, `render_demo.rs` reikalauja `song_active()`; artist preset'ai
> ten duotų netikrų fail'ų. Content'ą naudoti tik taikiniam `realtime.rs`.

**Etapas 0/3 — samply + profiling build + render matrica:**
```
cargo install --locked samply
```
```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && cargo --config "profile.profiling.inherits='release'" --config "profile.profiling.debug=true" --config "profile.profiling.strip='none'" build --locked --profile profiling --bin dreist-render
```
Smoke (patikrinti `$LASTEXITCODE`, `missing sample` = 0, `peak` > 0):
```
target\profiling\dreist-render.exe "User\Artist Presets\Armin Van Buuren\Trance Construction.geist" "%AuditDir%\render-b64.wav" 60 --sr 48000 --block 64
```
Matrica pagal planą §6 Etapas 3 (smoke 512×1; 64/128/512×3, patvirtinimui 5; 60 s audio; RTF =
wall/60). Profilis atskirai: `samply record --save-only -o "%AuditDir%\render-b64.json" -- target\profiling\dreist-render.exe ...`.

**Etapas 4 — standalone (vartotojas pritildo garsą!):**
```
set "LIBCLANG_PATH=C:\Users\eigulys\Documents\AlchemyBridge\tools\MSVC\VC\Tools\Llvm\x64\bin" && cargo --config "profile.profiling.inherits='release'" --config "profile.profiling.debug=true" --config "profile.profiling.strip='none'" build --locked --profile profiling -p dreist-plugin --features standalone --bin dreist-standalone
```
```
set "DREIST_BACKGROUND_GUI=1" && target\profiling\dreist-standalone.exe --debug-json --play "User\Artist Presets\Armin Van Buuren\Trance Construction.geist" --duration 300 --fail-on-late 0 --sample-rate 48000 --period-size 64 2> "%AuditDir%\standalone-b64.log"
```
Kartoti 128/512. Įrašyti `audio` (faktinė konfigūracija), `late`/`slow`/`worst_*`/`peak_rss_mb`,
`summary`, exit code (3 = late>0). Biudžetas ms = 1000*block/48000.

**Host — naudojam jau įkeltą VST3 (provenance užfiksuotas, žr. §6 finding 4):**
Įkeltas `C:\Program Files\Common Files\VST3\Dreist.vst3` = 2026-11-30 15:05 compat build'as
(hash `8C83330E7CC705B8…`); FL jį atidaro. Audio variklis ≡ v0.7.0 / `dd9f126` kelias (compat
keičia tik identitetą). Host pass: FL'e per plugin GUI atidaryti **stripped** auditinį projektą
(`User\Artist Presets\...\Trance Construction.geist`), groti ~60 s; surinkti Dreist diag logą
(`%APPDATA%\Dreist\Logs` ar platform folder) + vartotojo FL CPU/glitch pastabas. Ataskaitoje
įrašyti FL versiją, plugin identitetą („Geist2"/compat), binaro hash/datą. **CLAP — nėra host'o,
„not tested".**
> Neprivaloma: jei norima griežto HEAD-tikslumo, surinkti šviežią normalų release
> (`cargo run --locked -p xtask --release -- bundle dreist-plugin --release`, patikrinti sintaksę
> vietoje) → `target/bundled/Dreist.vst3` → vartotojas (admin) pakeičia įkeltąjį.

## 6. Jau nustatyti finding'ai (nešti į ataskaitą, E1)

1. **`[RELATIVE]` markeris neatpažįstamas** — Geist2 factory preset'ai render'inasi tyliai.
   `model.rs:173` (tik `\`→`/`), `resolve_sample` `model.rs:225` (literalus join), `load_layer`
   `engine.rs:2789` (`sample=None`). Fix'as commons'e (`dreist-formats`), o commons URL =
   `koeves/dreist-commons` (ne fork'as) → reikia commons fork'o. Compatibility track, ne CPU/RT.
2. **`AudioFileManager` tekstiniai įrašai ignoruojami** — `model.rs:102` skaito tik `string=`
   atributą; factory preset'ai naudoja `>...<` tekstą. Antrinė spraga.
3. **`realtime.rs` be content'o — tuščias pass** (`harness.rs:13` `presets()`); ne skip. Aprėpties
   caveat; šiame audite mitiguota per `AuditContent`.
4. **Įkeltas „Dreist.vst3" = Geist2-compat binaras** — visi 4 binarai (įkeltas Dreist, įkeltas
   Geist2, `target/bundled/Dreist.vst3`, `target/bundled/Geist2.vst3`) hash-identiški
   (`8C83330E7CC705B8…`, 8 231 936 B, 2026-11-30 15:05); pakartotinai patikrinta. Vartotojas
   patvirtina, kad FL jį nuskenavo ir atidaro (kaip „Geist2" identitetą). **Host pass naudoja šį
   įkeltą build'ą**, ataskaitoje užfiksuojant hash/datą/identitetą; audio variklis ≡ v0.7.0
   (`dd9f126` engine nepakitęs), tad CPU/RT išvados galioja. Šviežias normalus build — neprivalomas.

## 7. Stop gate

Po ataskaitos (§7 privaloma struktūra, lietuviškai) — **STOP**. 1–3 rekomenduojami veiksmai su
įrodymais, acceptance testais ir rollback sąlyga; laukti vartotojo patvirtinimo. Jokių kodo,
manifesto, golden ar dependency pakeitimų be atskiro sutikimo.
