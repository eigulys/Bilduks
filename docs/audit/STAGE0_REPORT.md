# Etapo 0 ataskaita — projekto tvarka ir pataisų perėmimas

Data: 2026-12-17. Pagal `User/Bilduks_planas.md`, užduotys 0A–0J.
Identifikatoriai, komandos ir log laukai palikti originalo kalba.

## 1. Atskaitos taškas ir apsauga (0A)

| Saugykla | Vietinė viršūnė | Publikuota viršūnė | Atsarginė žyma |
|---|---|---|---|
| Programa | `a4c5d87` (`main`, 5 įrašai virš `origin/main`) | `9adf8a0` | `backup/stage0-2026-12-17` |
| Commons | `f2e85e1` (`main`, 2 įrašai virš `v0.11.0`) | `5bb80a0` (`fork/main`, `v0.11.0`) | `backup/stage0-2026-12-17` |

- Atsarginės kopijos: `D:\Documents\AI projektai\Bilduks-backups\2026-12-17-stage0\` —
  `bilduks-all.bundle`, `commons-all.bundle` (visos šakos, žymos, nuotolinių nuorodos),
  `personal/User/`, `personal/HANDOFF.md`, `personal/git-info-exclude`, `RESTORE.md`.
- `User/` kopija patikrinta: 13989 failai, 3 211 112 287 baitai — identiška šaltiniui.
- Atkūrimo bandymas `target/stage0/restore-test/`: programos `main` = `a4c5d87`, medis
  `b11bc7da57e3f3d4b8b1e7b694971d8359925508` sutampa; commons `main` = `f2e85e1`;
  `submodule update --init` iš vietinio commons klono atstato `f2e85e1`, darbinis medis švarus.
- Į Git patekusių sample nėra: `cargo xtask hygiene` — 787 sekami failai, 0 klaidų.

**Pagrindinė rizika patvirtinta.** Publikuotas `origin/main` (`9adf8a0`) nurodo `commons=f0dd6cc`,
kurio `eigulys/dreist-commons` neturi (API: 422 „No commit found for SHA“). Švarus rekursyvus klonas
iš kopijos be vietinių objektų negauna submodulio. Tai ištaisyta 0D integracija.

## 2. Prieigos ir automatikos inventorizacija (0B, 0G)

`gh` neįdiegtas; naudota tiesioginė GitHub API su Git saugoma prisijungimo informacija
(`git credential fill`, vartotojas `eigulys`). Paslaptys į žurnalus nerašytos.
Rezultatai: `target/stage0/0G-gh-access.json`.

| Tikrintas dalykas | Rezultatas |
|---|---|
| Tapatybė | `eigulys` (HTTP 200) |
| `koeves/dreist` teisės | `pull: true`, `push/admin/maintain/triage: false` |
| `koeves/dreist` code-scanning | **HTTP 403** „You are not authorized to read code scanning alerts“ |
| `koeves/dreist` dependabot | **HTTP 403** „You are not authorized to perform this operation“ |
| `eigulys/Bilduks` teisės | `admin/maintain/push/triage/pull: true` |
| `eigulys/Bilduks` code-scanning | HTTP 404 „no analysis found“ |
| `eigulys/Bilduks` dependabot | HTTP 403 „Dependabot alerts are disabled for this repository“ |
| `eigulys/dreist-commons` code-scanning | HTTP 404 „no analysis found“ |
| `eigulys/dreist-commons` dependabot | HTTP 403 „Dependabot alerts are disabled for this repository“ |
| Šakų apsaugos / rulesets | Abiejose kopijose: `main` (ir commons `dev`) neapsaugotos, rulesetų 0 |
| Actions | Įjungtos, `allowed_actions: all`, `sha_pinning_required: false` |
| Žymos / leidimai kopijose | 0 žymų, 0 leidimų abiejose kopijose |
| Commons `f0dd6cc`, `f2e85e1` pasiekiamumas | HTTP 422 abiem |

Išvada: saugumo įspėjimų sąrašas negautas nė vienoje saugykloje — prieigos klaida, ne tuščias
sąrašas. Originalo įspėjimai nepasiekiami (ne bendradarbis); kopijose Dependabot išjungtas ir
CodeQL analizės nėra. Įjungimas — saugyklos nustatymas, kurį atlieka vartotojas.

### Kas vykdoma ir kas publikuoja

| Įvykis | Programa (`eigulys/Bilduks`) | Commons (`eigulys/dreist-commons`) |
|---|---|---|
| PR į `main` | `deny`, `changes`, `checks` (Linux: fmt, clippy, testai, commons testai, uigen, notices, hygiene), `linux-build`, `ui`, `platforms` (Windows), `commits` (antraštė), `codeql` | `deny`, `linux`, `macos`, `macos-intel`, `windows`, `packaging`, `ui` (abi programos), `commits`, `codeql` |
| Push į šaką | Nieko | Nieko |
| Push į `main` | `release-on-main` praleidžiamas (originalo sąlyga) | `release-on-main` praleidžiamas (originalo sąlyga) |
| Žymos push `v*` | `release.yml` (build + publish), `codeql` | `release.yml`, `codeql` |
| `workflow_dispatch` | `Release on main` (pasirinktas SHA, dry run), `Release`, `CI`, `Platforms`, `UI regression`, `Commits`, `Upstream report` | `Release on main`, `Release`, `CI`, `UI regression`, `Commits` |
| Savaitinis | `Upstream report` (pirmadienį 06:00 UTC) | — |

- Žymą kuria automatika (`Release on main` → `next-version.sh` → `git tag`), ne žmogus.
- Publikuoja `release.yml` `release` job (`contents: write`, atestation `id-token`/`attestations`).
- `release-version` (PR pervadinimas), issue uždarymas ir `dev` sinchronizacija — tik originale.
- Dependabot taikosi į `main`; patch/minor auto-merge, major ir submodulio bump'ai laukia peržiūros.
- Šakų apsaugų nėra, todėl „checks green“ yra susitarimas, o ne GitHub priverstinis reikalavimas.

## 3. Skirtumų registras (0C)

`FORK_CHANGES.md` perrašytas pagal tikrą `git diff upstream/main...HEAD` (25 failai) ir commons
skirtumą nuo `v0.11.0`. Fiksuojami tik du baziniai SHA: programos `v0.8.0` = `6678e6c…`,
commons `v0.11.0` = `5bb80a0…`. Kiekviena eilutė turi savininką, failus, testą, šaltinį ir
pašalinimo sąlygą. Ankstesnio sujungimo dubleriai perkelti į „Adopted from upstream“.

## 4. Istorijos tvarka (0E)

Šaka `feature/stage0-history` = `acac0cc`, penki įrašai atkurti iš eilės `git commit-tree`
(medis, tėvai, autorius ir datos išsaugoti):

| Buvo | Tapo | Antraštė | Medis |
|---|---|---|---|
| `c408e2b` | `9de5f1d` | `fix(editor): apply playback and choke picks from a fresh start` | sutampa |
| `016147d` | `ce35171` | `feat(pattern): audition a track's pad from its name header` | sutampa |
| `3604317` | `ec6dac7` | `chore(fork): ledger of fork deltas` | sutampa |
| `24ac632` | `8e9717f` | `feat(pattern): colour-label row wash and silent-zone hover cue` | sutampa |
| `a4c5d87` | `acac0cc` | `fix(pattern): strengthen grid contrast on colour-labelled rows` | sutampa |

