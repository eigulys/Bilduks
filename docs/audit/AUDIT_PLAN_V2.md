# `dreist` CPU ir realaus laiko audito planas V2

**Paskirtis:** savarankiška instrukcija agentui, atliekančiam `dreist` CPU, alokacijų ir realaus laiko saugos auditą Windows x64 aplinkoje prieš bet kokius optimizavimo pakeitimus.  
**Statusas:** pakeičia ankstesnio sujungto plano vykdymo dalį; pradiniai dokumentai paliekami palyginimui.  
**Svarbu:** techninės prielaidos patikrintos pagal 2026-12-01 pasiekiamas GitHub versijas, tačiau audito metu autoritetingiausias yra lokalus `HEAD` ir prikabintas `commons` commit. Tai nėra paties audito ataskaita.

---

## 1. Senojo plano vertinimas

Sujungtas planas turi gerą pagrindinę idėją – matuoti prieš optimizuojant, tikrinti karštąjį kelią ir sustoti prieš pakeitimus. Tačiau jis dar nebuvo saugiai įgyvendinama instrukcija: kelios komandos buvo netikslės, o metodai sumaišė statinius įtarimus, offline našumą ir realaus laiko saugumą.

| Silpnoji vieta | Rizika | Pataisa V2 |
|---|---|---|
| `dreist-render` pateikti neegzistuojantys `--kit`, `--pattern`, `--project`, `--sample-rate`, `--block-size` argumentai | Kopijuojama komanda neveikia arba argumentai interpretuojami kaip poziciniai failai | Naudojama reali sintaksė: `<file.geist> <out.wav> [seconds] [--sr N] [--block N]`; prieš vykdymą dar kartą tikrinamas lokalus `render.rs` |
| `dreist-nulltest` pasiūlytas kaip sintetinės apkrovos šaltinis | Netinkamas įrankis ir klaidinga apkrova | `dreist-nulltest` naudojamas tik dviejų WAV palyginimui; be reprezentatyvaus projekto kiekybinės išvados neformuluojamos |
| „Read-only“ prieštarauja automatiniam profilio ir feature įrašymui bei neriboto įrankių diegimo | Keičiamas audituojamas pagrindas ir aplinka | Uždrausta keisti šaltinius, manifestus, submodule būseną ir golden failus; build/log artefaktai leidžiami, diegimas ir pakeitimai tik atskirai patvirtinus |
| Ignoruojamos esamos `AGENTS.md` taisyklės, `CountingAlloc`, `realtime.rs`, `fx_realtime.rs` ir standalone diagnostika | Kartojamas jau atliktas darbas, praleidžiami geriausi projekto įrankiai | Pirmiausia naudojamos esamos priemonės; papildomi testai tik identifikavus aprėpties spragą |
| Offline render laikytas realaus laiko įrodymu | Galima praleisti wrapper, host, gijos planavimo ir deadline problemas | Atskirami: offline throughput, `CountingAlloc` saugumas, standalone `late`/`slow` įvykiai ir pasirinktinis VST3/CLAP patikrinimas |
| `samply` pristatytas kaip alokacijų trackeris su „Allocations“ kortele | Netikslūs ar neegzistuojantys alokacijų įrodymai | `samply` naudojamas CPU ir off-CPU stekų mėginiams; alokacijos ir free tikrinamos projekto allocator testais bei atskiru wrapper testu, jei jis egzistuoja |
| `ScopedFtz` laikytas viešu per-effect API ir prilygintas FTZ+DAZ | Neteisinga rekomendacija ir galimas bereikalingas papildomas darbas | Tikrinamas būtent vendored `process_wrapper`; dabartinėje versijoje jis įjungia FTZ, o `ScopedFtz` yra privatus. DAZ ir denormal poveikis vertinami atskirai |
| `Vec::push`, `clone`, `Mutex`, `RwLock` ar kanalas automatiškai žymimi High | Daugybė false positive; jau rezervuota talpa ir `try_lock` gali būti sąmoningas RT sprendimas | Vertinamas vykdymo kontekstas: ar auga talpa, ar paskutinis savininkas naikina objektą audio gijoje, ar naudojamas blocking variantas, kas vyksta contention metu |
| `no_std` ir `panic=abort` pateikti kaip RT audito tikslai | Netinkamas plugin architektūrai; abort gali nutraukti host procesą | Tikslas – įrodytai ribotas ir neblokuojantis audio callback, o ne `no_std`; `panic=abort` nerekomenduojamas kaip universali pataisa |
| Visame kode įjungiami `pedantic` ir `nursery` | Triukšmas paslepia realias problemas; root workspace neapima `commons` | Naudojamos projekto taisyklės su `-D warnings`; root ir `commons` tikrinami atskirai, papildomi lints tik taikiniui |
| `RUSTFLAGS` nustatomas neatsižvelgiant į `.cargo/config.toml` | Galima pakeisti build konfigūraciją ir prarasti Windows `+crt-static` | Pagrindiniame profilyje išlaikoma repo konfigūracija; frame pointers įjungiami tik diagnostiniam pakartojimui, išsaugant esamus flags |
| „47 effects per layer“ ir nepatikrintas `HARD_REALTIME_ONLY = false` | Klaidingas architektūros žemėlapis | Skiriami 47 efektų tipai ir faktinės grandinės; neegzistuojančios konstantos ar simboliai neperkeliami į planą |
| Nėra revision, aplinkos, apkrovos hash, pakartojimų ir rezultatų artefaktų | Rezultatų negalima atkartoti ar palyginti | Fiksuojami abiejų repozitorijų SHA, dirty būsena, toolchain, build flags, CPU/OS, projekto hash, matrica, raw logs ir profiliai |
| Privalomi „Top 5“ su iš anksto paskirstytais High/Med/Low | Skatina sugalvoti išvadas ir painioja tikimybę su poveikiu | Pateikiamos tik pagrįstos išvados; atskiriami `Severity`, `Confidence` ir matavimo vienetai; nėra privalomo skaičiaus |
| Nėra optimizacijos priėmimo kriterijų | Galimas regresija garso teisingume ar realiu laiku | Kiekvienas pasiūlymas turi turėti prieš/po matavimą, RT testus, golden/audio palyginimą ir aiškią rollback sąlygą |
| Fiksuoti 5–30 min. etapai ir iš anksto siūlomos SIMD bibliotekos | Nerealūs lūkesčiai ir optimizavimas prieš diagnozę | Etapai turi completion gates, o ne laikrodžio pažadus; SIMD svarstomas tik patvirtinus hotspot ir codegen naudą |

