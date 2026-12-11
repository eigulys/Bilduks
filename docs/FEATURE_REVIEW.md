# Bilduko funkcijų peržiūra

Darbinis sąrašas vystymo planui, inventorizuota iš kodo 2026-11-30.
Kaip žymėti: eilutės gale prirašyk verdiktą — `reikia`, `nereikia`, `keisti: …` — arba komentarą.
Naujas funkcijas rašyk į skyrių „Naujos funkcijos ir kryptys". Nežymėta = palikta kaip yra.

## 1. Garso variklis ir sampleris

- [ ] 8 varikliai (engines), 8 sluoksniai (layers) per padą; grandinė layer → pad → engine → master (`dreist-engine/engine.rs`).
- [ ] Balsų (voices) paskirstymas; realaus laiko saugus garso kelias (be alokacijų po įšilimo).
- [ ] Grojimo režimai: one-shot, gated, hold; sample regionai (start/end), pitch coarse/fine (`trigger`, `hold`).
- [ ] Amp ir free envelope'ai; balsų filtrai: SVF, ladder, analoginiai modeliai (MS20, SH101, SP1200).
- [ ] Laiko tempimas (timestretch) sluoksniams — Signalsmith Stretch; rezultatas iš principo skiriasi nuo originalo (`stretch.rs`).
- [ ] Slice režimas, `.gsa` slice analizės failai, REX loop'ų importas (`gsa.rs`, `rex.rs`).
- [ ] Velocity split'ai (`velsplit.rs`).
- [ ] Sample cache, bangos formos (peaks), preview (`audio.rs`, `peaks.rs`, `preview.rs`).
- [ ] Metronomas, tap tempo (`metronome.rs`, `tap.rs`).
- [ ] Retro įrašymas: live žingsniai į buferį, pasibaigus ciklui perkeliami į patterną (`retro`).
- [ ] Live/MIDI natų įvestis: padų natos (pad + 36), note-repeat tinklelis, variklių padų režimai (`live.rs`).

## 2. Sekvenceris, scenos, daina

- [ ] Žingsnių sekvenceris: žingsnių skaičius ir ilgis, quantize, gated, restart, remix, duplicate, copy to next, nudge (`sequencer.rs`, `pattern.rs`).
- [ ] Patternų dalys: save/load, export/import kaip MIDI (`midifile.rs`).
- [ ] Scenos: paleidimas, snapshot į kitą sceną (`scene.rs`).
- [ ] Dainos (song) sekvenceris ir įrašymas (`song.rs`, `songrec.rs`).
- [ ] Swing/groove šablonai: extract groove, swing ir MIDI šablonų importas.

## 3. Maišytuvas ir efektai

- [ ] Trys maišytuvo lygiai: Layer Mixer, Pad Mixer, Global Mixer; režimai Mix / Sends / Effects.
- [ ] FX grandinės kanalams; 47 efektų tipai, 6 kategorijos: Distortion, Dynamics, EQ, Filters, FX, Reverbs (`EFFECT_TYPES`, `dreist-formats/params.rs`).
- [ ] Efektų ir grandinių preset'ai (`.fxpreset`, `.fxchain`); gamykliniai preset'ai, grandinės ir pattern/swing šablonai bundle'yje (`assets/factory`).
- [ ] EQ/filtrų atsako kreivių rodymas efektų panelėse (`fx/display.rs`).
- [ ] 32 vidiniai sub išėjimai; 16 stereo sub portų hostui (`SUB_OUTPUTS`, `SUB_PORTS`).
- [ ] Lygio indikatoriai (meters).

## 4. Moduliacijos

- [ ] Transmod: 4 makro rankenėlės, 16 moduliatorių lizdų, 8 moduliatorių tipai, 28 šaltiniai + parametrų savimoduliacija (`transmod.rs`).
- [ ] Moduliacijų vizualizacija (`transmodvis`).

## 5. MIDI ir valdymas

- [ ] Mapping tab: valdiklių priskyrimas MIDI žinutėms.
- [ ] MIDI learn, MIDI konsolė, MIDI žemėlapis (`learn`, `midiconsole`, `midimap`).
- [ ] 128 host automatizavimo parametrų su binding'ais (`AUTOMATION_PARAMS`, `[re:0ad0c9]`).

## 6. Naršyklė ir failai

- [ ] Browser: vietos, preview, auto/slice režimai, next/prev failas ir vieta, refresh.
- [ ] Paieška; dingusių sample'ų Auto Find / Find Selected (`search`, `filefind`).
- [ ] Drag & drop (`dragdrop`).
- [ ] Formatai: `.geist` projektai, kitai, patternai; `.dreist` šeimos save; dalys (engine/kit/pattern); MIDI; swing šablonai.
- [ ] Audio export (WAV, daugiakanalis renderis), source list export į aplanką.
- [ ] Layer sample save; default preset (Tools › Save as default preset).

## 7. UI

- [ ] 7 editor tab'ai: Pattern, Scenes, Song, Layer Mixer, Pad Mixer, Global Mixer, Mapping.
- [ ] 2 utility tab'ai: Browser, Transmod.
- [ ] Skin'ai ir temos (generuojamas UI, `scripts/uigen`); lango dydžio keitimas, zoom slider.
- [ ] Undo/redo, klaviatūros shortcut'ai, tooltip'ai, žymekliai.
- [ ] Inspector, metadata, modaliniai dialogai, About ir nustatymai.

## 8. Host integracija

- [ ] VST3, CLAP ir standalone (nih-plug).
- [ ] Sesijos būsena: dokumentas ir sample keliai išsaugomi su hosto sesija (`Session`).
- [ ] Host MIDI ir transporto sinchronizacija.
- [ ] Standalone: audio/MIDI įrenginių pasirinkimas (`devices`).
- [ ] FL Studio: presetų ekstrakcija iš `.flp` (`dreist-flp`) — pristatyta, žr. `docs/COMPATIBILITY.md`.

## 9. CLI įrankiai

- [ ] `dreist-inspect`, `dreist-render`, `dreist-nulltest`, `dreist-stemfit`, `dreist-bands`, `dreist-flp`.

## 10. Naujos funkcijos ir kryptys (iš vizijos — papildyk savomis)

- [ ] Našumo (performance) peržiūra ir gerinimas: įskiepio CPU, atmintis, užsikrovimo laikas.
- [ ] UI optimizavimas: lėtas užsikrovimas ir glitch'avimas FL Studio lange (dabar softbuffer + tiny-skia programinis renderinimas).
- [ ] Geresnis FL Studio suderinamumas: parametrų vardai/layout, sub išėjimai per FL mixerį, MIDI/transporto/loop sync.
- [ ] Maschine MK3 gili integracija (nice to have).
- [ ] (tavo idėja)
- [ ] (tavo idėja)
- [ ] (tavo idėja)