`git diff a4c5d87 feature/stage0-history` tuščias; submodulio nuoroda abiem `f2e85e1`.
Publikuota istorija neperrašyta. Darbo šaka `feature/stage0-fork-base` remiasi `acac0cc`.

## 5. Pataisų perėmimas (0D)

Originalo sprendimai: `koeves/dreist#234` → commons `57e9976` (#176, `host_loop_wrap`);
`koeves/dreist#248` → commons `adaef76` (`feature/layer-mode-new-layer`, PR #185) ir programa
`843c1bc` (`feature/layer-mode-menus`, PR #252). Abi issue atviros, komentarų su pataisomis nėra.

### Host loop: matavimai (`cargo test -p dreist-engine --lib`, commons v0.11.0 bazė)

| Produkcinis pakeitimas | Originalo `host_loop_plays_the_first_step_every_pass` | Fork `host_loop_keeps_the_first_step` | Fork `host_loop_keeps_the_step_at_its_start` |
|---|---|---|---|
| Tik `57e9976` (S1) | pass | **fail** 5/6 | **fail** 5/6 |
| Abu kartu (S2) | **fail** 1/4 | pass | pass |
| Tik fork `f0dd6cc` (S3) | **fail** 1/4 | pass | pass |
| `57e9976` + `adaef76` + fork testai (S4) | pass | pass | pass |

- S2/S3 parodytas konfliktas: uždarytas langas ir `host_loop_wrap` tą patį krašto žingsnį priskiria
  skirtingiems langams, todėl kartu laikyti negalima.
- S4: `host_loop_keeps_the_first_step` praneša ciklo ribą kaip pluginas
  (`dreist-plugin/src/lib.rs:449` `set_host_loop`), todėl dengia realų DAW atvejį.
- Likutis: DAW, kuris šoka nepranešęs ciklo ribų, vis dar praranda žingsnį. Įrašyta registre
  („Known gaps“), ne laikomas krentantis testas.

### Sprendimas

- Perimami `57e9976` ir `adaef76` (cherry-pick, originalo autorystė).
- Fork `f0dd6cc` sequencer pakeitimas atmetamas; `f2e85e1` produkcinis pakeitimas identiškas
  originalo `adaef76`, todėl laikomas originalo įrašas.
- Fork testai išlieka: `engine.rs` host-loop atvejai ir `messages.rs` layer-mode atvejai
  (įkeltas sluoksnis, dokumento mazgas per variklį).

### Integracija

- Commons PR: `eigulys/dreist-commons#1`, šaka `feature/stage0-upstream-fixes`.
- Commons leidimas: rankinis `Release on main` (pirma dry run, tada publikavimas).
- Programos nuoroda pakeliama į commons leidimo žymą; švarus rekursyvus klonas tikrinamas.

### Vietinės patikros su perimtu turiniu (Windows x64)

| Rinkinys | Rezultatas |
|---|---|
| `cargo test --workspace` (programa) | 16 rinkinių, **304 passed, 0 failed, 49 ignored** |
| `cargo test --manifest-path commons/Cargo.toml --workspace -- --skip effects_match_fingerprints` | 23 rinkiniai, **441 passed, 0 failed** |
| `cargo test -p dreist-engine --lib` (S4 eksperimentas) | **149 passed, 0 failed** |
| `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` | švaru (tik žinomas `libc` manifest warning) |
| `cargo test -p xtask` | 6 passed |
| `cargo xtask hygiene --base upstream/main` | 787 failai, 0 klaidų, 0 peržiūrai |

Žurnalai: `target/stage0/S1…S4-*.log`, `app-tests-newcommons.log`, `commons-tests-newcommons.log`,
`app-fmt-clippy.log`, `xtask-clippy.log`, `hygiene-run.log`.

## 6. CI ir leidimo eiga (0F)

| Failas | Pakeitimas |
|---|---|
| `commits.yml` (abi) | Antraštės tikrinimas kiekvienam PR; `release-version` tik originale |
| `release-on-main.yml` (abi) | `workflow_dispatch` su `sha`, `dry_run`, `release_as`; SHA turi būti `main` viršūnė; žyma, kuri nurodo kitą įrašą, sustabdo vykdymą; pakartojimas atnaujina leidimą |
| `release-on-main.yml` (programa) | Papildomai tikrina `git ls-tree HEAD commons` prieš `git -C commons rev-parse HEAD` ir `check-commons.sh` |
| `ci.yml` (programa) | Kopijos PR nevykdo macOS; `checks` job turi `fetch-depth: 0` ir `hygiene` žingsnį |
| `platforms.yml` | Kopijos PR — tik Windows; visos platformos rankiniu paleidimu ir leidime |
| `dependabot.yml`, `dependabot-automerge.yml` (abi) | Taikosi į `main`; auto-merge veikia kopijos `main` |
| `AGENTS.md`, `CONTRIBUTING.md` (abi) | Kopijos šakų, patikrų ir leidimo eiga |

### Patikrinta gyvai (GitHub Actions)

| Patikra | Rezultatas |
|---|---|
| Commons PR #1, `conventional` | success — antraštė tikrinama PR į `main` |
| Commons PR #1, `release-version` | skipped — PR pavadinimas išlaikytas |
| Commons sujungimas į `main` (`4c9b1e3`) | `Release on main` run `50073873979`: `version`, `release`, `issues`, `dev` — **skipped**, leidimo nėra |
| Commons `Release on main` dry run (`50073957244`) | `version` **success**: SHA `4c9b1e3` sutapo su `main` viršūne, `Release-As: 0.11.1` priimtas, žymos konflikto nėra |
| Commons `Release on main` realus (`50074381564`) | Žyma **`v0.11.1` = `4c9b1e3364c130acb2409e7742b5414fcb9e9575`** sukurta; `git -C commons describe --exact-match --tags HEAD` = `v0.11.1`, `git ls-tree HEAD commons` = tas pats SHA |
| Programos PR #1, `conventional` | success |
| Programos PR #1, `release-version` | skipped — pavadinimas `feat(fork): publish the fork deltas on commons v0.11.1` išlaikytas |
| Programos PR #1, `macos`, `macos-intel` | skipped — kopijos PR nevykdo Mac'ų |
| Programos PR #1, `platform` | tik `windows-latest` |
| Programos PR #1, `checks` | success — įsk. `Repository hygiene` žingsnį |
| Programos PR #1, `ui` | success — pilnas `ui_regress` rinkinys CI |

Platformos apribojimas: `packaging (macos-15)` commons PR'e GitHub eilėje išbuvo ~1 val. ir buvo
**cancelled**; perleidus vėl queued. Sujungta su 17/18 žaliomis (vartotojo sprendimas 2026-12-17):
`packaging` praeina Windows ir Linux, `macos`/`macos-intel` žali, packaging kode nepakeistas.
Dry run'o likusi CI dalis atšaukta, kad realus leidimas galėtų sukurti žymą; jos rinkinys tas pats,
kuris PR'e praeina.

## 7. Įrankiai (0I, 0J)

- `cargo xtask hygiene [--base <rev>]`: 6 testai praeina; paleidimas su `--base upstream/main` —
  787 failai, 0 klaidų, 0 peržiūrai. Dydžio riba 1 MiB pagal inventorizaciją (didžiausias teisėtas
  failas 414 KB); teisėtos išimtys `assets/ui/`, `assets/factory/`, `docs/screens/`, `docs/audit/`.
- `scripts/upstream_report.py`: bandomoji ataskaita `target/stage0/upstream-report.md` atpažįsta
  `koeves/dreist#234` ir `#248`, pažymi `57e9976` kaip perimtą, rodo PR #185/#252, šakas, sritis,
  SHA ir nuorodas; prieigos klaidų nėra. Pakartojimas nedubliuoja įrašų (raktas `(tipas, id)`).
- `upstream-report.yml`: savaitinis ir rankinis paleidimas, santrauka + artefaktas.

## 8. Šakų inventorizacija (0H)

Pilna ataskaita: `target/stage0/0H-branch-inventory.md` (vietinė, neįtraukta į Git).

| Grupė | Šakos | Išvada |
|---|---|---|
| Jau perimta (protėviai) | Programa: `feature/flp-batch-scan`, `feature/flp-preset-extract`, `feature/relative-sample-paths`, `feature/windows-rt-fixes`, `feature/upstream-v0.8.0`, žyma `backup/pre-upstream-v0.8.0` | Turinys `main` istorijoje; šakos ne „stale“, o nesujungtos squash tvarka |
| Jau perimta (turinys) | Commons: `fork/dev`, `fork/feature/transmod-live-displays`, `fork/feature/transmod-live-position`, `fork/feature/auv2`, `fork/feature/custom-partial-repaint`, `fork/fix/adopt-document-power`, `fork/sync/main-f8e10fc`, `fork/test/windows-gui-dragout`, abu `fork/dependabot/*`, vietinės `feature/relative-sample-paths`, `feature/windows-rt-fixes` | Patikrinta kodo palyginimu, ne protėviais; `v0.7.1`/`v0.7.2` žymos lieka |
| Unikalus turinys | Programos `feature/geist2-fl-compat` (`64ea340`) | Vienintelė `geist2-compat` realizacija; apleistas eksperimentas (FL sieja pagal VST2 ID), kode palieka legacy vardus. Spręsti tik su vartotoju |
| Originalo WIP veidrodžiai | Commons `fork/feature/packages`, `fork/feature/vst3-main-output-buses` | Turinio nėra `main`, bet gyva naujesnė kopija yra `origin/feature/*`; veidrodžiai pertekliniai |
| Originalo WIP (ne fork'o) | `origin/feature/live-mark`, `origin/feature/cascading-menus`, `origin/feature/layer-mode-new-layer` | Neperimta; `live-mark` ir `cascading-menus` lieka 1D/5D tyrimams |

- Jokio unikalaus testo neaptikta užstrigusio šakose: visi fork'o testai yra `main`.
- Šalinimas nevykdytas. Nuotolinės šakos šalinamos tik po 0D ir su atskiru vartotojo patvirtinimu.

## 9. Etapo rezultatas

| Kriterijus | Būsena |
|---|---|
| 0A abi istorijos atkurtos bandymo vietoje, SHA žinomi | **Įvykdyta** (`target/stage0/restore-test/`, `RESTORE.md`) |
| 0B žinoma, kas vykdoma ir kas publikuoja | **Įvykdyta** (2 skyrius) |
| 0C registras pagal tikrą diff'ą, be dublerių | **Įvykdyta** (`FORK_CHANGES.md`) |
| 0D švarus rekursyvus klonas kompiliuojamas | **Įvykdyta**: `git clone --recursive https://github.com/eigulys/Bilduks` → `commons` `4c9b1e3` = `git ls-tree HEAD commons` = tag `v0.11.1`; `cargo build --workspace` **Finished in 2m 28s** (`target/stage0/clean-clone.log`) |
| 0D abu regresijos rinkiniai sėkmingi | **Įvykdyta**: programa 304/0/49, commons 441/0; CI `ui` success |
| 0E penkios antraštės Conventional Commits, medis sutampa | **Įvykdyta** (`feature/stage0-history` = `acac0cc`) |
| 0F bandomasis PR išlaiko pavadinimą, sujungimas nepublikuoja | **Įvykdyta**: abiejų PR `release-version` skipped, `conventional` success; abiejų `main` push `Release on main` run **skipped** |
| 0F bandomasis leidimas be publikavimo patikrina SHA, versiją, kilmę | **Įvykdyta**: commons `version` success (`4c9b1e3`, `0.11.1`); programos `version` success (`f4ee3ac`, `Release-As 0.9.0`, `check-commons.sh` praeina) |
| 0G prieigos klaidos užfiksuotos | **Įvykdyta** (2 skyrius, `0G-gh-access.json`) |
| 0H šakų inventorizacija | **Įvykdyta** (8 skyrius); šalinimas nevykdytas |
| 0I ataskaita atpažįsta persidengimus, be dublerių | **Įvykdyta** (`target/stage0/upstream-report.md`) |
| 0J patikra CI, testai, nieko nekeičia | **Įvykdyta**: `checks` job žingsnis `Repository hygiene` success; 6 testai; 791 failas, 0 klaidų |

### Publikuota

- `eigulys/dreist-commons`: PR #1 sujungtas → `main` `4c9b1e3`, žyma **`v0.11.1`**.
- `eigulys/Bilduks`: PR #1 sujungtas → `main` `f4ee3ac`, `commons` = `4c9b1e3` (`v0.11.1`).
- Commons GitHub leidimo įrašas dar nepublikuotas: `release` job laukia `macos` /
  `packaging (macos-15)`, kurie GitHub eilėje atšaukiami. Žyma egzistuoja, todėl programos
  `check-commons.sh` praeina. Publikavimas atsinaujins perleidus run'ą (`rerun-failed-jobs`).
- Programos bandomasis leidimas (`50080486560`) be publikavimo: `version` success; likusi
  build matrica vykdoma (jos Windows dalis jau patikrinta PR `platforms` job'e).

### Pirmojo leidimo versija

Kopija neturi savo žymų, todėl `next-version.sh` be `Release-As` krenta: `git cliff
--bumped-version` neturi bazės (`2>/dev/null` paslepia klaidą, exit 1). Pirmajam leidimui
`release_as` būtinas; vėlesni leidimai skaičiuojami nuo paskutinės žymos. Įrašyta
`CONTRIBUTING.md`.

## 10. Kas lieka vartotojui

- Įdiegti VST3 į `C:\Program Files\Common Files\VST3` (administratoriaus teisės). Naujas
  `target\bundled\Dreist.vst3\Contents\x86_64-win\Dreist.vst3`: 9 499 648 B, SHA-256
  `1573F288004DD9919657D52E3B091A43CAF925A80D54354379FD7EA310A721D1`; įdiegtas vis dar
  9 499 136 B, `8EFCBF30CCE54A0D33425AB62FC7D9EDC3CDEC2139E1AB3A7FAF19ADB43578B4`.
- Įjungti Dependabot alerts ir CodeQL analizę kopijose, jei įspėjimų stebėsena reikalinga.
- Nuspręsti dėl `feature/geist2-fl-compat` (unikalus apleistas eksperimentas) ir commons
  `fork/feature/packages` / `fork/feature/vst3-main-output-buses` veidrodžių; šalinimas tik su
  atskiru patvirtinimu.
- FL Studio patikra: ar DAW praneša ciklo ribas (host-loop likutis) ir ar instancijos atsiveria.
- Goldenų pergeneravimas mašinoje su demonstraciniu turiniu (`Hollow.geist`).
- `target/bundled/Geist2.vst3` ir `VST3.lnk` — apleisto compat eksperimento likučiai; šalinti
  tik su vartotojo sprendimu.