**Bendras vertinimas:** ankstesnį planą verta išlaikyti kaip idėjų sąrašą, bet nevykdyti pažodžiui. V2 pirmenybę teikia projekto esamiems įrankiams, atskiriems matavimo klausimams ir aiškiam įrodymų standartui.

---

## 2. Tikslai ir ribos

### Privalomi klausimai

1. Ar audio kelyje po warm-up yra heap `alloc`, `realloc` arba `free`?
2. Ar audio gijoje yra blocking lock, I/O, logging, thread sinchronizacijos ar objektų naikinimo?
3. Kur yra išmatuojami CPU hotspotai reprezentatyvioje apkrovoje?
4. Ar palaikomuose buffer dydžiuose ir realioje audio įrangoje pasitaiko `late` arba `slow` blokų?
5. Ar denormal, bypass, per-sample skaičiavimai ar atminties išdėstymas turi **išmatuotą**, o ne numanomą poveikį?
6. Kuriuos 1–3 pakeitimus verta atlikti pirmiausia ir kaip įrodyti, kad jie nepablogino elgsenos?

### Ne tikslai šiame etape

- Neoptimizuoti ir nerefaktorinti kodo.
- Nekeisti DSP operacijų tvarkos, golden ar fingerprint reikšmių.
- Nediegti SIMD bibliotekų ar keisti release/LTO parametrų „geresnei praktikai“ be matavimo.
- Neteigti hard-real-time garantijų Windows aplinkoje; audituojami stebimi pažeidimai ir jų mechanizmai.

---

## 3. Negriūnančios taisyklės

1. **Source read-only:** draudžiama keisti `Cargo.toml`, `Cargo.lock`, `.rs`, golden, submodule pointer ir kitus šaltinio failus. Build katalogai, WAV, JSON, log ir ataskaitos artefaktai nėra šaltinio pakeitimai.
2. **Jokio tylaus setup:** `git submodule update`, paketų diegimas, administratoriaus teisių naudojimas, DAW diegimas ar naujo harness kūrimas atliekami tik gavus atskirą sutikimą.
3. **Lokalus kodas svarbiau už pavyzdžius:** prieš komandą patikrinti lokalų CLI, features, test target ir vendored dependency versiją. Nesikliauti `main`, jei auditas atliekamas kitam commit.
4. **Jokio privačių duomenų viešinimo:** profilių nekelti į viešą Firefox Profiler share ar kitą tarnybą be sutikimo; juose gali būti failų kelių, projekto ir sistemos duomenų.
5. **Jokių false positive pagal vieną tokeną:** grep/clippy rezultatas yra lead, ne išvada. Reikia vykdymo kelio ir mechanizmo.
6. **Nesimatuoti ir profiliuoti tuo pačiu acceptance run:** profileris gali keisti laikus. Throughput/deadline bazė ir diagnostinis profiler run atliekami atskirai.
7. **Neslėpti neigiamų ar neišsamų rezultatų:** nurodyti praleistus testus, trūkstamus garso failus, nepalaikomus režimus ir neapimtas sritis.
8. **Stop gate:** po ataskaitos sustoti. Bet koks kodo, manifesto ar testų pakeitimas pradedamas tik vartotojui patvirtinus konkretų veiksmą.

---

## 4. Įrodymų ir prioriteto modelis

### Įrodymų lygiai

| Kodas | Reikšmė | Ko pakanka / ko nepakanka |
|---|---|---|
| **E0 – hipotezė** | Įtartinas pattern ar nepatikrinta prielaida | Pateikiama tik „Atviri klausimai“, ne kaip finding |
| **E1 – statiškai pagrįsta** | Patvirtintas pasiekiamas kelias ir mechanizmas su `file:line` | Pakanka RT rizikai aptarti, bet ne CPU procentui ar realiam poveikiui teigti |
| **E2 – dinamiškai atkarta** | Tikslus testas ar scenarijus reprodukuoja alloc/free, blocking, late ar kitą problemą | Pakanka RT defect patvirtinimui testo aprėptyje |
| **E3 – išmatuota apkrovoje** | Pakartojamas benchmark/profiliavimas su raw duomenimis ir palyginimu | Pakanka hotspot ar throughput prioritetui; vis dar ne before/after naudai |
| **E4 – patvirtinta pataisa** | Tas pats pakeitimas išmatuotas prieš/po, keli kartai, be regresijų | Pasiekiama tik vėlesniame, vartotojo patvirtintame etape |

### Poveikis ir pasitikėjimas

- **Critical:** host stabdymas, nekontroliuojamas abort ar patikimai atkuriamas sunkus RT pažeidimas realiame naudojimo scenarijuje.
- **High:** patvirtintas alloc/free/blocking/I/O audio gijoje, repeatable `late`, arba didelė išmatuota deadline rizika palaikomame scenarijuje.
- **Medium:** reikšmingas pakartojamas CPU/throughput hotspot arba riboto scenarijaus RT defektas.
- **Low:** nedidelis ar retas poveikis be didesnio architektūrinio pavojaus.
- **Confidence:** `Low/Medium/High` nustatomas pagal E0–E4, o ne pagal tai, kaip įtikinamai skamba paaiškinimas.

Nebūtina pateikti penkių išvadų. Vienas E2/E3 finding vertingesnis už penkis grep rezultatus.

---

## 5. Reikalingi įėjimo duomenys ir dalinis režimas

### Pilnam auditui

- `dreist` repo su inicializuotu `commons` submodule ir visais vendored failais.
- Bent vienas reprezentatyvus `.geist` projektas su **visais pasiekiamais garso failais**; pageidautina įprasta ir sunki apkrova.
- Rust/MSVC build aplinka, atitinkanti repo instrukcijas.
- `samply`, jei reikalingas CPU profilis.
- Reali ar virtuali Windows audio įranga standalone testui; saugi išvesties garsumo būsena.
- Pasirinktinai – VST3 ir CLAP host su versijomis, jei auditas turi apimti abu plugin formatus.

### Jei ko nors trūksta

- Trūkstant `samply`: atlikti statinę, testų ir throughput dalį, bet hotspotus pažymėti kaip neišmatuotus.
- Trūkstant projekto ar samples: nekeisti jų nepatvirtintu sintetiniu WAV; pateikti tik statinius/testų rezultatus ir prašyti apkrovos artefakto.
- Trūkstant audio įrangos: nedaryti išvados apie realius `late` įvykius iš offline render.
- Trūkstant host: aiškiai pažymėti, kad VST3/CLAP wrapper ir host sąveika nepatikrinta.

---

## 6. Vykdymo etapai

### Etapas 0 – fiksuoti audito pagrindą

**Completion gate:** žinoma, koks kodas, toolchain, apkrova ir aplinka bus matuojami; nėra nežinomų dirty pakeitimų.

Perskaityti lokalų `AGENTS.md`, `CONTRIBUTING.md`, root ir `commons` `Cargo.toml`, `.cargo/config.toml`, `crates/dreist-cli/Cargo.toml`, `crates/dreist-plugin/Cargo.toml` bei lokalų `render.rs`. Vykdyti repo taisykles, įskaitant jų numatytas saugumo patikras, bet neplėsti CPU/RT audito į nesusijusius pakeitimus.

```powershell
# Paleisti iš dreist repo šaknies. Komandos nekeičia šaltinio.
git status --short
git rev-parse HEAD
git submodule status --recursive
git diff --stat
rustc -vV
cargo --version
cargo metadata --locked --no-deps --format-version 1

# Atskiras katalogas tik artefaktams; nekeičia repo failų.
$AuditDir = Join-Path $env:TEMP ("dreist-audit-" + (git rev-parse --short HEAD) + "-" + (Get-Date -Format "yyyyMMdd-HHmmss"))
New-Item -ItemType Directory -Path $AuditDir -Force | Out-Null
$AuditDir
```

Jei `commons/` tuščias arba vendored failų nėra – sustabdyti build dalį ir paprašyti sutikimo paruošti workspace. Neatlikti `git submodule update` automatiškai. Jei submodule dirty, jo nevalyti: įrašyti diff ir įsitikinti, kad būtent ši būsena yra audito taikinys.

Įrašyti: Windows build, CPU modelį, RAM, maitinimo režimą, aktyvų antivirusinį/indeksavimo triukšmą, `rustc`, target, features, abiejų repo SHA ir dirty diff. Įrašyti projekto SHA-256 ir patikrinti `missing sample` pranešimus:

```powershell
$Project = "C:\path\to\heavy.geist"  # Pakeisti į tikrą failą.
Get-FileHash -Algorithm SHA256 $Project
Get-Command samply -ErrorAction SilentlyContinue
```

Jei `samply` nėra ir vartotojas patvirtino diegimą:

```powershell
cargo install --locked samply
samply --version
samply record --help
```

`flamegraph` nėra privalomas; nediegti abiejų profilerių pro forma.

### Etapas 1 – esami testai ir statinė bazė

**Completion gate:** žinomi esami pass/fail/skip rezultatai ir RT testų aprėptis prieš kuriant naujus testus.

Root workspace ir `commons` yra atskiri workspaces. Naudoti projekto lints, o ne visuotinį `pedantic + nursery`. `--locked` neleidžia Cargo pakeisti lock failų; jei Cargo reikalauja juos atnaujinti arba trūksta dependencies, sustoti ir suderinti setup, o ne tyliai keisti audito pagrindą:

```powershell
$env:DREIST_BACKGROUND_GUI = "1"
$env:DREIST_UI = (Resolve-Path "assets/ui").Path
$env:DREIST_RESOURCES = (Resolve-Path "assets/factory").Path

cargo fmt --all --check
cargo fmt --manifest-path commons/Cargo.toml --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace

cargo clippy --locked --manifest-path commons/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --locked --manifest-path commons/Cargo.toml --workspace
```

Esami RT testai, kuriuos reikia paleisti ir perskaityti prieš interpretuojant:

```powershell
cargo test --locked --manifest-path commons/Cargo.toml -p dreist-engine --test realtime -- --nocapture
cargo test --locked --manifest-path commons/Cargo.toml -p dreist-dsp --test fx_realtime -- --nocapture
```

- `dreist-engine/tests/realtime.rs` tikrina alloc/realloc/free po warm-up, ne tik allocations; apima 512, 33 ir 4096 blokus bei daugelį interaktyvių scenarijų.
- `dreist-dsp/tests/fx_realtime.rs` tikrina portuotus efektų tipus, parametrų sweeps, panic ir skirtingus blokus.
- `ALLOC_TRACE=1` įjungti tik tiksliniam failing test pakartojimui, nes backtrace renkamas ne kaip našumo benchmark:

```powershell
$env:ALLOC_TRACE = "1"
# Pakartoti tik vieną failing testą, tada pašalinti kintamąjį.
Remove-Item Env:ALLOC_TRACE
```

**Aprėpties ribos:** testų pass nėra įrodymas visoms apkrovoms, visoms gijoms, C/C++ allocatoriams ar plugin wrapper. `CountingAlloc` matuoja ten, kur įjungtas jo tracking; `assert_process_allocs` veikia tik debug ir `nih-plug` wrapper kontekste. Jei testas nekviečia `Plugin::process()` per wrapper, jo negalima pateikti kaip wrapper zero-allocation įrodymo.

Clippy/test kompiliavimo klaidą, existing failure ir tikrą RT failure atskirti. Neperrašinėti golden su `UPDATE_GOLDEN=1`.

### Etapas 2 – karštojo kelio ir RT rizikų žemėlapis

**Completion gate:** kiekvienam režimui žinomas callback kelias ir aišku, ką kiekvienas testas iš tikrųjų pasiekia.

Sudaryti trumpą graph su tiksliomis lokaliomis `file:line` nuorodomis:

1. **Plugin:** host/wrapper → `process_wrapper` → `DreistPlugin::process` → `engine.process_with_input` → sequencer/voices/effects/mixer.
2. **Standalone:** CPAL/WASAPI → `nih-plug` standalone wrapper → tas pats plugin kelias + standalone diagnostika.
3. **Offline:** `dreist-render` → `Dreist::load` → `render_multi` → tiesioginis engine process. Neperkelti plugin wrapper, GUI, MIDI/host ar FTZ prielaidų į šį režimą be įrodymo.
4. **Gijos ir lifetimes:** kas kuria, perduoda ir naikina engine, `Arc`, queues, samples ir takes; kas vyksta audio, worker, UI ir host gijose.

Tikrinti pagal kontekstą:

| Sritis | Ką įrodyti | Ko nepakanka išvadai |
|---|---|---|
| Heap ir lifetimes | Ar konkretus alloc/realloc/free įvyksta audio gijoje po warm-up; ar paskutinis `Arc`/Box drop patenka į callback | Pats `Vec::push` su rezervuota talpa ar neheap `clone` nėra defektas |
| Locks ir channels | Blocking variantas, galimas laukimas/priority inversion, contention elgsena, queue pilnumo pasekmė | `try_lock` ar nonblocking queue egzistavimas savaime nėra blocking įrodymas |
| I/O, logging, syscalls | Failo/console/network operacija ar sinkronizacija pasiekiama callback metu | Logging šaltinis ne audio kelyje nėra RT finding |
| Denormals | Subnormalų atsiradimas ir išmatuotas tail poveikis; koks FTZ/DAZ režimas konkrečioje gijoje ir režime | Vendored FTZ nereiškia DAZ; per-effect FTZ nereikia siūlyti automatiškai |
| Bypass ir silence | Ar galima praleisti darbą neiškraipant tail, state, events, smoothing ir click-free elgsenos | „Mažiau matematikos“ nėra pakankamas pasiūlymas |
| Per-sample / per-block | Koks parametro/update dažnis privalomas elgsenai ir kiek išmatuota kainuoja | Per-sample smoothing ar moduliavimas nėra automatiškai klaida |
| SIMD / memory | Hotspot, aliasing/layout/cache/codegen įrodymai ir pelnas po eksperimento | Bibliotekos pavadinimas ar nevektorizuotas ciklas nėra nauda |
| Panic / host sauga | Ar unwind kertamas per `extern "C"`, ar panic handlinamas be host abort | `no_std` ar `panic=abort` nėra universalus sprendimas |

`HARD_REALTIME_ONLY`, konkrečius effect skaičius grandinėje ir kitus simbolius įtraukti tik jei jie egzistuoja lokalioje versijoje.

### Etapas 3 – reproducible offline throughput ir `samply`

**Completion gate:** bent vienas validus render be missing samples, įrašytas raw output; skirtingi buffer rezultatai lyginami identiškomis sąlygomis.

Sukurti profiling profile **be Cargo.toml pakeitimo**, paveldint tikrą release konfigūraciją:

```powershell
cargo --config 'profile.profiling.inherits="release"' `
      --config 'profile.profiling.debug=true' `
      --config 'profile.profiling.strip="none"' `
      build --locked --profile profiling --bin dreist-render
```

PowerShell tęstinumui naudojamas backtick (`` ` ``), ne CMD `^`. Jei backtick kelia problemų, komandą rašyti viena eilute.

Patikrinti lokalų `render.rs`, tada paleisti canonical smoke run:

```powershell
& .\target\profiling\dreist-render.exe `
    $Project "$AuditDir\render-b64.wav" 60 --sr 48000 --block 64
```

Patikrinti `$LASTEXITCODE`, `missing sample` pranešimus ir išvesties `peak`. Jei projektas negroja ar naudoja neteisingą turinį, matavimas negalioja.

#### Minimali matrica

| Scenarijus | Sample rate | Block | Trukmė | Pakartojimai |
|---|---:|---:|---:|---:|
| Smoke | 48 000 | 512 | 60 s audio | 1 |
| Small block | 48 000 | 64 | 60 s audio | 3, patvirtinimui 5 |
| Small block | 48 000 | 128 | 60 s audio | 3, patvirtinimui 5 |
| Reference | 48 000 | 512 | 60 s audio | 3, patvirtinimui 5 |

- Naudoti tą patį projektą, trukmę, build, flags ir turinį. Pirmą OS/cache warm-up paleidimą atskirti nuo įrašomų pakartojimų.
- `dreist-render` išveda render wall time; saugoti pilną stdout/stderr kiekvienam run. Skaičiuoti `RTF = render_wall_time / rendered_audio_duration` ir nurodyti medianą bei min–max.
- RTF yra offline throughput, **ne CPU procentas ir ne deadline įrodymas**. Timer neapima projekto load ir WAV write, bet apima `render_multi` vidų, įskaitant jo buferių darbą.
- Naujas procesas reiškia naują engine; nepainioti su standalone steady-state warm-up.
- Papildomus 44 100/96 000 Hz, 33/256/1024/4096 blokus ir idle/tail scenarijus vykdyti tik pagal pirmos matricos rezultatą. 64 samples nėra iš anksto paskelbiamas visada blogiausiu atveju.

Atskiram diagnostiniam profiliui:

```powershell
samply record --save-only -o "$AuditDir\render-b64.json" -- `
    .\target\profiling\dreist-render.exe `
    $Project "$AuditDir\profile-b64.wav" 60 --sr 48000 --block 64

samply load "$AuditDir\render-b64.json"
```

Analizuoti:

- kur vykdomas engine render darbas ir ar kitos gijos nekeičia rezultato;
- inclusive ir self samples, ne tik flamegraph plotį;
- on-CPU ir off-CPU stekus, kai jie pasiekiami;
- ar simboliai ir inline frames pilni; ar profilyje nėra build/load dominavimo, kuris paneigtų palyginimą;
- ar hotspot matomas pakartotinai ir ar jis susijęs su išmatuotu throughput skirtumu.

Sampling skaičiaus nepaversti tiksliu funkcijos laiku be pagrindo. `samply` profilyje neieškoti neegzistuojančio Rust heap „Allocations“ įrodymo.

Jei stekai neįskaitomi, papildomame diagnostiniame build galima naudoti frame pointers, bet išsaugoti repo `+crt-static` ir pažymėti pakeistą build:

```powershell
$env:RUSTFLAGS = "-C force-frame-pointers=yes -C target-feature=+crt-static"
# Perkompiliuoti tik diagnostinę versiją, užfiksuoti flags, po run pašalinti:
Remove-Item Env:RUSTFLAGS
```

### Etapas 4 – tikras standalone deadline patikrinimas

**Completion gate:** įrašyta faktinė audio konfigūracija, `summary`, visi `late`/`slow` įvykiai ir exit code; acceptance run atliktas be profiler.

```powershell
cargo --config 'profile.profiling.inherits="release"' `
      --config 'profile.profiling.debug=true' `
      --config 'profile.profiling.strip="none"' `
      build --locked --profile profiling -p dreist-plugin --features standalone --bin dreist-standalone

$env:DREIST_BACKGROUND_GUI = "1"
& .\target\profiling\dreist-standalone.exe `
    --debug-json --play $Project --duration 300 --fail-on-late 0 `
    --sample-rate 48000 --period-size 64 `
    2> "$AuditDir\standalone-b64.log"
```

- Pakartoti atskirai su 128 ir 512 period size; nekeisti kitų parametrų tuo pačiu metu.
- Patikrinti `start`, `audio`, `stats`, `late`, `slow` ir `summary` įrašus. Įrašas `audio` patvirtina faktinę, ne tik paprašytą, konfigūraciją.
- Exit code `3` šiame režime reiškia `late > 0`; tai audito rezultatas, ne „command not found“ ar build klaida.
- Fiksuoti `late`, `slow`, `worst_second`, `worst_block`, jų pozicijas ir `peak_rss_mb`. RSS nėra RT alloc įrodymas.
- Skaičiuoti bloko biudžetą `1000 * block_frames / sample_rate` ms ir pateikti blogiausią stebėtą apkrovą kartu su šiuo biudžetu.
- Jei pasitaiko `late`, atskiru pakartojimu profiliuoti tą pačią apkrovą ir susieti įvykio laiką/poziciją su stekais. Paties acceptance run nenaudoti profiler rezultatų.

**Scenarijų aprėptis:** ilgalaikis steady-state nepakanka. Jei įmanoma be naujo kodo, atskirai patikrinti start/stop/loop, dense MIDI/automation, editor open/close ir engine rebuild. Jei esami CLI to neautomatizuoja, tai pažymėti kaip spragą, o ne imituoti nepatvirtintais teiginiais.

**VST3/CLAP:** kai host prieinamas ir vartotojas sutinka, pakartoti tą pačią apkrovą abiem formatais, įrašyti host/version ir eksportuoti projekto diagnostiką. Neautomatiškai diegti DAW ir nevaldyti aktyvaus desktop be sutikimo.

### Etapas 5 – išvadų patvirtinimas ir pasiūlymų parinkimas

**Completion gate:** kiekvienas finding turi mechanizmą, aprėptį, įrodymą ir validavimo būdą; nėra nepagrįsto SIMD ar perrašymo pasiūlymo.

1. Patvirtinti, ar problema pasikartoja tame pačiame commit ir scenarijuje bent du kartus.
2. Pašalinti akivaizdžius confounders: missing samples, build klaidas, antivirusą, thermal throttling, skirtingas audio konfigūracijas ir profiler overhead.
3. RT defektui pateikti minimalų esamo testo/scenarijaus repro; CPU hotspotui – self/inclusive įrodymą ir jo dalį visoje apkrovoje.
4. Pasiūlymui nurodyti mažiausią pakankamą pakeitimą, o ne bibliotekos ar architektūros pakeitimą iš anksto.
5. Kiekvienam pasiūlymui pridėti acceptance testus:
   - root ir `commons` clippy/test;
   - atitinkamas `realtime.rs` ir/ar `fx_realtime.rs`;
   - esami golden/fingerprint testai be nepaaiškintų pokyčių;
   - tas pats workload ir bent 5 before/after pakartojimai reikšmingam performance claim;
   - standalone `late`/`slow` palyginimas, jei keičiamas audio kelias;
   - `dreist-nulltest reference.wav port.wav`, jei egzistuoja validus originalo reference ir tikslas yra bitų/elgsenos palyginimas.
6. Iš anksto nurodyti rollback sąlygą: pablogėjęs garso fingerprint be pateisinto sprendimo, naujas RT alloc, padidėję `late` ar skirtumas, neviršijantis matavimo paklaidos.

---

## 7. Privaloma ataskaita ir stop gate

Ataskaitą rašyti lietuviškai, o identifikatorius, komandas ir log laukus palikti originalo kalba. Nenaudoti tuščių „Top 5“ vietų.

### 1. Audit scope ir reproducibility

- Main SHA, `commons` SHA, dirty būsena ir diff apimtis.
- OS/CPU/RAM/power, Rust/MSVC, target, features ir pilni build flags.
- Projekto failo hash, samples būsena, host/audio įranga.
- AuditDir ir artefaktų sąrašas su hash, jei jie bus perduodami.

### 2. Aprėpties ir neigiamų rezultatų matrica

| Patikra | Režimas / blokai | Rezultatas | Įrodymas | Neapimta |
|---|---|---|---|---|
| `realtime.rs` | … | pass/fail/skip | komanda + log | … |
| `fx_realtime.rs` | … | pass/fail/skip | komanda + log | … |
| Offline | … | RTF mediana/min–max | run logs | … |
| Standalone | … | late/slow/worst | JSON log | … |
| VST3 / CLAP | … | tested/not tested | host + log | … |

### 3. Hot-path žemėlapis

Atskirai parodyti plugin, standalone ir offline kelius su `file:line`. Aiškiai nurodyti, kur prasideda ir baigiasi warm-up bei kas matuoja alloc/free.

### 4. Matavimai

- Throughput lentelė: SR, block, scenario, runs, RTF mediana/min–max, missing samples = 0.
- Standalone lentelė: faktinė konfigūracija, block budget ms, late, slow, worst second/block, trukmė.
- Profiler: thread, function, self/inclusive samples ar procentai, pakartojamumas ir artefakto kelias.
- Jokių CPU % ar ms skaičių, jei jų negalima pagrįsti raw duomenimis.

### 5. Prioritetiniai findings

Kiekvienam:

```markdown
#### [Severity: High | Confidence: High | E2] Trumpas pavadinimas
- **Vieta:** `path/to/file.rs:line` ir kvietimo kelias.
- **Režimas:** VST3 / CLAP / standalone / offline / test.
- **Mechanizmas:** kas vyksta per block/sample ir kodėl tai svarbu.
- **Įrodymas:** tiksli komanda, log/profilis, iteracijos, raw reikšmės.
- **Poveikis:** išmatuota reikšmė su vienetais; jei neišmatuota – taip ir parašyta.
- **Minimalus pasiūlymas:** konkretus mažiausias pakeitimas be nepagrįsto perrašymo.
- **Validavimas:** RT/test/golden/audio/performance priėmimo kriterijai.
- **Rizika ir rollback:** ką galima sugadinti ir kada pakeitimą atmesti.
```

### 6. Atviri klausimai ir aprėpties spragos

E0 hipotezės, nepaleisti testai, trūkstamas turinys, netikrintas wrapper ir kiti apribojimai. Juos atskirti nuo patvirtintų findings.

### 7. Rekomenduojami 1–3 veiksmai

Rikiuoti pagal RT pavojų, išmatuotą naudą, įrodymų stiprumą ir pakeitimo riziką. Nurodyti, kokį rezultatą reikia gauti, kad būtų tęsiama.

**STOP:** čia sustoti ir laukti vartotojo patvirtinimo. Nedaryti jokio kodo, manifesto, golden ar dependency pakeitimo.

---

## 8. Audito užbaigimo kriterijai

Planas įvykdytas pilnai tik tada, kai:

- [ ] Užfiksuoti main ir `commons` SHA, dirty būsena, toolchain ir aplinka.
- [ ] Root ir `commons` statiniai/test rezultatai atskirti ir išsaugoti.
- [ ] Esami RT alloc/free testai paleisti ir įvertinta jų aprėptis.
- [ ] Validus reprezentatyvus projektas be missing samples naudotas visuose palyginimuose.
- [ ] Offline throughput neprilygintas real-time deadline įrodymui.
- [ ] Standalone `late`/`slow` rezultatai ir faktinė audio konfigūracija išsaugoti arba aiškiai pažymėta, kodėl jų nėra.
- [ ] VST3/CLAP aprėptis nurodyta, o ne numanoma.
- [ ] Kiekvienas finding turi E1–E3 įrodymą; E4 nežadama prieš pakeitimą.
- [ ] Nėra išvados vien iš grep, clippy ar flamegraph pločio.
- [ ] Pasiūlymai turi regresijos testus, matavimo planą ir rollback sąlygą.
- [ ] Ataskaitoje pateikti neigiami rezultatai ir spragos; sustota prieš pakeitimus.

---

## 9. Pirminiai techniniai šaltiniai

Šaltiniai naudoti tik plano prielaidoms patikrinti; audito metu cituojamos lokalios versijos ir eilutės.

- [`dreist` repo taisyklės ir esami RT įrankiai](https://github.com/koeves/dreist/blob/main/AGENTS.md)
- [Root `Cargo.toml`: atskiri workspaces ir vendored `nih-plug` patch](https://github.com/koeves/dreist/blob/main/Cargo.toml)
- [`.cargo/config.toml`: Windows `+crt-static`](https://github.com/koeves/dreist/blob/main/.cargo/config.toml)
- [`dreist-render` tikroji CLI sintaksė ir timerio ribos](https://github.com/koeves/dreist/blob/main/crates/dreist-cli/src/render.rs)
- [`dreist-nulltest` paskirtis](https://github.com/koeves/dreist/blob/main/crates/dreist-cli/src/nulltest.rs)
- [Standalone diagnostikos vartotojo instrukcija](https://github.com/koeves/dreist/blob/main/AGENTS.md#build-run-test)
- [`realtime.rs` `CountingAlloc` testai, pinned `commons` versija](https://github.com/koeves/dreist-commons/blob/8b20b868dfaef55cf00840b73ac0edb366674352/crates/dreist-engine/tests/realtime.rs)
- [`fx_realtime.rs`, pinned `commons` versija](https://github.com/koeves/dreist-commons/blob/8b20b868dfaef55cf00840b73ac0edb366674352/crates/dreist-dsp/tests/fx_realtime.rs)
- [`CountingAlloc` įgyvendinimas ir jo ribos](https://github.com/koeves/dreist-commons/blob/8b20b868dfaef55cf00840b73ac0edb366674352/crates/dreist-testkit/src/lib.rs)
- [Vendored `nih-plug` `process_wrapper` ir FTZ](https://github.com/koeves/dreist-commons/blob/8b20b868dfaef55cf00840b73ac0edb366674352/vendor/nih-plug/src/wrapper/util.rs)
- [Vendored `nih-plug` `assert_process_allocs` aprašymas](https://github.com/koeves/dreist-commons/blob/8b20b868dfaef55cf00840b73ac0edb366674352/vendor/nih-plug/Cargo.toml)
- [`samply` oficiali dokumentacija: sampling, simboliai ir duomenų lokalumas](https://github.com/mstange/samply#readme)
- [`samply` CLI: `--save-only`, `-o`, iterations ir output](https://github.com/mstange/samply/blob/main/samply/src/cli.rs)
- [Cargo `--config` profile overrides](https://doc.rust-lang.org/cargo/reference/config.html#command-line-overrides)
