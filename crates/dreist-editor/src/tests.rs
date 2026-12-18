use super::*;
use crate::editor::engine_menu::ENGINE_NAME_EDIT;
use crate::editor::knobs::KNOB_EDIT;

/// A file of the installed factory content (`DREIST_CONTENT` overrides
/// its location).
fn demo(rel: &str) -> std::path::PathBuf {
    dreist_formats::legacy::demo(rel)
}

/// An editor on a factory project; `None` when the content or the skin is
/// not installed.
/// Turns the selected layer's filter on, so its knobs and menus are live.
pub(crate) fn filter_on(ed: &mut Editor) {
    let e = ed.model.engine;
    let (pad, l) = (ed.model.pad[e], ed.model.layer[e]);
    ed.model.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{pad}")).child_mut_or_insert("Layer", &format!("Layer{l}")).set("FilterActive", 1.0);
    ed.sync();
}

/// The filter knobs and menus follow Filter Active (live in MIDI learn),
/// the loop controls the Looping mode, and an empty layer's mixer strip
/// is disabled, as in the original.
#[test]
fn layer_controls_disable_as_in_the_original() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.sync();
    let on = |ed: &Editor, n: &str| ed.app.ctrl(&ed.app.root.path_of(n).unwrap()).unwrap().enabled;
    let filter = ["Cutoff", "Resonance", "FilterDrive", "FilterAlgorithm", "FilterType"];
    let looping = ["SampleLoopStartPoint", "SampleLoopEndPoint", "XFadeLoopTime", "XFadeLoopCurve", "LoopInRelease", "AltLoopMode"];
    assert!(filter.iter().chain(&looping).all(|n| !on(&ed, n)));
    assert!(on(&ed, "VoiceGain") && on(&ed, "FilterActive") && on(&ed, "PlayMode"));
    ed.learn.active = true;
    ed.sync();
    assert!(filter.iter().all(|n| on(&ed, n)) && looping.iter().all(|n| !on(&ed, n)));
    ed.learn.active = false;
    filter_on(&mut ed);
    assert!(filter.iter().all(|n| on(&ed, n)));
    let e = ed.model.engine;
    let (pad, l) = (ed.model.pad[e], ed.model.layer[e]);
    ed.model.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{pad}")).child_mut_or_insert("Layer", &format!("Layer{l}")).set("PlaybackMode", "Gated");
    ed.sync();
    assert!(looping.iter().all(|n| !on(&ed, n)));
    ed.model.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{pad}")).child_mut_or_insert("Layer", &format!("Layer{l}")).set("PlaybackMode", "Looping");
    ed.sync();
    assert!(looping.iter().all(|n| on(&ed, n)));
    // Layer Mixer strips: layer 0 loaded, the rest empty.
    ed.model.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{pad}")).child_mut_or_insert("Layer", "Layer0").set("AudioFileName", "hit.wav");
    ed.model.editor_tab = 3;
    ed.sync();
    let mut strips: Vec<(String, bool)> = Vec::new();
    fn walk(c: &Ctrl, shown: bool, out: &mut Vec<(String, bool)>) {
        let shown = shown && c.visible;
        if shown && matches!(c.name.as_str(), "PanKnob" | "GainSlider" | "MuteButton" | "SoloButton" | "OutputCombo") {
            out.push((c.name.clone(), c.enabled));
        }
        for k in &c.children {
            walk(k, shown, out);
        }
    }
    walk(&ed.app.root, true, &mut strips);
    let pans: Vec<bool> = strips.iter().filter(|(n, _)| n == "PanKnob").map(|s| s.1).collect();
    assert_eq!(pans.len(), 8, "{strips:?}");
    assert_eq!(pans, [true, false, false, false, false, false, false, false]);
    assert_eq!(strips.iter().filter(|s| !s.1).count(), 7 * 5, "{strips:?}");
}

fn demo_editor(rel: &str) -> Option<Editor> {
    let proj = dreist_formats::Project::load(&demo(rel)).ok()?;
    Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)).ok()
}

#[test]
fn modulator_trigger_panel_and_popups() {
    use dreist_gui::app::UiEvent;
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    ed.model.doc.children.retain(|c| c.class != "Modulator");
    let mut n = dreist_formats::Node::new("Modulator", Some("Modulator0"));
    n.set("Type", "LFO");
    ed.model.doc.children.push(n);
    ed.sync();
    // Paths of named controls inside slot 0.
    fn find(c: &Ctrl, name: &str, path: &mut Vec<usize>, slot: bool) -> Option<Vec<usize>> {
        let slot = slot || c.attr("modSlot") == Some("0");
        if slot && c.name == name {
            return Some(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if let Some(p) = find(k, name, path, slot) {
                return Some(p);
            }
            path.pop();
        }
        None
    }
    let shape = find(&ed.app.root, "Control2", &mut Vec::new(), false).unwrap();
    assert_eq!(ed.app.ctrl(&shape).unwrap().text, "Sin");
    ed.handle(&UiEvent::Clicked { path: shape.clone(), name: "Control2".into(), id: 0, on: false });
    ed.handle(&UiEvent::MenuSelected { anchor: shape.clone(), name: "Control2".into(), index: 3 });
    assert_eq!(ed.app.ctrl(&shape).unwrap().text, "Saw Up");
    let trig = find(&ed.app.root, "Trigger", &mut Vec::new(), false).unwrap();
    ed.handle(&UiEvent::Clicked { path: trig, name: "Trigger".into(), id: 0, on: false });
    assert_eq!(ed.trigger.open, Some(0));
    let ov = ed.app.root.path_of("TriggerOverlay").unwrap();
    assert!(ed.app.ctrl(&ov).unwrap().visible);
    let pad = (ed.app.ctrl(&ov).unwrap()).path_of("Pad5").map(|p| [ov.clone(), p].concat()).unwrap();
    ed.handle(&UiEvent::Clicked { path: pad.clone(), name: "Pad5".into(), id: 0, on: true });
    let e = ed.model.engine;
    let m = ed.model.doc.children.iter().find(|c| c.name.as_deref() == Some("Modulator0")).unwrap();
    assert_eq!(m.bool(&format!("PadTrig{e}-5")), Some(true));
    assert!(ed.app.ctrl(&pad).unwrap().on);
    let tstart = (ed.app.ctrl(&ov).unwrap()).path_of("TStart").map(|p| [ov.clone(), p].concat()).unwrap();
    ed.handle(&UiEvent::Clicked { path: tstart, name: "TStart".into(), id: 0, on: false });
    let m = ed.model.doc.children.iter().find(|c| c.name.as_deref() == Some("Modulator0")).unwrap();
    assert_eq!(m.bool("ResetAtStart"), Some(false));
}

#[test]
fn pad_labels_show_names() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    let name = ed.model.pad_name(ed.model.engine, 0).unwrap();
    assert!(name.starts_with("P1 "), "{name}");
    let m = ed.app.root.find("PadsMatrix").unwrap();
    assert_eq!(m.children.len(), 16);
    assert!(m.children.iter().all(|p| p.rect.right() <= m.rect.w), "pads overflow the matrix");
    let label = m.children[0].find("NameLabel").unwrap();
    assert_eq!(label.text, name);
    assert!(label.rect.w > 0 && label.rect.h > 0, "{:?}", label.rect);
}

#[test]
fn grid_multi_tool_draws_erases_and_chains() {
    use dreist_gui::app::MouseButton;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let gp = ed.app.root.path_of("PatternGrid").unwrap();
    let (gx, gy) = ed.app.origin(&gp);
    let e = ed.model.engine;
    let pat = ed.model.current_pattern(e);
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let at = |step: usize, row: usize| (gx as f32 + lay.step_x(step) + lay.step_w / 2.0, gy as f32 + lay.row_y(row) + lay.row_h / 2.0);
    let send = |ed: &mut Editor, evs: Vec<UiEvent>| {
        for ev in evs {
            ed.handle(&ev);
        }
    };
    // Clear track 0, then a left click turns step 0 on; another left
    // click leaves it on (no toggle); a right click turns it off.
    for st in 0..16 {
        ed.handle(&UiEvent::Mouse { path: gp.clone(), overload: "PatternGrid".into(), kind: dreist_gui::app::MouseKind::RightDown, x: lay.step_x(st) + 1.0, y: lay.row_y(0) + 1.0 });
        ed.handle(&UiEvent::Mouse { path: gp.clone(), overload: "PatternGrid".into(), kind: dreist_gui::app::MouseKind::Up, x: lay.step_x(st) + 1.0, y: lay.row_y(0) + 1.0 });
    }
    let on = |ed: &Editor, k: usize| ed.model.pattern(e, pat).tracks[0].steps[k].on;
    assert!(!on(&ed, 0));
    let (x, y) = at(0, 0);
    {
        let evs = ed.app.mouse_move(x, y);
        send(&mut ed, evs);
    }
    {
        let evs = ed.app.mouse_down(MouseButton::Left);
        send(&mut ed, evs);
    }
    {
        let evs = ed.app.mouse_up(MouseButton::Left);
        send(&mut ed, evs);
    }
    assert!(on(&ed, 0));
    {
        let evs = ed.app.mouse_down(MouseButton::Left);
        send(&mut ed, evs);
    }
    {
        let evs = ed.app.mouse_up(MouseButton::Left);
        send(&mut ed, evs);
    }
    assert!(on(&ed, 0), "a left click does not toggle off");
    {
        let evs = ed.app.mouse_down(MouseButton::Right);
        send(&mut ed, evs);
    }
    {
        let evs = ed.app.mouse_up(MouseButton::Right);
        send(&mut ed, evs);
    }
    assert!(!on(&ed, 0));
    // A gated pad: dragging from step 2 to step 5 makes one tied chain.
    let l0 = ed.model.pad_mut(e, 0).child_mut_or_insert("Layer", "Layer0");
    l0.set("PlaybackMode", "Gated");
    if l0.attr("AudioFileName").is_none_or(|f| f.is_empty()) {
        l0.set("AudioFileName", "x.wav");
    }
    assert!(!ed.model.pad_one_shot(e, 0));
    let (x2, y2) = at(2, 0);
    let (x5, _) = at(5, 0);
    {
        let evs = ed.app.mouse_move(x2, y2);
        send(&mut ed, evs);
    }
    {
        let evs = ed.app.mouse_down(MouseButton::Left);
        send(&mut ed, evs);
    }
    {
        let evs = ed.app.mouse_move(x5, y2);
        send(&mut ed, evs);
    }

    {
        let evs = ed.app.mouse_up(MouseButton::Left);
        send(&mut ed, evs);
    }
    let t = &ed.model.pattern(e, pat).tracks[0];
    assert!((2..=5).all(|k| t.steps[k].on), "{:?}", (0..8).map(|k| t.steps[k].on).collect::<Vec<_>>());
    assert!(!t.steps[2].tied() && (3..=5).all(|k| t.steps[k].tied()));
    // The hover cursor over the chain's end.
    let c = ed.pattern.as_ref().unwrap().hover_cursor(&ed.app, &ed.model, &gp, "PatternGrid", lay.step_x(5) + 2.0, lay.row_y(0) + 2.0);
    assert_eq!(c, Some(dreist_gui::cursor::Cursor::image("ResizeRightThin")));
}

#[test]
fn x0x_pads_show_step_states() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let e = ed.model.engine;
    ed.model.engine_mut(e).set("EnginePadMode", "x0x");
    assert_eq!(ed.model.pad_mode(e), dreist_engine::live::PadMode::X0x);
    let (track, cur) = (ed.model.pad[e], ed.model.current_pattern(e));
    let steps = ed.model.pattern(e, cur).steps as usize;
    let mut on = dreist_engine::pattern::StepData::off();
    on.on = true;
    on.lanes[0] = 1.0;
    let mut half = on.clone();
    half.lanes[0] = 0.5;
    let off = dreist_engine::pattern::StepData::off();
    let target = if track == 1 { 2 } else { 1 };
    ed.step_writes(&[
        dreist_engine::StepWrite { engine: e, pattern: cur, track, step: 0, data: on },
        dreist_engine::StepWrite { engine: e, pattern: cur, track, step: target, data: half },
        dreist_engine::StepWrite { engine: e, pattern: cur, track, step: 3, data: off },
    ]);
    let style = |ed: &Editor, i: usize| {
        fn find<'a>(c: &'a dreist_gui::Ctrl, idx: &str) -> Option<&'a dreist_gui::Ctrl> {
            if c.overload == "EditorPad" && c.attr("padIndex") == Some(idx) {
                return Some(c);
            }
            c.children.iter().find_map(|k| find(k, idx))
        }
        let c = find(&ed.app.root, &i.to_string()).unwrap();
        (c.style.clone(), c.enabled)
    };
    let sel0 = track == 0;
    assert_eq!(style(&ed, 0).0, if sel0 { "PadAccentSelectedStyle" } else { "PadAccentStyle" });
    assert_eq!(style(&ed, target).0, if target == track { "PadOnSelectedStyle" } else { "PadOnStyle" });
    assert!(style(&ed, 3).0.starts_with("PadOff"));
    if steps < 64 {
        if let Some(v) = (steps..64).find(|&i| i < ed.model.visible_pads().1) {
            assert!(!style(&ed, v).1, "pads past the step count are disabled");
        }
    }
}

#[test]
fn pad_mode_popup_menu() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let pp = ed.app.root.path_of("PadMode").unwrap();
    let (x, y) = ed.app.origin(&pp);
    let click = |ed: &mut Editor, x: f32, y: f32| {
        for ev in ed.app.mouse_move(x, y) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
    };
    click(&mut ed, x as f32 + 10.0, y as f32 + 10.0);
    let m = ed.app.menu.clone().expect("menu open");
    assert_eq!(m.items.len(), 6);
    if let Ok(out) = std::env::var("DREIST_MENU_SHOT") {
        ed.render(1.0).save_png(out).unwrap();
    }
    // Pick "Chromatic" (item 1).
    click(&mut ed, m.x + 20.0, m.y + 3.0 + 18.0 * 1.5);
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::SetPadMode { mode: dreist_engine::live::PadMode::Chromatic, .. })), "{cmds:?}");
    assert_eq!(ed.model.pad_mode(ed.model.engine), dreist_engine::live::PadMode::Chromatic);
    assert!(ed.app.menu.is_none());
}

#[test]
fn loading_a_sample_rebuilds_with_it() {
    let content = browser::content_dir();
    let p = content.join(dreist_formats::legacy::DEMO_FACTORY).join("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Some(hit) =
        std::fs::read_dir(content.join(dreist_formats::legacy::DEMO_FACTORY).join("Hits/Kicks")).ok().and_then(|rd| rd.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "wav")))
    else {
        return;
    };
    let mut model = Model::new(proj.raw);
    model.samples = Some(dreist_formats::model::samples_dir(&p));
    model.engine = 0;
    model.pad[0] = 5;
    model.layer[0] = 0;
    browser::load_sample_into_doc(&mut model, &hit);
    assert_eq!(model.layer_sample(0, 5, 0).as_deref(), Some(hit.as_path()));
    let mut cache = dreist_engine::audio::SampleCache::default();
    let g = dreist_engine::Dreist::from_document(&model.doc, model.samples.as_ref().unwrap(), 44100.0, dreist_engine::RenderOptions::default(), &mut cache).unwrap();
    assert!(g.missing_samples.is_empty(), "{:?}", g.missing_samples);
    assert!(model.layer(0, 5, 0).valid);
}

#[test]
fn typing_a_tempo() {
    let p = browser::content_dir().join(dreist_formats::legacy::DEMO_FACTORY).join("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    let bp = ed.app.root.path_of("BPMTextBox").unwrap();
    let (x, y) = ed.app.origin(&bp);
    ed.app.mouse_move(x as f32 + 5.0, y as f32 + 5.0);
    // [re:b0c3e9]: a press drags the tempo; a double click edits it.
    for b in [true, false, true] {
        let evs = if b { ed.app.mouse_down(dreist_gui::app::MouseButton::Left) } else { ed.app.mouse_up(dreist_gui::app::MouseButton::Left) };
        for ev in evs {
            ed.handle(&ev);
        }
    }
    assert!(ed.app.is_editing());
    for _ in 0..8 {
        ed.app.key_named("Backspace");
    }
    assert!(ed.app.key_text("98"));
    let (evs, used) = ed.app.key_named("Enter");
    assert!(used);
    for ev in &evs {
        ed.handle(ev);
    }
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SET_TEMPO && (m.value[0] - 98.0).abs() < 1e-3)), "{cmds:?}");
    assert!((ed.model.tempo() - 98.0).abs() < 1e-6);
}

#[test]
fn undo_restores_the_document() {
    let p = browser::content_dir().join(dreist_formats::legacy::DEMO_FACTORY).join("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    let orig = ed.model.doc.clone();
    ed.handle(&UiEvent::TextCommitted { path: vec![], name: "PatternNameBox".into(), text: "Renamed".into() });
    assert_ne!(ed.model.doc, orig);
    let undo = ed.app.root.path_of("UndoButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: undo, name: "UndoButton".into(), id: 0, on: false });
    assert_eq!(ed.model.doc, orig);
    assert!(ed.take_commands().iter().any(|c| matches!(c, Command::Rebuild { .. })));
    let redo = ed.app.root.path_of("RedoButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: redo, name: "RedoButton".into(), id: 0, on: false });
    assert_ne!(ed.model.doc, orig);
}

#[test]
fn sampler_source_list_offers_external_and_the_outputs() {
    use dreist_engine::binding::id;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let e = ed.model.engine;
    ed.model.engine_mut(e).set("EnginePadMode", "Sampler");
    ed.sync();
    let Some(host) = ed.app.root.path_of("SamplerPanel") else { return };
    let Some(sl) = ed.app.ctrl(&host).and_then(|c| c.path_of("SourceList")).map(|q| [host.clone(), q].concat()) else { return };
    // A new document records the master (the constructor's default).
    assert_eq!(ed.app.ctrl(&sl).unwrap().text, "Master");
    ed.handle(&UiEvent::Clicked { path: sl.clone(), name: "SourceList".into(), id: 0, on: false });
    let items = ed.app.menu.as_ref().map(|m| m.items.clone()).unwrap();
    assert_eq!(items.len(), 34);
    assert_eq!((items[0].as_str(), items[1].as_str(), items[33].as_str()), ("External", "Master", "Sub output 32"));
    ed.app.menu = None;
    ed.handle(&UiEvent::MenuSelected { anchor: sl.clone(), name: "SourceList".into(), index: 0 });
    let src: Vec<f32> = ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { (m.kind == id::SAMPLER_RECORD_SOURCE).then_some(m.value[0]) } else { None }).collect();
    assert_eq!(src, vec![38.0]);
    ed.sync();
    assert_eq!(ed.app.ctrl(&sl).unwrap().text, "External");
}

#[test]
fn editor_only_bindings_learn_and_act() {
    use dreist_engine::binding::Message;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    // Learning AllPads makes an editor-only binding (0x1c6).
    let Some(ap) = ed.app.root.path_of("AllPads") else { return };
    let ctrl = ed.app.ctrl(&ap).unwrap().clone();
    let t = ed.editor_binding_target(&ap, &ctrl).expect("editor binding");
    assert_eq!((t.proto.kind, t.proto.editor, t.name.as_str(), t.group.as_str()), (0x1c6, true, "All Pads", "Global"));
    let node = midimap::add_binding(&mut ed.model.doc, true, 0, 20, &t.proto, 0, &t.group, &t.name, t.kind);
    assert_eq!(node.attr("EditorOnly"), Some("true"));
    // The binding's message sets the toggle (value ≥ 0.5) and acts.
    let msg = |kind: u32, v: f32| {
        let mut m = Message::new(kind, &[], &[v]);
        m.editor = true;
        m
    };
    ed.binding_messages(&[msg(0x1c6, 1.0)]);
    assert!(ed.model.all_pads);
    ed.binding_messages(&[msg(0x1c6, 0.0)]);
    assert!(!ed.model.all_pads);
    // Panels: Song tab.
    ed.binding_messages(&[msg(0x148, 1.0)]);
    assert_eq!(ed.model.editor_tab, 2);
    // Pattern length from the value: ⌊0.5·1023 + 1⌋ = 512.
    ed.binding_messages(&[msg(0x146, 1.0)]);
    ed.take_commands();
    ed.binding_messages(&[msg(0x1b2, 0.5)]);
    let cmds = ed.take_commands();
    let steps: Vec<f32> = cmds.iter().filter_map(|c| if let Command::Message(m) = c { (m.kind == dreist_engine::binding::id::SET_PATTERN_STEP_COUNT).then_some(m.value[0]) } else { None }).collect();
    assert_eq!(steps, vec![512.0]);
    // The longer pattern comes with a rebuild (the engine does not
    // allocate step storage on the audio thread), last.
    assert!(matches!(cmds.last(), Some(Command::Rebuild { .. })), "rebuild after growing the pattern");
    ed.binding_messages(&[msg(0x1b2, 0.0)]);
    assert!(!ed.take_commands().iter().any(|c| matches!(c, Command::Rebuild { .. })), "no rebuild when it shrinks");
    // Undo through its binding.
    ed.model.doc.set("Probe", 1);
    let before = ed.model.doc.clone();
    ed.history.undo.push_back(("Edit".into(), project::new_document()));
    ed.binding_messages(&[msg(0x18d, 1.0)]);
    assert_ne!(ed.model.doc, before);
}

#[test]
fn sampler_mode_opens_the_sampler_panel() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    let e = ed.model.engine;
    ed.model.engine_mut(e).set("EnginePadMode", "Sampler");
    ed.sync();
    let host = ed.app.root.find("SamplerPanel").unwrap();
    assert!(host.visible);
    assert_eq!(host.rect.h, sampler::OPEN_HEIGHT);
    let m = ed.app.root.find("PadsMatrix").unwrap();
    assert!(m.rect.y > sampler::OPEN_HEIGHT, "{:?}", m.rect);
    assert!(m.children.iter().all(|p| p.rect.bottom() <= m.rect.h), "pads overflow the matrix");
    let ap = ed.app.root.path_of("ArmButton").unwrap();
    let (x, y) = ed.app.origin(&ap);
    for ev in ed.app.mouse_move(x as f32 + 3.0, y as f32 + 3.0) {
        ed.handle(&ev);
    }
    for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
        ed.handle(&ev);
    }
    for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
        ed.handle(&ev);
    }
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SAMPLER_TOGGLE_ARMED)), "{cmds:?}");
}

#[test]
fn pattern_zoom_and_scroll() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let click = |ed: &mut Editor, name: &str| {
        let bp = ed.app.root.path_of(name).unwrap();
        let (x, y) = ed.app.origin(&bp);
        for ev in ed.app.mouse_move(x as f32 + 3.0, y as f32 + 3.0) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
    };
    click(&mut ed, "ZoomInH");
    let e = ed.model.engine;
    assert_eq!(ed.model.pattern_view[e].h_zoom, 2);
    let hb = ed.app.root.find("HScrollBar").unwrap();
    assert!(hb.attr_f32("realPage", 1.0) < 1.0, "zoomed in: the bar has a thumb");
    click(&mut ed, "NudgeTrackForwardButton");
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::NUDGE_TRACK_FORWARD)), "{cmds:?}");
    // Follow playback cursor: a playing step past the view scrolls to it.
    let pat = ed.model.pattern(e, ed.model.current_pattern(e));
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let last = pat.steps - 1;
    assert!((last as usize) >= lay.first_step + lay.visible_steps);
    let mut steps = [None; 8];
    steps[e] = Some(last);
    ed.set_playback(true, steps, None);
    assert_eq!(ed.model.pattern_view[e].h_scroll, 0, "follow is off by default");
    ed.model.follow_playback = true;
    steps[e] = Some(last - 1);
    ed.set_playback(true, steps, None);
    assert_eq!(ed.model.pattern_view[e].h_scroll, last as usize - 1);
    steps[e] = Some(last);
    ed.set_playback(true, steps, None);
    assert_eq!(ed.model.pattern_view[e].h_scroll, last as usize - 1, "still in view");
}

#[test]
fn graph_lane_click_sets_the_step_value() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    // The single global graph (toolbar View).
    if let Some(pp) = ed.pattern.as_mut() {
        pp.multi = false;
    }
    ed.sync();
    let gp = ed.app.root.path_of("PatternGraph").unwrap();
    let (x, y) = ed.app.origin(&gp);
    let h = ed.app.ctrl(&gp).unwrap().rect.h as f32;
    for ev in ed.app.mouse_move(x as f32 + 5.0, y as f32 + h * 0.75) {
        ed.handle(&ev);
    }
    for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
        ed.handle(&ev);
    }
    for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
        ed.handle(&ev);
    }
    let e = ed.model.engine;
    let pat = ed.model.pattern(e, ed.model.current_pattern(e));
    let v = pat.tracks[ed.model.pad[e]].steps[0].lanes[0];
    assert!((v - 0.25).abs() < 0.05, "velocity {v}");
}

#[test]
fn midi_learn_binds_the_next_cc() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let click = |ed: &mut Editor, path: &[usize]| {
        let (x, y) = ed.app.origin(path);
        for ev in ed.app.mouse_move(x as f32 + 3.0, y as f32 + 3.0) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
    };
    let lb = ed.app.root.path_of("LearnButton").unwrap();
    click(&mut ed, &lb);
    assert!(ed.learn.active);
    // Target: the first layer param knob (Gain) in the pad inspector.
    let knob = ed.app.root.path_of("VoiceGain").unwrap();
    let before = ed.model.doc.clone();
    click(&mut ed, &knob);
    let _ = ed.take_commands();
    assert!(ed.learn.target.is_some(), "a learn target");
    assert_eq!(ed.model.doc, before, "learn mode does not operate the control");
    ed.midi_cc(1, 0, 7);
    let rows = crate::midimap::rows(&ed.model.doc);
    assert!(rows.iter().any(|r| r.locale() == "MIDI Ch 1 CC 7"), "{rows:?}");
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::AddBinding(_))));
}

#[test]
fn song_recording_and_retro() {
    use dreist_engine::songrec::SongEvent;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let song = |ed: &Editor| ed.model.doc.children.iter().find(|c| c.class == "SongSequencer").map(dreist_engine::song::Song::from_node).unwrap();
    // Recording: a part lands in the song when its pattern stops.
    ed.song_events(&[
        SongEvent::State(2),
        SongEvent::Started { track: 1, pattern: 2, time: 4.0, recording: true, phase: 0.0 },
        SongEvent::Stopped { track: 1, pattern: 2, time: 12.0, recording: true },
    ]);
    let s = song(&ed);
    assert_eq!(s.tracks[1].len(), 1);
    assert_eq!((s.tracks[1][0].start, s.tracks[1][0].length, s.tracks[1][0].pattern), (4.0, 8.0, 2));
    assert!(!ed.history.undo.is_empty(), "recording leaves an undo point");
    // Not recording: the part goes to the retro buffer; Retro appends it
    // after the song's end (rounded up to the pattern length).
    ed.song_events(&[
        SongEvent::State(0),
        SongEvent::Started { track: 0, pattern: 0, time: 2.0, recording: false, phase: 0.0 },
        SongEvent::Stopped { track: 0, pattern: 0, time: 6.0, recording: false },
    ]);
    assert_eq!(song(&ed).tracks[0].len(), 0);
    // The Retro button grabs the song retro buffer while the song is on.
    if let Some(seq) = ed.model.doc.children.iter_mut().find(|c| c.class == "SongSequencer") {
        seq.set("SongActive", "true");
    }
    let rb = ed.app.root.path_of("RetroButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: rb, name: "RetroButton".into(), id: 0, on: false });
    let s = song(&ed);
    assert_eq!(s.tracks[0].len(), 1);
    let len = super::song::retro_len_for_test(&ed.model, 1, 2);
    let end = dreist_engine::song::quantize_round(((12.0 + len) / len).floor() * len);
    let len0 = super::song::retro_len_for_test(&ed.model, 0, 0);
    let earliest = dreist_engine::song::quantize_round((2.0f64 / len0).floor() * len0);
    assert!((s.tracks[0][0].start - (2.0 + end - earliest)).abs() < 1e-9, "{:?}", s.tracks[0]);
}

/// Dreist #184: patterns started by scenes (not recording) draw nothing in
/// the song view; parts being recorded show while recording.
#[test]
fn song_view_shows_only_parts_being_recorded() {
    use dreist_engine::songrec::SongEvent;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 2;
    ed.sync();
    let body = path_of_overload(&ed.app.root, "SongBody").expect("song body");
    let r = ed.app.abs_rect(&body);
    let shot = |ed: &mut Editor| {
        ed.app.dirty = true;
        let px = ed.render_frame(1.0).clone();
        (r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y))).map(|(x, y)| px.pixel(x as u32, y as u32)).collect::<Vec<_>>()
    };
    ed.model.song_pos = Some(6.0);
    let before = shot(&mut ed);
    // Scene launches while the song plays: every track starts a pattern.
    let starts: Vec<SongEvent> = (0..8).map(|t| SongEvent::Started { track: t, pattern: t, time: 1.5, recording: false, phase: 0.0 }).collect();
    ed.song_events(&starts);
    ed.song.as_mut().unwrap().tick(&ed.model);
    assert!(shot(&mut ed) == before, "no parts drawn over the song");
    // The next scene stops them: they go to the retro buffer (for a Grab)
    // and still draw nothing.
    let stops: Vec<SongEvent> = (0..8).map(|t| SongEvent::Stopped { track: t, pattern: t, time: 4.0, recording: false }).collect();
    ed.song_events(&stops);
    assert!(ed.song.as_ref().unwrap().has_retro(), "kept for a Grab");
    assert!(shot(&mut ed) == before, "no retro parts drawn over the song");
    // Recording: the started pattern shows as a growing part.
    ed.song_events(&[SongEvent::State(2), SongEvent::Started { track: 0, pattern: 0, time: 2.0, recording: true, phase: 0.0 }]);
    assert!(shot(&mut ed) != before, "the part being recorded shows");
}

/// The song page as the original draws it: track headers show the engine
/// names ("Engine n" without one), empty lanes are light (the track styles'
/// fill), and a part wide enough for its pattern sections carries the dark
/// bottom strip, a narrow one does not.
#[test]
fn song_page_names_lanes_and_part_strips() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.engine_mut(1).set("Name", "Pops");
    if !ed.model.doc.children.iter().any(|c| c.class == "SongSequencer") {
        ed.model.doc.children.push(dreist_formats::Node::new("SongSequencer", Some("SongSequencer")));
    }
    let mut song = ed.model.doc.children.iter().find(|c| c.class == "SongSequencer").map(dreist_engine::song::Song::from_node).unwrap();
    song.add_part(2, dreist_engine::song::SongPart { start: 0.0, length: 16.0, pattern: 0, phase: 0.0, mute: false });
    song.add_part(3, dreist_engine::song::SongPart { start: 0.0, length: 0.5, pattern: 0, phase: 0.0, mute: false });
    if let Some(seq) = ed.model.doc.children.iter_mut().find(|c| c.class == "SongSequencer") {
        song.write_tracks(seq);
        seq.set("SongActive", "true");
    }
    ed.model.engine = 0;
    ed.model.editor_tab = 2;
    ed.sync();
    let hp = ed.app.root.find("TrackHeaderPanel").expect("song headers");
    let names: Vec<String> = hp.children.iter().filter_map(|h| h.find("TrackNumberLabel")).map(|l| l.text.clone()).collect();
    assert_eq!(names.get(1).map(String::as_str), Some("Pops"));
    assert_eq!(names.get(5).map(String::as_str), Some("Engine 6"));
    let body = path_of_overload(&ed.app.root, "SongBody").expect("song body");
    let r = ed.app.abs_rect(&body);
    let rh = ((r.h as f32 - 20.0) / 8.0).floor();
    let px = ed.render_frame(1.0).clone();
    let at = |x: f32, y: f32| {
        let c = px.pixel((r.x as f32 + x) as u32, (r.y as f32 + y) as u32).unwrap();
        (c.red(), c.green(), c.blue())
    };
    let styles = &ed.app.skin.styles;
    let light = styles.colour("SongTrackPanelStyle0", "colFill", dreist_gui::Colour::BLACK);
    let lane = at(r.w as f32 - 5.0, 20.0 + 4.5 * rh);
    assert_eq!(lane, (light.r, light.g, light.b), "an empty lane in the track style's fill");
    let border = styles.colour("SongPartStyle", "colBorder", dreist_gui::Colour::WHITE);
    let zoom = super::song::DEFAULT_ZOOM;
    // The wide part: its bottom strip, away from the grip.
    let strip = at(zoom * 3.0, 20.0 + 3.0 * rh - 3.0);
    assert_eq!(strip, (border.r, border.g, border.b), "the wide part's bottom strip");
    // The narrow part (8 px): no strip.
    let narrow = at(zoom * 0.25, 20.0 + 4.0 * rh - 4.0);
    assert_ne!(narrow, (border.r, border.g, border.b), "no strip on a narrow part");
}

#[test]
fn graph_rec_knob_writes_the_current_step() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let e = ed.model.engine;
    ed.model.pattern_view[e].lane = 0;
    let knob = ed.app.root.path_of("InstoGraph").unwrap();
    let rec = ed.app.root.path_of("RecButton").unwrap();
    // Not recording: nothing is written.
    ed.model.playing = true;
    ed.model.steps[e] = Some(3);
    let pat = ed.model.current_pattern(e);
    let track = ed.model.pad[e];
    let before = ed.model.pattern(e, pat).tracks[track].steps[3].lanes[0];
    ed.handle(&UiEvent::ValueChanged { path: knob.clone(), name: "InstoGraph".into(), id: 0, value: 0.25 });
    assert_eq!(ed.model.pattern(e, pat).tracks[track].steps[3].lanes[0], before);
    ed.app.ctrl_mut(&rec).unwrap().on = true;
    ed.handle(&UiEvent::ValueChanged { path: knob, name: "InstoGraph".into(), id: 0, value: 0.25 });
    assert!((ed.model.pattern(e, pat).tracks[track].steps[3].lanes[0] - 0.25).abs() < 1e-6);
}

#[test]
fn scene_copy_paste_and_activity() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 1;
    ed.sync();
    let used = |ed: &Editor, n: usize| {
        dreist_engine::scene::SceneManager::from_node(ed.model.doc.children.iter().find(|c| c.class == "SceneManager").unwrap_or(&dreist_formats::Node::new("SceneManager", None))).scenes[n].used
    };
    // Snapshot scene 0, copy it, paste into scene 2.
    let snap = ed.app.root.path_of("SnapshotButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: snap, name: "SnapshotButton".into(), id: 0, on: false });
    assert!(used(&ed, 0));
    let m = ed.app.root.path_of("ScenesPanel").unwrap();
    let cell = |k: usize| [m.clone(), vec![k]].concat();
    let ev = |kind, k| UiEvent::Mouse { path: cell(k), overload: "EditorScene".into(), kind, x: 5.0, y: 5.0 };
    ed.handle(&ev(dreist_gui::app::MouseKind::RightDown, 0));
    ed.handle(&UiEvent::MenuSelected { anchor: cell(0), name: String::new(), index: 1 });
    ed.handle(&ev(dreist_gui::app::MouseKind::RightDown, 2));
    ed.handle(&UiEvent::MenuSelected { anchor: cell(2), name: String::new(), index: 2 });
    assert!(used(&ed, 2));
    // Cut clears the source.
    ed.handle(&ev(dreist_gui::app::MouseKind::RightDown, 0));
    ed.handle(&UiEvent::MenuSelected { anchor: cell(0), name: String::new(), index: 0 });
    assert!(!used(&ed, 0));
    // An activation shows the activity label.
    ed.scene_events(&[dreist_engine::scene::SceneEvent::Activated(1)]);
    ed.sync();
    let label = ed.app.ctrl(&cell(1)).unwrap().find("ActivityLabel").unwrap();
    assert_eq!(label.text, "\u{25b6}");
}

/// The scene matrix runs bottom-up like the pads: the bank's first scene
/// (C-2) is the bottom-left cell, the last row of keys on top.
#[test]
fn scene_matrix_runs_bottom_up() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 1;
    ed.sync();
    let m = ed.app.root.find("ScenesPanel").expect("scene matrix");
    let cols = m.attr_i32("intNumberOfCols", 4) as usize;
    let cell = |n: usize| m.children.iter().find(|c| c.attr("cell") == Some(n.to_string().as_str())).expect("cell");
    let (first, last) = (cell(0), cell(15));
    assert_eq!(first.find("SelectButton").unwrap().text, "C -2");
    assert_eq!(first.rect.x, 0, "C-2 in the left column");
    assert!(m.children.iter().filter(|c| c.attr("cell").is_some()).all(|c| c.rect.y <= first.rect.y), "C-2 on the bottom row");
    assert!(last.rect.y < first.rect.y && cell(16 - cols).rect.y == last.rect.y, "the last keys on top");
    assert!(cell(1).rect.x > first.rect.x && cell(1).rect.y == first.rect.y, "keys run left to right");
}

#[test]
fn aux_pre_post_button_sets_pre_fade() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    fn all(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if !c.visible {
            return;
        }
        if c.name == "PrePostButton" {
            out.push(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            all(k, path, out);
            path.pop();
        }
    }
    let mut found = Vec::new();
    for tab in 0..8 {
        ed.model.editor_tab = tab;
        ed.sync();
        all(&ed.app.root, &mut Vec::new(), &mut found);
        if !found.is_empty() {
            break;
        }
    }
    let Some(b) = found.first().cloned() else { panic!("an aux strip with PrePostButton") };
    ed.handle(&UiEvent::Clicked { path: b.clone(), name: "PrePostButton".into(), id: 0, on: true });
    let pre = ed.model.doc.children.iter().filter(|c| c.class == "GlobalAux").any(|c| c.attr("IsPreFade") == Some("true"));
    assert!(pre, "a GlobalAux marked pre-fade");
    ed.sync();
    assert!(ed.app.ctrl(&b).unwrap().on);
}

#[test]
fn mixer_strip_selection_show_fx_and_compact_effects_mode() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 5;
    ed.sync();
    fn find_all(c: &Ctrl, path: &mut Vec<usize>, f: &dyn Fn(&Ctrl) -> bool, out: &mut Vec<Vec<usize>>) {
        if !c.visible {
            return;
        }
        if f(c) {
            out.push(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            find_all(k, path, f, out);
            path.pop();
        }
    }
    let find = |ed: &Editor, f: &dyn Fn(&Ctrl) -> bool| {
        let mut v = Vec::new();
        find_all(&ed.app.root, &mut Vec::new(), f, &mut v);
        v
    };
    let label = |ed: &Editor| find(ed, &|c| c.name == "IdentifierLabel").first().and_then(|p| ed.app.ctrl(p)).map(|c| c.text.clone());
    let page = ed.mixers.iter().find(|m| m.kind == mixer::Kind::Global).map(|m| m.page.clone()).unwrap();
    let panel = [page.clone(), vec![0]].concat();
    let r = ed.app.ctrl(&panel).unwrap().rect;
    // Tall: the chain on its own 200 px row.
    ed.app.ctrl_mut(&panel).unwrap().set_rect(dreist_gui::Rect::new(r.x, r.y, r.w, 420));
    ed.sync();
    assert_eq!(label(&ed).as_deref(), Some("E 1"));
    // A press on aux 2's strip shows its chain and highlights its title.
    let aux = find(&ed, &|c| c.overload == "MixerStrip" && c.attr("channel") == Some("Aux(1)"));
    let aux = aux.first().cloned().expect("aux strip");
    ed.handle(&UiEvent::Mouse { path: aux.clone(), overload: "MixerStrip".into(), kind: dreist_gui::app::MouseKind::Down, x: 5.0, y: 5.0 });
    assert_eq!(label(&ed).as_deref(), Some("A 2"));
    let title = ed.app.ctrl(&aux).and_then(|c| c.find("NameLabel")).map(|c| c.style.clone());
    assert_eq!(title.as_deref(), Some("MixerChannelEditTitleSelectedStyle"));
    // Show FX › M: the master chain.
    let v = find(&ed, &|c| c.name == "EffectViewGroup");
    let v = v.first().cloned();
    // Tall layout: the popup is hidden and Effects disabled.
    assert!(v.is_none(), "Show FX hidden when the chain has its own row");
    // Compact: Effects shows the chain beside the mode buttons.
    ed.app.ctrl_mut(&panel).unwrap().set_rect(dreist_gui::Rect::new(r.x, r.y, r.w, 300));
    ed.sync();
    let effects = find(&ed, &|c| c.text == "Effects" && c.class == "CtrlButton");
    let effects = effects.first().cloned().expect("Effects button");
    assert!(ed.app.ctrl(&effects).unwrap().enabled);
    ed.handle(&UiEvent::Clicked { path: effects, name: String::new(), id: 0, on: true });
    ed.sync();
    let v = find(&ed, &|c| c.name == "EffectViewGroup").first().cloned().expect("Show FX shown in Effects mode");
    assert!(find(&ed, &|c| c.name == "ChannelScroller").is_empty(), "strips hidden");
    ed.handle(&UiEvent::Clicked { path: v.clone(), name: "EffectViewGroup".into(), id: 0, on: false });
    assert_eq!(ed.app.menu.as_ref().map(|m| m.items.len()), Some(13));
    ed.app.menu = None;
    ed.handle(&UiEvent::MenuSelected { anchor: v.clone(), name: "EffectViewGroup".into(), index: 12 });
    assert_eq!(label(&ed).as_deref(), Some("Mst"));
    assert_eq!(ed.app.ctrl(&v).unwrap().text, "M");
    // E3 selects engine 3.
    ed.handle(&UiEvent::Clicked { path: v.clone(), name: "EffectViewGroup".into(), id: 0, on: false });
    ed.app.menu = None;
    ed.handle(&UiEvent::MenuSelected { anchor: v, name: "EffectViewGroup".into(), index: 2 });
    assert_eq!(ed.model.engine, 2);
    assert_eq!(label(&ed).as_deref(), Some("E 3"));
}

#[test]
fn browser_loading_bar_follows_loader_progress() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let Some(b) = ed.browser.as_mut() else { return };
    b.loading = Some((std::path::PathBuf::from("/x/Kick.wav"), 0.0));
    ed.load_progress(0.5);
    assert_eq!(ed.browser.as_ref().unwrap().loading.as_ref().map(|l| l.1), Some(0.5));
    ed.load_progress(1.5);
    assert!(ed.browser.as_ref().unwrap().loading.is_none());
}

#[test]
fn pattern_key_drag_out_writes_a_midi_file() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let Some(k) = ed.app.root.path_of("Key2") else { return };
    ed.handle(&UiEvent::DragOut { from: k });
    let files = ed.app.drag_out.take().expect("files for the OS drag");
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].extension().and_then(|e| e.to_str()), Some("mid"));
    assert!(files[0].exists());
    let _ = std::fs::remove_file(&files[0]);
}

#[test]
fn mixer_output_menu_routes_the_channel() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 5;
    ed.sync();
    // First visible OutputCombo with a strip channel.
    fn all(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.name == "OutputCombo" && c.visible {
            out.push(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            all(k, path, out);
            path.pop();
        }
    }
    let mut combos = Vec::new();
    all(&ed.app.root, &mut Vec::new(), &mut combos);
    let before = ed.model.doc.clone();
    for c in combos {
        ed.handle(&UiEvent::Clicked { path: c.clone(), name: "OutputCombo".into(), id: 0, on: false });
        ed.handle(&UiEvent::MenuSelected { anchor: c.clone(), name: "OutputCombo".into(), index: 3 });
        if ed.model.doc != before {
            break;
        }
    }
    fn find(n: &dreist_formats::Node) -> bool {
        n.attr("OutputLocation") == Some("Sub output 2") || n.children.iter().any(find)
    }
    assert!(find(&ed.model.doc), "a channel routed to Sub output 2");
    assert_eq!(super::mixer::output_items()[3], "S 2");
}

/// The global mixer's engine and aux output menus list no Parent: an
/// unrouted engine or aux reads "Master", and the menu starts at Master.
/// Pad and layer strips keep Parent.
#[test]
fn global_mixer_outputs_read_master() {
    use super::mixer::{Channel, output_text};
    assert_eq!(output_text(Channel::Engine(0), 0), "Master");
    assert_eq!(output_text(Channel::Aux(0), 0), "Master");
    assert_eq!(output_text(Channel::Engine(0), 3), "S 2");
    assert_eq!(output_text(Channel::Pad(0), 0), "Parent");
    assert_eq!(output_text(Channel::Layer(0), 0), "Parent");
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 5;
    ed.sync();
    // The shown strips' combos (hidden pages pruned).
    fn shown(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<(Vec<usize>, String)>) {
        if !c.visible {
            return;
        }
        if c.name == "OutputCombo" {
            out.push((path.clone(), c.text.clone()));
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            shown(k, path, out);
            path.pop();
        }
    }
    let mut combos = Vec::new();
    shown(&ed.app.root, &mut Vec::new(), &mut combos);
    assert!(!combos.is_empty() && combos.iter().all(|(_, t)| t == "Master"), "global mixer outputs: {combos:?}");
    // The menu starts at Master: its third item routes the engine to S 2.
    let (c, _) = combos[0].clone();
    ed.handle(&UiEvent::Clicked { path: c.clone(), name: "OutputCombo".into(), id: 0, on: false });
    assert_eq!(ed.app.menu.as_ref().and_then(|m| m.items.first().cloned()).as_deref(), Some("Master"));
    ed.handle(&UiEvent::MenuSelected { anchor: c, name: "OutputCombo".into(), index: 2 });
    let engine = ed.model.doc.children.iter().find(|n| n.class == "Engine" && n.name.as_deref() == Some("Engine0"));
    assert_eq!(engine.and_then(|n| n.attr("OutputLocation")), Some("Sub output 2"));
}

/// Dreist #186: the Layer Mixer's pan knobs show the layers' pan
/// (`LayerPan`), not the pad's.
#[test]
fn layer_mixer_pan_knobs_show_the_layer_pan() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let e = ed.model.engine;
    let pad = ed.model.pad[e];
    ed.model.layer_mut(e, pad, 0).set("LayerPan", 0.1);
    ed.model.layer_mut(e, pad, 1).set("LayerPan", 0.9);
    ed.model.editor_tab = 3;
    ed.sync();
    fn knobs(c: &Ctrl, out: &mut Vec<f32>) {
        if c.name == "PanKnob" && c.visible {
            out.push(c.value);
        }
        if c.visible {
            c.children.iter().for_each(|k| knobs(k, out));
        }
    }
    let mut v = Vec::new();
    knobs(&ed.app.root, &mut v);
    assert!(v.len() >= 2, "layer strips: {v:?}");
    assert!((v[0] - 0.1).abs() < 1e-4 && (v[1] - 0.9).abs() < 1e-4, "{v:?}");
}

#[test]
fn mixer_pad_strip_right_click_opens_the_pad_menu() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 5;
    ed.sync();
    fn all(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.name == "OutputCombo" && c.visible {
            out.push(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            all(k, path, out);
            path.pop();
        }
    }
    let mut combos = Vec::new();
    all(&ed.app.root, &mut Vec::new(), &mut combos);
    let mut opened = false;
    for c in combos {
        let strip = c[..c.len() - 1].to_vec();
        if ed.mixers.iter().any(|m| m.pad_strip_at(&ed.app, &strip).is_some()) {
            ed.handle(&UiEvent::RightClicked { path: strip.clone(), name: String::new() });
            let items = ed.app.menu.as_ref().map(|m| m.items.clone()).unwrap_or_default();
            assert!(items.iter().any(|s| s.ends_with("Lock pad")), "{items:?}");
            opened = true;
            break;
        }
    }
    assert!(opened, "a pad strip");
}

#[test]
fn header_song_loop_restart_panic_and_gain() {
    use dreist_engine::binding::id;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let kinds = |ed: &mut Editor| -> Vec<(u32, f32)> { ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { Some((m.kind, m.value[0])) } else { None }).collect() };
    let ctrl = |ed: &Editor, n: &str| ed.app.ctrl(&ed.app.root.path_of(n).unwrap()).unwrap().clone();
    // Song mode off: Restart and Loop disabled.
    assert!(!ctrl(&ed, "RestartButton").enabled);
    assert!(!ctrl(&ed, "LoopButton").enabled);
    let p = ed.app.root.path_of("SongButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: p, name: "SongButton".into(), id: 0, on: true });
    assert!(kinds(&mut ed).contains(&(id::SONG_SET_ACTIVE, 1.0)));
    assert!(ctrl(&ed, "SongButton").on);
    assert!(ctrl(&ed, "RestartButton").enabled);
    assert!(ctrl(&ed, "LoopButton").enabled);
    // A host loop disables Loop.
    ed.set_host_loop(true);
    assert!(!ctrl(&ed, "LoopButton").enabled);
    ed.set_host_loop(false);
    let p = ed.app.root.path_of("LoopButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: p, name: "LoopButton".into(), id: 0, on: true });
    assert!(kinds(&mut ed).contains(&(id::SONG_SET_INTERNAL_LOOP_ACTIVE, 1.0)));
    assert!(ctrl(&ed, "LoopButton").on);
    let p = ed.app.root.path_of("RestartButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: p, name: "RestartButton".into(), id: 0, on: false });
    assert!(kinds(&mut ed).iter().any(|k| k.0 == id::RETURN_TO_ZERO));
    // Panic: the message, play and record off.
    let rec = ed.app.root.path_of("RecButton").unwrap();
    ed.app.ctrl_mut(&rec).unwrap().on = true;
    let p = ed.app.root.path_of("PanicButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: p, name: "PanicButton".into(), id: 0, on: false });
    assert!(kinds(&mut ed).iter().any(|k| k.0 == id::PANIC));
    assert!(!ctrl(&ed, "RecButton").on);
    // Master gain: drag, then a double click resets to 0 dB.
    let g = ed.app.root.path_of("GlobalGain").unwrap();
    ed.handle(&UiEvent::ValueChanged { path: g.clone(), name: "GlobalGain".into(), id: 6000, value: 0.5 });
    assert!(kinds(&mut ed).contains(&(id::SET_MASTER_CHANNEL_GAIN, 0.5)));
    assert_eq!(ctrl(&ed, "GlobalGain").value, 0.5);
    ed.handle(&UiEvent::DoubleClicked { path: g, name: "GlobalGain".into() });
    assert!(kinds(&mut ed).contains(&(id::SET_MASTER_CHANNEL_GAIN, dreist_formats::params::UNITY_GAIN)));
    // Indicators: 10 ticks after a MIDI block or a stolen voice.
    let mut m = dreist_engine::Meters { midi_received: true, ..Default::default() };
    ed.update_meters(&m);
    assert!(ctrl(&ed, "MIDIIndi").on);
    assert!(!ctrl(&ed, "VoiceIndi").on);
    m.midi_received = false;
    for _ in 0..9 {
        ed.update_meters(&m);
    }
    assert!(ctrl(&ed, "MIDIIndi").on);
    ed.update_meters(&m);
    assert!(!ctrl(&ed, "MIDIIndi").on);
    // Learn: the tempo box binds tap tempo.
    let t = ed.app.root.path_of("BPMTextBox").unwrap();
    let target = ed.learn_capture(&UiEvent::Pressed { path: t, name: "BPMTextBox".into() }).unwrap();
    assert_eq!((target.proto.kind, target.name.as_str(), target.group.as_str(), target.kind), (id::TAP_TEMPO, "Tap tempo", "Transport", "Gated"));
}

#[test]
fn undo_history_menu_steps_back() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let original = ed.model.doc.clone();
    for k in 0..3 {
        let before = ed.model.doc.clone();
        ed.model.doc.set("Probe", k);
        // Mimic an edit event's snapshot.
        ed.history.undo.push_back((format!("Edit {k}"), before));
    }
    let h = ed.app.root.path_of("UndoHistory").unwrap();
    ed.handle(&UiEvent::Clicked { path: h.clone(), name: "UndoHistory".into(), id: 0, on: false });
    // Items: "Edit 2", divider, "Edit 1", "Edit 0": index 3 undoes all three.
    ed.handle(&UiEvent::MenuSelected { anchor: h, name: "UndoHistory".into(), index: 3 });
    assert_eq!(ed.model.doc, original);
    assert_eq!(ed.history.redo.len(), 3);
    assert_eq!(ed.history.redo.last().map(|r| r.0.as_str()), Some("Edit 0"));
}

/// Repro: a menu closed without a pick (Escape, a click elsewhere) keeps
/// nothing for later: the next pick, in another menu, belongs to that menu.
#[test]
fn dismissed_menu_does_not_take_the_next_pick() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let before = ed.model.doc.clone();
    ed.model.doc.set("Probe", 1);
    ed.history.undo.push_back(("Edit".into(), before));
    let edited = ed.model.doc.clone();
    let h = ed.app.root.path_of("UndoHistory").unwrap();
    ed.handle(&UiEvent::Clicked { path: h, name: "UndoHistory".into(), id: 0, on: false });
    assert!(ed.app.escape(), "the undo history menu was open");
    // Engine 1's selector menu, then its "Copy" (changes nothing).
    let mut sel = [ed.header.selectors.clone().unwrap(), vec![0]].concat();
    sel.push(ed.app.ctrl(&sel).unwrap().children.iter().position(|c| c.name == "EngineSelectionButton").unwrap());
    ed.handle(&UiEvent::RightClicked { path: sel.clone(), name: "EngineSelectionButton".into() });
    let menu = ed.app.menu.take().expect("the engine menu opened");
    assert_eq!(menu.items[3], "Copy");
    ed.handle(&UiEvent::MenuSelected { anchor: sel, name: "EngineSelectionButton".into(), index: 3 });
    assert_eq!(ed.model.doc, edited, "the engine menu's pick went to the dismissed undo history");
}

#[test]
fn pattern_export_renders_the_engine_pattern() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.patmenu.export = true;
    ed.handle(&UiEvent::Wheel { path: vec![], overload: String::new(), dy: 0.0, dx: 0.0 });
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::Play(false))));
    let e = ed.model.engine;
    assert!(
        cmds.iter().any(
            |c| matches!(c, Command::ExportAudio { options, reveal: true, path, .. } if options.source == dreist_engine::export::Source::Engine(e) && path.extension().is_some_and(|x| x == "wav"))
        )
    );
}

#[test]
fn multitrack_automation_lanes() {
    let mut ed = synthetic_pattern_editor();
    let pp = ed.pattern.as_mut().expect("pattern panel");
    pp.multi = true;
    ed.sync();
    // Open track row 0's automation.
    let rows = ed.app.root.path_of("ControlsScrollView").unwrap();
    let row0 = ed.app.ctrl(&rows).unwrap().children.iter().position(|c| c.attr("trackRow") == Some("0")).unwrap();
    let ab = ed.app.ctrl(&[rows.clone(), vec![row0]].concat()).unwrap().children.iter().position(|c| c.name == "AutomateButton").unwrap();
    let ab = [rows.clone(), vec![row0, ab]].concat();
    ed.handle(&UiEvent::Clicked { path: ab, name: "AutomateButton".into(), id: 0, on: true });
    let autos = |ed: &Editor| ed.app.ctrl(&rows).unwrap().children.iter().filter(|c| c.attr("autoTrack").is_some()).count();
    assert_eq!(autos(&ed), 1, "one lane row");
    // Add a second lane.
    let a = ed.app.ctrl(&rows).unwrap().children.iter().position(|c| c.attr("autoTrack").is_some()).unwrap();
    let add = ed.app.ctrl(&[rows.clone(), vec![a]].concat()).unwrap().children.iter().position(|c| c.name == "AddButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: [rows.clone(), vec![a, add]].concat(), name: "AddButton".into(), id: 0, on: false });
    assert_eq!(autos(&ed), 2);
    // Draw on the first lane row: the top track's velocity lane.
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let (gx, gy) = ed.app.origin(&grid);
    let e = ed.model.engine;
    let first = ed.model.visible_pads().0 + 15;
    let lay = ed.pattern.as_ref().unwrap().layout_for(&ed.model, ed.app.ctrl(&grid).unwrap().rect.w, ed.app.ctrl(&grid).unwrap().rect.h);
    let g = lay.graphs[1];
    assert_eq!((g.track, g.lane), (first, 0));
    let _ = (gx, gy);
    ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind: dreist_gui::app::MouseKind::Down, x: 2.0, y: g.y + g.h * 0.75 });
    ed.handle(&UiEvent::Mouse { path: grid, overload: "PatternGrid".into(), kind: dreist_gui::app::MouseKind::Up, x: 2.0, y: g.y + g.h * 0.75 });
    let pat = ed.model.pattern(e, ed.model.current_pattern(e));
    let v = pat.tracks[first].steps[lay.first_step].lanes[0];
    assert!((v - 0.25).abs() < 0.02, "velocity drawn {v}");
    if let Ok(out) = std::env::var("DREIST_MULTITRACK_SHOT") {
        ed.render(1.0).save_png(out).unwrap();
    }
}

#[test]
fn song_part_select_move_duplicate() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 2;
    ed.sync();
    let body = ed.app.root.path_of("SongBody").unwrap();
    let (bx, by) = ed.app.origin(&body);
    let press = |ed: &mut Editor, x: f32, y: f32, drag_to: Option<f32>| {
        for ev in ed.app.mouse_move(bx as f32 + x, by as f32 + y) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
        if let Some(x2) = drag_to {
            for ev in ed.app.mouse_move(bx as f32 + x2, by as f32 + y) {
                ed.handle(&ev);
            }
        }
        for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
    };
    // Insert a part on track 1 at bar 1, then drag it two bars right.
    press(&mut ed, 5.0, 30.0, None);
    let song = |ed: &Editor| ed.model.doc.children.iter().find(|c| c.class == "SongSequencer").map(dreist_engine::song::Song::from_node).unwrap();
    assert_eq!(song(&ed).tracks[0].len(), 1);
    let zoom = 16.0;
    press(&mut ed, 5.0, 30.0, Some(5.0 + 8.0 * zoom));
    assert!((song(&ed).tracks[0][0].start - 8.0).abs() < 1e-6, "{:?}", song(&ed).tracks[0]);
    let dup = ed.app.root.path_of("DuplicateButton").unwrap();
    let (dx, dy) = ed.app.origin(&dup);
    for ev in ed.app.mouse_move(dx as f32 + 3.0, dy as f32 + 3.0) {
        ed.handle(&ev);
    }
    for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
        ed.handle(&ev);
    }
    for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
        ed.handle(&ev);
    }
    assert_eq!(song(&ed).tracks[0].len(), 2);
}

/// Clicks as the window delivers them (press, release, the editor's
/// handling and frame) repaint only what changed: each frame equals a full
/// render, and opening and closing menus or toggling header and mixer
/// buttons repaints no whole window.
#[test]
fn clicks_repaint_like_full_renders() {
    use dreist_gui::app::MouseButton;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.sync();
    for scale in [1.0, 2.0] {
        let _ = ed.render(scale);
        let frame = |ed: &mut Editor, evs: Vec<UiEvent>, what: &str, partial_only: bool| {
            for e in evs {
                ed.handle(&e);
            }
            let path = ed.app.tooltip_target();
            ed.handle(&UiEvent::ToolTip { path });
            let _ = ed.take_commands();
            ed.animate();
            assert!(!partial_only || !ed.app.dirty, "scale {scale}: {what} repaints the whole window");
            let partial = ed.render_frame(scale).clone();
            let full = ed.render(scale);
            // As `damaged_frames_match_full_renders`: shapes cut at a
            // repainted region's edge may differ in a few anti-aliased pixels.
            let px = |d: &[u8]| d.chunks(4).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
            let (a, b) = (px(partial.data()), px(full.data()));
            let off = a.iter().zip(&b).filter(|(x, y)| x.iter().zip(y.iter()).any(|(p, q)| p.abs_diff(*q) > 1)).count();
            assert!(off * 1000 <= a.len(), "scale {scale}: {what}: {off} pixels differ");
        };
        let click = |ed: &mut Editor, x: f32, y: f32, what: &str, partial_only: bool| {
            let ev = ed.app.mouse_move(x, y);
            frame(ed, ev, &format!("{what} move"), false);
            let ev = ed.app.mouse_down(MouseButton::Left);
            frame(ed, ev, &format!("{what} press"), partial_only);
            let ev = ed.app.mouse_up(MouseButton::Left);
            frame(ed, ev, &format!("{what} release"), partial_only);
        };
        let centre = |ed: &Editor, p: &[usize]| {
            let r = ed.app.abs_rect(p);
            (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0)
        };
        let (gx, gy) = centre(&ed, &ed.app.root.path_of("HelpButton").unwrap());
        // The Help menu: closed by a click beside it, then its MIDI console
        // item shown.
        click(&mut ed, gx, gy, "menu open", true);
        assert!(ed.app.menu.is_some());
        click(&mut ed, 5.0, 5.0, "menu close", true);
        assert!(ed.app.menu.is_none());
        // (The console then covers the menu's button.)
        {
            click(&mut ed, gx, gy, "menu open", true);
            let m = ed.app.menu.clone().unwrap();
            let i = m.items.iter().position(|t| t.contains("MIDI Console")).unwrap();
            click(&mut ed, m.x + 10.0, m.y + i as f32 * 20.0 + 10.0, "MIDI console item", false);
        }
        // Buttons whose clicks change code-drawn panels (zoom, follow,
        // the pattern tools): those panels repaint, nothing else.
        for name in ["ZoomInButton", "ZoomOutButton", "Div2Button", "x2Button", "FollowButton", "MultiButton", "EraseButton"] {
            let Some(p) = ed.app.root.path_of(name).filter(|p| ed.app.shown(p)) else { continue };
            let (x, y) = centre(&ed, &p);
            click(&mut ed, x, y, name, false);
            click(&mut ed, x, y, name, false);
        }
        // A knob pressed, then double-clicked (reset to its default).
        fn knobs(c: &dreist_gui::Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            if !c.visible || !c.enabled {
                return;
            }
            if c.class == "CtrlKnob" && !c.passive {
                out.push(path.clone());
            }
            for (i, k) in c.children.iter().enumerate() {
                path.push(i);
                knobs(k, path, out);
                path.pop();
            }
        }
        let mut found = Vec::new();
        knobs(&ed.app.root, &mut Vec::new(), &mut found);
        let mut resets = 0;
        for k in found.iter().take(3) {
            let (x, y) = centre(&ed, k);
            click(&mut ed, x, y, "knob", true);
            // Two more clicks at once: one of the presses (the first or,
            // after a slow frame, the second) is a double click.
            let mut ev = Vec::new();
            for _ in 0..2 {
                ev.extend(ed.app.mouse_down(MouseButton::Left));
                ev.extend(ed.app.mouse_up(MouseButton::Left));
            }
            resets += ev.iter().filter(|e| matches!(e, UiEvent::DoubleClicked { .. })).count();
            frame(&mut ed, ev, "knob double click", true);
        }
        assert!(found.is_empty() || resets > 0, "no double click");
        for name in ["MetroButton", "MuteButton"] {
            let Some(p) = ed.app.root.path_of(name).filter(|p| ed.app.shown(p)) else { continue };
            let (x, y) = centre(&ed, &p);
            click(&mut ed, x, y, name, true);
            click(&mut ed, x, y, name, true);
        }
    }
}

#[test]
fn damaged_frames_match_full_renders() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    ed.model.editor_tab = 5;
    ed.sync();
    for scale in [1.0, 2.0] {
        let _ = ed.render(scale);
        for k in 0..4 {
            let mut m = dreist_engine::Meters { master: [0.3 + 0.1 * k as f32, 0.5], ..Default::default() };
            for e in 0..8 {
                m.engine[e] = [0.1 * e as f32 + 0.05 * k as f32, 0.2];
            }
            ed.update_meters(&m);
            assert!(!ed.app.dirty && ed.app.needs_redraw());
            let partial = ed.render_frame(scale).clone();
            let full = ed.render(scale);
            // Shapes crossing a damage edge go through clip masks:
            // only a few anti-aliased edge pixels may differ.
            let px = |d: &[u8]| d.chunks(4).map(|c| [c[0], c[1], c[2]]).collect::<Vec<_>>();
            let (a, b) = (px(partial.data()), px(full.data()));
            let off = a.iter().zip(&b).filter(|(x, y)| x.iter().zip(y.iter()).any(|(p, q)| p.abs_diff(*q) > 1)).count();
            assert!(off * 1000 <= a.len(), "scale {scale} tick {k}: {off} pixels differ");
        }
    }
    // Hover over controls, then over an open menu's items.
    let _ = ed.render(1.0);
    let check = |ed: &mut Editor, what: &str| {
        let partial = ed.render_frame(1.0).clone();
        let full = ed.render(1.0);
        let off = partial.data().chunks(4).zip(full.data().chunks(4)).filter(|(x, y)| x.iter().zip(y.iter()).take(3).any(|(p, q)| p.abs_diff(*q) > 1)).count();
        assert!(off * 1000 <= partial.data().len() / 4, "{what}: {off} pixels differ");
    };
    for (x, y) in [(1160.0, 20.0), (1200.0, 20.0), (1240.0, 47.0), (100.0, 700.0), (300.0, 140.0)] {
        let _ = ed.app.mouse_move(x, y);
        check(&mut ed, "hover");
    }
    if let Some(p) = ed.app.root.path_of("ToolButton") {
        ed.app.open_menu(&p, vec!["One".into(), "Two".into(), "Three".into()], None);
        let _ = ed.render(1.0);
        let m = ed.app.menu.clone().unwrap();
        for i in 0..3 {
            let _ = ed.app.mouse_move(m.x + 5.0, m.y + 9.0 + i as f32 * 18.0);
            check(&mut ed, "menu hover");
        }
        ed.app.menu = None;
    }
    // Playheads on the song and pattern tabs.
    for tab in [2, 0] {
        ed.model.editor_tab = tab;
        ed.sync();
        let _ = ed.render(1.0);
        for k in 0..5u32 {
            ed.set_playback(true, [Some(k); 8], Some(k as f64 * 1.37));
            let partial = ed.render_frame(1.0).clone();
            let full = ed.render(1.0);
            let off = partial.data().chunks(4).zip(full.data().chunks(4)).filter(|(x, y)| x.iter().zip(y.iter()).take(3).any(|(p, q)| p.abs_diff(*q) > 1)).count();
            assert!(off * 1000 <= partial.data().len() / 4, "tab {tab} tick {k}: {off} pixels differ");
        }
    }
}

#[test]
fn keyboard_accelerators() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    ed.modals.options.set("RespondToExtendedKeyboard", false);
    let key = |ed: &mut Editor, k: &str, cmd: bool, shift: bool| {
        ed.app.mods.cmd = cmd;
        ed.app.mods.shift = shift;
        for ev in ed.app.shortcut(k) {
            ed.handle(&ev);
        }
        ed.app.mods = Default::default();
    };
    let plays = |ed: &mut Editor| ed.outbox.drain(..).filter_map(|c| if let Command::Play(on) = c { Some(on) } else { None }).collect::<Vec<_>>();
    // A plugin without "extended keyboard": Space is not a shortcut.
    key(&mut ed, " ", false, false);
    assert!(plays(&mut ed).is_empty());
    // The standalone's menu bar: Space toggles Play.
    ed.menu_bar = true;
    key(&mut ed, " ", false, false);
    assert_eq!(plays(&mut ed), vec![true]);
    assert!(ed.model.playing);
    key(&mut ed, " ", false, false);
    assert_eq!(plays(&mut ed), vec![false]);
    // Number keys switch panels; M toggles the metronome.
    key(&mut ed, "8", false, false);
    assert_eq!(ed.model.editor_tab, 2);
    key(&mut ed, "3", false, false);
    assert_eq!(ed.model.editor_tab, 0);
    key(&mut ed, "m", false, false);
    assert!(ed.outbox.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::TOGGLE_METRONOME && m.value[0] == 1.0)));
    // Menu bar items run regardless of the keyboard options.
    ed.menu_bar = false;
    ed.menu_command(0x1b);
    assert_eq!(plays(&mut ed), vec![true]);
    let (app, menus) = ed.menu_bar_items();
    assert!(app.iter().any(|i| i.title == "Audio Settings..."));
    assert_eq!(menus.iter().map(|m| m.0.as_str()).collect::<Vec<_>>(), ["File", "Edit", "Browser", "Transport", "View"]);
    assert!(menus[0].1.iter().any(|i| i.title == "Open Others..." && i.submenu.iter().any(|s| s.title == "Open Pattern As MIDI")));
    // Cmd+Z runs the header's Undo (nothing to undo: no change).
    let doc = ed.model.doc.clone();
    key(&mut ed, "z", true, false);
    assert_eq!(ed.model.doc, doc);
}

/// File > New Preset: straight to a new document when nothing is unsaved;
/// otherwise Save / Don't Save / Cancel first.
#[test]
fn new_preset_asks_to_save_unsaved_changes() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let (_, menus) = ed.menu_bar_items();
    let new = &menus[0].1[0];
    assert_eq!((new.title.as_str(), new.key.as_str(), new.cmd, new.shift), ("New Preset", "n", true, false));
    let marked = |ed: &Editor| ed.model.doc.attr("NewPresetTest").is_some();
    let edit = |ed: &mut Editor| {
        ed.model.doc.set("NewPresetTest", 1);
        ed.history.mark_modified();
    };
    let answer = |ed: &mut Editor, index: usize| {
        let m = ed.app.menu.take().expect("the question");
        assert_eq!(m.items, unsaved::items());
        ed.handle(&UiEvent::MenuSelected { anchor: m.anchor, name: "LoadButton".into(), index });
    };
    // Nothing unsaved: no question.
    ed.model.doc.set("NewPresetTest", 1);
    ed.menu_command(accel::NEW_PRESET_ID as isize);
    assert!(ed.app.menu.is_none());
    assert!(!marked(&ed));
    // Cancel keeps the preset.
    edit(&mut ed);
    ed.menu_command(accel::NEW_PRESET_ID as isize);
    answer(&mut ed, 4);
    assert!(marked(&ed) && ed.history.is_modified());
    // Don't Save.
    ed.menu_command(accel::NEW_PRESET_ID as isize);
    answer(&mut ed, 3);
    assert!(!marked(&ed) && !ed.history.is_modified());
    // Save: a cancelled dialog cancels, else saved first.
    edit(&mut ed);
    ed.dialogs = Some(Box::new(|_| None));
    ed.menu_command(accel::NEW_PRESET_ID as isize);
    answer(&mut ed, 2);
    assert!(marked(&ed) && ed.history.is_modified());
    let dir = std::env::temp_dir().join(format!("dreist-new-preset-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("Saved");
    let f2 = file.clone();
    ed.dialogs = Some(Box::new(move |_| Some(f2.clone())));
    key_cmd_n(&mut ed);
    answer(&mut ed, 2);
    let saved = file.with_extension(dreist_formats::profile::get().save.project);
    assert!(saved.is_file());
    assert!(!marked(&ed) && !ed.history.is_modified() && ed.project_path.is_none());
    // Saving leaves nothing unsaved.
    edit(&mut ed);
    ed.accelerator_message(0x174);
    assert!(!ed.history.is_modified());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Cmd+N, as the keyboard sends it.
fn key_cmd_n(ed: &mut Editor) {
    ed.app.mods.cmd = true;
    for ev in ed.app.shortcut("n") {
        ed.handle(&ev);
    }
    ed.app.mods = Default::default();
}

#[test]
fn pattern_select_copy_paste() {
    let mut ed = synthetic_pattern_editor();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    let on = |ed: &Editor| -> Vec<(usize, usize)> {
        let pat = ed.model.pattern(e, cur);
        (0..16).flat_map(|t| (0..pat.steps as usize).map(move |s| (t, s))).filter(|&(t, s)| pat.tracks[t].steps[s].on).collect()
    };
    let before = on(&ed);
    assert!(!before.is_empty());
    let key = |ed: &mut Editor, k: &str, cmd: bool| {
        ed.app.mods.cmd = cmd;
        for ev in ed.app.shortcut(k) {
            ed.handle(&ev);
        }
        ed.app.mods.cmd = false;
    };
    key(&mut ed, "a", true);
    key(&mut ed, "x", true);
    assert!(on(&ed).is_empty(), "cut removes the steps");
    ed.model.pad[e] = 0;
    key(&mut ed, "v", true);
    let after = on(&ed);
    // Pasted relative to the top track, so the same set when the
    // selection started at track 0 / step 0.
    let (t0, s0) = (before.iter().map(|x| x.0).min().unwrap(), before.iter().map(|x| x.1).min().unwrap());
    let expect: Vec<(usize, usize)> = before.iter().map(|&(t, s)| (t - t0, s - s0)).collect();
    assert_eq!(after, expect);
    key(&mut ed, "right", false);
    assert_eq!(on(&ed).len(), after.len());
}

#[test]
fn pattern_track_level_knob_sets_the_pad_gain() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    let rows = ed.app.root.path_of("ControlsScrollView").unwrap();
    // The third track row's knob.
    let mut found = Vec::new();
    fn walk(c: &dreist_gui::Ctrl, p: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.name == "PadLevel" {
            out.push(p.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            p.push(i);
            walk(k, p, out);
            p.pop();
        }
    }
    walk(ed.app.ctrl(&rows).unwrap(), &mut Vec::new(), &mut found);
    let knob = [rows.clone(), found[2].clone()].concat();
    ed.take_commands();
    ed.handle(&UiEvent::ValueChanged { path: knob, name: "PadLevel".into(), id: 0, value: 0.4 });
    let e = ed.model.engine;
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SET_PAD_PARAMETER && m.index[..2] == [e as i32, 2] && m.value[0] == 0.4)), "{cmds:?}");
    assert!((ed.model.pad_gain(e, 2) - 0.4).abs() < 1e-6);
}

#[test]
fn pattern_track_name_tab_previews_at_the_press_velocity() {
    use dreist_gui::app::MouseKind;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.sync();
    let e = ed.model.engine;
    let rows = ed.app.root.path_of("ControlsScrollView").unwrap();
    // A row's child path, the row's track and its audition zones from the
    // laid-out children (`TrackDivider`, the `SelectArea` label, the knob).
    let parts = |ed: &Editor, r: usize| -> (Vec<usize>, usize, Vec<usize>, Vec<usize>, crate::pattern::AuditionZones) {
        let mut row = rows.clone();
        row.push(r);
        let c = ed.app.ctrl(&row).unwrap();
        let pos = |n: &str| c.children.iter().position(|k| k.name == n).unwrap();
        let mut divider = row.clone();
        divider.push(pos("TrackDivider"));
        let mut sa = row.clone();
        sa.push(pos("SelectArea"));
        let divider_x = ed.app.ctrl(&divider).unwrap().rect.x as f32;
        let label_left = ed.app.ctrl(&sa).unwrap().rect.x as f32;
        let wheel = c.children[pos("PadLevel")].rect.x as f32;
        let zones = crate::pattern::AuditionZones { tab_left: 0.0, divider: divider_x, safety: wheel - crate::pattern::AUDITION_BUFFER };
        assert_eq!(zones, crate::pattern::audition_zones(Some(label_left), wheel), "the hit test uses the drawn layout");
        (row, c.attr("track").unwrap().parse::<usize>().unwrap(), divider, sa, zones)
    };
    let (row, track, divider, sa, zones) = parts(&ed, 0);
    // The divider sits in the left margin before the label's text.
    let label_left = ed.app.ctrl(&sa).unwrap().rect.x as f32;
    assert!(zones.divider > zones.tab_left, "the silent zone is not empty: {zones:?}");
    assert!(zones.divider < label_left, "the divider stays left of the text: {} vs {label_left}", zones.divider);
    assert!(zones.divider + crate::pattern::DIVIDER_INSET <= label_left, "the 2 px inset is out of the silent zone");
    assert!(zones.active_width() > 0.0, "the row has a preview zone: {zones:?}");
    let mouse = |ed: &mut Editor, path: &[usize], overload: &str, kind: MouseKind, x: f32| ed.handle(&UiEvent::Mouse { path: path.to_vec(), overload: overload.into(), kind, x, y: 1.0 });
    let hits = |ed: &mut Editor| -> Vec<(usize, usize, u32)> {
        ed.take_commands()
            .into_iter()
            .filter_map(|c| match c {
                Command::PadHit { engine, pad, velocity } => Some((engine, pad, velocity)),
                _ => None,
            })
            .collect()
    };
    let releases = |ed: &mut Editor, pad: usize| -> usize { ed.take_commands().into_iter().filter(|c| matches!(c, Command::PadRelease { engine, pad: p } if *engine == e && *p == pad)).count() };
    // `x` is local to the control at `path`; `row_x` is the row's x.
    let local = |ed: &Editor, path: &[usize], row_x: f32| row_x - ed.app.ctrl(path).unwrap().rect.x as f32;
    // The silent zone selects the row's pad and previews nothing, on the
    // press and on the release.
    ed.model.pad[e] = (track + 1) % 64;
    ed.take_commands();
    mouse(&mut ed, &row, "TrackHeader", MouseKind::Down, zones.divider - 1.0);
    assert!(hits(&mut ed).is_empty());
    assert_eq!(ed.model.pad[e], track);
    // Holding from the silent margin and dragging into the active zone
    // stays silent too.
    mouse(&mut ed, &row, "TrackHeader", MouseKind::Drag, (zones.divider + zones.safety) * 0.5);
    assert!(hits(&mut ed).is_empty());
    mouse(&mut ed, &row, "TrackHeader", MouseKind::Up, zones.divider - 1.0);
    assert!(ed.take_commands().is_empty());
    // The active zone: 1 at its left edge (the divider itself), 64 in the
    // middle, 127 at its right edge; the pad is released once.
    for (row_x, path, velocity) in [(zones.divider, &divider, 1u32), ((zones.divider + zones.safety) * 0.5, &sa, 64), (zones.safety, &sa, 127)] {
        ed.take_commands();
        let x = local(&ed, path, row_x);
        mouse(&mut ed, path, if path == &divider { "TrackDivider" } else { "TrackSelectArea" }, MouseKind::Down, x);
        assert_eq!(hits(&mut ed), vec![(e, track, velocity)]);
        mouse(&mut ed, path, if path == &divider { "TrackDivider" } else { "TrackSelectArea" }, MouseKind::Up, x);
        assert_eq!(releases(&mut ed, track), 1);
    }
    // The safety buffer before `PadLevel` never previews.
    ed.take_commands();
    let x = local(&ed, &sa, zones.safety + 1.0);
    mouse(&mut ed, &sa, "TrackSelectArea", MouseKind::Down, x);
    assert!(hits(&mut ed).is_empty());
    mouse(&mut ed, &sa, "TrackSelectArea", MouseKind::Up, x);
    ed.take_commands();
    // A drag after the press does not re-trigger.
    let x = local(&ed, &sa, zones.safety);
    mouse(&mut ed, &sa, "TrackSelectArea", MouseKind::Down, x);
    ed.take_commands();
    for row_x in [zones.divider + 8.0, zones.safety - 1.0, zones.divider, zones.safety] {
        let x = local(&ed, &sa, row_x);
        mouse(&mut ed, &sa, "TrackSelectArea", MouseKind::Drag, x);
        assert!(hits(&mut ed).is_empty(), "a drag does not re-trigger");
    }
    // Releasing outside the tab still sends the one release, and a second
    // release sends nothing.
    let outside = ed.app.ctrl(&sa).unwrap().rect.w as f32 + 2.0;
    mouse(&mut ed, &sa, "TrackSelectArea", MouseKind::Up, outside);
    assert_eq!(releases(&mut ed, track), 1);
    mouse(&mut ed, &sa, "TrackSelectArea", MouseKind::Up, outside);
    assert!(ed.take_commands().is_empty());
    // The auditioned pad is the clicked row's, not the selected one.
    let (row1, track1, divider1, _, zones1) = parts(&ed, 1);
    assert_ne!(track1, track);
    ed.model.pad[e] = track;
    ed.take_commands();
    mouse(&mut ed, &row1, "TrackHeader", MouseKind::Down, zones1.divider - 1.0);
    assert!(hits(&mut ed).is_empty());
    assert_eq!(ed.model.pad[e], track1, "the silent zone selects the clicked row");
    assert_eq!(ed.app.ctrl(&divider1).unwrap().rect.x as f32, zones1.divider);
    ed.model.pad[e] = track;
    mouse(&mut ed, &divider1, "TrackDivider", MouseKind::Down, 0.0);
    assert_eq!(hits(&mut ed), vec![(e, track1, 1)]);
    mouse(&mut ed, &divider1, "TrackDivider", MouseKind::Up, 0.0);
    assert_eq!(releases(&mut ed, track1), 1);
    // Real pointer routing: a click in the row's leading margin reaches the
    // row, the divider and the label their own controls.
    use dreist_gui::app::MouseButton;
    let click = |ed: &mut Editor, x: f32, y: f32| {
        for ev in ed.app.mouse_move(x, y) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_down(MouseButton::Left) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_up(MouseButton::Left) {
            ed.handle(&ev);
        }
    };
    let (ox, oy) = ed.app.origin(&row);
    ed.model.pad[e] = (track + 1) % 64;
    ed.take_commands();
    click(&mut ed, ox as f32 + 2.0, oy as f32 + 1.0);
    assert!(hits(&mut ed).is_empty(), "the leading margin stays silent");
    assert_eq!(ed.model.pad[e], track);
    click(&mut ed, ox as f32 + zones.divider + 0.5, oy as f32 + 1.0);
    let at_divider = hits(&mut ed);
    assert_eq!(at_divider.len(), 1, "a press on the divider previews once");
    assert_eq!(at_divider[0].0, e);
    assert_eq!(at_divider[0].1, track);
    assert!(at_divider[0].2 <= 2, "the divider is the active zone's left edge: {at_divider:?}");
    let (sx, sy) = ed.app.origin(&sa);
    click(&mut ed, sx as f32 + (zones.divider + zones.safety) * 0.5 - label_left, sy as f32 + 1.0);
    assert_eq!(hits(&mut ed), vec![(e, track, 64)]);
}

#[test]
fn pattern_track_silent_zone_hover_cue() {
    use dreist_gui::app::MouseButton;
    use dreist_gui::cursor::Cursor;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.sync();
    let e = ed.model.engine;
    let rows = ed.app.root.path_of("ControlsScrollView").unwrap();
    let row_path = |r: usize| {
        let mut p = rows.clone();
        p.push(r);
        p
    };
    let (row0, row1) = (row_path(0), row_path(1));
    // A row header's root origin, divider x, label x, safety edge, size and
    // track (the same values the hit test uses).
    let geom = |ed: &Editor, row: &[usize]| -> (f32, f32, f32, f32, f32, i32, i32, usize) {
        let c = ed.app.ctrl(row).unwrap();
        let (ox, oy) = ed.app.origin(row);
        let rect = |n: &str| c.children.iter().find(|k| k.name == n).unwrap().rect;
        let divider = rect("TrackDivider").x as f32;
        let label = rect("SelectArea").x as f32;
        let knob = rect("PadLevel").x as f32;
        (ox as f32, oy as f32, divider, label, knob - crate::pattern::AUDITION_BUFFER, c.rect.w, c.rect.h, c.attr("track").unwrap().parse().unwrap())
    };
    let track0 = ed.app.ctrl(&row0).unwrap().attr("track").unwrap().parse::<usize>().unwrap();
    // Row 0 already selected, so a silent press leaves the row's fill alone.
    ed.model.pad[e] = track0;
    ed.sync();
    let (ox0, oy0, divider0, label0, safety0, rw0, rh0, _) = geom(&ed, &row0);
    let (ox1, oy1, divider1, _, _, _, rh1, _) = geom(&ed, &row1);
    assert!(divider0 > 0.0 && divider0 < label0, "the divider is left of the label");
    assert!(ox1 == ox0 && oy1 > oy0, "row 1 is below row 0");
    let move_to = |ed: &mut Editor, x: f32, y: f32| {
        for ev in ed.app.mouse_move(x, y) {
            ed.handle(&ev);
        }
    };
    let press = |ed: &mut Editor| {
        for ev in ed.app.mouse_down(MouseButton::Left) {
            ed.handle(&ev);
        }
    };
    let release = |ed: &mut Editor| {
        for ev in ed.app.mouse_up(MouseButton::Left) {
            ed.handle(&ev);
        }
    };
    // Differing pixels between two frames: count and bounding box.
    let changed = |a: &dreist_gui::tiny_skia::Pixmap, b: &dreist_gui::tiny_skia::Pixmap| -> (usize, i32, i32, i32, i32) {
        let w = a.width() as i32;
        let (mut n, mut x0, mut y0, mut x1, mut y1) = (0usize, i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for (i, (p, q)) in a.data().chunks(4).zip(b.data().chunks(4)).enumerate() {
            if p.iter().zip(q).take(3).any(|(u, v)| u.abs_diff(*v) > 1) {
                n += 1;
                let (x, y) = (i as i32 % w, i as i32 / w);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
        (n, x0, y0, x1, y1)
    };
    // The cue's expected rectangle on a row: the silent zone up to the
    // divider plus the divider line.
    let in_cue = |d: (usize, i32, i32, i32, i32), ox: f32, oy: f32, divider: f32, rh: i32| {
        d.1 >= ox as i32 && d.3 <= (ox + divider + crate::pattern::DIVIDER_W as f32) as i32 && d.2 >= oy as i32 && d.4 < oy as i32 + rh
    };
    let partial_matches_full = |ed: &mut Editor| -> (bool, dreist_gui::tiny_skia::Pixmap) {
        let partial = ed.render_frame(1.0).clone();
        let full = ed.render(1.0);
        (changed(&partial, &full).0 <= 4, full)
    };

    let rest = ed.render(1.0);
    // Hovering the silent margin: the pointer hand and a tint confined to
    // that row's silent zone; the partial repaint matches the full frame.
    move_to(&mut ed, ox0 + 2.0, oy0 + 1.0);
    assert_eq!(ed.app.cursor, Cursor::Hand, "the silent margin is the pointer hand");
    let (ok, full) = partial_matches_full(&mut ed);
    assert!(ok, "the hover repaint of the silent zone matches a full frame");
    let d = changed(&rest, &full);
    assert!(d.0 > 0 && in_cue(d, ox0, oy0, divider0, rh0), "the hover tints only the silent zone: {d:?}");
    // Hovering the arrow strip keeps the cue (the strip is inside the
    // silent zone) and the disclosure button still owns its click.
    move_to(&mut ed, ox0 + 10.0, oy0 + 2.0);
    assert_eq!(ed.app.cursor, Cursor::Hand);
    let (ok, full) = partial_matches_full(&mut ed);
    assert!(ok);
    let d = changed(&rest, &full);
    assert!(d.0 > 0 && in_cue(d, ox0, oy0, divider0, rh0), "the arrow strip is in the silent zone: {d:?}");
    // Moving into the active zone clears the tint at once; its cursor is
    // the editor's existing horizontal-resize one.
    move_to(&mut ed, ox0 + label0 + 5.0, oy0 + rh0 as f32 * 0.5);
    assert_eq!(ed.app.cursor, Cursor::LeftRight, "the active zone has the horizontal cursor");
    let (ok, full) = partial_matches_full(&mut ed);
    assert!(ok);
    assert!(changed(&rest, &full).0 <= 4, "moving into the active zone clears the tint");
    // Only the hovered row is tinted: hovering row 1 leaves row 0 at rest.
    move_to(&mut ed, ox1 + 2.0, oy1 + 1.0);
    assert_eq!(ed.app.cursor, Cursor::Hand);
    let (ok, full) = partial_matches_full(&mut ed);
    assert!(ok);
    let d = changed(&rest, &full);
    assert!(d.0 > 0 && in_cue(d, ox1, oy1, divider1, rh1), "only the hovered row is tinted: {d:?}");
    // The right safety buffer and the pad level knob keep the arrow and
    // show no tint.
    move_to(&mut ed, ox0 + safety0 + 1.0, oy0 + 1.0);
    assert_eq!(ed.app.cursor, Cursor::Arrow, "the safety buffer keeps the arrow");
    let full = ed.render(1.0);
    assert!(changed(&rest, &full).0 <= 4, "the safety buffer shows no tint");
    move_to(&mut ed, ox0 + 114.0, oy0 + rh0 as f32 * 0.5);
    assert_eq!(ed.app.cursor, Cursor::Arrow, "the pad level knob keeps the arrow");
    let full = ed.render(1.0);
    assert!(changed(&rest, &full).0 <= 4, "the pad level knob shows no tint");
    // A drag that starts in the silent zone keeps the tint visible across
    // the active zone, capped at the divider, and previews/re-triggers
    // nothing; the release clears it.
    ed.take_commands();
    move_to(&mut ed, ox0 + 2.0, oy0 + 1.0);
    press(&mut ed);
    assert!(ed.take_commands().is_empty(), "the silent press stays silent");
    assert_eq!(ed.model.pad[e], track0);
    assert_eq!(ed.app.cursor, Cursor::Hand);
    let held = ed.render(1.0);
    let d = changed(&rest, &held);
    assert!(d.0 > 0 && in_cue(d, ox0, oy0, divider0, rh0), "the held press keeps the tint: {d:?}");
    move_to(&mut ed, ox0 + label0 + 12.0, oy0 + rh0 as f32 * 0.5);
    assert!(ed.take_commands().is_empty(), "dragging into the active zone does not preview");
    let (ok, full) = partial_matches_full(&mut ed);
    assert!(ok);
    let d = changed(&rest, &full);
    assert!(d.0 > 0 && in_cue(d, ox0, oy0, divider0, rh0), "the tint stays capped at the divider: {d:?}");
    release(&mut ed);
    assert!(ed.take_commands().is_empty(), "the silent drag's release stays silent");
    let full = ed.render(1.0);
    assert!(changed(&rest, &full).0 <= 4, "the tint clears on release in the active zone");
    // A drag that started in the active zone does not tint the silent zone
    // when it crosses it; the release there settles the hover cue.
    ed.take_commands();
    move_to(&mut ed, ox0 + label0 + 12.0, oy0 + rh0 as f32 * 0.5);
    press(&mut ed);
    assert!(!ed.take_commands().is_empty(), "an active press previews");
    move_to(&mut ed, ox0 + 3.0, oy0 + rh0 as f32 * 0.5);
    let full = ed.render(1.0);
    assert!(changed(&rest, &full).0 <= 4, "an active drag does not tint the silent zone");
    release(&mut ed);
    ed.take_commands();
    let full = ed.render(1.0);
    let d = changed(&rest, &full);
    assert!(d.0 > 0 && in_cue(d, ox0, oy0, divider0, rh0), "the release over the silent zone shows the hover cue: {d:?}");
    // Leaving the row to the pattern grid clears the cue.
    move_to(&mut ed, ox0 + 2.0, oy0 + 1.0);
    assert_eq!(ed.app.cursor, Cursor::Hand);
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let (gx, gy) = ed.app.origin(&grid);
    move_to(&mut ed, gx as f32 + 20.0, gy as f32 + 8.0);
    let full = ed.render(1.0);
    assert!(changed(&rest, &full).0 <= 4, "leaving the row clears the cue");
    assert_ne!(ed.app.cursor, Cursor::Hand);
    // A move whose hover events are not delivered still clears the cue at
    // the next frame (the pointer reconciliation).
    move_to(&mut ed, ox0 + 2.0, oy0 + 1.0);
    assert_eq!(ed.app.cursor, Cursor::Hand);
    let _ = ed.app.mouse_move(ox0 + label0 + 5.0, oy0 + rh0 as f32 * 0.5);
    let (ok, full) = partial_matches_full(&mut ed);
    assert!(ok, "the frame reconciliation repaints the cleared cue");
    assert!(changed(&rest, &full).0 <= 4, "the stale cue is cleared");
    // At rest again, the header is unchanged.
    move_to(&mut ed, gx as f32 + 20.0, gy as f32 + 8.0);
    let full = ed.render(1.0);
    assert!(changed(&rest, &full).0 <= 4, "the header returns to its at-rest look");
    let _ = rw0;
}

#[test]
fn pattern_track_colour_label_tints_the_whole_row_and_header() {
    use dreist_gui::app::{MouseKind, UiEvent};
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    // All 64 pads: the track rows scroll, so a colour must follow the
    // logical track when its visible row changes.
    ed.model.bank = 4;
    ed.sync();
    let e = ed.model.engine;
    let pad_before = ed.model.pad[e];
    let rows = ed.app.root.path_of("ControlsScrollView").unwrap();
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let row_at = |r: usize| -> Vec<usize> {
        let mut p = rows.clone();
        p.push(r);
        p
    };
    let (row0, row1) = (row_at(0), row_at(1));
    let select_area = |ed: &Editor, row: &[usize]| -> Vec<usize> {
        let rel = ed.app.ctrl(row).unwrap().path_of("SelectArea").unwrap();
        [row.to_vec(), rel].concat()
    };
    let sa1 = select_area(&ed, &row1);
    let track0 = ed.app.ctrl(&row0).unwrap().attr("track").unwrap().parse::<usize>().unwrap();
    let track1 = ed.app.ctrl(&row1).unwrap().attr("track").unwrap().parse::<usize>().unwrap();
    assert_ne!(track0, track1);
    assert_eq!(ed.model.pad_node(e, track1).and_then(|n| n.attr("PadColour")), None);
    let geometry = |ed: &Editor| -> Vec<(String, i32, i32, i32, i32)> {
        let mut v = Vec::new();
        for (name, p) in [("rows", rows.clone()), ("grid", grid.clone()), ("row0", row0.clone()), ("row1", row1.clone())] {
            let c = ed.app.ctrl(&p).unwrap();
            let (x, y) = ed.app.origin(&p);
            v.push((name.to_string(), x, y, c.rect.w, c.rect.h));
            if name.starts_with("row") {
                for k in &c.children {
                    v.push((format!("{name}/{}", k.name), x + k.rect.x, y + k.rect.y, k.rect.w, k.rect.h));
                }
            }
        }
        v
    };
    let layout_sig = |ed: &Editor| format!("{:?}", ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap());
    let geom_before = geometry(&ed);
    let lay_before = layout_sig(&ed);
    let base = ed.render(1.0);
    let changed = |a: &dreist_gui::tiny_skia::Pixmap, b: &dreist_gui::tiny_skia::Pixmap| -> usize {
        a.data().chunks(4).zip(b.data().chunks(4)).filter(|(p, q)| p.iter().zip(q.iter()).take(3).any(|(u, v)| u.abs_diff(*v) > 1)).count()
    };
    let pick_menu = |ed: &mut Editor, area: &[usize], label: &str| {
        ed.handle(&UiEvent::Mouse { path: area.to_vec(), overload: "TrackSelectArea".into(), kind: MouseKind::RightDown, x: 5.0, y: 5.0 });
        let items = ed.app.menu.as_ref().expect("track menu").items.clone();
        let i = items.iter().position(|s| s == label).unwrap_or_else(|| panic!("{label} in {items:?}"));
        ed.handle(&UiEvent::MenuSelected { anchor: area.to_vec(), name: "SelectArea".into(), index: i });
    };
    // Pick the blue label (#0080ff) through the real track menu.
    pick_menu(&mut ed, &sa1, "Set colour label... ▸");
    ed.handle(&UiEvent::MenuSelected { anchor: sa1.clone(), name: "SelectArea".into(), index: 8 });
    // The app consumes the menu on the click; the direct event above leaves
    // it open, so close it before rendering the frame.
    ed.app.menu = None;
    assert_eq!(ed.model.pad_node(e, track1).and_then(|n| n.attr("PadColour")), Some("0, 128, 255, 255"));
    assert_eq!(ed.model.pad_node(e, track0).and_then(|n| n.attr("PadColour")), None, "the action targets the right-clicked row's track");
    assert_eq!(geometry(&ed), geom_before, "the colour changes no geometry");
    assert_eq!(layout_sig(&ed), lay_before, "the colour changes no grid layout");
    // The update repaints immediately: the partial frame matches a full one.
    let partial = ed.render_frame(1.0).clone();
    let full = ed.render(1.0);
    assert!(changed(&partial, &full) <= 4, "the colour repaint is complete");
    let px = |pm: &dreist_gui::tiny_skia::Pixmap, x: f32, y: f32| pm.pixel(x as u32, y as u32).unwrap();
    let (ox0, oy0) = ed.app.origin(&row0);
    let (ox1, oy1) = ed.app.origin(&row1);
    let (gx, gy) = ed.app.origin(&grid);
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let cell = |track: usize, step: usize| -> (f32, f32) { (gx as f32 + lay.step_x(step) + lay.step_w * 0.5, gy as f32 + lay.row_y(lay.row_of(track)) + lay.row_h * 0.5) };
    let (hx, hy) = (ox1 as f32 + 2.0, oy1 as f32 + 2.0);
    let (gx1, gy1) = cell(track1, 1);
    let (gx0, gy0) = cell(track0, 1);
    assert_ne!(px(&base, hx, hy), px(&full, hx, hy), "the header row is tinted");
    assert_ne!(px(&base, gx1, gy1), px(&full, gx1, gy1), "the grid lane is tinted");
    assert_eq!(px(&base, ox0 as f32 + 2.0, oy0 as f32 + 2.0), px(&full, ox0 as f32 + 2.0, oy0 as f32 + 2.0), "the uncoloured row's header is unchanged");
    assert_eq!(px(&base, gx0, gy0), px(&full, gx0, gy0), "the uncoloured row's lane is unchanged");
    // The shared bottom rule must also contrast with the tinted row.
    let w = base.width() as i32;
    let (rw1, rh1) = (ed.app.ctrl(&row1).unwrap().rect.w, ed.app.ctrl(&row1).unwrap().rect.h);
    let gw = ed.app.ctrl(&grid).unwrap().rect.w;
    let grid_row1 = gy + lay.row_y(lay.row_of(track1)) as i32;
    let mut outside = 0usize;
    let view = ed.app.abs_rect(&rows);
    for (i, (p, q)) in base.data().chunks(4).zip(full.data().chunks(4)).enumerate() {
        if !p.iter().zip(q).take(3).any(|(u, v)| u.abs_diff(*v) > 1) {
            continue;
        }
        let (x, y) = (i as i32 % w, i as i32 / w);
        let in_header = x >= ox1 && x < ox1 + rw1 && y >= oy1 && y < oy1 + rh1;
        let in_lane = x >= gx && x < gx + gw && y >= grid_row1 && y <= grid_row1 + lay.row_h as i32;
        let in_view = x >= view.x && x < gx + gw && y >= view.y && y < view.y + view.h;
        if in_view && !in_header && !in_lane {
            outside += 1;
        }
    }
    assert_eq!(outside, 0, "the tint stays inside the coloured row's header and lane (columns {gx}+{gw})");
    // Both rows show distinct grid lines and a wider fourth-step accent.
    let line_x = |step: usize| gx as f32 + lay.step_x(step).round();
    let (beat_x, step_x) = (line_x(4), line_x(5));
    let y1 = grid_row1 as f32 + lay.row_h * 0.5;
    assert_ne!(px(&base, beat_x, y1), px(&full, beat_x, y1), "the labelled row's beat accent is redrawn");
    assert_ne!(px(&base, step_x, y1), px(&full, step_x, y1), "the labelled row's step separator is redrawn");
    assert_ne!(px(&full, beat_x, y1), px(&full, step_x, y1), "the beat accent differs from an ordinary separator");
    let y0 = gy as f32 + lay.row_y(lay.row_of(track0)) + lay.row_h * 0.5;
    for y in [y0, y1] {
        let ordinary = px(&full, step_x, y);
        let accent = px(&full, beat_x, y);
        assert!(ordinary.green() < px(&full, step_x + 3.0, y).green());
        assert!(accent.green() < ordinary.green());
        assert_eq!(px(&full, beat_x + 1.0, y), accent);
        assert_ne!(px(&full, step_x + 1.0, y), ordinary);
    }
    for y in [grid_row1 as f32, grid_row1 as f32 + lay.row_h] {
        let line = px(&full, step_x + 4.0, y);
        for side in [-2.0, 2.0] {
            assert!(line.green() < px(&full, step_x + 4.0, y + side).green());
        }
    }
    // Selection stays distinguishable from the label colour.
    ed.model.pad[e] = track1;
    ed.sync();
    let selected = ed.render(1.0);
    assert_ne!(px(&selected, hx, hy), px(&full, hx, hy), "the selected header still reads as selected");
    assert_ne!(px(&selected, gx1, gy1), px(&full, gx1, gy1), "the selected lane still reads as selected");
    ed.model.pad[e] = pad_before;
    ed.sync();
    // Scrolling moves the logical track to another row without a rebuild;
    // the colour moves with the track, not with a stale row index.
    let before_scroll_row1_track = ed.app.ctrl(&row1).unwrap().attr("track").unwrap().parse::<usize>().unwrap();
    assert_eq!(before_scroll_row1_track, track1);
    ed.model.pattern_view[e].v_scroll = 1;
    ed.model.pattern_view[e].multi_scroll = pattern::MultiScroll::Row { row: 1, inset: 0 };
    ed.sync();
    assert_eq!(ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap().first_row, 1);
    assert_eq!(ed.app.ctrl(&row0).unwrap().attr("track").unwrap().parse::<usize>().unwrap(), track1, "the track moved up to row 0");
    let scrolled = ed.render(1.0);
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let scrolled_cell = |row: usize| -> (f32, f32) { (gx as f32 + lay.step_x(1) + lay.step_w * 0.5, gy as f32 + lay.row_y(row) + lay.row_h * 0.5) };
    let (sx0, sy0) = scrolled_cell(0);
    let (sx1, sy1) = scrolled_cell(1);
    assert_ne!(px(&base, sx0, sy0), px(&scrolled, sx0, sy0), "the colour follows the track to its new row");
    assert_eq!(px(&base, sx1, sy1), px(&scrolled, sx1, sy1), "the old row is uncoloured again");
    // Clear the label: the stock row appearance returns.
    ed.model.pattern_view[e].v_scroll = 0;
    ed.model.pattern_view[e].multi_scroll = pattern::MultiScroll::Top;
    ed.sync();
    assert_eq!(ed.app.ctrl(&row1).unwrap().attr("track").unwrap().parse::<usize>().unwrap(), track1);
    pick_menu(&mut ed, &sa1, "Set colour label... ▸");
    ed.handle(&UiEvent::MenuSelected { anchor: sa1.clone(), name: "SelectArea".into(), index: 0 });
    ed.app.menu = None;
    assert_eq!(ed.model.pad_node(e, track1).and_then(|n| n.attr("PadColour")), None, "the transparent cell clears the label");
    let cleared = ed.render(1.0);
    assert_eq!(changed(&base, &cleared), 0, "clearing the label restores the stock row");
}

#[test]
fn knob_double_click_resets() {
    use dreist_engine::binding::id;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let dbl = |ed: &mut Editor, path: Vec<usize>, name: &str| {
        ed.take_commands();
        ed.handle(&UiEvent::DoubleClicked { path, name: name.into() });
        ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { Some(m) } else { None }).collect::<Vec<_>>()
    };
    // Layer cutoff → 1.0 (base value even with a transmod source shown).
    ed.model.source = 3;
    let cutoff = ed.app.root.path_of("Cutoff").unwrap();
    let m = dbl(&mut ed, cutoff, "Cutoff");
    let cut = dreist_formats::LayerParam::FilterCutoff as u8 as f32;
    assert!(m.iter().any(|m| m.kind == id::SET_LAYER_PARAMETER && m.value[..3] == [cut, 1.0, 0.0]), "{m:?}");
    assert_eq!(ed.model.source, 3);
    // A mixer strip's pan → 0.5.
    ed.model.editor_tab = 4;
    ed.sync();
    let pan = ed.app.root.path_of("PanKnob").unwrap();
    let m = dbl(&mut ed, pan, "PanKnob");
    assert!(m.iter().any(|m| m.value[0] == 0.5 || (m.kind == id::SET_LAYER_PARAMETER && m.value[1] == 0.5)), "{m:?}");
    // Off: a typed edit instead.
    let mut o = options::Options::load();
    o.set("DoubleClickResets", false);
    o.save();
    let cutoff = ed.app.root.path_of("Cutoff").unwrap();
    assert!(dbl(&mut ed, cutoff, "Cutoff").is_empty());
    assert!(ed.app.root.path_of(KNOB_EDIT).is_some());
}

#[test]
fn hovering_a_modulated_layer_knob_outlines_its_sources() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let e = ed.model.engine;
    let (pad, l) = (ed.model.pad[e], ed.model.layer[e]);
    let key = dreist_engine::engine::doc::attr_name(dreist_formats::LayerParam::FilterCutoff.name(), 3).unwrap();
    let layer = ed.model.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{pad}")).child_mut_or_insert("Layer", &format!("Layer{l}"));
    layer.set(&key, 0.4);
    filter_on(&mut ed);
    let style = |ed: &Editor, n: &str| ed.app.ctrl(&ed.app.root.path_of(n).unwrap()).unwrap().style.clone();
    let knob = ed.app.root.path_of("Cutoff").unwrap();
    let (x, y) = ed.app.origin(&knob);
    for ev in ed.app.mouse_move(x as f32 + 4.0, y as f32 + 4.0) {
        ed.handle(&ev);
    }
    assert_eq!(style(&ed, "Src3"), "TransmodButtonStyleHighlight");
    assert_eq!(style(&ed, "Src4"), "TransmodButtonStyle");
    for ev in ed.app.mouse_move(2.0, 2.0) {
        ed.handle(&ev);
    }
    assert_eq!(style(&ed, "Src3"), "TransmodButtonStyle");
}

#[test]
fn knob_right_click_menu() {
    use dreist_engine::binding::id;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let cutoff = ed.app.root.path_of("Cutoff").unwrap();
    let open = |ed: &mut Editor| {
        ed.handle(&UiEvent::RightClicked { path: cutoff.clone(), name: "Cutoff".into() });
        ed.app.menu.as_ref().map(|m| m.items.clone()).unwrap_or_default()
    };
    let pick = |ed: &mut Editor, index: usize| {
        ed.take_commands();
        ed.handle(&UiEvent::MenuSelected { anchor: cutoff.clone(), name: "Cutoff".into(), index });
        ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { Some(m) } else { None }).collect::<Vec<_>>()
    };
    assert_eq!(open(&mut ed), ["Reset", "Edit", "", "Remove all modulation from this control"]);
    let cut = dreist_formats::LayerParam::FilterCutoff as u8 as f32;
    let m = pick(&mut ed, 0);
    assert!(m.iter().any(|m| m.kind == id::SET_LAYER_PARAMETER && m.value[..3] == [cut, 1.0, 0.0]));
    let m = {
        open(&mut ed);
        pick(&mut ed, 3)
    };
    assert_eq!(m.iter().filter(|m| m.kind == id::SET_LAYER_PARAMETER && m.value[1] == 0.0).count(), 28);
    // Edit: typed in Hz.
    open(&mut ed);
    pick(&mut ed, 1);
    let edit = ed.app.root.path_of(KNOB_EDIT).unwrap();
    assert!(ed.app.ctrl(&edit).unwrap().text.ends_with("Hz"));
    ed.take_commands();
    ed.handle(&UiEvent::TextCommitted { path: edit, name: KNOB_EDIT.into(), text: "440 Hz".into() });
    let v = dreist_formats::params::Curve::Cutoff.from_units(440.0);
    let m: Vec<_> = ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { Some(m) } else { None }).collect();
    assert!(m.iter().any(|m| m.kind == id::SET_LAYER_PARAMETER && m.value[0] == cut && (m.value[1] - v).abs() < 1e-5), "{m:?}");
    assert!(ed.app.root.path_of(KNOB_EDIT).is_none());
}

#[test]
fn pad_bank_menu() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let bank = ed.app.root.path_of("PadBank").unwrap();
    let a = [bank.clone(), vec![0]].concat();
    let b = [bank.clone(), vec![1]].concat();
    let pick = |ed: &mut Editor, at: &Vec<usize>, index: usize| {
        ed.handle(&UiEvent::RightClicked { path: at.clone(), name: "x".into() });
        let items = ed.app.menu.as_ref().unwrap().items.clone();
        ed.handle(&UiEvent::MenuSelected { anchor: at.clone(), name: "x".into(), index });
        items
    };
    let items = pick(&mut ed, &a, 4);
    assert_eq!(items[0], "Cut");
    assert!(items[2].starts_with(dreist_gui::menu::DISABLED));
    let e = ed.model.engine;
    assert!((0..16).all(|q| ed.model.pad_mute(e, q)));
    pick(&mut ed, &a, 9);
    assert!((0..16).all(|q| !ed.model.pad_mute(e, q)));
    // Copy bank A, paste into B.
    let name0 = ed.model.pad_name(e, 0);
    pick(&mut ed, &a, 1);
    pick(&mut ed, &b, 2);
    assert_eq!(ed.model.pad_name(e, 16), name0);
}

#[test]
fn output_selector_route_all_menu() {
    use dreist_engine::binding::id;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    ed.model.editor_tab = 4;
    ed.sync();
    // The first visible OutputCombo of the pad mixer.
    fn find(c: &dreist_gui::Ctrl, path: &mut Vec<usize>) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if (k.visible && k.name == "OutputCombo") || (k.visible && find(k, path)) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut oc = Vec::new();
    assert!(find(&ed.app.root, &mut oc));
    ed.handle(&UiEvent::RightClicked { path: oc.clone(), name: "OutputCombo".into() });
    let items = ed.app.menu.as_ref().unwrap().items.clone();
    ed.take_commands();
    ed.handle(&UiEvent::MenuSelected { anchor: oc, name: "OutputCombo".into(), index: items.len() - 1 });
    let m: Vec<_> = ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { Some(m) } else { None }).collect();
    let kinds: std::collections::BTreeSet<u32> = m.iter().map(|m| m.kind).collect();
    assert!(kinds.len() == 1 && [id::SET_PAD_OUTPUT, id::SET_LAYER_OUTPUT, id::SET_ENGINE_OUTPUT].contains(kinds.iter().next().unwrap()), "{items:?} {kinds:?}");
    assert!(m.iter().enumerate().all(|(i, m)| m.value[0] == (i + 2) as f32));
}

/// Dreist engine names: the engine buttons show each engine's name, cut at
/// the end without "..." to fit, or the number while the name is the
/// default "Engine N"; a rename shows at once.
#[test]
fn engine_buttons_show_the_engine_names() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let base = ed.header.selectors.clone().unwrap();
    let label = |ed: &Editor, e: usize| ed.app.ctrl(&base).unwrap().children[e].find("NameLabel").unwrap().text.clone();
    ed.sync();
    assert_eq!((0..8).map(|e| label(&ed, e)).collect::<Vec<_>>(), ["1", "2", "3", "4", "5", "6", "7", "8"]);
    for (e, n) in ["Rev", "Pops", "Engine 3", "Engine 1", "Whistle", "Supercalifragilistic"].into_iter().enumerate() {
        ed.model.engine_mut(e).set("Name", n);
    }
    ed.sync();
    assert_eq!(label(&ed, 0), "Rev");
    assert_eq!(label(&ed, 1), "Pops");
    // The default name shows the number, another engine's default the name.
    assert_eq!(label(&ed, 2), "3");
    assert!(label(&ed, 3).starts_with("Eng"), "{}", label(&ed, 3));
    for e in [3, 4, 5] {
        let (full, shown) = (ed.model.engine_name(e), label(&ed, e));
        assert!(!shown.contains("...") && full.starts_with(&shown) && !shown.is_empty(), "{full} shows as {shown}");
    }
    let long = label(&ed, 5);
    assert!(long.chars().count() < 20, "a long name is cut: {long}");
    let mut w = |t: &str| {
        let l = ed.app.ctrl(&base).unwrap().children[5].find("NameLabel").unwrap().clone();
        let font = ed.app.skin.styles.font(&l.style);
        (ed.app.fonts.measure(&font, t).0, l.rect.w as f32)
    };
    let (shown_w, room) = w(&long);
    assert!(shown_w <= room, "{long} fits: {shown_w} > {room}");
    let longer: String = "Supercalifragilistic".chars().take(long.chars().count() + 1).collect();
    assert!(w(&longer).0 > room, "only what fits is dropped: {longer} would fit too");
    // The cut keeps at least one character.
    assert_eq!(crate::header::cut_to_width("Wide", 0.0, &mut |t| t.len() as f32), "W");
}

#[test]
fn engine_selector_menu() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    let base = ed.header.selectors.clone().unwrap();
    let sel = |e: usize| {
        let mut p = [base.clone(), vec![e]].concat();
        let s = ed_ctrl_child(&ed, &p, "EngineSelectionButton");
        p.push(s);
        p
    };
    fn ed_ctrl_child(ed: &Editor, p: &[usize], n: &str) -> usize {
        ed.app.ctrl(p).unwrap().children.iter().position(|c| c.name == n).unwrap()
    }
    let s6 = sel(6);
    let s0 = sel(0);
    let pick = |ed: &mut Editor, at: &Vec<usize>, index: usize| {
        ed.handle(&UiEvent::RightClicked { path: at.clone(), name: "EngineSelectionButton".into() });
        let items = ed.app.menu.as_ref().unwrap().items.clone();
        ed.handle(&UiEvent::MenuSelected { anchor: at.clone(), name: "x".into(), index });
        items
    };
    let items = pick(&mut ed, &s6, 3);
    assert_eq!(items[0], "Rename engine");
    assert!(items[4].starts_with(dreist_gui::menu::DISABLED));
    let pads = |ed: &Editor, e: usize| ed.model.engine_node(e).map(|n| n.children.iter().filter(|c| c.class == "Pad").count()).unwrap_or(0);
    let pads6 = pads(&ed, 6);
    assert!(pads6 > 0);
    // Paste engine 7's copy over engine 1.
    pick(&mut ed, &s0, 4);
    assert_eq!(pads(&ed, 0), pads6);
    // Reset engine 1.
    pick(&mut ed, &s0, 10);
    assert!(ed.model.engine_node(0).is_none());
    // Rename.
    pick(&mut ed, &s6, 0);
    let edit = ed.app.root.path_of(ENGINE_NAME_EDIT).unwrap();
    ed.handle(&UiEvent::TextCommitted { path: edit, name: ENGINE_NAME_EDIT.into(), text: "Drums".into() });
    assert_eq!(ed.model.engine_name(6), "Drums");
}

#[test]
fn source_button_menu() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let src = ed.app.root.path_of("Src3").unwrap();
    let pick = |ed: &mut Editor, index: usize, open: bool| {
        if open {
            ed.handle(&UiEvent::RightClicked { path: src.clone(), name: "Src3".into() });
        }
        let items = ed.app.menu.as_ref().unwrap().items.clone();
        ed.handle(&UiEvent::MenuSelected { anchor: src.clone(), name: "Src3".into(), index });
        items
    };
    let items = pick(&mut ed, 0, true);
    assert_eq!(items[2], "Remove all modulation from Dreist");
    assert!(items[0].starts_with(dreist_gui::menu::CHECK));
    let name = dreist_formats::TransmodSource::ALL[3].name();
    assert_eq!(ed.model.doc.bool(&format!("Polar_{name}")), Some(false));
    // Remove all modulation from this source, confirmed.
    let e = ed.model.engine;
    let (pad, l) = (ed.model.pad[e], ed.model.layer[e]);
    let key = dreist_engine::engine::doc::attr_name(dreist_formats::LayerParam::FilterCutoff.name(), 3).unwrap();
    ed.model.layer_mut(e, pad, l).set(&key, 0.5);
    pick(&mut ed, 1, true);
    let confirm = pick(&mut ed, 2, false);
    assert!(confirm[0].starts_with("Are you sure"));
    assert!(ed.model.layer_node(e, pad, l).unwrap().attr(&key).is_none());
}

#[test]
fn effect_panel_cut_copy_paste() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    fn find(c: &dreist_gui::Ctrl, path: &mut Vec<usize>, f: &dyn Fn(&dreist_gui::Ctrl) -> bool) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            if !k.visible {
                continue;
            }
            path.push(i);
            if f(k) || find(k, path, f) {
                return true;
            }
            path.pop();
        }
        false
    }
    for tab in [3, 4, 5] {
        ed.model.editor_tab = tab;
        ed.sync();
        // The mixer's Effects mode shows the selected strip's chain.
        let mut mg = Vec::new();
        if find(&ed.app.root, &mut mg, &|k| k.name == "ModeGroup") {
            mg.push(ed.app.ctrl(&mg).unwrap().children.len() - 1);
            ed.handle(&UiEvent::Clicked { path: mg, name: "x".into(), id: 0, on: true });
            ed.sync();
        }
        let mut panel = Vec::new();
        if !find(&ed.app.root, &mut panel, &|k| k.attr("fxSlot").is_some() && k.attr("fxKind").is_some_and(|v| v != "0")) {
            continue;
        }
        ed.handle(&UiEvent::RightClicked { path: panel.clone(), name: "x".into() });
        let items = ed.app.menu.as_ref().map(|m| m.items.clone()).unwrap_or_default();
        assert_eq!(items[..2], ["Cut".to_string(), "Copy".into()]);
        ed.handle(&UiEvent::MenuSelected { anchor: panel.clone(), name: "x".into(), index: 1 });
        ed.handle(&UiEvent::RightClicked { path: panel.clone(), name: "x".into() });
        let items = ed.app.menu.as_ref().unwrap().items.clone();
        assert_eq!(items[2], "Paste");
        ed.take_commands();
        ed.handle(&UiEvent::MenuSelected { anchor: panel, name: "x".into(), index: 2 });
        assert!(ed.take_commands().iter().any(|c| matches!(c, Command::Rebuild { .. })));
        return;
    }
    panic!("no effect panel found");
}

/// As the original, an effect chain shows six slots: an empty chain six
/// Add buttons, and an effect added from the third one goes into slot 2
/// with the others still empty around it.
#[test]
fn effect_chain_shows_six_slots() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 3;
    ed.sync();
    // The mixer's Effects mode.
    let mg = ed.app.root.path_of("ModeGroup").expect("mode group");
    let last = ed.app.ctrl(&mg).unwrap().children.len() - 1;
    ed.handle(&UiEvent::Clicked { path: [mg, vec![last]].concat(), name: "x".into(), id: 0, on: true });
    ed.sync();
    let adds = |ed: &Editor| {
        let mut v = Vec::new();
        fn rec(app: &dreist_gui::app::App, c: &dreist_gui::Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            if c.name == "AddButton" && c.class == "CtrlButton" && app.shown(path) {
                out.push(path.clone());
            }
            for (i, k) in c.children.iter().enumerate() {
                path.push(i);
                rec(app, k, path, out);
                path.pop();
            }
        }
        rec(&ed.app, &ed.app.root, &mut Vec::new(), &mut v);
        v.retain(|p| {
            let mut q = p.clone();
            q.pop();
            ed.app.ctrl(&q).is_some_and(|c| c.attr("emptySlot").is_some())
        });
        v
    };
    let a = adds(&ed);
    assert_eq!(a.len(), 6, "an empty chain shows six slots");
    ed.handle(&UiEvent::Clicked { path: a[2].clone(), name: "AddButton".into(), id: 0, on: false });
    ed.handle(&UiEvent::MenuSelected { anchor: a[2].clone(), name: "AddButton".into(), index: 0 });
    ed.handle(&UiEvent::MenuSelected { anchor: a[2].clone(), name: "AddButton".into(), index: 0 });
    ed.sync();
    let fx = crate::fxchain::effects(&ed.model, crate::fxchain::Target::Layer(ed.model.engine, ed.model.pad[ed.model.engine], ed.model.layer[ed.model.engine]));
    assert_eq!(fx.iter().map(|f| f.0).collect::<Vec<_>>(), [2], "the effect went into slot 2");
    assert_eq!(adds(&ed).len(), 5);
}

#[test]
fn last_step_survives_a_one_cell_trim_at_every_scale() {
    let themes = dreist_gui::Skin::themes();
    assert!(!themes.is_empty());
    for theme in themes {
        check_one_cell_trim(&theme);
    }
}

fn check_one_cell_trim(theme: &str) {
    use dreist_gui::app::MouseKind;
    let mut model = Model::new(project::new_document());
    let e = model.engine;
    let cur = model.current_pattern(e);
    let pat = model.engine_mut(e).child_mut_or_insert("StepPattern", &format!("StepPattern{cur}"));
    let tr = pat.child_mut_or_insert("Track", "Track0");
    tr.set("TrackLength", 16);
    for st in [2, 15] {
        tr.child_mut_or_insert("Step", &format!("Step{st}")).set("State", true).set("Velocity", 1.0);
    }
    model.pad_mut(e, 1).set("PadColour", "8, 87, 94, 255");
    model.steps[e] = Some(3);
    let mut ed = Editor::new(theme, model).unwrap();
    ed.sync();
    ed.pattern.as_mut().unwrap().selection.insert((0, 2));
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let (gx, gy) = ed.app.origin(&grid);
    let w = ed.app.ctrl(&grid).unwrap().rect.w as f32;
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let y = lay.row_y(lay.row_of(0));
    let x = lay.step_x(15);
    let drag = |ed: &mut Editor, from, to| {
        for (kind, x) in [(MouseKind::Down, from), (MouseKind::Drag, to), (MouseKind::Up, to)] {
            ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x, y: y + 3.0 });
        }
        ed.sync();
    };
    for scale in [1.0, 1.25, 1.5, 2.0] {
        let pixel = |frame: &dreist_gui::tiny_skia::Pixmap, dx: f32, dy: f32| frame.pixel(((gx as f32 + dx) * scale).floor() as u32, ((gy as f32 + y + dy) * scale).floor() as u32).unwrap();
        let mid = lay.row_h * 0.5;
        let before = ed.render(scale);
        let hit = pixel(&before, x + lay.step_w * 0.5, mid);
        assert!(hit.green() < 80);
        let centre = |st| pixel(&before, lay.step_x(st) + lay.step_w * 0.5, mid);
        assert_ne!(centre(2), hit, "{theme} selected and ordinary hit at {scale}");
        assert_ne!(centre(2), centre(3), "{theme} selected hit and play column at {scale}");
        assert_ne!(centre(3), centre(1), "{theme} play column and empty cell at {scale}");
        for row in [0.0, -lay.row_h] {
            let at = |st| pixel(&before, lay.step_x(st).round() + 0.5, row + mid).green();
            assert!(at(4) < at(5) && at(5) < pixel(&before, lay.step_x(5) + 4.0, row + mid).green(), "vertical rules at {scale}");
            assert!(pixel(&before, lay.step_x(5) + 4.0, row + 0.5).green() < pixel(&before, lay.step_x(5) + 4.0, row + mid).green(), "horizontal rule at {scale}");
        }
        drag(&mut ed, w - 5.0, x + 2.0);
        assert_eq!(ed.model.pattern(e, cur).tracks[0].length, 15);
        let short = ed.render(scale);
        let grey: Vec<_> = (12..lay.step_w as i32 - 2).map(|d| pixel(&short, x + d as f32, mid)).collect();
        assert!(grey.iter().all(|p| p.red().abs_diff(p.blue()) < 6 && p.green() > 90));
        assert!(grey.iter().any(|p| p.green() < 170) && grey.iter().any(|p| p.green() > 180), "hatching at {scale}");
        assert!(pixel(&short, x + 5.0, lay.row_h.min(15.0) * 0.5).green() < 90, "marker above hatching");
        drag(&mut ed, x + 4.0, w - 1.0);
        let track = &ed.model.pattern(e, cur).tracks[0];
        assert_eq!(track.length, 16);
        assert!(track.steps[15].on);
        assert_eq!(pixel(&ed.render(scale), x + lay.step_w * 0.5, mid), hit);
    }
}

#[test]
fn track_length_marker_drag_and_reset() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let w = ed.app.ctrl(&grid).unwrap().rect.w as f32;
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let e = ed.model.engine;
    let first = lay.track(0);
    let mouse = |ed: &mut Editor, kind: MouseKind, x: f32, y: f32| ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x, y });
    ed.take_commands();
    // The full-length marker sits at the right edge.
    mouse(&mut ed, MouseKind::Down, w - 5.0, lay.row_y(0) + 3.0);
    mouse(&mut ed, MouseKind::Drag, lay.step_x(4) + 2.0, lay.row_y(0) + 3.0);
    mouse(&mut ed, MouseKind::Up, lay.step_x(4) + 2.0, lay.row_y(0) + 3.0);
    let m: Vec<_> = ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { Some(m) } else { None }).collect();
    assert!(m.iter().any(|m| m.kind == dreist_engine::binding::id::SET_TRACK_LENGTH && m.index[1] == first as i32 && m.value[0] == 4.0), "{m:?}");
    let cur = ed.model.current_pattern(e);
    assert_eq!(ed.model.pattern(e, cur).tracks[first].length, 4);
    // Right press on the marker resets it.
    let x = lay.step_x(4) + 3.0;
    mouse(&mut ed, MouseKind::RightDown, x, lay.row_y(0) + 3.0);
    let steps = ed.model.pattern(e, cur).steps;
    assert_eq!(ed.model.pattern(e, cur).tracks[first].length, steps);
}

#[test]
fn source_and_macro_names_and_rename() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let text = |ed: &Editor, n: &str| ed.app.ctrl(&ed.app.root.path_of(n).unwrap()).unwrap().text.clone();
    // Modulator 0 is an LFO, 1 S&H; macro 1 is "Reverb".
    assert_eq!(text(&ed, "Src5"), "LFO");
    assert_eq!(text(&ed, "Src6"), "S&H");
    assert_eq!(text(&ed, "Src21"), "Reverb");
    let m0 = ed.app.root.path_of("Macro0").unwrap();
    assert_eq!(ed.app.ctrl(&m0).unwrap().display_name, "Reverb");
    // Rename modulator 0 from its source button.
    let src = ed.app.root.path_of("Src5").unwrap();
    ed.handle(&UiEvent::RightClicked { path: src.clone(), name: "Src5".into() });
    let items = ed.app.menu.as_ref().unwrap().items.clone();
    assert_eq!(items.last().map(String::as_str), Some("Rename"));
    ed.handle(&UiEvent::MenuSelected { anchor: src, name: "Src5".into(), index: items.len() - 1 });
    let edit = ed.app.root.path_of("TransmodNameEdit").unwrap();
    ed.handle(&UiEvent::TextCommitted { path: edit, name: "TransmodNameEdit".into(), text: "Wobble".into() });
    assert_eq!(text(&ed, "Src5"), "Wobble");
    // Rename macro 1 from its knob.
    ed.handle(&UiEvent::RightClicked { path: m0.clone(), name: "Macro0".into() });
    let items = ed.app.menu.as_ref().unwrap().items.clone();
    assert_eq!(items, ["Reset", "Edit", "Rename"]);
    ed.handle(&UiEvent::MenuSelected { anchor: m0, name: "Macro0".into(), index: 2 });
    let edit = ed.app.root.path_of("TransmodNameEdit").unwrap();
    ed.handle(&UiEvent::TextCommitted { path: edit, name: "TransmodNameEdit".into(), text: "".into() });
    assert_eq!(text(&ed, "Src21"), "M 1");
}

#[test]
fn automation_reaches_the_document() {
    use dreist_engine::binding::{Message, id};
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let gain = dreist_formats::LayerParam::Gain as i32 as f32;
    ed.automation(&[Message::new(id::SET_LAYER_PARAMETER, &[0, 0, 0], &[gain, 0.25, 0.0])]);
    let l = ed.model.engine_node(0).and_then(|e| e.children.iter().find(|c| c.class == "Pad")).and_then(|p| p.children.iter().find(|c| c.class == "Layer"));
    assert_eq!(l.and_then(|l| l.f32("LayerGain")), Some(0.25));
    assert!(ed.history.undo.is_empty());
}

/// Dreist #173 ([re:29be50] [re:271b80]): with Slice on, a press on an
/// audio file opens the slicer on it and, with Preview on, also plays it;
/// a press on another file switches the open slicer to it. Auto load with
/// Preview loads the file and plays it.
#[test]
fn slice_and_auto_load_presses_preview_too() {
    use dreist_gui::app::MouseKind;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let dir = preview_files("slice-press");
    let Some(list) = browser_list(&mut ed, &dir) else { return };
    let ev = |kind, row: f32| UiEvent::Mouse { path: list.clone(), overload: "BrowserFileList".into(), kind, x: 5.0, y: row * 18.0 + 2.0 };
    let previews = |cmds: &[Command]| cmds.iter().filter(|c| matches!(c, Command::Preview(Some(_)))).count();
    {
        let b = ed.browser.as_mut().unwrap();
        (b.slice_mode, b.preview_mode) = (true, true);
    }
    ed.handle(&ev(MouseKind::Down, 0.0));
    ed.handle(&ev(MouseKind::Up, 0.0));
    assert_eq!(previews(&ed.take_commands()), 1, "Slice + Preview plays a.wav");
    assert!(ed.slicer.open);
    assert_eq!(ed.slicer.file.as_deref(), Some(dir.join("a.wav").as_path()));
    ed.handle(&ev(MouseKind::Down, 1.0));
    ed.handle(&ev(MouseKind::Up, 1.0));
    assert_eq!(previews(&ed.take_commands()), 1, "and b.wav");
    assert_eq!(ed.slicer.file.as_deref(), Some(dir.join("b.wav").as_path()), "the slicer follows the selection");
    // Slice alone: the slicer follows without a sound.
    ed.browser.as_mut().unwrap().preview_mode = false;
    ed.handle(&ev(MouseKind::Down, 0.0));
    assert_eq!(previews(&ed.take_commands()), 0);
    assert_eq!(ed.slicer.file.as_deref(), Some(dir.join("a.wav").as_path()));
    // Auto load + Preview, Slice off: loads and plays.
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let Some(list) = browser_list(&mut ed, &dir) else { return };
    let ev = |kind, row: f32| UiEvent::Mouse { path: list.clone(), overload: "BrowserFileList".into(), kind, x: 5.0, y: row * 18.0 + 2.0 };
    {
        let b = ed.browser.as_mut().unwrap();
        (b.auto_load, b.preview_mode) = (true, true);
    }
    ed.handle(&ev(MouseKind::Down, 1.0));
    let cmds = ed.take_commands();
    assert_eq!(previews(&cmds), 1, "Auto load + Preview plays b.wav");
    assert!(cmds.iter().any(|c| matches!(c, Command::Rebuild { .. })), "and loads it");
    assert!(!ed.slicer.open);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn header_options_menu() {
    use dreist_engine::binding::id;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let header = ed.app.root.path_of("Header").unwrap();
    let ob = [header.clone(), (ed.app.ctrl(&header).unwrap()).path_of("OptionsButton").unwrap()].concat();
    let open = |ed: &mut Editor| {
        ed.handle(&UiEvent::Clicked { path: ob.clone(), name: "OptionsButton".into(), id: 100001, on: true });
        ed.app.menu.as_ref().map(|m| m.items.clone()).unwrap_or_default()
    };
    let pick = |ed: &mut Editor, index: usize| {
        ed.outbox.clear();
        ed.handle(&UiEvent::MenuSelected { anchor: ob.clone(), name: "OptionsButton".into(), index });
        ed.outbox.iter().filter_map(|c| if let Command::Message(m) = c { Some((m.kind, m.value[0], m.value[1])) } else { None }).collect::<Vec<_>>()
    };
    let items = open(&mut ed);
    assert_eq!(items.len(), 15, "{items:?}");
    assert_eq!(items[1], "✓ Pad selection follows MIDI");
    assert_eq!(items[4], "✓ No pre-roll");
    assert!(items[14].ends_with('▸'));
    assert_eq!(pick(&mut ed, 6), [(id::SET_PREROLL_MODE, 2.0, 0.0)]);
    assert_eq!(open(&mut ed)[6], "✓ 2 bars");
    assert_eq!(pick(&mut ed, 2), [(id::REGISTRY_FOLLOW_OPTIONS_CHANGED, 1.0, 1.0)]);
    // "Metronome only when recording" shares the pre-roll key.
    open(&mut ed);
    assert_eq!(pick(&mut ed, 9), [(id::SET_PREROLL_ONLY_ON_REC, 0.0, 0.0)]);
    open(&mut ed);
    assert_eq!(pick(&mut ed, 10), [(id::SET_METRO_ONLY_DURING_REC, 1.0, 0.0)]);
    assert!(open(&mut ed)[9].starts_with('✓'));
    assert!(!ed.model.follow_playback);
    pick(&mut ed, 0);
    assert!(ed.model.follow_playback);
    // The output sub menu.
    open(&mut ed);
    assert!(pick(&mut ed, 14).is_empty());
    let outs = ed.app.menu.as_ref().unwrap().items.clone();
    assert_eq!((outs.len(), outs[0].as_str(), outs[31].as_str()), (32, "✓ Master", "Sub output 31"));
    assert_eq!(pick(&mut ed, 3), [(id::SET_METRONOME_OUTPUT_LOCATION, 4.0, 0.0)]);
    let metro = |ed: &Editor, k: &str| ed.model.doc.children.iter().find(|c| c.class == "Metronome").and_then(|n| n.attr(k)).map(str::to_string);
    assert_eq!(metro(&ed, "OutputLocation").as_deref(), Some("Sub output 3"));
    // The volume slider and the metronome button write the document.
    open(&mut ed);
    ed.handle(&UiEvent::MenuSlider { anchor: ob.clone(), index: 13, value: 0.25 });
    assert_eq!(metro(&ed, "Gain").as_deref(), Some("0.25"));
    let mb = ed.app.root.path_of("MetroButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: mb, name: "MetroButton".into(), id: 0, on: true });
    assert_eq!(metro(&ed, "Mute").as_deref(), Some("false"));
    // Engine follow messages select.
    let m = |kind, index: &[i32]| dreist_engine::binding::Message { editor: true, ..dreist_engine::binding::Message::new(kind, index, &[]) };
    ed.binding_messages(&[m(id::UPDATE_ENGINE_SELECTION_CHANGED, &[3]), m(id::UPDATE_PAD_SELECTION_CHANGED, &[3, 9])]);
    assert_eq!((ed.model.engine, ed.model.pad[3]), (3, 9));
}

#[test]
fn graph_menu_inserts_a_ramp() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    // The single global graph (toolbar View).
    if let Some(pp) = ed.pattern.as_mut() {
        pp.multi = false;
    }
    ed.sync();
    let ac = ed.app.root.path_of("SingleAutoControl").unwrap();
    let ob = {
        let c = ed.app.ctrl(&ac).unwrap();
        let mut p = ac.clone();
        p.extend(c.path_of("OptionsButton").unwrap());
        p
    };
    let (x, y) = ed.app.origin(&ob);
    for ev in ed.app.mouse_move(x as f32 + 3.0, y as f32 + 3.0) {
        ed.handle(&ev);
    }
    for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
        ed.handle(&ev);
    }
    for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
        ed.handle(&ev);
    }
    ed.handle(&UiEvent::MenuSelected { anchor: ob.clone(), name: "OptionsButton".into(), index: 12 });
    ed.handle(&UiEvent::MenuSelected { anchor: ob.clone(), name: "OptionsButton".into(), index: 0 });
    let e = ed.model.engine;
    let pat = ed.model.pattern(e, ed.model.current_pattern(e));
    let t = &pat.tracks[ed.model.pad[e]];
    assert!(t.steps[0].lanes[0] < 0.01 && t.steps[8].lanes[0] > 0.4, "ramp up on velocity");
}

#[test]
fn pattern_toolbar_duplicate_quantize_remix_copy() {
    let mut ed = synthetic_pattern_editor();
    let view = pattern::LaneView { open: true, lanes: vec![2, 7, 5] };
    view.save(&mut ed.model, 0);
    ed.sync();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    // The toolbar's buttons (the pads and the header share names).
    let click = |ed: &mut Editor, n: &str| {
        let tb = ed.app.root.path_of("ToolBar").unwrap();
        let path = [tb.clone(), (ed.app.ctrl(&tb).unwrap()).path_of(n).unwrap()].concat();
        ed.handle(&UiEvent::Clicked { path, name: n.into(), id: 0, on: true });
    };
    let before = ed.model.pattern(e, cur);
    let n = before.steps as usize;
    click(&mut ed, "RepeatButton");
    let after = ed.model.pattern(e, cur);
    assert_eq!(pattern::LaneView::read(&ed.model, 0), view);
    assert_eq!(after.steps as usize, (n * 2).min(1024));
    for t in 0..16 {
        for s in 0..n {
            assert_eq!(after.tracks[t].steps[s + n].on, before.tracks[t].steps[s].on, "track {t} step {s}");
        }
    }
    // Quantize resets every Shift lane.
    ed.handle(&UiEvent::Clicked { path: vec![], name: "QuantizeButton".into(), id: 0, on: true });
    let d = dreist_formats::params::step_lane_default(3);
    assert!(ed.model.pattern(e, cur).tracks.iter().all(|tr| tr.steps.iter().all(|st| (st.lanes[3] - d).abs() < 1e-4)));
    click(&mut ed, "Remix");
    assert_eq!(ed.model.pattern(e, cur).mono, !after.mono);
    // Copy to the next empty pattern.
    let next = (cur + 1..24).find(|&p| !ed.model.pattern_used(e, p));
    click(&mut ed, "CopyToNext");
    if let Some(to) = next {
        assert_eq!(ed.model.current_pattern(e), to);
        assert_eq!(pattern::LaneView::read(&ed.model, 0), view);
        assert!(ed.model.pattern_name(e, to).ends_with(" (Copy)"));
        assert_eq!(ed.model.pattern(e, to).steps, ed.model.pattern(e, cur).steps);
    }
    // Single Track View switches to the single global graph (and back,
    // restoring the saved option).
    let multi = ed.pattern.as_ref().unwrap().multi;
    click(&mut ed, "OptionsButton");
    ed.handle(&UiEvent::MenuSelected { anchor: vec![], name: "OptionsButton".into(), index: 2 });
    assert_eq!(ed.pattern.as_ref().unwrap().multi, !multi);
    click(&mut ed, "OptionsButton");
    ed.handle(&UiEvent::MenuSelected { anchor: vec![], name: "OptionsButton".into(), index: 2 });
    assert_eq!(ed.pattern.as_ref().unwrap().multi, multi);
}

#[test]
fn sampler_take_is_saved_and_loaded_into_the_next_layer() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let dir = std::env::temp_dir().join(format!("dreist-takes-{}", std::process::id()));
    ed.modals.options.set("SamplerRecordPath", dir.to_string_lossy());
    ed.model.sampler.auto_mode = 2;
    ed.model.samples = Some(dir.clone());
    ed.sampler.target = Some((0, 9, 3));
    let tone: Vec<f32> = (0..4410).map(|i| (i as f32 * 0.05).sin() * 2.0).collect();
    let r = ed.sampler_take(&tone, &tone, 44100.0);
    assert_eq!(r, Some(sampler::TakeAction::Loaded));
    let file = ed.model.layer_sample(0, 9, 3).expect("layer 3 of pad 10 holds the take");
    assert!(file.starts_with(&dir) && file.exists());
    let d = dreist_engine::audio::SampleCache::default().get(&file).expect("readable wav");
    let peak = d.left.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak <= 0.999 && peak > 0.9, "normalised: {peak}");
    assert_eq!(ed.sampler.target, Some((0, 9, 4)));
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SAMPLER_SET_ARMED)));
    assert!(cmds.iter().any(|c| matches!(c, Command::Rebuild { .. })));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn engine_step_writes_reach_the_document() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(crate::project::new_document())) else { return };
    let mut data = dreist_engine::pattern::StepData::off();
    data.on = true;
    ed.step_writes(&[dreist_engine::StepWrite { engine: 0, pattern: 2, track: 5, step: 7, data }]);
    let st = ed
        .model
        .engine_node(0)
        .and_then(|n| n.children.iter().find(|c| c.class == "StepPattern" && c.name.as_deref() == Some("StepPattern2")))
        .and_then(|p| p.children.iter().find(|c| c.name.as_deref() == Some("Track5")))
        .and_then(|t| t.children.iter().find(|c| c.name.as_deref() == Some("S7")));
    assert_eq!(st.and_then(|n| n.attr("State")), Some("true"));
}

#[test]
fn v2a_knob_reset_and_edit() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let show = ed.app.root.path_of("ShowSplits").unwrap();
    ed.handle(&UiEvent::Clicked { path: show, name: "ShowSplits".into(), id: 0, on: true });
    let knob = ed.app.root.path_of("v2a").unwrap();
    let v2a = |cmds: &[Command]| {
        cmds.iter().find_map(|c| match c {
            Command::Message(m) if m.kind == dreist_engine::binding::id::SET_PAD_PARAMETER && m.value[1] == 2.0 => Some(m.value[0]),
            _ => None,
        })
    };
    ed.take_commands();
    ed.handle(&UiEvent::RightClicked { path: knob.clone(), name: "v2a".into() });
    assert_eq!(ed.app.menu.as_ref().unwrap().items, vec!["Reset".to_string(), "Edit".to_string()]);
    ed.handle(&UiEvent::MenuSelected { anchor: knob.clone(), name: "v2a".into(), index: 0 });
    assert_eq!(v2a(&ed.take_commands()), Some(1.0));
    ed.app.menu = None;
    ed.handle(&UiEvent::RightClicked { path: knob.clone(), name: "v2a".into() });
    ed.handle(&UiEvent::MenuSelected { anchor: knob.clone(), name: "v2a".into(), index: 1 });
    assert!(ed.app.is_editing());
    for _ in 0..5 {
        ed.app.key_named("Backspace");
    }
    ed.app.key_text("40");
    let (evs, _) = ed.app.key_named("Enter");
    for ev in evs {
        ed.handle(&ev);
    }
    let got = v2a(&ed.take_commands()).expect("edit posts 0x4e");
    assert!((got - 0.4).abs() < 1e-6, "{got}");
    assert!(ed.app.root.path_of("V2AValueEdit").is_none(), "edit box removed");
}

#[test]
fn file_menu_parts_save_and_open() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    ed.model.samples = Some(dreist_formats::model::samples_dir(&p));
    let dir = std::env::temp_dir().join(format!("dreist-parts-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let d2 = dir.clone();
    ed.dialogs = Some(Box::new(move |d| match d {
        Dialog::SavePart(part) | Dialog::OpenPart(part) => Some(d2.join(format!("x.{}", part.file_type().0))),
        Dialog::SaveMidi | Dialog::OpenMidi => Some(d2.join("x.mid")),
        _ => None,
    }));
    let button = ed.app.root.path_of("LoadButton").unwrap();
    let pick = |ed: &mut Editor, label: &str| {
        let items = ed.app.menu.as_ref().expect("file menu").items.clone();
        let i = items.iter().position(|s| s == label).unwrap_or_else(|| panic!("{label} in {items:?}"));
        ed.handle(&UiEvent::MenuSelected { anchor: button.clone(), name: "LoadButton".into(), index: i });
    };
    let open = |ed: &mut Editor| ed.handle(&UiEvent::Clicked { path: button.clone(), name: "LoadButton".into(), id: 0, on: false });
    open(&mut ed);
    let items = ed.app.menu.as_ref().unwrap().items.clone();
    assert!(!items.contains(&"New".to_string()) && items.contains(&"Open Engine".to_string()) && items.contains(&"Save Kit As...".to_string()), "{items:?}");
    pick(&mut ed, "Save Engine As...");
    let text = std::fs::read_to_string(dir.join("x.dreistengine")).expect("engine file");
    assert!(text.contains("<Engine name=\"Engine\""), "{}", &text[..200.min(text.len())]);
    assert!(dir.join("x.samples").is_dir(), "samples collected");
    // Save others ▸ Save Pattern.
    ed.app.menu = None;
    open(&mut ed);
    pick(&mut ed, "Save others... ▸");
    pick(&mut ed, "Save Pattern");
    assert!(std::fs::read_to_string(dir.join("x.dreistpattern")).unwrap().contains("<StepPattern name=\"StepPattern\""));
    ed.app.menu = None;
    open(&mut ed);
    pick(&mut ed, "Save others... ▸");
    pick(&mut ed, "Save Pattern As MIDI");
    let mid = std::fs::read(dir.join("x.mid")).expect("midi file");
    assert_eq!(&mid[..4], b"MThd");
    let ch = (ed.model.engine & 15) as u8;
    assert!(mid.windows(1).any(|w| w[0] == 0x90 | ch), "note ons on the engine's channel");
    // Open Pattern From MIDI brings the same pattern back (steps on).
    let pat = ed.model.current_pattern(ed.model.engine);
    let on_before: usize = ed.model.pattern(ed.model.engine, pat).tracks.iter().map(|t| t.steps.iter().filter(|s| s.on).count()).sum();
    ed.app.menu = None;
    open(&mut ed);
    pick(&mut ed, "Open others... ▸");
    pick(&mut ed, "Open Pattern From MIDI");
    let on_after: usize = ed.model.pattern(ed.model.engine, pat).tracks.iter().map(|t| t.steps.iter().filter(|s| s.on).count()).sum();
    assert!(on_after > 0 && on_after <= on_before, "{on_after} vs {on_before}");
    assert_eq!(ed.model.pattern_name(ed.model.engine, pat), "x");
    // Change the engine, then Open Engine brings the file back.
    let e = ed.model.engine;
    let before = ed.model.engine_node(e).and_then(|n| n.children.iter().find(|c| c.class == "Pad").cloned());
    ed.model.engine_mut(e).children.retain(|c| c.class != "Pad");
    ed.take_commands();
    ed.app.menu = None;
    open(&mut ed);
    pick(&mut ed, "Open Engine");
    let after = ed.model.engine_node(e).and_then(|n| n.children.iter().find(|c| c.class == "Pad").cloned());
    assert_eq!(after.map(|n| n.name), before.map(|n| n.name));
    assert!(ed.take_commands().iter().any(|c| matches!(c, Command::Rebuild { .. })));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn swing_menu_head_items_and_template_pick() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let Some(drop) = ed.app.root.path_of("SwingDrop") else { return };
    ed.handle(&UiEvent::Clicked { path: drop.clone(), name: "SwingDrop".into(), id: 0, on: false });
    let items = ed.app.menu.as_ref().expect("swing menu").items.clone();
    assert_eq!(&items[..3], &["Extract timing from current pattern".to_string(), "Import MIDI template".into(), "Import Guru shuffle".into()]);
    if items.len() > 4 {
        ed.take_commands();
        ed.handle(&UiEvent::MenuSelected { anchor: drop.clone(), name: "SwingDrop".into(), index: 4 });
        assert!(ed.take_commands().iter().any(|c| matches!(c, Command::SwingTemplate(..))));
    }
    // The Swing knob's right-click adds Reset / Edit.
    ed.app.menu = None;
    if let Some(knob) = ed.app.root.path_of("SwingKnob") {
        ed.handle(&UiEvent::RightClicked { path: knob.clone(), name: "SwingKnob".into() });
        let items = ed.app.menu.as_ref().expect("knob menu").items.clone();
        assert_eq!(&items[items.len() - 2..], &["Reset".to_string(), "Edit".into()]);
        let anchor = ed.app.menu.as_ref().unwrap().anchor.clone();
        ed.take_commands();
        ed.handle(&UiEvent::MenuSelected { anchor, name: "SwingDrop".into(), index: items.len() - 2 });
        assert!(ed.take_commands().iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SET_ENGINE_SWING_TEMPLATE_DEPTH && m.value[0] == 0.0)));
    }
    // Import MIDI template turns a file's timing into a template.
    let dir = std::env::temp_dir().join(format!("dreist-swing-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let mid = dir.join("Groove Test.mid");
    assert!(ed.save_pattern_midi(&mid));
    if let Some(out) = ed.import_midi_template(&mid) {
        assert!(out.ends_with("Groove Test.swingtemplate"));
        let _ = std::fs::remove_file(&out);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn engine_selector_level_overlay() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let mut m = dreist_engine::Meters::default();
    m.engine[0] = [1.0, 1.0];
    ed.update_meters(&m);
    fn find(c: &dreist_gui::Ctrl) -> Option<&dreist_gui::Ctrl> {
        if c.attr("volEngine") == Some("0") {
            return Some(c);
        }
        c.children.iter().find_map(find)
    }
    let a = find(&ed.app.root).and_then(|c| c.attr("overlayAlpha")).and_then(|v| v.parse::<f32>().ok());
    assert_eq!(a, Some(0.75));
    if let Ok(out) = std::env::var("DREIST_HEADER_SHOT") {
        let mut m = dreist_engine::Meters::default();
        m.engine[0] = [1.0, 1.0];
        m.master = [0.8, 0.8];
        ed.update_meters(&m);
        ed.render(1.0).save_png(out).unwrap();
    }
    // Falls by 0.8149 of the gap per tick.
    ed.update_meters(&dreist_engine::Meters::default());
    let a = find(&ed.app.root).and_then(|c| c.attr("overlayAlpha")).and_then(|v| v.parse::<f32>().ok()).unwrap();
    assert!((a - 0.75 * 0.8149294).abs() < 1e-4, "{a}");
}

#[test]
fn layer_wave_zoom_bar() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    ed.model.samples = Some(dreist_formats::model::samples_dir(&p));
    let e = ed.model.engine;
    let Some((pad, l)) = (0..64).flat_map(|p| (0..model::LAYERS).map(move |l| (p, l))).find(|&(p, l)| ed.model.layer_sample(e, p, l).is_some_and(|f| f.exists())) else { return };
    ed.model.pad[e] = pad;
    ed.model.layer[e] = l;
    ed.sync();
    assert_eq!(ed.inspector.view, (0.0, 1.0));
    fn tagged(c: &dreist_gui::Ctrl, name: &str, path: &mut Vec<usize>) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if (k.name == name && k.attr("layerZoom").is_some()) || tagged(k, name, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut zin = Vec::new();
    assert!(tagged(&ed.app.root, "ZoomInButton", &mut zin));
    if let Ok(out) = std::env::var("DREIST_WAVE_SHOT") {
        ed.render(1.0).save_png(out).unwrap();
    }
    ed.handle(&UiEvent::Clicked { path: zin, name: "ZoomInButton".into(), id: 0, on: false });
    assert!((ed.inspector.view.1 - 0.5).abs() < 1e-4, "{:?}", ed.inspector.view);
    let mut group = Vec::new();
    assert!(tagged(&ed.app.root, "AutoZoomGroup", &mut group));
    group.push(2);
    ed.handle(&UiEvent::Clicked { path: group.clone(), name: String::new(), id: 0, on: true });
    assert!((ed.inspector.view.1 - 0.01).abs() < 1e-4, "start-marker zoom: {:?}", ed.inspector.view);
    // Back to no auto zoom (the option is restored).
    *group.last_mut().unwrap() = 0;
    ed.handle(&UiEvent::Clicked { path: group, name: String::new(), id: 0, on: true });
}

#[test]
fn pad_menu_multi_selection() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let e = ed.model.engine;
    multipad::select(&mut ed.model, e, 1, false, false);
    multipad::select(&mut ed.model, e, 3, true, false);
    fn find(c: &dreist_gui::Ctrl, path: &mut Vec<usize>) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if (k.overload == "EditorPad" && k.attr("padIndex") == Some("1")) || find(k, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut pad1 = Vec::new();
    assert!(find(&ed.app.root, &mut pad1));
    let menu = |ed: &mut Editor, label: &str| {
        ed.handle(&UiEvent::Mouse { path: pad1.clone(), overload: "EditorPad".into(), kind: dreist_gui::app::MouseKind::RightDown, x: 5.0, y: 5.0 });
        let items = ed.app.menu.as_ref().expect("pad menu").items.clone();
        assert!(!items.iter().any(|s| s == "Cut" || s.starts_with("Rename")), "{items:?}");
        assert!(items.contains(&"(Clear pad)".to_string()), "{items:?}");
        let i = items.iter().position(|s| s.ends_with(label)).unwrap_or_else(|| panic!("{label} in {items:?}"));
        ed.handle(&UiEvent::MenuSelected { anchor: pad1.clone(), name: "EditorPad".into(), index: i });
    };
    menu(&mut ed, "Lock pad");
    assert!(padmenu::pad_locked(&ed.model, e, 1) && padmenu::pad_locked(&ed.model, e, 3));
    assert!(!padmenu::pad_locked(&ed.model, e, 2));
    menu(&mut ed, "Set colour label... ▸");
    ed.handle(&UiEvent::MenuSelected { anchor: pad1.clone(), name: "EditorPad".into(), index: 8 });
    assert_eq!(ed.model.pad_node(e, 3).and_then(|n| n.attr("PadColour")), Some("0, 128, 255, 255"));
}

#[test]
fn layer_row_menu() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let mut model = Model::new(proj.raw);
    model.samples = Some(dreist_formats::model::samples_dir(&p));
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), model) else { return };
    fn find(c: &dreist_gui::Ctrl, path: &mut Vec<usize>) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if k.overload == "LayerRow" && k.attr("layer") == Some("0") {
                return true;
            }
            if find(k, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut row = Vec::new();
    assert!(find(&ed.app.root, &mut row), "layer row");
    let e = ed.model.engine;
    let pad = ed.model.pad[e];
    let menu = |ed: &mut Editor, label: &str| -> Vec<String> {
        ed.handle(&UiEvent::Mouse { path: row.clone(), overload: "LayerRow".into(), kind: dreist_gui::app::MouseKind::RightDown, x: 5.0, y: 5.0 });
        let items = ed.app.menu.as_ref().expect("layer menu").items.clone();
        let i = items.iter().position(|s| s.ends_with(label)).unwrap_or_else(|| panic!("{label} in {items:?}"));
        ed.handle(&UiEvent::MenuSelected { anchor: row.clone(), name: "LayerRow".into(), index: i });
        items
    };
    assert!(ed.model.layer(e, pad, 0).valid);
    ed.model.layer_mut(e, pad, 0).set("Gain", 0.3).set("AmpEnvAttack", 0.4).set("AmpEnvAttack_Slot1", 0.2);
    menu(&mut ed, "Reset Envelopes");
    let n = ed.model.layer_node(e, pad, 0).unwrap();
    assert!(n.attr("AmpEnvAttack").is_none() && n.attr("AmpEnvAttack_Slot1").is_some() && n.attr("Gain").is_some());
    assert!(n.f32("AmpEnvHold").is_some_and(|h| (0.0..=1.0).contains(&h)));
    menu(&mut ed, "Reset");
    let n = ed.model.layer_node(e, pad, 0).unwrap();
    assert!(n.attr("Gain").is_none() && n.attr("AmpEnvAttack_Slot1").is_none() && n.attr("AudioFileName").is_some());
    // Locked rows refuse Cut / Paste / Clear.
    menu(&mut ed, "Copy");
    menu(&mut ed, "Lock");
    assert!(padmenu::layer_locked(&ed.model, e, pad, 0));
    let items = menu(&mut ed, "Lock");
    assert!(items[8].starts_with(dreist_gui::menu::CHECK));
    for i in [0, 2, 4, 5, 6] {
        assert!(items[i].starts_with(dreist_gui::menu::DISABLED), "{}", items[i]);
    }
    menu(&mut ed, "Cut");
    assert!(!ed.model.layer(e, pad, 0).valid);
    menu(&mut ed, "Paste");
    assert!(ed.model.layer(e, pad, 0).valid);
    menu(&mut ed, "Clear");
    assert!(ed.model.layer_node(e, pad, 0).is_some_and(|n| n.attrs.is_empty()));
}

#[test]
fn pad_menu_locks_colours_and_swaps() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    fn find(c: &dreist_gui::Ctrl, idx: &str, path: &mut Vec<usize>) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if k.overload == "EditorPad" && k.attr("padIndex") == Some(idx) {
                return true;
            }
            if find(k, idx, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut pad1 = Vec::new();
    assert!(find(&ed.app.root, "1", &mut pad1));
    let menu = |ed: &mut Editor, label: &str| {
        ed.handle(&UiEvent::Mouse { path: pad1.clone(), overload: "EditorPad".into(), kind: dreist_gui::app::MouseKind::RightDown, x: 5.0, y: 5.0 });
        let items = ed.app.menu.as_ref().expect("pad menu").items.clone();
        let i = items.iter().position(|s| s.ends_with(label)).unwrap_or_else(|| panic!("{label} in {items:?}"));
        ed.handle(&UiEvent::MenuSelected { anchor: pad1.clone(), name: "EditorPad".into(), index: i });
    };
    let e = ed.model.engine;
    menu(&mut ed, "Lock pad");
    assert!(padmenu::pad_locked(&ed.model, e, 1));
    // Locked pads survive kit loads.
    let before = ed.model.pad_node(e, 1).cloned();
    let kit = browser::content_dir().join(dreist_formats::legacy::DEMO_FACTORY);
    let kit = walk_find(&kit, "geistkit");
    if let Some(k) = kit {
        assert!(browser::load_kit_into_doc(&mut ed.model, &k));
        assert_eq!(ed.model.pad_node(e, 1).cloned(), before);
    }
    menu(&mut ed, "Unlock all pads");
    assert!(!padmenu::pad_locked(&ed.model, e, 1));
    menu(&mut ed, "Set colour label... ▸");
    ed.handle(&UiEvent::MenuSelected { anchor: pad1.clone(), name: "EditorPad".into(), index: 8 });
    assert_eq!(ed.model.pad_node(e, 1).and_then(|n| n.attr("PadColour")), Some("0, 128, 255, 255"));
    let (a, b) = (ed.model.pad_name(e, 1), ed.model.pad_name(e, 2));
    menu(&mut ed, "Swap pad to... ▸");
    ed.handle(&UiEvent::MenuSelected { anchor: pad1.clone(), name: "EditorPad".into(), index: 2 });
    assert_eq!((ed.model.pad_name(e, 2), ed.model.pad_name(e, 1)), (a, b));
    assert!(ed.take_commands().iter().any(|c| matches!(c, Command::Rebuild { .. })));
}

/// The right-click menu of the `EditorPad` with `padIndex` `idx`: picks
/// the item ending with `label`; returns the pad's path.
fn pad_menu_pick(ed: &mut Editor, idx: usize, label: &str) -> Vec<usize> {
    fn find(c: &dreist_gui::Ctrl, idx: &str, path: &mut Vec<usize>) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if (k.overload == "EditorPad" && k.attr("padIndex") == Some(idx)) || find(k, idx, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut path = Vec::new();
    assert!(find(&ed.app.root, &idx.to_string(), &mut path));
    ed.handle(&UiEvent::Mouse { path: path.clone(), overload: "EditorPad".into(), kind: dreist_gui::app::MouseKind::RightDown, x: 5.0, y: 5.0 });
    let items = ed.app.menu.as_ref().expect("pad menu").items.clone();
    let i = items.iter().position(|s| s.ends_with(label)).unwrap_or_else(|| panic!("{label} in {items:?}"));
    ed.handle(&UiEvent::MenuSelected { anchor: path.clone(), name: "EditorPad".into(), index: i });
    path
}

/// The grid label of pad `p` of the first bank.
fn pad_grid_label(ed: &Editor, p: usize) -> String {
    ed.app.root.find("PadsMatrix").unwrap().children[p].find("NameLabel").unwrap().text.clone()
}

/// Clear pad resets the whole pad, name included, keeping the colour and
/// the links ([re:2e5fb5]); the default name shows as the pad number
/// ([re:20a1ed]).
#[test]
fn clear_pad_resets_the_pad_and_its_name() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let e = ed.model.engine;
    assert!(ed.model.layer(e, 0, 0).valid);
    ed.model.set_pad_name(e, 0, "Kick");
    ed.model.pad_mut(e, 0).set("V2A", "0.25").set("Gain", "0.5").set("PadMode", "Random").set("PadColour", "0, 128, 255, 255").set("Link5", "true");
    pad_menu_pick(&mut ed, 0, "Clear pad");
    let pad = ed.model.pad_node(e, 0).unwrap();
    assert_eq!(ed.model.pad_name(e, 0), None);
    assert!(pad.children.is_empty(), "{pad:?}");
    assert_eq!(pad.attrs, vec![("PadColour".to_string(), "0, 128, 255, 255".to_string()), ("Link5".to_string(), "true".to_string())]);
    assert!(!ed.model.layer(e, 0, 0).valid);
    assert_eq!(pad_grid_label(&ed, 0), "1");
    // A stored default name also shows as the number.
    ed.model.set_pad_name(e, 0, "Pad 1");
    ed.model.set_pad_name(e, 1, "Pad 1");
    pad_menu_pick(&mut ed, 2, "Lock pad");
    assert_eq!((pad_grid_label(&ed, 0), pad_grid_label(&ed, 1)), ("1".to_string(), "Pad 1".to_string()));
}

/// Clear all pads resets every unlocked pad and skips locked ones
/// ([re:2e5fb5]).
#[test]
fn clear_all_pads_resets_unlocked_pads() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let e = ed.model.engine;
    ed.model.set_pad_name(e, 1, "Snare");
    pad_menu_pick(&mut ed, 1, "Lock pad");
    let locked = ed.model.pad_node(e, 1).cloned();
    pad_menu_pick(&mut ed, 0, "Clear all pads");
    assert_eq!(ed.model.pad_node(e, 1).cloned(), locked);
    for p in (0..16).filter(|&p| p != 1) {
        assert_eq!(ed.model.pad_name(e, p), None, "pad {p}");
        assert!(!ed.model.layer(e, p, 0).valid, "pad {p}");
        assert_eq!(pad_grid_label(&ed, p), (p + 1).to_string());
    }
}

/// Move pad copies the pad and resets the source, name included
/// ([re:2e5fb5]).
#[test]
fn move_pad_resets_the_source() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let e = ed.model.engine;
    ed.model.set_pad_name(e, 0, "Kick");
    let src = ed.model.pad_node(e, 0).cloned().unwrap();
    let path = pad_menu_pick(&mut ed, 0, "Move pad to... ▸");
    ed.handle(&UiEvent::MenuSelected { anchor: path, name: "EditorPad".into(), index: 5 });
    let mut moved = ed.model.pad_node(e, 5).cloned().unwrap();
    moved.name = src.name.clone();
    assert_eq!(moved, src);
    assert_eq!(ed.model.pad_name(e, 5).as_deref(), Some("Kick"));
    assert_eq!(ed.model.pad_name(e, 0), None);
    assert!(!ed.model.layer(e, 0, 0).valid);
    assert_eq!(pad_grid_label(&ed, 0), "1");
}

fn walk_find(dir: &std::path::Path, ext: &str) -> Option<std::path::PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = walk_find(&p, ext) {
                return Some(f);
            }
        } else if p.extension().is_some_and(|x| x == ext) {
            return Some(p);
        }
    }
    None
}

#[test]
fn pattern_and_track_menus() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    let e = ed.model.engine;
    let sel = ed.app.root.path_of("Selectors").unwrap();
    let key0 = {
        let c = ed.app.ctrl(&sel).unwrap();
        let mut p = sel.clone();
        p.extend(c.path_of("Key0").unwrap());
        p
    };
    let pick = |ed: &mut Editor, anchor: &Vec<usize>, label: &str| {
        let items = ed.app.menu.as_ref().expect("menu").items.clone();
        let i = items.iter().position(|s| s.starts_with(label)).unwrap_or_else(|| panic!("{label} in {items:?}"));
        ed.handle(&UiEvent::MenuSelected { anchor: anchor.clone(), name: String::new(), index: i });
    };
    ed.handle(&UiEvent::RightClicked { path: key0.clone(), name: "Key0".into() });
    pick(&mut ed, &key0, "Lock pattern");
    assert!(ed.model.pattern_node(e, 0).and_then(|n| n.attr("LockState")).is_some());
    let used0 = ed.model.pattern_used(e, 0);
    let empty = (1..24).find(|&q| !ed.model.pattern_used(e, q)).unwrap();
    ed.handle(&UiEvent::RightClicked { path: key0.clone(), name: "Key0".into() });
    pick(&mut ed, &key0, "Copy to");
    ed.handle(&UiEvent::MenuSelected { anchor: key0.clone(), name: String::new(), index: empty });
    assert_eq!(ed.model.pattern_used(e, empty), used0);
    // Track name area of the first row.
    let rows = ed.app.root.path_of("ControlsScrollView").unwrap();
    let row = ed.app.ctrl(&rows).unwrap();
    let t = row.children[0].attr("track").unwrap().parse::<usize>().unwrap();
    let mut sa = rows.clone();
    sa.push(0);
    sa.push(row.children[0].children.iter().position(|c| c.name == "SelectArea").unwrap());
    // Cut takes only the selected steps (into the clipboard pattern).
    let cur = ed.model.current_pattern(e);
    {
        let sp = ed.model.engine_mut(e).child_mut_or_insert("StepPattern", &format!("StepPattern{cur}"));
        sp.attrs.retain(|(k, _)| k != "LockState");
        let tr = sp.child_mut_or_insert("Track", &format!("Track{t}"));
        tr.child_mut_or_insert("Step", "S2").set("State", "true");
        tr.child_mut_or_insert("Step", "S5").set("State", "true");
    }
    ed.pattern.as_mut().unwrap().selection = [(t, 2)].into_iter().collect();
    ed.handle(&UiEvent::Mouse { path: sa.clone(), overload: "TrackSelectArea".into(), kind: dreist_gui::app::MouseKind::RightDown, x: 2.0, y: 2.0 });
    pick(&mut ed, &sa, "Cut");
    let steps_of = |n: &dreist_formats::Node| -> Vec<String> {
        n.children.iter().filter(|c| c.name.as_deref() == Some(&format!("Track{t}"))).flat_map(|tr| tr.children.iter().filter_map(|s| s.name.clone())).collect()
    };
    let left = steps_of(ed.model.pattern_node(e, cur).unwrap());
    assert!(left.contains(&"S5".to_string()) && !left.contains(&"S2".to_string()), "{left:?}");
    assert_eq!(steps_of(ed.clipboard.pattern.as_ref().unwrap()), vec!["S2".to_string()]);
    assert!(ed.pattern.as_ref().unwrap().selection.is_empty());
    ed.handle(&UiEvent::Mouse { path: sa.clone(), overload: "TrackSelectArea".into(), kind: dreist_gui::app::MouseKind::RightDown, x: 2.0, y: 2.0 });
    pick(&mut ed, &sa, "Lock track");
    assert!(padmenu::track_node(&ed.model, e, t).and_then(|n| n.attr("LockState")).is_some());
}

#[test]
fn song_resize_start_phase_band_quantize() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 2;
    ed.sync();
    let body = ed.app.root.path_of("SongBody").unwrap();
    let (bx, by) = ed.app.origin(&body);
    let drag = |ed: &mut Editor, x: f32, y: f32, x2: f32, y2: f32, shift: bool| {
        ed.app.mods.shift = shift;
        for ev in ed.app.mouse_move(bx as f32 + x, by as f32 + y) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_move(bx as f32 + x2, by as f32 + y2) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
        ed.app.mods.shift = false;
    };
    let song = |ed: &Editor| ed.model.doc.children.iter().find(|c| c.class == "SongSequencer").map(dreist_engine::song::Song::from_node).unwrap();
    let rh = {
        let c = ed.app.ctrl(&body).unwrap();
        ((c.rect.h as f32 - 20.0) / 8.0).floor().max(12.0)
    };
    let mid = 20.0 + rh * 0.3;
    // Insert (one 4 QN pattern = 64 px at zoom 16).
    drag(&mut ed, 5.0, mid, 5.0, mid, false);
    assert_eq!(song(&ed).tracks[0].len(), 1);
    let snap = ed.song.as_ref().unwrap().snap_qn();
    // Right edge: two snap steps longer.
    drag(&mut ed, 63.0, mid, 63.0 + 32.0 * snap as f32, mid, false);
    let p = song(&ed).tracks[0][0].clone();
    assert!((p.length - (4.0 + 2.0 * snap)).abs() < 1e-6, "{p:?}");
    // Left edge: one step later, end fixed, phase follows.
    drag(&mut ed, 1.0, mid, 1.0 + 16.0 * snap as f32, mid, false);
    let p = song(&ed).tracks[0][0].clone();
    assert!((p.start - snap).abs() < 1e-6 && (p.end() - (4.0 + 2.0 * snap)).abs() < 1e-6, "{p:?}");
    assert!((p.phase - snap % 4.0).abs() < 1e-6, "{p:?}");
    // Bottom band: phase drag.
    let x = (p.start as f32 + 1.0) * 16.0;
    let low = 20.0 + rh - 3.0;
    drag(&mut ed, x, low, x + 16.0 * snap as f32, low, false);
    let q = song(&ed).tracks[0][0].clone();
    assert!((q.start - p.start).abs() < 1e-6 && (q.phase - (p.phase - snap).rem_euclid(4.0)).abs() < 1e-6, "{q:?}");
    // Shift band over empty space selects nothing new, over the part selects it.
    drag(&mut ed, 300.0, mid, 2.0, mid, true);
    assert_eq!(ed.song.as_ref().unwrap().selected.len(), 1);
}

#[test]
fn missing_files_auto_find() {
    let dir = std::env::temp_dir().join(format!("dreist-missing-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("found")).unwrap();
    std::fs::write(dir.join("found/hat.wav"), b"").unwrap();
    let mut doc = project::new_document();
    {
        let eng = doc.child_mut_or_insert("Engine", "Engine0");
        let pad = eng.child_mut_or_insert("Pad", "Pad2");
        let l = pad.child_mut_or_insert("Layer", "Layer0");
        l.set("AudioFileName", "/nowhere/at/all/hat.wav");
    }
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.open_document(doc, Some(dir.clone()), None);
    assert!(ed.filefind.open);
    assert_eq!(ed.filefind.items.len(), 1);
    let d2 = dir.clone();
    ed.dialogs = Some(Box::new(move |_| Some(d2.clone())));
    let auto = ed.app.root.path_of("AutoButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: auto, name: "AutoButton".into(), id: 0, on: true });
    // The job runs on a worker; the scanning panel shows meanwhile.
    assert!(ed.filefind.scanning());
    for _ in 0..200 {
        ed.animate();
        if !ed.filefind.scanning() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!ed.filefind.open);
    assert_eq!(ed.model.layer_node(0, 2, 0).and_then(|n| n.attr("AudioFileName")), Some(dir.join("found").join("hat.wav").to_string_lossy().as_ref()));
    assert!(ed.take_commands().iter().any(|c| matches!(c, Command::Rebuild { .. })));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn convert_timing_through_messages() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let mut m = Model::new(proj.raw);
    let e = m.engine;
    let cur = m.current_pattern(e);
    let want = m.pattern(e, cur).convert_timing(8, dreist_engine::pattern::resolution_index("1/8"));
    let mut out = Vec::new();
    convertor::convert(&m, cur, 8, dreist_engine::pattern::resolution_index("1/8"), &mut out);
    for c in &out {
        m.apply(c);
    }
    let got = m.pattern(e, cur);
    assert_eq!(got.steps, 8);
    for t in 0..16 {
        for s in 0..8 {
            assert_eq!(got.tracks[t].steps[s].on, want.tracks[t].steps[s].on, "t{t} s{s}");
        }
    }
    assert!(want.tracks.iter().any(|t| t.steps.iter().any(|s| s.on)));
}

/// Every fourth track has a stronger top rule. The play column rests
/// on the first step when stopped.
#[test]
fn pattern_grid_groups_tracks_and_shows_the_play_column() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.sync();
    let grid = path_of_overload(&ed.app.root, "PatternGrid").expect("pattern grid");
    let r = ed.app.abs_rect(&grid);
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).expect("layout");
    let e = ed.model.engine;
    let (first, count) = ed.model.visible_pads();
    assert!(count >= 8);
    let shot = |ed: &mut Editor| {
        ed.app.dirty = true;
        ed.render_frame(1.0).clone()
    };
    let cell = |track: usize, step: usize| ((r.x as f32 + lay.step_x(step) + lay.step_w / 2.0) as u32, (r.y as f32 + lay.row_y(lay.row_of(track)) + lay.row_h / 2.0) as u32);
    let top = |track: usize| ((r.x as f32 + lay.step_x(1) + lay.step_w / 2.0) as u32, (r.y as f32 + lay.row_y(lay.row_of(track)).round()) as u32);
    let px = shot(&mut ed);
    let at = |(x, y): (u32, u32)| px.pixel(x, y).unwrap();
    // Tracks 4 and 8 (the 4th and 8th) close a group of four.
    assert_eq!(at(top(first + 3)), at(top(first + 7)));
    assert!(at(top(first + 3)).green() < at(top(first + 2)).green(), "group line is darker");
    assert!(at(top(first + 2)).green() < at(cell(first + 2, 1)).green(), "ordinary line is visible");
    assert_eq!(at(top(first + 2)), at(top(first + 1)));
    // Stopped: the play column sits on step 1.
    assert_ne!(at(cell(first + 5, 0)), at(cell(first + 5, 1)), "play column on the first step");
    ed.model.playing = true;
    ed.model.steps[e] = Some(1);
    let px = shot(&mut ed);
    let at = |(x, y): (u32, u32)| px.pixel(x, y).unwrap();
    assert_ne!(at(cell(first + 5, 1)), at(cell(first + 5, 0)), "play column follows the step");
}

#[test]
fn pad_options_velocity_splits() {
    use dreist_gui::app::{MouseKind, UiEvent};
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let e = ed.model.engine;
    let pad = ed.model.pad[e];
    let at = |ed: &Editor, name: &str| ed.app.root.path_of(name).unwrap();
    let show = at(&ed, "ShowSplits");
    ed.handle(&UiEvent::Clicked { path: show, name: "ShowSplits".into(), id: 0, on: true });
    assert!(ed.app.ctrl(&at(&ed, "VelocitySplitPanel")).unwrap().visible);
    // It slides over the layer panel, which hides at the end.
    assert!(ed.app.ctrl(&at(&ed, "LayerPanel")).unwrap().visible);
    assert!(!ed.app.ctrl(&at(&ed, "ShowSplits")).unwrap().enabled);
    std::thread::sleep(std::time::Duration::from_millis(380));
    ed.animate();
    assert!(!ed.app.ctrl(&at(&ed, "LayerPanel")).unwrap().visible);
    assert!(ed.app.ctrl(&at(&ed, "ShowSplits")).unwrap().enabled);
    assert_eq!(ed.app.ctrl(&at(&ed, "VelocitySplitPanel")).unwrap().rect.x, ed.app.ctrl(&at(&ed, "LayerPanel")).unwrap().rect.x);
    // Layer play mode.
    let combo = at(&ed, "SelModeCombo");
    ed.handle(&UiEvent::Clicked { path: combo.clone(), name: "SelModeCombo".into(), id: 0, on: false });
    ed.handle(&UiEvent::MenuSelected { anchor: combo.clone(), name: "SelModeCombo".into(), index: 1 });
    assert_eq!(ed.model.pad_node(e, pad).unwrap().attr("PadMode"), Some("Velocity split"));
    assert_eq!(ed.app.ctrl(&combo).unwrap().text, "Velocity split");
    // Auto split.
    let valid: Vec<bool> = (0..model::LAYERS).map(|l| ed.model.layer(e, pad, l).valid).collect();
    let ins = at(&ed, "Insert");
    assert!(ed.app.ctrl(&ins).unwrap().enabled);
    ed.handle(&UiEvent::Clicked { path: ins.clone(), name: "Insert".into(), id: 0, on: false });
    ed.handle(&UiEvent::MenuSelected { anchor: ins.clone(), name: "Insert".into(), index: 0 });
    let mut want = [dreist_engine::velsplit::DEFAULT; model::LAYERS];
    dreist_engine::velsplit::auto_split(&valid, &mut want);
    let split = |ed: &Editor, l: usize| dreist_engine::engine::doc::layer_split(ed.model.layer_node(e, pad, l).unwrap());
    let first = valid.iter().position(|v| *v).unwrap();
    assert_eq!(split(&ed, first), want[first]);
    assert_eq!(ed.history.undo.back().unwrap().0, format!("Engine {} Pad {} auto velocity split", e + 1, pad + 1));
    // Drag the highest handle of the first layer left by 20 velocities
    // (the high turnover follows).
    let row = at(&ed, &format!("VSplit{first}"));
    let c = ed.app.ctrl(&row).unwrap();
    assert!(c.enabled);
    let (w, h) = (c.rect.w as f32, c.rect.h as f32);
    let px = velsplit::to_px(want[first], w);
    let mx = px[3] + 4.0;
    let dx = (20.0 * (w - 8.0) / 127.0).round();
    let mouse = |kind, x: f32| UiEvent::Mouse { path: row.clone(), overload: "VelocitySplitEditor".into(), kind, x, y: h - 4.0 };
    ed.handle(&mouse(MouseKind::Down, mx));
    ed.handle(&mouse(MouseKind::Drag, mx - dx));
    ed.handle(&mouse(MouseKind::Up, mx - dx));
    let got = split(&ed, first);
    assert!((want[first][3] as i32 - got[3] as i32 - 20).abs() <= 1, "{got:?} vs {:?}", want[first]);
    assert_eq!(want[first][3] - got[3], want[first][2] - got[2]);
    assert_eq!(&got[..2], &want[first][..2]);
    // Pad linking.
    let link = at(&ed, "LinkButton6");
    ed.handle(&UiEvent::Clicked { path: link.clone(), name: "LinkButton6".into(), id: 0, on: true });
    assert_eq!(ed.model.pad_node(e, pad).unwrap().bool("Link5"), Some(true));
    assert!(ed.app.ctrl(&link).unwrap().on);
    // Back to all layers: editors and Auto disable.
    ed.handle(&UiEvent::Clicked { path: combo.clone(), name: "SelModeCombo".into(), id: 0, on: false });
    ed.handle(&UiEvent::MenuSelected { anchor: combo, name: "SelModeCombo".into(), index: 0 });
    assert!(!ed.app.ctrl(&ins).unwrap().enabled);
    assert!(!ed.app.ctrl(&row).unwrap().enabled);
}

#[test]
fn browser_search_box_menu_and_advanced_search() {
    use dreist_gui::app::UiEvent;
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    let Some(page) = ed.browser.as_ref().map(|b| b.page().to_vec()) else { return };
    let find = |ed: &Editor, name: &str| (ed.app.ctrl(&page).unwrap()).path_of(name).map(|p| [page.clone(), p].concat()).unwrap();
    let sb = find(&ed, "SearchBox");
    let nav_y = ed.app.ctrl(&find(&ed, "Navigator")).unwrap().rect.y;
    // Search box menu → Advanced search... opens the pane.
    ed.handle(&UiEvent::Pressed { path: sb.clone(), name: "SearchBox".into() });
    ed.handle(&UiEvent::MenuSelected { anchor: sb.clone(), name: "SearchBox".into(), index: 2 });
    let search = find(&ed, "Search");
    assert!(ed.app.ctrl(&search).unwrap().visible);
    // 750 ms animation block.
    std::thread::sleep(std::time::Duration::from_millis(770));
    ed.animate();
    assert_eq!(ed.app.ctrl(&find(&ed, "Navigator")).unwrap().rect.y, nav_y + search::PANE_HEIGHT);
    assert_eq!(ed.app.ctrl(&search).unwrap().rect.h, search::PANE_HEIGHT);
    // Sub folders on.
    let was = ed.browser.as_ref().unwrap().pane_sub_folders();
    ed.handle(&UiEvent::Pressed { path: sb.clone(), name: "SearchBox".into() });
    ed.handle(&UiEvent::MenuSelected { anchor: sb.clone(), name: "SearchBox".into(), index: 0 });
    assert_ne!(ed.browser.as_ref().unwrap().pane_sub_folders(), was);
    if !ed.browser.as_ref().unwrap().pane_sub_folders() {
        ed.handle(&UiEvent::Pressed { path: sb.clone(), name: "SearchBox".into() });
        ed.handle(&UiEvent::MenuSelected { anchor: sb.clone(), name: "SearchBox".into(), index: 0 });
    }
    // Option 1: File name contains "hollow".
    let opt1 = find(&ed, "Option1");
    let term = (ed.app.ctrl(&opt1).unwrap()).path_of("SearchTermBox").map(|p| [opt1.clone(), p].concat()).unwrap();
    ed.handle(&UiEvent::TextCommitted { path: term, name: "SearchTermBox".into(), text: "hollow".into() });
    // Option 2: File type Folder, matched with "any".
    let opt2 = find(&ed, "Option2");
    let ty = (ed.app.ctrl(&opt2).unwrap()).path_of("SearchType").map(|p| [opt2.clone(), p].concat()).unwrap();
    ed.handle(&UiEvent::Clicked { path: ty.clone(), name: "SearchType".into(), id: 0, on: false });
    ed.handle(&UiEvent::MenuSelected { anchor: ty.clone(), name: "SearchType".into(), index: 3 });
    let sub = (ed.app.ctrl(&opt2).unwrap()).path_of("SubSearchType").map(|p| [opt2.clone(), p].concat()).unwrap();
    ed.handle(&UiEvent::Clicked { path: sub.clone(), name: "SubSearchType".into(), id: 0, on: false });
    ed.handle(&UiEvent::MenuSelected { anchor: sub.clone(), name: "SubSearchType".into(), index: 3 });
    assert_eq!(ed.app.ctrl(&sub).unwrap().text, "Folder");
    let go = find(&ed, "DoSearchButton");
    // Search from the content root.
    ed.browser.as_mut().unwrap().browse(browser::content_dir());
    ed.handle(&UiEvent::Clicked { path: go.clone(), name: "DoSearchButton".into(), id: 0, on: false });
    let hits = ed.browser.as_ref().unwrap().entry_paths();
    assert!(hits.iter().any(|p| p.file_name().is_some_and(|n| n == "Hollow.geist")));
    assert!(hits.iter().any(|p| p.is_dir()));
    // Match all: only folders named like "hollow".
    let all = find(&ed, "MatchAllButton");
    ed.handle(&UiEvent::Clicked { path: all, name: "MatchAllButton".into(), id: 0, on: true });
    ed.handle(&UiEvent::Clicked { path: go, name: "DoSearchButton".into(), id: 0, on: false });
    let hits = ed.browser.as_ref().unwrap().entry_paths();
    assert!(hits.iter().all(|p| p.is_dir()));
    // Recent items from a quick search.
    ed.handle(&UiEvent::TextCommitted { path: sb.clone(), name: "SearchBox".into(), text: "Blister".into() });
    assert!(ed.browser.as_ref().unwrap().entry_paths().iter().any(|p| p.file_name().is_some_and(|n| n == "Blister.geist")));
    ed.handle(&UiEvent::Pressed { path: sb.clone(), name: "SearchBox".into() });
    ed.handle(&UiEvent::MenuSelected { anchor: sb.clone(), name: "SearchBox".into(), index: 4 });
    ed.handle(&UiEvent::MenuSelected { anchor: sb.clone(), name: "SearchBox".into(), index: 0 });
    assert!(ed.browser.as_ref().unwrap().entry_paths().iter().any(|p| p.file_name().is_some_and(|n| n == "Blister.geist")));
    // Leave the saved option as it was.
    if !was {
        ed.handle(&UiEvent::Pressed { path: sb.clone(), name: "SearchBox".into() });
        ed.handle(&UiEvent::MenuSelected { anchor: sb, name: "SearchBox".into(), index: 0 });
    }
}

/// Dreist #165 ([re:34a990] [re:3cdd80]): the slicer shows the preview
/// voice's position while it plays the slicer's file, from the slicer's
/// own preview or the browser's preview of the same file, and nothing for
/// another sample.
#[test]
fn slicer_shows_the_preview_position() {
    use dreist_gui::app::MouseKind;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let dir = preview_files("slice-play");
    let Some(list) = browser_list(&mut ed, &dir) else { return };
    let file = dir.join("a.wav");
    let browser_preview = |ed: &mut Editor| {
        ed.take_commands().into_iter().find_map(|c| match c {
            Command::Preview(Some(d)) => Some(std::sync::Arc::as_ptr(&d) as usize),
            _ => None,
        })
    };
    ed.browser.as_mut().unwrap().preview_mode = true;
    ed.handle(&UiEvent::Mouse { path: list.clone(), overload: "BrowserFileList".into(), kind: MouseKind::Down, x: 5.0, y: 2.0 });
    let ptr = browser_preview(&mut ed).expect("a.wav previews");
    assert!(ed.slicer.start(&ed.model, &file));
    ed.slicer.sync(&mut ed.app);
    let _ = ed.render_frame(1.0);
    ed.set_preview_position(Some((ptr, 120)));
    assert_eq!(ed.slicer.play, Some(120), "the browser's preview of the slicer's file");
    ed.set_preview_position(Some((ptr + 64, 130)));
    assert_eq!(ed.slicer.play, None, "another sample");
    ed.set_preview_position(None);
    assert_eq!(ed.slicer.play, None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A graph stroke (press, drags across steps, release) is one undo
/// step, and undoing it restores every step.
#[test]
fn graph_stroke_is_one_undo_step() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    ed.sync();
    let gp = ed.app.root.path_of("PatternGraph").unwrap();
    let h = ed.app.ctrl(&gp).unwrap().rect.h as f32;
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let sx = |st: usize| (st - lay.first_step) as f32 * lay.step_w + lay.step_w / 2.0;
    let ev = |kind, st: usize, y: f32| UiEvent::Mouse { path: gp.clone(), overload: "PatternGraph".into(), kind, x: sx(st), y };
    let f = lay.first_step;
    let before = ed.model.doc.clone();
    let steps = ed.history.undo.len();
    ed.handle(&ev(MouseKind::Down, f, h * 0.9));
    for k in 1..6 {
        ed.handle(&ev(MouseKind::Drag, f + k, h * 0.1));
    }
    ed.handle(&ev(MouseKind::Up, f + 5, h * 0.1));
    assert_ne!(ed.model.doc, before, "the stroke edited the pattern");
    assert_eq!(ed.history.undo.len(), steps + 1);
    let undo = ed.app.root.path_of("UndoButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: undo, name: "UndoButton".into(), id: 0, on: false });
    assert!(ed.model.doc == before, "one undo restores the whole stroke");
}

#[test]
fn graph_line_fine_erase_and_menu_from_step() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    if let Some(pp) = ed.pattern.as_mut() {
        pp.multi = false;
    }
    ed.sync();
    let gp = ed.app.root.path_of("PatternGraph").unwrap();
    let h = ed.app.ctrl(&gp).unwrap().rect.h as f32;
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let sx = |st: usize| (st - lay.first_step) as f32 * lay.step_w + lay.step_w / 2.0;
    let ev = |kind, st: usize, y: f32| UiEvent::Mouse { path: gp.clone(), overload: "PatternGraph".into(), kind, x: sx(st), y };
    let e = ed.model.engine;
    let vel = |ed: &Editor, st: usize| {
        let pat = ed.model.pattern(e, ed.model.current_pattern(e));
        pat.tracks[ed.model.pad[e]].steps[st].lanes[0]
    };
    let f = lay.first_step;
    // Option-drag: a line from 1.0 at the first step to 0.0 four steps on.
    ed.app.mods.alt = true;
    ed.handle(&ev(MouseKind::Down, f, 0.0));
    ed.handle(&ev(MouseKind::Drag, f + 4, h));
    ed.handle(&ev(MouseKind::Up, f + 4, h));
    ed.app.mods.alt = false;
    assert!((vel(&ed, f) - 1.0).abs() < 0.02 && (vel(&ed, f + 2) - 0.5).abs() < 0.02 && vel(&ed, f + 4) < 0.02, "line");
    // Shift: fine adjustment, 0.001 per pixel.
    ed.handle(&ev(MouseKind::Down, f + 6, h * 0.5));
    ed.app.mods.shift = true;
    ed.handle(&ev(MouseKind::Drag, f + 6, h * 0.5 - 100.0));
    ed.app.mods.shift = false;
    ed.handle(&ev(MouseKind::Up, f + 6, h * 0.5 - 100.0));
    assert!((vel(&ed, f + 6) - 0.6).abs() < 0.02, "fine {}", vel(&ed, f + 6));
    // Right-drag erases to the default.
    let def = dreist_formats::params::step_lane_default(0);
    ed.handle(&ev(MouseKind::RightDown, f, h));
    ed.handle(&ev(MouseKind::Drag, f + 2, h));
    ed.handle(&ev(MouseKind::Up, f + 2, h));
    assert!((vel(&ed, f + 1) - def).abs() < 1e-4);
    // Option-right: the menu, Insert Ramp Up from that step.
    ed.app.mods.alt = true;
    ed.handle(&ev(MouseKind::RightDown, f + 8, h));
    ed.app.mods.alt = false;
    // The menu and its Insert menu fit their items, not the graph's width.
    let narrow = |ed: &Editor| {
        let (mw, gw) = (ed.app.menu.as_ref().unwrap().w, ed.app.ctrl(&gp).unwrap().rect.w as f32);
        assert!(mw < 300.0 && mw < gw / 2.0, "menu {mw} wide, graph {gw}");
    };
    narrow(&ed);
    ed.handle(&UiEvent::MenuSelected { anchor: gp.clone(), name: "PatternGraph".into(), index: 12 });
    narrow(&ed);
    ed.handle(&UiEvent::MenuSelected { anchor: gp.clone(), name: "PatternGraph".into(), index: 0 });
    assert!(vel(&ed, f + 8) < 0.01, "ramp starts at the clicked step");
    assert!((vel(&ed, f + 6) - 0.6).abs() < 0.02, "steps before it untouched");
}

#[test]
fn graph_edit_on_a_selected_step_offsets_the_selection() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    if let Some(pp) = ed.pattern.as_mut() {
        pp.multi = false;
    }
    ed.sync();
    let gp = ed.app.root.path_of("PatternGraph").unwrap();
    let h = ed.app.ctrl(&gp).unwrap().rect.h as f32;
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let sx = |st: usize| (st - lay.first_step) as f32 * lay.step_w + lay.step_w / 2.0;
    let e = ed.model.engine;
    let t = ed.model.pad[e];
    let other = (t + 1) % 16;
    let f = lay.first_step;
    let vel = |ed: &Editor, tr: usize, st: usize| ed.model.pattern(e, ed.model.current_pattern(e)).tracks[tr].steps[st].lanes[0];
    let before = [vel(&ed, t, f), vel(&ed, t, f + 1), vel(&ed, t, f + 2), vel(&ed, other, f)];
    ed.pattern.as_mut().unwrap().selection = [(t, f), (t, f + 2), (other, f)].into_iter().collect();
    ed.handle(&UiEvent::Mouse { path: gp.clone(), overload: "PatternGraph".into(), kind: MouseKind::Down, x: sx(f), y: h * 0.75 });
    ed.handle(&UiEvent::Mouse { path: gp, overload: "PatternGraph".into(), kind: MouseKind::Up, x: sx(f), y: h * 0.75 });
    let d = 0.25 - before[0];
    assert!((vel(&ed, t, f) - 0.25).abs() < 0.02);
    assert!((vel(&ed, t, f + 2) - (before[2] + d).clamp(0.0, 1.0)).abs() < 0.02, "selected step moved by the delta");
    assert!((vel(&ed, other, f) - (before[3] + d).clamp(0.0, 1.0)).abs() < 0.02, "selection on another track too");
    assert_eq!(vel(&ed, t, f + 1), before[1], "unselected step untouched");
}

#[test]
fn midi_learn_of_a_graph_lane() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    if let Some(pp) = ed.pattern.as_mut() {
        pp.multi = false;
    }
    ed.sync();
    ed.learn.active = true;
    let ac = ed.app.root.path_of("SingleAutoControl").unwrap();
    let knob = [ac.clone(), (ed.app.ctrl(&ac).unwrap()).path_of("ScaleKnob").unwrap()].concat();
    ed.handle(&UiEvent::Pressed { path: knob, name: "ScaleKnob".into() });
    let t = ed.learn.target.clone().expect("target");
    assert_eq!(t.proto.kind, dreist_engine::binding::id::SET_INSTO_MIDI_GRAPH_VALUE);
    let e = ed.model.engine;
    assert_eq!(t.proto.index[4], ed.model.pad[e] as i32);
    assert_eq!(t.proto.value[1], ed.model.pattern_view[e].lane as f32);
    assert!(t.group.starts_with(&format!("Engine {} | Pattern", e + 1)), "{}", t.group);
    ed.midi_cc(1, 0, 20);
    let rows = crate::midimap::rows(&ed.model.doc);
    assert!(rows.iter().any(|r| r.locale() == "MIDI Ch 1 CC 20"), "{rows:?}");
}

#[test]
fn fx_chain_preset_menu_loads_and_steps() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 5;
    ed.sync();
    fn all(c: &Ctrl, name: &str, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.name == name && c.visible {
            out.push(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            all(k, name, path, out);
            path.pop();
        }
    }
    let mut combos = Vec::new();
    all(&ed.app.root, "PresetCombo", &mut Vec::new(), &mut combos);
    let pc = combos.first().cloned().expect("chain PresetCombo on the global mixer");
    let res = dreist_formats::paths::skin_dir();
    if fxchain::chain_presets(&res).is_empty() {
        return;
    }
    let chain_of = |ed: &Editor| {
        fn find(n: &dreist_formats::Node) -> Option<dreist_formats::Node> {
            if n.class == "EffectChain" && fxchain::chain_name(n).is_some() {
                return Some(n.clone());
            }
            n.children.iter().find_map(find)
        }
        find(&ed.model.doc)
    };
    // Next with no current preset loads the first one.
    let mut nexts = Vec::new();
    all(&ed.app.root, "PresetNext", &mut Vec::new(), &mut nexts);
    ed.handle(&UiEvent::Clicked { path: nexts[0].clone(), name: "PresetNext".into(), id: 0, on: false });
    let first = chain_of(&ed).and_then(|c| fxchain::chain_name(&c)).expect("a preset loaded");
    ed.handle(&UiEvent::Clicked { path: nexts[0].clone(), name: "PresetNext".into(), id: 0, on: false });
    let second = chain_of(&ed).and_then(|c| fxchain::chain_name(&c)).unwrap();
    assert_ne!(first, second);
    // Clear chain from the menu.
    ed.handle(&UiEvent::Clicked { path: pc.clone(), name: "PresetCombo".into(), id: 0, on: false });
    ed.handle(&UiEvent::MenuSelected { anchor: pc.clone(), name: "PresetCombo".into(), index: 1 });
    assert!(chain_of(&ed).is_none(), "cleared");
    // The chain header's Active button: 0x60, and prev / next disable.
    assert!(ed.app.ctrl(&nexts[0]).unwrap().enabled);
    let host = &nexts[0][..nexts[0].len() - 1];
    let active = (0..ed.app.ctrl(host).unwrap().children.len()).map(|i| [host, &[i]].concat()).find(|p| ed.app.ctrl(p).unwrap().name == "ActiveButton").expect("chain ActiveButton beside PresetNext");
    ed.handle(&UiEvent::Clicked { path: active.clone(), name: "ActiveButton".into(), id: 0, on: false });
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SET_FX_CHAIN_ACTIVE && m.value[0] == 0.0)), "{cmds:?}");
    ed.sync();
    assert!(!ed.app.ctrl(&nexts[0]).unwrap().enabled, "prev / next follow the chain's active state");
    assert!(!ed.app.ctrl(&active).unwrap().on);
}

#[test]
fn slicer_slides_over_the_main_panel() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let f = dreist_formats::legacy::demo("Hits/Cymbals/CY Cym Ar82 01 C2A St GB.wav");
    if !ed.open_slicer(&f) {
        return;
    }
    let ov = ed.app.root.path_of("SlicerOverlay").unwrap();
    let main = ed.app.root.path_of("MainPanel").unwrap();
    assert_eq!(ed.app.ctrl(&ov).unwrap().rect.w, ed.app.ctrl(&main).unwrap().rect.w);
    std::thread::sleep(std::time::Duration::from_millis(370));
    ed.animate();
    let panel = [ov.clone(), vec![0]].concat();
    assert_eq!(ed.app.ctrl(&panel).unwrap().rect.y, 0);
    if let Ok(f) = std::env::var("DREIST_SHOT") {
        ed.render(1.0).save_png(f).unwrap();
    }
}

/// Dreist #187: a stereo file shows two lanes in the slice view, left
/// above right; a file loud on the left and silent on the right draws in
/// the upper lane only.
#[test]
fn slicer_draws_stereo_files_in_two_lanes() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let dir = std::env::temp_dir().join(format!("dreist-stereo-lanes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("left only.wav");
    let left: Vec<f32> = (0..44100).map(|i| (i as f32 * 0.05).sin() * 0.9).collect();
    dreist_engine::write_wav(&f, 44100, &left, &vec![0.0; 44100]).unwrap();
    let quiet = dir.join("quiet.wav");
    dreist_engine::write_wav(&quiet, 44100, &vec![0.0; 44100], &vec![0.0; 44100]).unwrap();
    assert!(ed.open_slicer(&quiet));
    std::thread::sleep(std::time::Duration::from_millis(370));
    ed.animate();
    let wave = find_overload(&ed.app.root, "SliceWaveEditor", None, &mut Vec::new()).expect("slice view");
    let r = ed.app.abs_rect(&wave);
    let top = r.y + crate::timeline::WAVE_TOP as i32;
    let lane = (r.y + r.h - top) / 2;
    let silent = ed.render_frame(1.0).clone();
    assert!(ed.open_slicer(&f));
    ed.app.dirty = true;
    let loud = ed.render_frame(1.0).clone();
    let changed = |y0: i32, y1: i32| {
        let mut n = 0;
        for y in y0..y1 {
            for x in (r.x + 4)..(r.x + r.w - 4) {
                if loud.pixel(x as u32, y as u32) != silent.pixel(x as u32, y as u32) {
                    n += 1;
                }
            }
        }
        n
    };
    let (upper, lower) = (changed(top, top + lane), changed(top + lane, top + 2 * lane));
    assert!(upper > 1000, "the left channel fills the upper lane: {upper}");
    assert!(lower * 10 < upper, "the silent right channel leaves the lower lane as it was: {lower} vs {upper}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn modulated_knob_centre_edits_the_base_and_ring_the_depth() {
    use dreist_gui::app::MouseButton;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.source = 5;
    ed.sync();
    let Some(k) = ed.app.root.path_of("VoicePan") else { return };
    assert_eq!(ed.app.ctrl(&k).unwrap().attr("editingDepth"), Some("true"));
    let (ox, oy) = ed.app.origin(&k);
    let r = ed.app.ctrl(&k).unwrap().rect;
    let drag = |ed: &mut Editor, x: f32, y: f32| {
        ed.take_commands();
        for e in ed.app.mouse_move(x, y) {
            ed.handle(&e);
        }
        for e in ed.app.mouse_down(MouseButton::Left) {
            ed.handle(&e);
        }
        for e in ed.app.mouse_move(x, y - 40.0) {
            ed.handle(&e);
        }
        for e in ed.app.mouse_up(MouseButton::Left) {
            ed.handle(&e);
        }
        ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { Some(m) } else { None }).rfind(|m| m.kind == dreist_engine::binding::id::SET_LAYER_PARAMETER)
    };
    // Centre: the base (source 0).
    let m = drag(&mut ed, (ox + r.w / 2) as f32, (oy + r.h / 2) as f32).expect("base edit");
    assert_eq!(m.value[2], 0.0);
    // Corner (outside the centre circle): the depth for source 5 (a
    // press apart from the first: a double click starts no drag).
    std::thread::sleep(std::time::Duration::from_millis(410));
    let m = drag(&mut ed, ox as f32 + 1.0, oy as f32 + 1.0).expect("depth edit");
    assert_eq!(m.value[2], 5.0);
}

#[test]
fn envelope_sliders_take_the_selected_sources_depth() {
    use dreist_gui::app::MouseButton;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.source = 5;
    ed.sync();
    let Some(k) = ed.app.root.path_of("AmpEnvAttack") else { return };
    assert_eq!(ed.app.ctrl(&k).unwrap().class, "CtrlTransmodSlider");
    assert_eq!(ed.app.ctrl(&k).unwrap().attr("editingDepth"), Some("true"));
    let (ox, oy) = ed.app.origin(&k);
    let r = ed.app.ctrl(&k).unwrap().rect;
    let drag = |ed: &mut Editor, x: f32, y: f32| {
        ed.take_commands();
        for e in ed.app.mouse_move(x, y) {
            ed.handle(&e);
        }
        for e in ed.app.mouse_down(MouseButton::Left) {
            ed.handle(&e);
        }
        for e in ed.app.mouse_move(x, y - 40.0) {
            ed.handle(&e);
        }
        for e in ed.app.mouse_up(MouseButton::Left) {
            ed.handle(&e);
        }
        ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { Some(m) } else { None }).rfind(|m| m.kind == dreist_engine::binding::id::SET_LAYER_PARAMETER)
    };
    // The modulation strip (right edge): the depth for source 5.
    let m = drag(&mut ed, (ox + r.w) as f32 - 1.0, (oy + r.h / 2) as f32).expect("depth edit");
    assert_eq!(m.value[0], dreist_formats::LayerParam::AmpEnvAttack as u8 as f32);
    assert_eq!(m.value[2], 5.0);
    // With no source selected the slider edits the base.
    ed.model.source = 0;
    ed.sync();
    assert_eq!(ed.app.ctrl(&k).unwrap().attr("editingDepth"), None);
    std::thread::sleep(std::time::Duration::from_millis(410));
    let m = drag(&mut ed, (ox + r.w / 2) as f32, (oy + r.h / 2) as f32).expect("base edit");
    assert_eq!(m.value[2], 0.0);
}

/// [re:c4583c] [re:c9b4e9]: the layer panel's transmod controls show the
/// selected layer's live values (−1 as 0); an unchanged value leaves the
/// mark alone, and another pad's values are ignored.
#[test]
fn live_values_move_the_layer_panel_marks() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.sync();
    let Some(k) = ed.app.root.path_of("AmpEnvAttack") else { return };
    let Some(cut) = ed.app.root.path_of("Cutoff") else { return };
    let mut live = dreist_engine::livemod::LiveSnapshot { view: ed.live_view(), ..Default::default() };
    live.layers[0][dreist_formats::LayerParam::AmpEnvAttack as usize] = 0.4;
    ed.set_live(&live);
    let mark = |ed: &Editor, p: &[usize]| ed.app.ctrl(p).unwrap().attr("modPosition").map(str::to_string);
    assert_eq!(mark(&ed, &k).as_deref(), Some("0.4"));
    assert_eq!(mark(&ed, &cut).as_deref(), Some("0"), "nothing played: 0");
    // Another pad's snapshot leaves the marks.
    let mut other = live.clone();
    other.view.pad = 5;
    other.layers[0][dreist_formats::LayerParam::AmpEnvAttack as usize] = 0.9;
    ed.set_live(&other);
    assert_eq!(mark(&ed, &k).as_deref(), Some("0.4"));
}

/// [re:d45697] [re:37ad21]: a slot's knobs show the parameters the slot
/// used; an S&H display keeps the pushed outputs.
#[test]
fn live_values_move_the_modulator_slots() {
    let mut doc = project::new_document();
    let mut m = dreist_formats::Node::new("Modulator", Some("Modulator0"));
    m.set("Type", "SampleAndHold");
    doc.children.push(m);
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(doc)) else { return };
    ed.model.utility_tab = 1;
    ed.sync();
    let sp = ed.transmod.slots_path().map(<[usize]>::to_vec).expect("slots");
    let k = ed.app.ctrl(&sp).and_then(|c| c.path_of("Control1")).map(|p| [sp.clone(), p].concat()).expect("slot 0's rate knob");
    let mut live = dreist_engine::livemod::LiveSnapshot { view: ed.live_view(), ..Default::default() };
    live.mod_params[0][1] = 0.3;
    live.mod_out[0] = 0.8;
    ed.set_live(&live);
    assert_eq!(ed.app.ctrl(&k).unwrap().attr("modPosition"), Some("0.3"));
}

#[test]
fn modulator_retrigger_flashes_its_source_button() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let Some(f) = ed.app.root.path_of("FlashSrc5") else { return };
    assert_eq!(ed.app.ctrl(&f).unwrap().attr("alpha"), Some("0"));
    ed.modulators_triggered(1 << 5);
    ed.animate();
    let a: f32 = ed.app.ctrl(&f).unwrap().attr("alpha").unwrap().parse().unwrap();
    assert!(a > 0.9, "{a}");
    std::thread::sleep(std::time::Duration::from_millis(520));
    ed.animate();
    assert_eq!(ed.app.ctrl(&f).unwrap().attr_f32("alpha", 1.0), 0.0);
}

#[test]
fn dialogs_slide_in_from_the_top_and_out() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let Some(ov) = ed.app.root.path_of("PreferencesOverlay") else { return };
    let dialog = [ov.clone(), vec![0]].concat();
    ed.show_modal("preferences");
    assert!(ed.app.ctrl(&ov).unwrap().visible);
    assert!(ed.app.ctrl(&dialog).unwrap().rect.y < 0, "starts above the window");
    std::thread::sleep(std::time::Duration::from_millis(520));
    ed.animate();
    let r = ed.app.ctrl(&dialog).unwrap().rect;
    assert_eq!(r.y, 0);
    assert_eq!(r.x, ed.app.ctrl(&ov).unwrap().rect.w / 2 - r.w / 2);
    let cancel = (ed.app.ctrl(&ov).unwrap()).path_of("CancelButton").map(|p| [ov.clone(), p].concat()).expect("cancel");
    ed.handle(&UiEvent::Clicked { path: cancel, name: "CancelButton".into(), id: 0, on: false });
    assert!(ed.app.ctrl(&ov).unwrap().visible, "visible while sliding out");
    std::thread::sleep(std::time::Duration::from_millis(520));
    ed.animate();
    assert!(!ed.app.ctrl(&ov).unwrap().visible);
}

#[test]
fn marker_buttons_only_in_learn_mode() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.sync();
    let Some(ps) = ed.app.root.path_of("PS") else { return };
    assert!(!ed.app.ctrl(&ps).unwrap().visible, "hidden outside learn");
    ed.set_learn(true);
    assert!(ed.app.ctrl(&ps).unwrap().visible);
    ed.handle(&UiEvent::Pressed { path: ps.clone(), name: "PS".into() });
    let t = ed.learn.target.clone().expect("learn target");
    assert_eq!(t.proto.kind, dreist_engine::binding::id::SET_LAYER_START_SAMPLE01);
    assert_eq!(t.name, "Play Start");
    assert!(t.group.starts_with("Engine 1 | Pad 1 | Layer 1"), "{}", t.group);
    ed.set_learn(false);
    assert!(!ed.app.ctrl(&ps).unwrap().visible);
}

#[test]
fn effect_panels_fold_on_header_double_click() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 5;
    ed.sync();
    let res = dreist_formats::paths::skin_dir();
    if fxchain::chain_presets(&res).is_empty() {
        return;
    }
    fn shown(c: &Ctrl, name: &str, path: &mut Vec<usize>) -> Option<Vec<usize>> {
        if !c.visible {
            return None;
        }
        if c.name == name {
            return Some(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if let Some(p) = shown(k, name, path) {
                return Some(p);
            }
            path.pop();
        }
        None
    }
    let Some(next) = shown(&ed.app.root, "PresetNext", &mut Vec::new()) else { return };
    ed.handle(&UiEvent::Clicked { path: next.clone(), name: "PresetNext".into(), id: 0, on: false });
    ed.sync();
    fn panels(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.attr("fxSlot").is_some() {
            out.push(path.clone());
            return;
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            panels(k, path, out);
            path.pop();
        }
    }
    let mut ps = Vec::new();
    panels(&ed.app.root, &mut Vec::new(), &mut ps);
    // The chain on the shown page.
    let visible = |ed: &Editor, p: &[usize]| (1..=p.len()).all(|n| ed.app.ctrl(&p[..n]).is_some_and(|c| c.visible));
    ps.retain(|p| visible(&ed, p));
    assert!(ps.len() >= 2, "a chain preset with two effects");
    let (p0, p1) = (ps[0].clone(), ps[1].clone());
    let w0 = ed.app.ctrl(&p0).unwrap().rect.w;
    let x1 = ed.app.ctrl(&p1).unwrap().rect.x;
    let active = |ed: &Editor| ed.app.ctrl(&p0).unwrap().find("ActiveButton").map(|c| c.visible);
    assert_eq!(active(&ed), Some(true));
    // Double click in the header (clear of its buttons).
    let (ox, oy) = ed.app.origin(&p0);
    ed.app.mouse_move(ox as f32 + 100.0, oy as f32 + 5.0);
    for _ in 0..2 {
        for e in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
            ed.handle(&e);
        }
        ed.app.mouse_up(dreist_gui::app::MouseButton::Left);
    }
    // Collapse start hides the controls at once.
    assert_eq!(active(&ed), Some(false));
    std::thread::sleep(std::time::Duration::from_millis(400));
    ed.animate();
    let c = ed.app.ctrl(&p0).unwrap();
    assert_eq!(c.rect.w, 20);
    assert!(dreist_gui::collapse::is_iconic(c));
    assert_eq!(ed.app.ctrl(&p1).unwrap().rect.x, x1 - w0 + 20, "siblings re-stack");
    for e in ed.app.fold(&p0, false) {
        ed.handle(&e);
    }
    std::thread::sleep(std::time::Duration::from_millis(400));
    ed.animate();
    assert_eq!(ed.app.ctrl(&p0).unwrap().rect.w, w0);
    assert_eq!(ed.app.ctrl(&p1).unwrap().rect.x, x1);
    assert_eq!(active(&ed), Some(true), "expand end shows them");
}

#[test]
fn effect_header_drag_moves_the_effect() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    // The engine's chain: a factory chain preset with two effects or more.
    let res = dreist_formats::paths::skin_dir();
    let Some(chain) = fxchain::chain_presets(&res).iter().filter_map(|p| fxchain::load_chain(p)).find(|c| c.children.iter().filter(|e| e.class == "Effect").count() >= 2) else { return };
    let eng = ed.model.engine_mut(0);
    eng.children.retain(|c| c.class != "EffectChain");
    eng.children.push(chain);
    // The global mixer in Effects mode shows the engine's chain.
    ed.model.editor_tab = 5;
    ed.sync();
    fn find(c: &Ctrl, path: &mut Vec<usize>, f: &dyn Fn(&Ctrl) -> bool) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            if !k.visible {
                continue;
            }
            path.push(i);
            if f(k) || find(k, path, f) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut mg = Vec::new();
    assert!(find(&ed.app.root, &mut mg, &|k| k.name == "ModeGroup"));
    mg.push(ed.app.ctrl(&mg).unwrap().children.len() - 1);
    ed.handle(&UiEvent::Clicked { path: mg, name: "x".into(), id: 0, on: true });
    ed.sync();
    fn panels(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.attr("fxSlot").is_some() {
            out.push(path.clone());
            return;
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            panels(k, path, out);
            path.pop();
        }
    }
    let mut ps = Vec::new();
    panels(&ed.app.root, &mut Vec::new(), &mut ps);
    let visible = |ed: &Editor, p: &[usize]| (1..=p.len()).all(|n| ed.app.ctrl(&p[..n]).is_some_and(|c| c.visible));
    ps.retain(|p| visible(&ed, p));
    assert!(ps.len() >= 2, "the chain's panels");
    let (p0, p1) = (ps[0].clone(), ps[1].clone());
    let kinds = |ed: &Editor| fxchain::effects(&ed.model, fxchain::Target::Engine(0)).iter().map(|(_, k, _)| *k).collect::<Vec<_>>();
    let before = kinds(&ed);
    // Drag the first header onto the right half of the second panel.
    let (ox, oy) = ed.app.origin(&p0);
    let (qx, _) = ed.app.origin(&p1);
    let w1 = ed.app.ctrl(&p1).unwrap().rect.w as f32;
    ed.app.mouse_move(ox as f32 + 100.0, oy as f32 + 5.0);
    for e in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
        ed.handle(&e);
    }
    for e in ed.app.mouse_move(qx as f32 + w1 - 20.0, oy as f32 + 60.0) {
        ed.handle(&e);
    }
    for e in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
        ed.handle(&e);
    }
    let after = kinds(&ed);
    assert_eq!(after[0], before[1]);
    assert_eq!(after[1], before[0]);
}

#[test]
fn scene_panel_pattern_selectors() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    let Some(sc) = ed.app.root.path_of("ScenePanel").or_else(|| ed.app.root.path_of("SnapshotToNextButton").map(|p| p[..p.len() - 1].to_vec())) else { return };
    // The Selectors under the scene page (not the pattern panel's).
    fn all(c: &Ctrl, name: &str, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.name == name {
            out.push(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            all(k, name, path, out);
            path.pop();
        }
    }
    let mut sels = Vec::new();
    all(&ed.app.root, "Selectors", &mut Vec::new(), &mut sels);
    let _ = sc;
    let scene_sel = sels
        .iter()
        .find(|s| {
            ed.app.ctrl(s).is_some_and(|c| c.find("Key5").is_some())
                && (1..s.len()).any(|n| ed.app.ctrl(&s[..n]).is_some_and(|c| c.find("SnapshotToNextButton").is_some() && c.find("GraphCombo").is_none()))
        })
        .cloned();
    let ss = scene_sel.expect("scene panel selectors");
    let key = [ss.clone(), (ed.app.ctrl(&ss).unwrap()).path_of("Key5").unwrap()].concat();
    ed.handle(&UiEvent::Clicked { path: key.clone(), name: "Key5".into(), id: 0, on: true });
    let e = ed.model.engine;
    assert_eq!(ed.model.current_pattern(e), 5);
    assert!(ed.app.ctrl(&key).unwrap().on);
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SELECT_PATTERN && m.index[3] == 5)));
    if let Ok(out) = std::env::var("DREIST_SELECTOR_SHOT") {
        ed.sync();
        ed.render(1.0).save_png(out).unwrap();
    }
}

#[test]
fn song_pattern_buttons_change_the_selection() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 2;
    ed.sync();
    let body = ed.app.root.path_of("SongBody").unwrap();
    let (bx, by) = ed.app.origin(&body);
    let click = |ed: &mut Editor, x: f32, y: f32| {
        for ev in ed.app.mouse_move(x, y) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_down(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
        for ev in ed.app.mouse_up(dreist_gui::app::MouseButton::Left) {
            ed.handle(&ev);
        }
    };
    let song = |ed: &Editor| ed.model.doc.children.iter().find(|c| c.class == "SongSequencer").map(dreist_engine::song::Song::from_node).unwrap();
    let next = ed.app.root.path_of("NextPatternButton").unwrap();
    assert!(!ed.app.ctrl(&next).unwrap().enabled, "disabled without a selection");
    // Insert a part (selected), then step its pattern.
    click(&mut ed, bx as f32 + 5.0, by as f32 + 30.0);
    assert!(ed.app.ctrl(&next).unwrap().enabled);
    ed.handle(&UiEvent::Clicked { path: next.clone(), name: "NextPatternButton".into(), id: 0, on: false });
    assert_eq!(song(&ed).tracks[0][0].pattern, 1);
    let prev = ed.app.root.path_of("PrevPatternButton").unwrap();
    for _ in 0..3 {
        ed.handle(&UiEvent::Clicked { path: prev.clone(), name: "PrevPatternButton".into(), id: 0, on: false });
    }
    assert_eq!(song(&ed).tracks[0][0].pattern, 0, "clamped at 0");
    let sel = ed.app.root.path_of("SelectPatternButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: sel.clone(), name: "SelectPatternButton".into(), id: 0, on: false });
    ed.handle(&UiEvent::MenuSelected { anchor: sel, name: "SelectPatternButton".into(), index: 5 });
    ed.app.menu = None;
    assert_eq!(song(&ed).tracks[0][0].pattern, 5);
    // Click the part: its part buttons appear inside it.
    click(&mut ed, bx as f32 + 5.0, by as f32 + 30.0);
    ed.sync();
    let pn = ed.app.root.path_of("PartNextPatternButton").unwrap();
    assert!(ed.app.ctrl(&pn).unwrap().visible);
    ed.handle(&UiEvent::Clicked { path: pn, name: "PartNextPatternButton".into(), id: 0, on: false });
    assert_eq!(song(&ed).tracks[0][0].pattern, 6);
    // Erase: press / release post e_songSetEraseState.
    // The song panel's EraseButton (the pads panel has one too).
    let dup = ed.app.root.path_of("DuplicateButton").unwrap();
    let er = (1..dup.len()).rev().find_map(|n| (ed.app.ctrl(&dup[..n]).unwrap()).path_of("EraseButton").map(|p| [dup[..n].to_vec(), p].concat())).unwrap();
    let _ = ed.take_commands();
    ed.handle(&UiEvent::Pressed { path: er.clone(), name: "EraseButton".into() });
    ed.handle(&UiEvent::Clicked { path: er, name: "EraseButton".into(), id: 0, on: false });
    let cmds = ed.take_commands();
    let erase: Vec<f32> = cmds.iter().filter_map(|c| if let Command::Message(m) = c { (m.kind == dreist_engine::binding::id::SONG_SET_ERASE_STATE).then_some(m.value[0]) } else { None }).collect();
    assert_eq!(erase, vec![1.0, 0.0]);
}

#[test]
fn drag_and_drop_pads_patterns_and_browser_files() {
    use dreist_gui::app::{Mods, MouseKind};
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    fn find(c: &dreist_gui::Ctrl, f: &dyn Fn(&dreist_gui::Ctrl) -> bool, path: &mut Vec<usize>) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if f(k) || find(k, f, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let by = |ed: &Editor, f: &dyn Fn(&dreist_gui::Ctrl) -> bool| {
        let mut v = Vec::new();
        assert!(find(&ed.app.root, f, &mut v));
        v
    };
    let pad = |ed: &Editor, i: usize| by(ed, &|k| k.overload == "EditorPad" && k.attr("padIndex") == Some(&i.to_string()));
    let e = ed.model.engine;
    let sample = |ed: &Editor, p: usize, l: usize| ed.model.layer_node(e, p, l).and_then(|n| n.attr("AudioFileName")).map(std::path::PathBuf::from);
    let name = |ed: &Editor, p: usize| ed.model.pad_node(e, p).map(|n| n.to_xml());
    let (n1, n2) = (name(&ed, 1), name(&ed, 2));
    // Plain drop swaps; the target becomes the selected pad.
    let (a, b) = (pad(&ed, 1), pad(&ed, 2));
    ed.handle(&UiEvent::Dropped { from: a.clone(), to: b.clone(), x: 0.0, y: 0.0 });
    assert_eq!(ed.model.pad[e], 2);
    assert_eq!(name(&ed, 1).map(|s| s.replace("Pad2", "Pad1")), n2.clone().map(|s| s.replace("Pad2", "Pad1")));
    assert_eq!(name(&ed, 2).map(|s| s.replace("Pad1", "Pad2")), n1.clone().map(|s| s.replace("Pad1", "Pad2")));
    // Alt copies 2 onto 3.
    ed.app.mods = Mods { alt: true, ..Mods::default() };
    let c = pad(&ed, 3);
    ed.handle(&UiEvent::Dropped { from: b.clone(), to: c.clone(), x: 0.0, y: 0.0 });
    assert_eq!(sample(&ed, 3, 0), sample(&ed, 2, 0));
    assert!(ed.history.undo.back().is_some_and(|u| u.0.starts_with("Copying pad 3 to pad 4")), "{:?}", ed.history.undo.back().map(|u| &u.0));
    ed.app.mods = Mods::default();
    // Pattern keys: swap.
    let key = |ed: &Editor, n: usize| by(ed, &|k| k.overload == "PatternSelector" && k.name == format!("Key{n}"));
    let pat = |ed: &Editor, n: usize| ed.model.pattern_node(e, n).map_or(0, |p| p.children.len());
    let (p0, p5) = (pat(&ed, 0), pat(&ed, 5));
    ed.handle(&UiEvent::Dropped { from: key(&ed, 0), to: key(&ed, 5), x: 0.0, y: 0.0 });
    assert_eq!((pat(&ed, 0), pat(&ed, 5)), (p5, p0));
    assert_eq!(ed.model.current_pattern(e), 5);
    // Browser: cmd-click two audio files, drop on pad 6 → pads 6 and 7.
    let dir = std::env::temp_dir().join(format!("dreist-dnd-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    for f in ["a.wav", "b.wav", "c.wav"] {
        let _ = std::fs::write(dir.join(f), b"");
    }
    ed.browser.as_mut().unwrap().browse(dir.clone());
    let list = by(&ed, &|k| k.overload == "BrowserFileList");
    let down = |ed: &mut Editor, row: f32| ed.handle(&UiEvent::Mouse { path: list.clone(), overload: "BrowserFileList".into(), kind: MouseKind::Down, x: 5.0, y: row * 18.0 + 2.0 });
    down(&mut ed, 0.0);
    ed.app.mods = Mods { cmd: true, ..Mods::default() };
    down(&mut ed, 2.0);
    ed.app.mods = Mods::default();
    assert_eq!(ed.browser.as_ref().unwrap().drag_items(), vec![dir.join("a.wav"), dir.join("c.wav")]);
    // A press on the selection keeps it for the drag.
    down(&mut ed, 2.0);
    ed.handle(&UiEvent::Dropped { from: list.clone(), to: pad(&ed, 6), x: 0.0, y: 0.0 });
    ed.handle(&UiEvent::Mouse { path: list.clone(), overload: "BrowserFileList".into(), kind: MouseKind::Up, x: -50.0, y: 0.0 });
    assert_eq!(sample(&ed, 6, 0), Some(dir.join("a.wav")));
    assert_eq!(sample(&ed, 7, 0), Some(dir.join("c.wav")));
    assert_eq!(ed.browser.as_ref().unwrap().drag_items().len(), 2);
    // One file with alt goes to the first free layer.
    down(&mut ed, 1.0);
    ed.handle(&UiEvent::Mouse { path: list.clone(), overload: "BrowserFileList".into(), kind: MouseKind::Up, x: 5.0, y: 20.0 });
    ed.app.mods = Mods { alt: true, ..Mods::default() };
    ed.handle(&UiEvent::Dropped { from: list.clone(), to: pad(&ed, 6), x: 0.0, y: 0.0 });
    ed.app.mods = Mods::default();
    assert_eq!(sample(&ed, 6, 1), Some(dir.join("b.wav")));
    // A locked pad takes nothing.
    padmenu::set_lock(ed.model.pad_mut(e, 8), true);
    ed.handle(&UiEvent::Dropped { from: list.clone(), to: pad(&ed, 8), x: 0.0, y: 0.0 });
    assert_eq!(sample(&ed, 8, 0).filter(|f| f.starts_with(&dir)), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sample_load_sets_holds_names_pads_and_respects_locks() {
    let wav = demo("Hits/Cymbals/CY Cym Ar82 01 C2A St GB.wav");
    if !wav.exists() {
        return;
    }
    let (frames, sr) = dreist_engine::audio::info(&wav).expect("header info");
    let mut m = Model::new(project::new_document());
    assert!(browser::load_sample_into_layer(&mut m, 0, 3, 0, &wav));
    let n = m.layer_node(0, 3, 0).unwrap();
    let get = |q: dreist_formats::params::LayerParam| q.default_value().clamp(0.0, 1.0);
    let want = dreist_engine::hold::reset_hold_time(&get, false, frames as f64, frames as f64, sr, false);
    assert!((n.f32("AmpEnvHold").unwrap() - want).abs() < 1e-6);
    assert_eq!(n.f32("FreeEnvHold"), n.f32("AmpEnvHold"));
    assert_eq!(m.pad_name(0, 3).as_deref(), Some("P4 CY Cym Ar82 01 C2A St GB"));
    // A second sample keeps the automatic name only while one sample is
    // present: with two the name stays.
    assert!(browser::load_sample_into_layer(&mut m, 0, 3, 1, &wav));
    assert_eq!(m.pad_name(0, 3).as_deref(), Some("P4 CY Cym Ar82 01 C2A St GB"));
    // Locked pads take nothing.
    padmenu::set_lock(m.pad_mut(0, 5), true);
    assert!(!browser::load_sample_into_layer(&mut m, 0, 5, 0, &wav));
    assert!(!m.layer(0, 5, 0).valid);
}

#[test]
fn finder_files_drop_onto_pads() {
    let wav = demo("Hits/Cymbals/CY Cym Ar82 01 C2A St GB.wav");
    if !wav.exists() {
        return;
    }
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    fn pad(c: &Ctrl, idx: &str, path: &mut Vec<usize>) -> Option<Vec<usize>> {
        if c.overload == "EditorPad" && c.attr("padIndex") == Some(idx) {
            return Some(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if let Some(p) = pad(k, idx, path) {
                return Some(p);
            }
            path.pop();
        }
        None
    }
    let Some(p2) = pad(&ed.app.root, "2", &mut Vec::new()) else { return };
    ed.handle(&UiEvent::Files { to: p2.clone(), files: vec![wav.clone()], x: 0.0, y: 0.0, dropped: false });
    assert_eq!(ed.app.cursor, dreist_gui::cursor::Cursor::image("DragAudio"));
    ed.handle(&UiEvent::Files { to: p2, files: vec![wav.clone()], x: 0.0, y: 0.0, dropped: true });
    let e = ed.model.engine;
    assert!(ed.model.layer(e, 2, 0).valid);
}

#[test]
fn dragging_files_over_the_pads_flashes_one_pad_per_file() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let Some(m) = ed.pads_matrix() else { return };
    let mc = ed.app.ctrl(&m).unwrap().clone();
    let slot = mc.children.iter().position(|c| c.attr("padIndex") == Some("1")).unwrap();
    let mut to = m.clone();
    to.push(slot);
    let (ox, oy) = ed.app.origin(&to);
    let files: Vec<std::path::PathBuf> = ["a.wav", "b.wav", "c.wav"].iter().map(std::path::PathBuf::from).collect();
    ed.handle(&UiEvent::Files { to: to.clone(), files: files.clone(), x: ox as f32 + 5.0, y: oy as f32 + 5.0, dropped: false });
    ed.animate();
    let lit = |ed: &Editor| -> Vec<String> {
        let mc = ed.app.ctrl(&m).unwrap();
        mc.children.iter().filter(|c| c.attr("flashAlpha").is_some()).filter_map(|c| c.attr("padIndex").map(str::to_string)).collect()
    };
    let mut got = lit(&ed);
    got.sort();
    assert_eq!(got, vec!["1", "2", "3"]);
    // Leaving the pads ends the loops; the flashes then fade out.
    ed.handle(&UiEvent::Files { to: Vec::new(), files, x: 0.0, y: 0.0, dropped: false });
    std::thread::sleep(std::time::Duration::from_millis(250));
    ed.animate();
    assert!(lit(&ed).is_empty());
    // A click flashes the pad.
    let ev = UiEvent::Mouse { path: to.clone(), overload: "EditorPad".into(), kind: dreist_gui::app::MouseKind::Down, x: 5.0, y: 5.0 };
    ed.handle(&ev);
    ed.animate();
    assert_eq!(lit(&ed), vec!["1"]);
}

#[test]
fn dragging_a_pattern_key_highlights_the_target_key() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    fn key(c: &Ctrl, name: &str, path: &mut Vec<usize>) -> Option<Vec<usize>> {
        if c.overload == "PatternSelector" && c.name == name {
            return Some(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if let Some(p) = key(k, name, path) {
                return Some(p);
            }
            path.pop();
        }
        None
    }
    let (Some(k0), Some(k1)) = (key(&ed.app.root, "Key0", &mut Vec::new()), key(&ed.app.root, "Key1", &mut Vec::new())) else { return };
    ed.handle(&UiEvent::DragOver { from: k0.clone(), to: k1.clone(), x: 0.0, y: 0.0 });
    assert_eq!(ed.app.ctrl(&k1).unwrap().attr("dragAlpha"), Some("0"));
    // One 1/30 s tick (+25), or more on a slow machine: wait up to 1 s for it.
    for _ in 0..25 {
        std::thread::sleep(std::time::Duration::from_millis(40));
        ed.animate();
        if ed.app.ctrl(&k1).unwrap().attr("dragAlpha") != Some("0") {
            break;
        }
    }
    assert!(matches!(ed.app.ctrl(&k1).unwrap().attr("dragAlpha"), Some("25" | "50" | "75" | "100")));
    // Back over the source: no highlight.
    ed.handle(&UiEvent::DragOver { from: k0.clone(), to: k0.clone(), x: 0.0, y: 0.0 });
    assert!(ed.app.ctrl(&k1).unwrap().attr("dragAlpha").is_none());
}

#[test]
fn utility_splitter_drags_and_collapses() {
    use dreist_gui::app::MouseButton;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let Some(sp) = ed.app.root.path_of("UtilitySplitter") else { return };
    let (ox, oy) = ed.app.origin(&sp);
    let c = ed.app.ctrl(&sp).unwrap().clone();
    let bar = dreist_gui::splitter::bar(&c);
    let start = dreist_gui::splitter::position(&c);
    let (bx, by) = ((ox + bar.x + bar.w / 2) as f32, (oy + bar.y + bar.h / 2) as f32);
    ed.app.mouse_move(bx, by);
    assert_eq!(ed.app.cursor, dreist_gui::cursor::Cursor::LeftRight);
    ed.app.mouse_down(MouseButton::Left);
    let evs = ed.app.mouse_move(bx + 50.0, by);
    assert!(matches!(evs.as_slice(), [UiEvent::Split { pos, end: false, .. }] if *pos == start + 50));
    let evs = ed.app.mouse_up(MouseButton::Left);
    for e in &evs {
        ed.handle(e);
    }
    let c = ed.app.ctrl(&sp).unwrap();
    let p0 = c.children.iter().find(|k| k.display_name == "SplitterPanel0").unwrap();
    assert_eq!(p0.rect.w, start + 50);
    // Clamped where the main column keeps its 832 px (1390 − 8 − 832; in
    // a wider window, at intMaxSize0 = 600).
    std::thread::sleep(std::time::Duration::from_millis(450));
    let bx = bx + 50.0;
    ed.app.mouse_move(bx, by);
    ed.app.mouse_down(MouseButton::Left);
    ed.app.mouse_move(bx + 900.0, by);
    ed.app.mouse_up(MouseButton::Left);
    assert_eq!(dreist_gui::splitter::position(ed.app.ctrl(&sp).unwrap()), 550);
    // A double click collapses panel 0 (optDbClkCollapse1 false), animated.
    std::thread::sleep(std::time::Duration::from_millis(450));
    let bx = (ox + 550 + bar.w / 2) as f32;
    ed.app.mouse_move(bx, by);
    for _ in 0..2 {
        ed.app.mouse_down(MouseButton::Left);
        ed.app.mouse_up(MouseButton::Left);
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    ed.animate();
    assert_eq!(dreist_gui::splitter::position(ed.app.ctrl(&sp).unwrap()), 0);
}

#[test]
fn window_sizer_resizes_the_root_within_the_minimum() {
    use dreist_gui::app::MouseButton;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let (w, h) = ed.app.size();
    let (x, y) = ((w - 7) as f32, (h - 7) as f32);
    ed.app.mouse_move(x, y);
    assert_eq!(ed.app.cursor, dreist_gui::cursor::Cursor::ResizeNwse);
    ed.app.mouse_down(MouseButton::Left);
    ed.app.mouse_move(x + 100.0, y + 40.0);
    assert_eq!(ed.app.size(), (w + 100, h + 40));
    assert!(ed.app.resize_request && ed.app.live_resizing());
    // The sizer follows the corner.
    let sz = ed.app.root.children.iter().find(|c| c.class == "CtrlWindowSizer").unwrap();
    assert_eq!((sz.rect.x, sz.rect.y), (w + 100 - 15, h + 40 - 15));
    // Below 1150 × 650 an axis keeps its size.
    ed.app.mouse_move(x - 2000.0, y + 60.0);
    assert_eq!(ed.app.size(), (w + 100, h + 60));
    ed.app.mouse_up(MouseButton::Left);
    ed.animate();
    assert_eq!(ed.modals.options.string("LastEditorSize", ""), format!("{},{}", w + 100, h + 60));
}

#[test]
fn ui_scale_applies_at_once_and_no_restores_it() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.modals.show(&mut ed.app, modal::Kind::Preferences);
    let Some(p) = ed.modals.prefs_path() else { return };
    let Some(ui) = ed.app.ctrl(&p).and_then(|c| c.path_of("UIScaling")).map(|q| [p.clone(), q].concat()) else { return };
    ed.handle(&UiEvent::MenuSelected { anchor: ui.clone(), name: "UIScaling".into(), index: 5 });
    assert!((ed.app.ui_scale - 1.5).abs() < 1e-6);
    std::thread::sleep(std::time::Duration::from_millis(2050));
    ed.animate();
    assert_eq!(ed.app.menu.as_ref().map(|m| m.items[0].clone()), Some(modal::KEEP_SCALE.to_string()));
    ed.app.menu = None;
    ed.handle(&UiEvent::MenuSelected { anchor: ui, name: "UIScaling".into(), index: 3 });
    assert!((ed.app.ui_scale - 1.0).abs() < 1e-6);
    assert_eq!(ed.modals.options.int("LastEditorScaleFactor", 0), 100);
}

#[test]
fn ui_style_applies_at_once() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.modals.show(&mut ed.app, modal::Kind::Preferences);
    let Some(p) = ed.modals.prefs_path() else { return };
    let Some(ui) = ed.app.ctrl(&p).and_then(|c| c.path_of("UIStyle")).map(|q| [p.clone(), q].concat()) else { return };
    ed.handle(&UiEvent::Clicked { path: ui.clone(), name: "UIStyle".into(), id: 0, on: false });
    let items = ed.app.menu.as_ref().map(|m| m.items.clone()).unwrap_or_default();
    let i = items.iter().position(|t| t == "Ember").expect("style menu");
    let before = ed.app.skin.styles.colours.clone();
    ed.handle(&UiEvent::MenuSelected { anchor: ui, name: "UIStyle".into(), index: i });
    assert_eq!(ed.app.skin.theme, "Ember");
    assert_ne!(ed.app.skin.styles.colours, before);
    assert_eq!(ed.modals.options.string("StyleSheet", ""), "Ember");
}

#[test]
fn documents_path_is_written_at_once_with_one_restart_alert() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.modals.show(&mut ed.app, modal::Kind::Preferences);
    let Some(p) = ed.modals.prefs_path() else { return };
    let find = |ed: &Editor, n: &str| ed.app.ctrl(&p).and_then(|c| c.path_of(n)).map(|q| [p.clone(), q].concat()).unwrap();
    let tb = find(&ed, "DocumentsPath");
    // Not a folder: reverted, nothing written.
    let before = ed.modals.documents_path();
    ed.handle(&UiEvent::TextCommitted { path: tb.clone(), name: "DocumentsPath".into(), text: "/no/such/folder".into() });
    assert_eq!(ed.app.ctrl(&tb).unwrap().text, before);
    assert!(ed.app.menu.is_none());
    // An existing folder: written straight away, the alert once.
    let dir = std::env::temp_dir().to_string_lossy().trim_end_matches('/').to_string();
    ed.handle(&UiEvent::TextCommitted { path: tb.clone(), name: "DocumentsPath".into(), text: dir.clone() });
    assert_eq!(ed.modals.options.string("LocalDocumentsPath", ""), dir);
    assert_eq!(ed.app.menu.as_ref().map(|m| m.items[0].clone()), Some(modal::docs_restart()));
    ed.app.menu = None;
    ed.handle(&UiEvent::MenuSelected { anchor: tb.clone(), name: "DocumentsPath".into(), index: 0 });
    // Reset asks; Yes writes the default without another alert.
    let rb = find(&ed, "ResetPathButton");
    ed.handle(&UiEvent::Clicked { path: rb.clone(), name: "ResetPathButton".into(), id: 0, on: false });
    assert!(ed.app.menu.as_ref().is_some_and(|m| m.items[0].starts_with("Are you sure you want to reset the Documents path to ")));
    ed.app.menu = None;
    ed.handle(&UiEvent::MenuSelected { anchor: rb, name: "ResetPathButton".into(), index: 2 });
    assert_eq!(ed.modals.options.string("LocalDocumentsPath", ""), modal::default_documents());
    assert!(ed.app.menu.is_none());
    // Browse hands the folder dialog to the editor.
    let bb = find(&ed, "BrowseButton");
    ed.handle(&UiEvent::Clicked { path: bb, name: "BrowseButton".into(), id: 0, on: false });
    assert!(!ed.modals.browse_requested, "taken by the editor (no dialog runner in tests)");
}

#[test]
fn export_panel_shows_progress_asks_and_closes() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.modals.show(&mut ed.app, modal::Kind::Export);
    let job = command::ExportProgress::default();
    ed.modals.export_job = Some(job.clone());
    job.lock().unwrap().progress = 0.5;
    ed.animate();
    let ov = ed.app.root.path_of("ExportOverlay").unwrap();
    let bar = [ov.clone(), (ed.app.ctrl(&ov).unwrap()).path_of("ProgressBar").unwrap()].concat();
    let c = ed.app.ctrl(&bar).unwrap();
    assert!(c.visible && (c.value - 0.5).abs() < 1e-6);
    job.lock().unwrap().prompt = Some("clipped?".into());
    ed.animate();
    assert_eq!(ed.app.menu.as_ref().map(|m| m.items[0].clone()), Some("clipped?".into()));
    ed.app.menu = None;
    ed.handle(&UiEvent::MenuSelected { anchor: bar.clone(), name: "ProgressBar".into(), index: 2 });
    assert_eq!(job.lock().unwrap().answer, Some(true));
    job.lock().unwrap().result = Some(Ok(Vec::new()));
    ed.animate();
    assert!(ed.modals.open.is_none() && ed.modals.export_job.is_none());
}

#[test]
fn rex_loops_slice_with_their_own_points_and_load_truncated_on_pads() {
    let home = std::env::var("HOME").unwrap_or_default();
    let f = std::path::PathBuf::from(home).join(dreist_formats::legacy::LITE_FACTORY).join("Loops/Breaks/130 Whitekit 03 KS.rx2");
    if !f.exists() || dreist_engine::rex::load(&f).is_none() {
        return;
    }
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    assert!(ed.slicer.start(&ed.model, &f));
    assert_eq!(ed.slicer.slices.len(), 14);
    // On a pad the layer refers to the ".truncated" composite.
    assert!(browser::load_sample_into_layer(&mut ed.model, 0, 0, 0, &f));
    let name = ed.model.layer_node(0, 0, 0).and_then(|n| n.attr("AudioFileName")).unwrap().to_string();
    assert!(name.ends_with(".rx2.truncated"));
    assert_eq!(ed.model.pad_name(0, 0).as_deref(), Some("P1 130 Whitekit 03 KS"));
}

#[test]
fn layer_toggles_reach_the_document() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    for (name, attr, want) in [("Phase", "PhasePosition", "-1"), ("Reverse", "IsReversed", "true"), ("EnvMode", "EnvTracksPitch", "true"), ("LayerMode", "SynthesisMode", "VintageSampler")] {
        let Some(b) = ed.app.root.path_of(name) else { continue };
        ed.handle(&UiEvent::Clicked { path: b.clone(), name: name.into(), id: 0, on: true });
        assert_eq!(ed.model.layer_node(0, 0, 0).and_then(|n| n.attr(attr)), Some(want), "{name}");
        assert!(ed.app.ctrl(&b).unwrap().on, "{name}");
    }
    assert!(ed.take_commands().iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SET_LAYER_PHASE_POSITION)));
}

/// The browser's file list (path) after browsing `dir`.
pub(crate) fn browser_list(ed: &mut Editor, dir: &std::path::Path) -> Option<Vec<usize>> {
    ed.browser.as_mut()?.browse(dir.to_path_buf());
    fn by(c: &Ctrl, path: &mut Vec<usize>) -> Option<Vec<usize>> {
        if c.overload == "BrowserFileList" {
            return Some(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if let Some(p) = by(k, path) {
                return Some(p);
            }
            path.pop();
        }
        None
    }
    by(&ed.app.root, &mut Vec::new())
}

/// A preview test folder with two short WAVs (`a.wav` 300 frames, `b.wav` 200).
pub(crate) fn preview_files(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("dreist-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (f, n) in [("a.wav", 300), ("b.wav", 200)] {
        let v = vec![0.25f32; n];
        dreist_engine::write_wav(&dir.join(f), 44100, &v, &v).unwrap();
    }
    dir
}

#[test]
fn browser_long_names_scroll_sideways() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let dir = std::env::temp_dir().join(format!("dreist-hscroll-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{}.wav", "a very long sample name ".repeat(8))), b"").unwrap();
    let Some(list) = browser_list(&mut ed, &dir) else { return };
    let _ = ed.render_frame(1.0);
    let side = |ed: &mut Editor, dy: f32, dx: f32| {
        ed.handle(&UiEvent::Wheel { path: list.clone(), overload: "BrowserFileList".into(), dy, dx });
        ed.browser.as_ref().unwrap().hscroll()
    };
    // A plain wheel scrolls rows only; a sideways one brings the name's
    // end into view and stops there.
    assert_eq!(side(&mut ed, -1.0, 0.0), 0.0);
    let x = side(&mut ed, -2.0, -2.0);
    assert!(x > 0.0);
    let end = side(&mut ed, -1000.0, -1000.0);
    assert!(end > x && end < 2000.0, "{end}");
    assert_eq!(side(&mut ed, 1000.0, 1000.0), 0.0);
    // A new folder starts at the left.
    side(&mut ed, -2.0, -2.0);
    ed.browser.as_mut().unwrap().browse(std::env::temp_dir());
    assert_eq!(ed.browser.as_ref().unwrap().hscroll(), 0.0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn browser_preview_starts_on_the_press_and_reuses_decoded_files() {
    use dreist_gui::app::MouseKind;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let dir = preview_files("preview-press");
    let Some(list) = browser_list(&mut ed, &dir) else { return };
    ed.browser.as_mut().unwrap().set_preview_mode(true);
    let ev = |kind, row: f32| UiEvent::Mouse { path: list.clone(), overload: "BrowserFileList".into(), kind, x: 5.0, y: row * 18.0 + 2.0 };
    let preview = |cmds: Vec<Command>| {
        cmds.into_iter().find_map(|c| match c {
            Command::Preview(Some(d)) => Some(d),
            _ => None,
        })
    };
    // Selecting a file previews it on the press, without waiting for the
    // next frame's poll (a local file decodes within the wait).
    ed.handle(&ev(MouseKind::Down, 0.0));
    let a = preview(ed.take_commands()).expect("the press previews a.wav");
    assert_eq!(a.left.len(), 300);
    ed.handle(&ev(MouseKind::Up, 0.0));
    assert!(preview(ed.take_commands()).is_none(), "the release adds nothing");
    ed.handle(&ev(MouseKind::Down, 1.0));
    assert_eq!(preview(ed.take_commands()).expect("b.wav").left.len(), 200);
    // Back to a.wav: the decoded audio is reused.
    ed.handle(&ev(MouseKind::Down, 0.0));
    let again = preview(ed.take_commands()).expect("a.wav again");
    assert!(std::sync::Arc::ptr_eq(&a, &again));
    // Preview off: a press only selects.
    ed.browser.as_mut().unwrap().set_preview_mode(false);
    ed.handle(&ev(MouseKind::Down, 1.0));
    assert!(preview(ed.take_commands()).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn browser_menu_acts_on_the_selection() {
    use dreist_gui::app::{Mods, MouseKind};
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let dir = std::env::temp_dir().join(format!("dreist-bmenu-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    for f in ["a.wav", "b.wav"] {
        let _ = std::fs::write(dir.join(f), b"");
    }
    let Some(b) = ed.browser.as_mut() else { return };
    b.browse(dir.clone());
    let Some(page) = ed.browser.as_ref().map(|b| b.page().to_vec()) else { return };
    let list = (ed.app.ctrl(&page).unwrap()).path_of("FileList").map(|p| [page.clone(), p].concat());
    fn by(c: &Ctrl, path: &mut Vec<usize>) -> Option<Vec<usize>> {
        if c.overload == "BrowserFileList" {
            return Some(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if let Some(p) = by(k, path) {
                return Some(p);
            }
            path.pop();
        }
        None
    }
    let list = list.filter(|p| ed.app.ctrl(p).is_some_and(|c| c.overload == "BrowserFileList")).or_else(|| by(&ed.app.root, &mut Vec::new())).unwrap();
    let ev = |kind, row: f32| UiEvent::Mouse { path: list.clone(), overload: "BrowserFileList".into(), kind, x: 5.0, y: row * 18.0 + 2.0 };
    ed.handle(&ev(MouseKind::Down, 0.0));
    ed.app.mods = Mods { cmd: true, ..Mods::default() };
    ed.handle(&ev(MouseKind::Down, 1.0));
    ed.app.mods = Mods::default();
    ed.handle(&ev(MouseKind::RightDown, 1.0));
    let items = ed.app.menu.as_ref().unwrap().items.clone();
    assert!(items.iter().any(|t| t == "Reveal selected items in Finder"), "{items:?}");
    assert!(items.iter().any(|t| t.starts_with("Add selected to shortlist")), "{items:?}");
    // Favourites take folders only: disabled for files.
    assert!(items.iter().any(|t| t == &dreist_gui::menu::item("Add selected items to favourites", false)), "{items:?}");
    // The shortlist sub menu is enabled for files (not chosen here: it
    // would write the user's shortlists).
    let k = items.iter().position(|t| t.starts_with("Add selected to shortlist")).unwrap();
    let anchor = ed.app.menu.as_ref().unwrap().anchor.clone();
    ed.handle(&UiEvent::MenuSelected { anchor, name: String::new(), index: k });
    let sub = ed.app.menu.as_ref().unwrap().items.clone();
    assert!(sub.iter().any(|t| t == "Add to new shortlist"), "{sub:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn browser_source_list_item_menu() {
    use dreist_gui::app::MouseKind;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let dir = std::env::temp_dir().join(format!("dreist-srcmenu-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let f = dir.join("snare.wav");
    let _ = std::fs::write(&f, b"x");
    let Some(b) = ed.browser.as_mut() else { return };
    let name = b.test_shortlist(vec![f.clone()]);
    fn by(c: &Ctrl, path: &mut Vec<usize>) -> Option<Vec<usize>> {
        if c.overload == "BrowserSourceList" {
            return Some(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if let Some(p) = by(k, path) {
                return Some(p);
            }
            path.pop();
        }
        None
    }
    let list = by(&ed.app.root, &mut Vec::new()).unwrap();
    let row = |ed: &Editor, label: &str| ed.browser.as_ref().unwrap().source_row(label);
    let menu = |ed: &mut Editor, r: usize, label: &str| {
        ed.handle(&UiEvent::Mouse { path: list.clone(), overload: "BrowserSourceList".into(), kind: MouseKind::RightDown, x: 5.0, y: r as f32 * 25.0 + 3.0 });
        let items = ed.app.menu.as_ref().expect("menu").items.clone();
        let i = items.iter().position(|s| s.ends_with(label)).unwrap_or_else(|| panic!("{label} in {items:?}"));
        ed.handle(&UiEvent::MenuSelected { anchor: list.clone(), name: String::new(), index: i });
        items
    };
    let (r, _) = row(&ed, &name).unwrap();
    let items = menu(&mut ed, r, "Set colour label... ▸");
    assert_eq!(
        items,
        vec![
            format!("Remove \"{name}\""),
            String::new(),
            "Set name...".into(),
            "Set colour label... ▸".into(),
            String::new(),
            "Export to folder".into(),
            "Export to folder and add as favourite".into()
        ]
    );
    ed.handle(&UiEvent::MenuSelected { anchor: list.clone(), name: String::new(), index: 5 });
    assert_eq!(row(&ed, &name).map(|r| r.1), Some(5));
    // Rename: the shortlist takes the name and keeps its colour.
    menu(&mut ed, r, "Set name...");
    let edit = ed.app.root.path_of(browser::SOURCE_RENAME_EDIT).expect("edit box");
    let new = format!("Drums {}", std::process::id());
    ed.handle(&UiEvent::TextCommitted { path: edit, name: browser::SOURCE_RENAME_EDIT.into(), text: new.clone() });
    assert_eq!(row(&ed, &new).map(|r| r.1), Some(5));
    // Export copies the files into <dir>/<name>.
    let out = ed.browser.as_mut().unwrap().export_shortlist(&new, &dir, false).unwrap();
    assert!(out.join("snare.wav").exists());
    // Remove asks first.
    let (r, _) = row(&ed, &new).unwrap();
    menu(&mut ed, r, &format!("Remove \"{new}\""));
    let items = ed.app.menu.as_ref().unwrap().items.clone();
    assert!(items[0].contains("Are you sure you want to remove"), "{items:?}");
    let yes = items.iter().position(|s| s == "Yes").unwrap();
    ed.handle(&UiEvent::MenuSelected { anchor: list.clone(), name: String::new(), index: yes });
    assert!(row(&ed, &new).is_none());
    // Places rows offer Reveal only.
    let (r, _) = row(&ed, "Desktop").unwrap();
    ed.handle(&UiEvent::Mouse { path: list.clone(), overload: "BrowserSourceList".into(), kind: MouseKind::RightDown, x: 5.0, y: r as f32 * 25.0 + 3.0 });
    assert_eq!(ed.app.menu.as_ref().unwrap().items, vec!["Reveal \"Desktop\" in Finder".to_string()]);
    // Places: the app's documents folder, its takes folder, Documents, Desktop.
    assert!(row(&ed, "Sampler Captures").is_some() && row(&ed, "Home").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dreist #200: the Hold faders' tooltips say the hold is the time at
/// the sustain level, with the value.
#[test]
fn hold_tooltips_explain_the_hold() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.sync();
    for (name, want) in [("AmpEnvHold", "Amp Env Hold (time at sustain"), ("FreeEnvHold", "Free Env Hold (time at sustain")] {
        let Some(path) = ed.app.root.path_of(name) else { panic!("{name}") };
        let (x, y) = ed.app.origin(&path);
        let c = ed.app.ctrl(&path).unwrap();
        let (cx, cy) = (x as f32 + c.rect.w as f32 / 2.0, y as f32 + c.rect.h as f32 / 2.0);
        for ev in ed.app.mouse_move(cx, cy) {
            ed.handle(&ev);
        }
        let t = ed.app.tooltip_target();
        ed.handle(&UiEvent::ToolTip { path: t });
        let tip = ed.app.tooltip.as_ref().map(|t| t.text.clone()).unwrap_or_default();
        assert!(tip.contains(want) && tip.contains(" sec"), "{name}: {tip:?}");
    }
    // The note follows the layer's playback mode, and a drag reads out
    // the value alone.
    use crate::tooltips::hold_note;
    assert!(hold_note("OneShotLengthBound").contains("full level"));
    assert!(hold_note("Gated").contains("not used") && hold_note("Looping").contains("not used"));
    let path = ed.app.root.path_of("AmpEnvHold").unwrap();
    ed.app.dragging = true;
    let (tip, _) = ed.tooltip_text(&path).expect("a readout while dragging");
    ed.app.dragging = false;
    assert!(tip.starts_with("Amp Env Hold:") && !tip.contains('('), "{tip:?}");
    // Dreist #196: with hints off the readout stays, without the note.
    ed.modals.options.set(crate::editor::tools_menu::HINTS_OPTION, false);
    let (tip, _) = ed.tooltip_text(&path).expect("a readout with hints off");
    ed.modals.options.set(crate::editor::tools_menu::HINTS_OPTION, true);
    assert!(tip.starts_with("Amp Env Hold:") && !tip.contains('('), "hints off: {tip:?}");
    // The other faders keep their plain names.
    let path = ed.app.root.path_of("AmpEnvDecay").unwrap();
    let (x, y) = ed.app.origin(&path);
    for ev in ed.app.mouse_move(x as f32 + 8.0, y as f32 + 60.0) {
        ed.handle(&ev);
    }
    let t = ed.app.tooltip_target();
    ed.handle(&UiEvent::ToolTip { path: t });
    let tip = ed.app.tooltip.as_ref().map(|t| t.text.clone()).unwrap_or_default();
    assert!(tip.contains("Amp Env Decay") && !tip.contains("sustain"), "{tip:?}");
}

#[test]
fn tooltips_follow_the_pointer() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    filter_on(&mut ed);
    let hover = |ed: &mut Editor, name: &str| -> Option<String> {
        let path = ed.app.root.path_of(name).unwrap();
        let (x, y) = ed.app.origin(&path);
        let c = ed.app.ctrl(&path).unwrap();
        let (cx, cy) = (x as f32 + c.rect.w as f32 / 2.0, y as f32 + c.rect.h as f32 / 2.0);
        for ev in ed.app.mouse_move(cx, cy) {
            ed.handle(&ev);
        }
        let t = ed.app.tooltip_target();
        ed.handle(&UiEvent::ToolTip { path: t });
        ed.app.tooltip.as_ref().map(|t| t.text.clone())
    };
    assert!(hover(&mut ed, "Cutoff").is_some_and(|t| t.starts_with("Filter Cutoff: ") && (t.ends_with("Hz") || t.ends_with("KHz"))));
    assert_eq!(hover(&mut ed, "GlobalGain").map(|t| t.starts_with("Master Level: ")), Some(true));
    assert_eq!(hover(&mut ed, "StepLengthCombo").as_deref(), Some("Length of time each step lasts"));
    // A shown transmod source: two lines.
    ed.model.source = 3;
    assert!(hover(&mut ed, "Cutoff").is_some_and(|t| t.contains(" -> Filter Cutoff:\n")), "{:?}", hover(&mut ed, "Cutoff"));
    // Leaving the window hides it.
    ed.app.mouse_left();
    assert!(ed.app.tooltip.is_none());
}

/// A layer slider's modulation strip names itself "<parameter> (transmod)";
/// its main track keeps the plain name.
#[test]
fn transmod_slider_strip_tooltip_says_transmod() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.sync();
    let Some(path) = ed.app.root.path_of("AmpEnvAttack") else { return };
    let (x, y) = ed.app.origin(&path);
    let r = ed.app.ctrl(&path).unwrap().rect;
    let mut hover = |px: f32| -> Option<String> {
        for ev in ed.app.mouse_move(x as f32 + px, y as f32 + r.h as f32 / 2.0) {
            ed.handle(&ev);
        }
        let t = ed.app.tooltip_target();
        ed.handle(&UiEvent::ToolTip { path: t });
        ed.app.tooltip.as_ref().map(|t| t.text.clone())
    };
    let main = hover(2.0).expect("main track tooltip");
    assert!(main.starts_with("Amp Env Attack: "), "{main}");
    let strip = hover(r.w as f32 - 1.0).expect("strip tooltip");
    assert!(strip.starts_with("Amp Env Attack (transmod): "), "{strip}");
}

/// A transmod knob's ring names the parameter "<parameter> (transmod)",
/// its centre keeps the plain name.
#[test]
fn transmod_knob_ring_tooltip_says_transmod() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    filter_on(&mut ed);
    let Some(path) = ed.app.root.path_of("Cutoff") else { return };
    let (x, y) = ed.app.origin(&path);
    let r = ed.app.ctrl(&path).unwrap().rect;
    let mut hover = |px: f32, py: f32| -> Option<String> {
        for ev in ed.app.mouse_move(x as f32 + px, y as f32 + py) {
            ed.handle(&ev);
        }
        let t = ed.app.tooltip_target();
        ed.handle(&UiEvent::ToolTip { path: t });
        ed.app.tooltip.as_ref().map(|t| t.text.clone())
    };
    let centre = hover(r.w as f32 / 2.0, r.h as f32 / 2.0).expect("centre tooltip");
    assert!(centre.starts_with("Filter Cutoff: "), "{centre}");
    let ring = hover(r.w as f32 / 2.0, 2.0).expect("ring tooltip");
    assert!(ring.starts_with("Filter Cutoff (transmod): "), "{ring}");
}

#[test]
fn layer_meta_data_editor_saves_the_gsa() {
    let dir = std::env::temp_dir().join(format!("dreist-meta-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    // A 2 s mono file: key data guessing gives 120 BPM over 1 bar.
    let wav = dir.join("loop 97.wav");
    let silence = vec![0.0f32; 88200];
    dreist_engine::write_wav(&wav, 44100, &silence, &silence).unwrap();
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let e = ed.model.engine;
    ed.model.layer_mut(e, 0, 0).set("AudioFileName", wav.to_string_lossy());
    ed.model.samples = Some(dir.clone());
    ed.sync();
    let row = ed
        .app
        .root
        .path_of("LayerRow")
        .or_else(|| {
            fn find(c: &Ctrl, path: &mut Vec<usize>) -> bool {
                for (i, k) in c.children.iter().enumerate() {
                    path.push(i);
                    if k.overload == "LayerRow" && k.attr("layer") == Some("0") {
                        return true;
                    }
                    if find(k, path) {
                        return true;
                    }
                    path.pop();
                }
                false
            }
            let mut p = Vec::new();
            find(&ed.app.root, &mut p).then_some(p)
        })
        .unwrap();
    ed.handle(&UiEvent::Mouse { path: row.clone(), overload: "LayerRow".into(), kind: dreist_gui::app::MouseKind::RightDown, x: 5.0, y: 5.0 });
    let items = ed.app.menu.as_ref().unwrap().items.clone();
    let i = items.iter().position(|s| s == "Edit meta data").unwrap_or_else(|| panic!("{items:?}"));
    ed.handle(&UiEvent::MenuSelected { anchor: row, name: String::new(), index: i });
    let ov = ed.app.root.path_of("MetaDataOverlay").unwrap();
    let inside = |ed: &Editor, n: &str| [ov.clone(), (ed.app.ctrl(&ov).unwrap()).path_of(n).unwrap()].concat();
    let bpm = inside(&ed, "BPMBox");
    assert_eq!(ed.app.ctrl(&bpm).unwrap().text, "120.00");
    ed.handle(&UiEvent::TextCommitted { path: bpm.clone(), name: "BPMBox".into(), text: "5000".into() });
    assert_eq!(ed.app.ctrl(&bpm).unwrap().text, "1000.00");
    let author = inside(&ed, "Author");
    ed.handle(&UiEvent::TextCommitted { path: author, name: "Author".into(), text: "me".into() });
    let save = inside(&ed, "SaveButton");
    ed.handle(&UiEvent::Clicked { path: save, name: "SaveButton".into(), id: 0, on: false });
    let f = dreist_engine::gsa::SliceFile::load(&wav.with_extension("gsa")).unwrap();
    assert_eq!((f.bpm, f.author.as_str()), (1000.0, "me"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mouse_drag_between_pads_emits_a_drop() {
    use dreist_gui::app::MouseButton;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    fn find(c: &dreist_gui::Ctrl, idx: &str, path: &mut Vec<usize>) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if (k.overload == "EditorPad" && k.attr("padIndex") == Some(idx)) || find(k, idx, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let centre = |ed: &Editor, idx: &str| {
        let mut v = Vec::new();
        assert!(find(&ed.app.root, idx, &mut v));
        let (x, y) = ed.app.origin(&v);
        let r = ed.app.ctrl(&v).unwrap().rect;
        (v, x as f32 + r.w as f32 / 2.0, y as f32 + r.h as f32 / 2.0)
    };
    let (a, ax, ay) = centre(&ed, "1");
    let (b, bx, by) = centre(&ed, "2");
    ed.app.mouse_move(ax, ay);
    ed.app.mouse_down(MouseButton::Left);
    let over = ed.app.mouse_move(bx, by);
    let drag = over.iter().find(|e| matches!(e, UiEvent::DragOver { .. })).cloned().expect("drag over");
    ed.handle(&drag);
    assert_eq!(ed.app.cursor, dreist_gui::cursor::Cursor::image("DragPad"));
    let evs = ed.app.mouse_up(MouseButton::Left);
    assert_eq!(ed.app.cursor, dreist_gui::cursor::Cursor::Arrow);
    assert!(matches!(&evs[0], UiEvent::Dropped { from, to, .. } if *from == a && to.starts_with(&b)), "{evs:?}");
    // A click without travel is not a drop.
    ed.app.mouse_move(ax, ay);
    ed.app.mouse_down(MouseButton::Left);
    let evs = ed.app.mouse_up(MouseButton::Left);
    assert!(!evs.iter().any(|e| matches!(e, UiEvent::Dropped { .. })));
}

#[test]
fn song_body_hover_cursors() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    fn find(c: &dreist_gui::Ctrl, path: &mut Vec<usize>) -> bool {
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            if k.overload == "SongBody" || find(k, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut body = Vec::new();
    if !find(&ed.app.root, &mut body) {
        return;
    }
    let ev = UiEvent::Hover { path: body.clone(), overload: "SongBody".into(), x: 5000.0, y: 30.0 };
    ed.handle(&ev);
    assert_eq!(ed.app.cursor, dreist_gui::cursor::Cursor::image("Pen"));
    ed.app.mods.shift = true;
    ed.handle(&ev);
    assert_eq!(ed.app.cursor, dreist_gui::cursor::Cursor::image("Selection"));
}

#[test]
fn save_layer_sample_crops_to_markers() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let mut model = Model::new(proj.raw);
    model.samples = Some(dreist_formats::model::samples_dir(&p));
    let e = model.engine;
    let Some((pad, l)) = (0..64).flat_map(|p| (0..8).map(move |l| (p, l))).find(|&(p, l)| model.layer_sample(e, p, l).is_some_and(|f| f.exists())) else { return };
    let out = std::env::temp_dir().join(format!("dreist-save-{}.wav", std::process::id()));
    padmenu::save_layer_sample(&model, e, pad, l, &out).unwrap();
    let bytes = std::fs::read(&out).unwrap();
    let ch = u16::from_le_bytes([bytes[22], bytes[23]]) as u32;
    let data = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]);
    let mut cache = dreist_engine::audio::SampleCache::default();
    let src = cache.get(&model.layer_sample(e, pad, l).unwrap()).unwrap();
    let m = inspector::wave_markers(&model, e, pad, l, src.left.len() as u32);
    assert_eq!(data, (m.end.min(src.left.len() as u32) - m.start) * 3 * ch);
    let _ = std::fs::remove_file(&out);
}

#[test]
fn pads_strip_erase_repeat_and_timing() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    let cp = ed.app.root.path_of("PadControl").unwrap();
    let child = |ed: &Editor, n: &str| {
        let c = ed.app.ctrl(&cp).unwrap();
        [cp.clone(), vec![c.children.iter().position(|k| k.name == n).unwrap()]].concat()
    };
    let er = child(&ed, "EraseButton");
    ed.handle(&UiEvent::Clicked { path: er.clone(), name: "EraseButton".into(), id: 0, on: true });
    let e = ed.model.engine;
    let st = |ed: &Editor, k: &str| ed.model.engine_node(e).and_then(|n| n.children.iter().find(|c| c.class == "EngineState")).and_then(|s| s.attr(k).map(str::to_string));
    assert_eq!(st(&ed, "NoteEraseEnabled").as_deref(), Some("true"));
    assert!(ed.app.ctrl(&er).unwrap().on);
    let rc = child(&ed, "RepeatCount");
    ed.handle(&UiEvent::Clicked { path: rc.clone(), name: "RepeatCount".into(), id: 0, on: false });
    let items = ed.app.menu.as_ref().unwrap().items.clone();
    assert_eq!(items[8], "✓ 1/16");
    assert_eq!(items.last().unwrap(), "✓ Sync to next division");
    let cmds = ed.take_commands();
    let _ = cmds;
    ed.handle(&UiEvent::MenuSelected { anchor: rc.clone(), name: "RepeatCount".into(), index: 10 });
    assert_eq!(ed.app.ctrl(&rc).unwrap().text, "1/32");
    let cmds = ed.take_commands();
    assert!(cmds.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SET_NOTE_REPEAT_BASE && (m.value[0] * 13.0).round() as i32 == 10)));
    // At the default size Full Level does not fit: it moves into the
    // Options menu.
    let op = child(&ed, "Options");
    if ed.app.ctrl(&op).unwrap().visible {
        assert!(!ed.app.ctrl(&child(&ed, "FullLevelKnob")).unwrap().visible);
        ed.handle(&UiEvent::Clicked { path: op.clone(), name: "Options".into(), id: 0, on: false });
        let items = ed.app.menu.as_ref().unwrap().items.clone();
        assert!(items.iter().any(|t| t.ends_with("Full Level")), "{items:?}");
        // The slider row sets the level and keeps the menu open.
        let i = items.iter().position(|t| dreist_gui::menu::slider_value(t).is_some()).expect("slider row");
        ed.outbox.clear();
        ed.handle(&UiEvent::MenuSlider { anchor: op.clone(), index: i, value: 0.5 });
        let cmds = std::mem::take(&mut ed.outbox);
        assert!(cmds.iter().any(|c| matches!(c, Command::Message(m) if m.kind == dreist_engine::binding::id::SET_FULL_LEVEL_LEVEL && (m.value[0] - 0.5).abs() < 1e-6)));
        assert!(ed.app.menu.is_some());
    }
}

/// Scene names come from the document (the engine keeps none).
#[test]
fn scene_names_come_from_the_document() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    assert_eq!(ed.model.scene_name(0), "Drums");
    ed.model.set_scene_name(5, "Fill");
    assert_eq!(ed.model.scene_name(5), "Fill");
    assert_eq!(ed.model.scene_name(95), "");
}

/// The running tempo (host / tap) reaches the document and the header,
/// without an undo step.
#[test]
fn engine_tempo_reaches_document_and_header() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let undo = ed.history.undo.len();
    ed.engine_tempo(133.25);
    assert_eq!(ed.model.tempo(), 133.25);
    let bpm = ed.app.root.path_of("BPMTextBox").and_then(|p| ed.app.ctrl(&p)).map(|c| c.text.clone());
    assert_eq!(bpm.as_deref(), Some("133.25"));
    assert_eq!(ed.history.undo.len(), undo);
}

/// "nan" / "inf" typed into a value box are not numbers: nothing is sent
/// and the document keeps its value.
#[test]
fn typed_non_numbers_are_ignored() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let Some(p) = ed.app.root.path_of("BPMTextBox") else { return };
    ed.take_commands();
    for text in ["nan", "inf", "-infinity", "NaN"] {
        ed.handle(&UiEvent::TextCommitted { path: p.clone(), name: "BPMTextBox".into(), text: text.into() });
        let cmds = ed.take_commands();
        assert!(cmds.is_empty(), "{text}: {cmds:?}");
        assert_eq!(ed.model.tempo(), 120.0, "{text}");
    }
    ed.handle(&UiEvent::TextCommitted { path: p.clone(), name: "BPMTextBox".into(), text: " 97.5 ".into() });
    assert_eq!(ed.model.tempo(), 97.5);
    assert_eq!(crate::conv::number("1e99"), None, "overflows to infinity");
}

/// The memory readout shows the engine's sample memory ([re:74a677]).
#[test]
fn memory_readout_shows_sample_memory() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let text = |ed: &Editor| ed.app.root.find("MemoryUsageBox").map(|c| c.text.clone()).unwrap_or_default();
    ed.sync();
    assert_eq!(text(&ed), "", "nothing before the plugin reports");
    ed.model.memory = Some(20_656_947);
    ed.sync();
    assert_eq!(text(&ed), "19.7MB");
}

/// An editor on an empty document (no content needed).
fn blank_editor() -> Option<Editor> {
    Editor::new(dreist_gui::skin::default_theme(), Model::new(dreist_formats::Node::new("root", None))).ok()
}

/// Dreist #199: a step drag keeps editing its track's value while the
/// pointer moves over other rows or out of the grid, so it reaches the
/// whole range (velocity and the other Drag Edits lanes).
#[test]
fn step_drags_reach_the_whole_range() {
    use dreist_engine::pattern::lane;
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = blank_editor() else { return };
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    let (t, s) = (1usize, 5usize);
    let (x, y) = (lay.step_x(s) + 2.0, lay.row_y(lay.row_of(t)) + lay.row_h / 2.0);
    let mouse = |ed: &mut Editor, kind: MouseKind, y: f32| ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x, y });
    for l in [lane::VELOCITY, lane::REPEATS] {
        ed.model.pattern_view[e].drag_lane = l;
        let value = |ed: &Editor| ed.model.pattern(e, cur).tracks[t].steps[s].lanes[l];
        for (dy, want) in [(-300.0f32, 1.0f32), (300.0, 0.0)] {
            mouse(&mut ed, MouseKind::Down, y);
            assert!(ed.model.pattern(e, cur).tracks[t].steps[s].on, "lane {l}: the press turns the step on");
            for k in 1..=30 {
                mouse(&mut ed, MouseKind::Drag, y + dy * k as f32 / 30.0);
            }
            mouse(&mut ed, MouseKind::Up, y + dy);
            assert!((value(&ed) - want).abs() < 1e-4, "lane {l}: dragging {dy} px gives {} (want {want})", value(&ed));
        }
    }
    // Only the pressed step changed: the rows passed over stay off.
    let pat = ed.model.pattern(e, cur);
    let on: Vec<(usize, usize)> = (0..pat.tracks.len()).flat_map(|t| (0..pat.steps as usize).map(move |s| (t, s))).filter(|&(t, s)| pat.tracks[t].steps[s].on).collect();
    assert_eq!(on, [(t, s)]);
}

/// Dreist #199: dragging the value of selected steps goes on past the
/// grid's edge, so it also reaches the whole range, and a release outside
/// the grid ends the drag.
#[test]
fn selected_step_drags_reach_the_whole_range() {
    use dreist_engine::pattern::lane;
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = blank_editor() else { return };
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    ed.model.pattern_view[e].drag_lane = lane::VELOCITY;
    // The bottom row: a drag down leaves the grid at once.
    let row = lay.tracks - 1;
    let t = lay.track(row);
    let at = |s: usize| (lay.step_x(s) + 2.0, lay.row_y(row) + lay.row_h / 2.0);
    let mouse = |ed: &mut Editor, kind: MouseKind, (x, y): (f32, f32)| ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x, y });
    for s in [3, 5] {
        mouse(&mut ed, MouseKind::Down, at(s));
        mouse(&mut ed, MouseKind::Up, at(s));
    }
    ed.app.mods.shift = true;
    mouse(&mut ed, MouseKind::Down, at(2));
    mouse(&mut ed, MouseKind::Drag, at(6));
    mouse(&mut ed, MouseKind::Up, at(6));
    ed.app.mods.shift = false;
    let values = |ed: &Editor| [3, 5].map(|s| ed.model.pattern(e, cur).tracks[t].steps[s].lanes[lane::VELOCITY]);
    let (x, y) = at(3);
    for (dy, want) in [(400.0f32, 0.0f32), (-400.0, 1.0)] {
        mouse(&mut ed, MouseKind::Down, (x, y));
        // A few pixels up or down in the row: a value drag, not a move.
        mouse(&mut ed, MouseKind::Drag, (x, y + dy.signum() * 4.0));
        for k in 1..=40 {
            mouse(&mut ed, MouseKind::Drag, (x, y + dy * k as f32 / 40.0));
        }
        mouse(&mut ed, MouseKind::Up, (x, y + dy));
        for v in values(&ed) {
            assert!((v - want).abs() < 1e-4, "dragging the selection {dy} px gives {v} (want {want})");
        }
    }
    // Both steps are still where they were (no move).
    let pat = ed.model.pattern(e, cur);
    let on: Vec<(usize, usize)> = (0..pat.tracks.len()).flat_map(|t| (0..pat.steps as usize).map(move |s| (t, s))).filter(|&(t, s)| pat.tracks[t].steps[s].on).collect();
    assert_eq!(on, [(t, 3), (t, 5)]);
}

#[test]
fn selection_drags_move_and_alt_copies() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = blank_editor() else { return };
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    let mouse = |ed: &mut Editor, kind: MouseKind, t: usize, s: usize| {
        let (x, y) = (lay.step_x(s) + 2.0, lay.row_y(lay.row_of(t)) + 2.0);
        ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x, y })
    };
    let on = |ed: &Editor| -> Vec<(usize, usize)> {
        let pat = ed.model.pattern(e, cur);
        (0..4).flat_map(|t| (0..pat.steps as usize).map(move |s| (t, s))).filter(|&(t, s)| pat.tracks[t].steps[s].on).collect()
    };
    // Two events on track 0.
    for s in [0, 2] {
        mouse(&mut ed, MouseKind::Down, 0, s);
        mouse(&mut ed, MouseKind::Up, 0, s);
    }
    assert_eq!(on(&ed), vec![(0, 0), (0, 2)]);
    // Shift-drag a band over both (from a step that is off: Shift on a
    // step that is on drags it).
    ed.app.mods.shift = true;
    mouse(&mut ed, MouseKind::Down, 0, 3);
    mouse(&mut ed, MouseKind::Drag, 0, 0);
    mouse(&mut ed, MouseKind::Up, 0, 0);
    ed.app.mods.shift = false;
    // Drag the selection one track down and one step right: it moves.
    mouse(&mut ed, MouseKind::Down, 0, 2);
    mouse(&mut ed, MouseKind::Drag, 1, 3);
    mouse(&mut ed, MouseKind::Up, 1, 3);
    assert_eq!(on(&ed), vec![(1, 1), (1, 3)]);
    // Alt-drag copies it back to track 0.
    ed.app.mods.alt = true;
    mouse(&mut ed, MouseKind::Down, 1, 1);
    mouse(&mut ed, MouseKind::Drag, 0, 0);
    mouse(&mut ed, MouseKind::Up, 0, 0);
    ed.app.mods.alt = false;
    assert_eq!(on(&ed), vec![(0, 0), (0, 2), (1, 1), (1, 3)]);
}

/// Dragging up or down over a step keeps editing its Drag Edits value after
/// the pointer leaves the row: the value follows the pointer over the whole
/// range instead of stopping a few pixels in.
#[test]
fn drag_edit_value_follows_the_pointer_past_the_row() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = blank_editor() else { return };
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    let lane = |ed: &Editor, step: usize, l: usize| ed.model.pattern(e, cur).tracks[0].steps[step].lanes[l];
    let mouse = |ed: &mut Editor, kind: MouseKind, step: usize, y: f32| {
        let x = lay.step_x(step) + 2.0;
        ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x, y })
    };
    // Velocity (the default Drag Edits lane): 120 px down is 0.6 of the range,
    // far below the row; the drag keeps it.
    assert!(120.0 > lay.row_h, "the drag leaves the row (row {} px)", lay.row_h);
    let y = lay.row_y(lay.row_of(0)) + 2.0;
    mouse(&mut ed, MouseKind::Down, 0, y);
    mouse(&mut ed, MouseKind::Drag, 0, y + 120.0);
    mouse(&mut ed, MouseKind::Up, 0, y + 120.0);
    let v = lane(&ed, 0, 0);
    assert!((v - 0.4).abs() < 0.02, "velocity {v}");
    // Another lane (lane 5 defaults to 0.5): the same drag reaches it.
    ed.model.pattern_view[e].drag_lane = 5;
    let y = lay.row_y(lay.row_of(0)) + 2.0;
    mouse(&mut ed, MouseKind::Down, 1, y);
    mouse(&mut ed, MouseKind::Drag, 1, y + 120.0);
    mouse(&mut ed, MouseKind::Up, 1, y + 120.0);
    let v = lane(&ed, 1, 5);
    assert!((v - 0.0).abs() < 0.02, "lane 5 {v}");
}

/// Dragging an existing step edits it from its own value, not from the
/// lane's default.
#[test]
fn drag_edit_starts_from_the_steps_value() {
    use dreist_engine::binding::{Message, id};
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = blank_editor() else { return };
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    // A step on at velocity 0.3 (a third of the range).
    ed.model.apply(&Command::Message(Message::new(id::SET_STEP_ON, &[e as i32, 0, -1, cur as i32, 0, 0], &[0.3, 1.0, 0.0])));
    assert!((ed.model.pattern(e, cur).tracks[0].steps[0].lanes[0] - 0.3).abs() < 1e-3);
    let (x, y) = (lay.step_x(0) + 2.0, lay.row_y(lay.row_of(0)) + 2.0);
    let mouse = |ed: &mut Editor, kind: MouseKind, y: f32| ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x, y });
    // 4 px down is 0.02 of the range.
    mouse(&mut ed, MouseKind::Down, y);
    mouse(&mut ed, MouseKind::Drag, y + 4.0);
    mouse(&mut ed, MouseKind::Up, y + 4.0);
    let v = ed.model.pattern(e, cur).tracks[0].steps[0].lanes[0];
    assert!((v - 0.28).abs() < 0.02, "velocity {v}");
}

/// A selection's Drag Edits value drag keeps editing after the pointer
/// leaves the rows, like a single step's.
#[test]
fn selection_value_drag_follows_the_pointer_past_the_row() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = blank_editor() else { return };
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    let (x, y) = (lay.step_x(2) + 2.0, lay.row_y(lay.row_of(0)) + 2.0);
    let mouse = |ed: &mut Editor, kind: MouseKind, y: f32| ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x, y });
    ed.model.pattern_view[e].drag_lane = 5;
    // Step 2 on, lane 5 at its default (0.5), and selected.
    mouse(&mut ed, MouseKind::Down, y);
    mouse(&mut ed, MouseKind::Up, y);
    ed.pattern.as_mut().unwrap().selection = [(0usize, 2usize)].into_iter().collect();
    assert!(120.0 > lay.row_h, "the drag leaves the row (row {} px)", lay.row_h);
    // Press on the selected step and drag down: 120 px is 0.6 of the range.
    // Small moves, as a pointer makes them: the drag declares itself a value
    // drag inside the row and then keeps going past it.
    mouse(&mut ed, MouseKind::Down, y);
    for k in 1..=30 {
        mouse(&mut ed, MouseKind::Drag, y + 4.0 * k as f32);
    }
    mouse(&mut ed, MouseKind::Up, y + 120.0);
    let v = ed.model.pattern(e, cur).tracks[0].steps[2].lanes[5];
    assert!(v < 0.02, "lane 5 {v}");
}

#[test]
fn step_context_menu() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = blank_editor() else { return };
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    let mouse = |ed: &mut Editor, kind: MouseKind, t: usize, s: usize| {
        let (x, y) = (lay.step_x(s) + 2.0, lay.row_y(lay.row_of(t)) + 2.0);
        ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x, y })
    };
    mouse(&mut ed, MouseKind::Down, 0, 4);
    mouse(&mut ed, MouseKind::Up, 0, 4);
    // Alt-right-click opens the menu instead of deleting.
    ed.app.mods.alt = true;
    mouse(&mut ed, MouseKind::RightDown, 0, 4);
    ed.app.mods.alt = false;
    let items = ed.app.menu.as_ref().expect("menu").items.clone();
    let at = |items: &[String], label: &str| items.iter().position(|i| i.trim_start_matches('\u{2}').trim_end_matches('▸').trim_end() == label).unwrap_or_else(|| panic!("{label} in {items:?}"));
    assert!(ed.model.pattern(e, cur).tracks[0].steps[4].on);
    // Copy the event, paste it at step 8 of track 2.
    ed.handle(&UiEvent::MenuSelected { anchor: grid.clone(), name: "PatternGrid".into(), index: at(&items, "Copy") });
    ed.app.mods.alt = true;
    mouse(&mut ed, MouseKind::RightDown, 2, 8);
    ed.app.mods.alt = false;
    let items = ed.app.menu.as_ref().expect("menu").items.clone();
    ed.handle(&UiEvent::MenuSelected { anchor: grid.clone(), name: "PatternGrid".into(), index: at(&items, "Paste") });
    assert!(ed.model.pattern(e, cur).tracks[2].steps[8].on);
    // Delete the clicked event.
    ed.pattern.as_mut().unwrap().selection.clear();
    ed.app.mods.alt = true;
    mouse(&mut ed, MouseKind::RightDown, 0, 4);
    ed.app.mods.alt = false;
    let items = ed.app.menu.as_ref().expect("menu").items.clone();
    ed.handle(&UiEvent::MenuSelected { anchor: grid.clone(), name: "PatternGrid".into(), index: at(&items, "Delete") });
    assert!(!ed.model.pattern(e, cur).tracks[0].steps[4].on);
    // Insert ▸ the first template from step 4 of track 1.
    ed.app.mods.alt = true;
    mouse(&mut ed, MouseKind::RightDown, 1, 4);
    ed.app.mods.alt = false;
    let items = ed.app.menu.as_ref().expect("menu").items.clone();
    ed.handle(&UiEvent::MenuSelected { anchor: grid.clone(), name: "PatternGrid".into(), index: at(&items, "Insert") });
    let templates = crate::patmenu::pattern_templates(&dreist_formats::paths::skin_dir());
    if let Some((_, bits)) = templates.first() {
        ed.handle(&UiEvent::MenuSelected { anchor: grid.clone(), name: "PatternGrid".into(), index: 0 });
        let pat = ed.model.pattern(e, cur);
        assert!((0..4).all(|s| !pat.tracks[1].steps[s].on), "nothing before the clicked step");
        assert_eq!(pat.tracks[1].steps[4].on, bits[0]);
    }
}

/// The path of the first control with overload `ov` (and `attr` = `val`).
fn find_overload(c: &Ctrl, ov: &str, attr: Option<(&str, &str)>, path: &mut Vec<usize>) -> Option<Vec<usize>> {
    if c.overload == ov && attr.is_none_or(|(a, v)| c.attr(a) == Some(v)) {
        return Some(path.clone());
    }
    for (i, k) in c.children.iter().enumerate() {
        path.push(i);
        if let Some(p) = find_overload(k, ov, attr, path) {
            return Some(p);
        }
        path.pop();
    }
    None
}

/// A slicer open on a one-second WAV with a hit every quarter second.
fn slicer_on_hits(name: &str) -> Option<(Editor, Vec<usize>, std::path::PathBuf)> {
    let dir = std::env::temp_dir().join(format!("dreist-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("hits.wav");
    let v: Vec<f32> = (0..44100).map(|i| if i % 11025 < 400 { 0.8 * (-((i % 11025) as f32) / 80.0).exp() * if i % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 }).collect();
    dreist_engine::write_wav(&f, 44100, &v, &v).unwrap();
    let mut ed = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())).ok()?;
    if !ed.open_slicer(&f) {
        return None;
    }
    let wave = find_overload(&ed.app.root, "SliceWaveEditor", None, &mut Vec::new())?;
    Some((ed, wave, dir))
}

fn wave_event(ed: &mut Editor, wave: &[usize], kind: dreist_gui::app::MouseKind, x: f32, y: f32) {
    ed.handle(&UiEvent::Mouse { path: wave.to_vec(), overload: "SliceWaveEditor".into(), kind, x, y });
}

#[test]
fn slicer_has_its_own_undo() {
    use dreist_gui::app::MouseKind;
    let Some((mut ed, wave, dir)) = slicer_on_hits("slicer-undo") else { return };
    let before = ed.slicer.slices.clone();
    // Insert tool: a click below the ruler adds a slice point.
    wave_event(&mut ed, &wave, MouseKind::Down, 40.0, 60.0);
    wave_event(&mut ed, &wave, MouseKind::Up, 40.0, 60.0);
    assert_eq!(ed.slicer.slices.len(), before.len() + 1);
    assert!(ed.step_undo(false));
    assert_eq!(ed.slicer.slices, before);
    assert!(ed.step_undo(true));
    assert_eq!(ed.slicer.slices.len(), before.len() + 1);
    assert!(!ed.step_undo(true), "nothing left to redo");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn slicer_ruler_units_and_region_markers() {
    use dreist_gui::app::MouseKind;
    let Some((mut ed, wave, dir)) = slicer_on_hits("slicer-ruler") else { return };
    // Right click on the ruler: Time / Beats.
    wave_event(&mut ed, &wave, MouseKind::RightDown, 50.0, 5.0);
    assert!(ed.app.menu.is_some());
    ed.app.menu = None;
    ed.handle(&UiEvent::MenuSelected { anchor: wave.clone(), name: "SliceWaveEditor".into(), index: 1 });
    assert!(ed.slicer.timeline_beats);
    // The Start marker (at x 0) dragged right in the marker strip.
    let w = ed.app.ctrl(&wave).unwrap().rect.w as f32;
    wave_event(&mut ed, &wave, MouseKind::Down, 1.0, 20.0);
    wave_event(&mut ed, &wave, MouseKind::Drag, w / 2.0, 20.0);
    wave_event(&mut ed, &wave, MouseKind::Up, w / 2.0, 20.0);
    let start = ed.slicer.analysis.start;
    assert!((20000..24000).contains(&start), "{start}");
    // One undo step for the whole drag.
    assert!(ed.step_undo(false));
    assert_eq!(ed.slicer.analysis.start, 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn slicer_drag_tool_loads_a_slice_onto_a_pad() {
    use dreist_gui::app::MouseKind;
    let Some((mut ed, wave, dir)) = slicer_on_hits("slicer-drag") else { return };
    assert!(!ed.slicer.auto_load);
    ed.slicer.tool = 3;
    let w = ed.app.ctrl(&wave).unwrap().rect.w as f32;
    // The second slice.
    wave_event(&mut ed, &wave, MouseKind::Down, w * 0.3, 60.0);
    assert!(ed.slicer.drag_slice.is_some());
    let Some(pad) = find_overload(&ed.app.root, "EditorPad", Some(("padIndex", "5")), &mut Vec::new()) else { return };
    assert!(ed.accepts_drop(&wave, &pad));
    ed.handle(&UiEvent::Dropped { from: wave.clone(), to: pad.clone(), x: 0.0, y: 0.0 });
    wave_event(&mut ed, &wave, MouseKind::Up, w * 0.3, 60.0);
    let l = ed.model.layer(0, 5, 0);
    assert!(l.valid);
    let n = ed.model.layer_node(0, 5, 0).unwrap();
    assert_eq!(n.child("FixedString", "LayerName").and_then(|c| c.attr("string")), Some("hits 2"));
    let m = n.child("AudioFileMarkers", "StartEndMarkers").unwrap();
    assert!((10000..12000).contains(&m.attr("StartSample").unwrap().parse::<u32>().unwrap()), "{m:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn slicer_auto_load_extracts_every_change() {
    use dreist_gui::app::MouseKind;
    let Some((mut ed, wave, dir)) = slicer_on_hits("slicer-auto") else { return };
    ed.browser.as_mut().unwrap().auto_load = true;
    ed.take_commands();
    wave_event(&mut ed, &wave, MouseKind::Down, 40.0, 60.0);
    wave_event(&mut ed, &wave, MouseKind::Up, 40.0, 60.0);
    assert!((0..4).all(|p| ed.model.layer(0, p, 0).valid), "the slices are on the pads");
    assert!(!ed.take_commands().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn right_clicks_while_drawing_cycle_the_insert_patterns() {
    use dreist_gui::app::MouseKind;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let lay = ed.pattern.as_ref().and_then(|p| p.layout(&ed.app, &ed.model)).unwrap();
    let templates = crate::patmenu::pattern_templates(&ed.pattern.as_ref().unwrap().resources);
    assert!(!templates.is_empty());
    let mouse =
        |ed: &mut Editor, kind: MouseKind, step: usize| ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x: lay.step_x(step) + 2.0, y: lay.row_y(0) + 3.0 });
    mouse(&mut ed, MouseKind::Down, 0);
    mouse(&mut ed, MouseKind::Drag, 7);
    ed.take_commands();
    let steps = |ed: &mut Editor| {
        let mut on = [None; 8];
        for c in ed.take_commands() {
            if let Command::Message(m) = c {
                if m.index[5] < 8 && (m.kind == dreist_engine::binding::id::SET_STEP_ON || m.kind == dreist_engine::binding::id::SET_STEP_OFF) {
                    on[m.index[5] as usize] = Some(m.kind == dreist_engine::binding::id::SET_STEP_ON);
                }
            }
        }
        on
    };
    // First right click: the first template over the drawn steps.
    mouse(&mut ed, MouseKind::RightDown, 7);
    let bits = &templates[0].1;
    let want: Vec<Option<bool>> = (0..8).map(|i| Some(bits[i % bits.len()])).collect();
    assert_eq!(steps(&mut ed).to_vec(), want);
    assert!(ed.app.menu.is_none(), "no context menu while drawing");
    // Past the last template: every step on again.
    for _ in 1..templates.len() {
        mouse(&mut ed, MouseKind::RightDown, 7);
    }
    ed.take_commands();
    mouse(&mut ed, MouseKind::RightDown, 7);
    assert_eq!(steps(&mut ed), [Some(true); 8]);
    mouse(&mut ed, MouseKind::Up, 7);
}

#[test]
fn browser_column_headings_sort_filter_and_columns() {
    use dreist_gui::app::MouseKind;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let dir = preview_files("headings");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("c.patterntemplate"), "<root/>").unwrap();
    let Some(list) = browser_list(&mut ed, &dir) else { return };
    let heads = find_overload(&ed.app.root, "BrowserFileHeadings", None, &mut Vec::new()).expect("column headings");
    let names = |ed: &Editor| ed.browser.as_ref().unwrap().entries.iter().map(|e| e.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&ed), ["sub", "a.wav", "b.wav", "c.patterntemplate"]);
    // Right click: View, Columns and Sort by; `last` picks the Sort by
    // item of a name both sections have.
    let pick = |ed: &mut Editor, t: &str, last: bool| {
        ed.handle(&UiEvent::Mouse { path: heads.clone(), overload: "BrowserFileHeadings".into(), kind: MouseKind::RightDown, x: 20.0, y: 5.0 });
        let items = ed.app.menu.take().unwrap().items;
        let mut hits = items.iter().enumerate().filter(|(_, s)| s.trim_start_matches("✓ ") == t).map(|(i, _)| i);
        let i = if last { hits.next_back() } else { hits.next() }.unwrap();
        ed.handle(&UiEvent::MenuSelected { anchor: heads.clone(), name: "FileHeadings".into(), index: i });
    };
    pick(&mut ed, "Size", false);
    assert!(ed.browser.as_ref().unwrap().view.size_column);
    pick(&mut ed, "Size", true);
    assert_eq!(names(&ed), ["sub", "c.patterntemplate", "b.wav", "a.wav"]);
    // A click on the sorted heading (Size, at the right) reverses it.
    let w = ed.app.ctrl(&heads).unwrap().rect.w as f32;
    ed.handle(&UiEvent::Mouse { path: heads.clone(), overload: "BrowserFileHeadings".into(), kind: MouseKind::Down, x: w - 5.0, y: 5.0 });
    assert_eq!(names(&ed), ["sub", "a.wav", "b.wav", "c.patterntemplate"]);
    // View: Audio and Folders off.
    pick(&mut ed, "Audio", false);
    pick(&mut ed, "Folders", false);
    assert_eq!(names(&ed), ["c.patterntemplate"]);
    assert!(ed.app.ctrl(&list).is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn tools_menu_toggles_save_samples_with_presets() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let tb = ed.app.root.path_of("ToolButton").unwrap();
    let open = |ed: &mut Editor| {
        ed.handle(&UiEvent::Clicked { path: tb.clone(), name: "ToolButton".into(), id: 0, on: false });
        ed.app.menu.take().unwrap().items
    };
    let items = open(&mut ed);
    let i = items.iter().position(|s| s.ends_with("Save samples with presets")).unwrap();
    assert_eq!(items[i], "✓ Save samples with presets");
    ed.handle(&UiEvent::MenuSelected { anchor: tb.clone(), name: "ToolButton".into(), index: i });
    assert!(!project::embed_samples());
    assert_eq!(open(&mut ed)[i], "Save samples with presets");
}

#[test]
fn tools_menu_toggles_keeping_slice_info_in_the_settings_folder() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let tb = ed.app.root.path_of("ToolButton").unwrap();
    let open = |ed: &mut Editor| {
        ed.handle(&UiEvent::Clicked { path: tb.clone(), name: "ToolButton".into(), id: 0, on: false });
        ed.app.menu.take().unwrap().items
    };
    let items = open(&mut ed);
    let i = items.iter().position(|s| s.ends_with("Keep slice info in the settings folder")).expect("menu item");
    assert_eq!(items[i], "Keep slice info in the settings folder", "off by default");
    ed.handle(&UiEvent::MenuSelected { anchor: tb.clone(), name: "ToolButton".into(), index: i });
    assert!(ed.modals.options.bool(options::SLICE_INFO_OPTION, false));
    assert_eq!(open(&mut ed)[i], "✓ Keep slice info in the settings folder");
    let p = options::slice_info_places(&ed.modals.options);
    assert!(p.keep && p.folder.as_ref().is_some_and(|f| f.ends_with("Slice Info")));
    ed.handle(&UiEvent::MenuSelected { anchor: tb.clone(), name: "ToolButton".into(), index: i });
    assert!(!ed.modals.options.bool(options::SLICE_INFO_OPTION, true));
}

/// Dreist #196: Tools › Show hints (on by default) turned off hides the
/// tooltips that only name a control, and keeps the value readouts.
#[test]
fn tools_menu_turns_hints_off() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.modals.options.set(crate::editor::tools_menu::HINTS_OPTION, true);
    ed.sync();
    let tb = ed.app.root.path_of("ToolButton").unwrap();
    let open = |ed: &mut Editor| {
        ed.handle(&UiEvent::Clicked { path: tb.clone(), name: "ToolButton".into(), id: 0, on: false });
        ed.app.menu.take().unwrap().items
    };
    let hover = |ed: &mut Editor, name: &str| -> Option<String> {
        let path = ed.app.root.path_of(name).unwrap();
        let (x, y) = ed.app.origin(&path);
        let c = ed.app.ctrl(&path).unwrap();
        let (cx, cy) = (x as f32 + c.rect.w as f32 / 2.0, y as f32 + c.rect.h as f32 / 2.0);
        for ev in ed.app.mouse_move(cx, cy) {
            ed.handle(&ev);
        }
        let t = ed.app.tooltip_target();
        ed.handle(&UiEvent::ToolTip { path: t });
        ed.app.tooltip.as_ref().map(|t| t.text.clone())
    };
    let items = open(&mut ed);
    let i = items.iter().position(|s| s.ends_with("Show hints")).expect("menu item");
    assert_eq!(items[i], "✓ Show hints", "on by default");
    assert!(hover(&mut ed, "PlayButton").is_some(), "a button's hint shows");
    assert!(hover(&mut ed, "StepLengthCombo").is_some(), "a help text shows");
    ed.handle(&UiEvent::MenuSelected { anchor: tb.clone(), name: "ToolButton".into(), index: i });
    assert!(!ed.modals.options.bool(crate::editor::tools_menu::HINTS_OPTION, true));
    assert_eq!(open(&mut ed)[i], "Show hints");
    assert_eq!(hover(&mut ed, "PlayButton"), None, "button hints are gone");
    assert_eq!(hover(&mut ed, "StepLengthCombo"), None, "help texts are gone");
    for name in ["GlobalGain", "AmpEnvHold"] {
        assert!(hover(&mut ed, name).is_some_and(|t| t.contains(':')), "{name} still reads out its value");
    }
    let split = ed.app.root.path_of("VSplit0").expect("velocity split editor");
    assert!(ed.shows_values(&split), "the velocity split editors read out their velocities");
    ed.handle(&UiEvent::MenuSelected { anchor: tb.clone(), name: "ToolButton".into(), index: i });
    assert!(hover(&mut ed, "PlayButton").is_some(), "back on");
}

/// With the option on, the slicer's Done saves to the settings folder and
/// reads that copy back; the sample's folder stays as it was (#172).
#[test]
fn slice_info_stays_out_of_the_sample_folder_when_asked() {
    let tmp = std::env::temp_dir().join(format!("dreist-slice-info-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let (samples, store) = (tmp.join("Samples"), tmp.join("Slice Info"));
    std::fs::create_dir_all(&samples).unwrap();
    let f = samples.join("hits.wav");
    let v: Vec<f32> = (0..44100).map(|i| if i % 11025 < 400 { 0.8 } else { 0.0 }).collect();
    dreist_engine::write_wav(&f, 44100, &v, &v).unwrap();
    let places = dreist_engine::gsa::Places { folder: Some(store.clone()), keep: true };
    let stored = places.stored(&f).unwrap();
    dreist_engine::gsa::with_places(places.clone(), || {
        let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
        assert!(ed.open_slicer(&f));
        let ov = ed.app.root.path_of("SlicerOverlay").expect("slicer overlay");
        let done = [ov.clone(), ed.app.ctrl(&ov).unwrap().path_of("DoneButton").expect("Done")].concat();
        ed.handle(&UiEvent::Clicked { path: done, name: "DoneButton".into(), id: 0, on: false });
        assert!(stored.is_file(), "saved in the settings folder");
        assert_eq!(std::fs::read_dir(&samples).unwrap().count(), 1, "only the sample in its folder");
        // Read back from there.
        assert!(ed.open_slicer(&f));
        assert_eq!(dreist_engine::gsa::SliceFile::load_for(&f), dreist_engine::gsa::SliceFile::load(&stored));
    });
    // Off again: saving goes next to the sample, the stored copy still reads.
    let off = dreist_engine::gsa::Places { keep: false, ..places };
    assert_eq!(off.find(&f), Some(stored.clone()));
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn graph_knobs_act_on_the_tracks_selected_steps() {
    let mut ed = synthetic_pattern_editor();
    if let Some(pp) = ed.pattern.as_mut() {
        pp.multi = false;
    }
    ed.sync();
    let e = ed.model.engine;
    let t = ed.model.pad[e];
    let other = (t + 1) % 16;
    let vel = |ed: &Editor, tr: usize, st: usize| ed.model.pattern(e, ed.model.current_pattern(e)).tracks[tr].steps[st].lanes[0];
    let before = [vel(&ed, t, 0), vel(&ed, t, 1), vel(&ed, t, 2), vel(&ed, other, 0)];
    let ac = ed.app.root.path_of("SingleAutoControl").unwrap();
    let knob = [ac.clone(), (ed.app.ctrl(&ac).unwrap()).path_of("ScaleKnob").unwrap()].concat();
    // The graph's track has selected steps: only those move; another
    // track's selection is not touched (no edit flag).
    ed.pattern.as_mut().unwrap().selection = [(t, 0), (t, 2), (other, 0)].into_iter().collect();
    ed.handle(&UiEvent::ValueChanged { path: knob, name: "ScaleKnob".into(), id: 0, value: 0.25 });
    assert!((vel(&ed, t, 0) - (before[0] - 0.5).clamp(0.0, 1.0)).abs() < 1e-4);
    assert!((vel(&ed, t, 2) - (before[2] - 0.5).clamp(0.0, 1.0)).abs() < 1e-4);
    assert_eq!(vel(&ed, t, 1), before[1], "unselected step of the track");
    assert_eq!(vel(&ed, other, 0), before[3], "selected step of another track");
    // Without a selection on the track every step moves (Comp fully up:
    // velocity's target, 1).
    ed.pattern.as_mut().unwrap().selection = [(other, 0)].into_iter().collect();
    let comp = [ac.clone(), (ed.app.ctrl(&ac).unwrap()).path_of("CompKnob").unwrap()].concat();
    ed.handle(&UiEvent::ValueChanged { path: comp, name: "CompKnob".into(), id: 0, value: 1.0 });
    assert_eq!(vel(&ed, t, 1), 1.0);
    assert_eq!(vel(&ed, other, 0), before[3]);
}

#[test]
fn graph_lane_menu_is_grouped() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    if let Some(pp) = ed.pattern.as_mut() {
        pp.multi = false;
    }
    ed.sync();
    let e = ed.model.engine;
    let ac = ed.app.root.path_of("SingleAutoControl").unwrap();
    let combo = [ac.clone(), (ed.app.ctrl(&ac).unwrap()).path_of("GraphCombo").unwrap()].concat();
    let open = |ed: &mut Editor| {
        ed.handle(&UiEvent::Clicked { path: combo.clone(), name: "GraphCombo".into(), id: 0, on: false });
        ed.app.menu.clone().expect("lane menu")
    };
    let m = open(&mut ed);
    let labels: Vec<String> = m.items.iter().map(|s| s.trim_start_matches(dreist_gui::menu::DISABLED).trim_start_matches(dreist_gui::menu::BLOCK).to_string()).collect();
    assert_eq!(
        labels,
        ["Velocity", "Pan", "Repeats", "Shift", "Reverse", "Octave", "Coarse Pitch", "Fine Pitch", "Filter... ▸", "Playback... ▸", "Sends... ▸", "Amp Envelope... ▸", "Free Envelope... ▸"]
    );
    // The shown lane is checked and disabled.
    assert_eq!(m.checked, Some(0));
    assert!(m.items[0].starts_with(dreist_gui::menu::DISABLED));
    // Repeats only on one-shot pads.
    assert_eq!(m.items[2].starts_with(dreist_gui::menu::DISABLED), !ed.model.pad_one_shot(e, ed.model.pad[e]));
    ed.handle(&UiEvent::MenuSelected { anchor: m.anchor.clone(), name: "GraphCombo".into(), index: 9 });
    let sub = ed.app.menu.clone().expect("Playback submenu");
    assert_eq!(sub.items, ["Start Point", "Force Layer", "Probability", "Loop Start", "Loop End"]);
    ed.handle(&UiEvent::MenuSelected { anchor: sub.anchor.clone(), name: "GraphCombo".into(), index: 2 });
    assert_eq!(ed.model.pattern_view[e].lane, 16, "Probability");
}

/// A resized window keeps the code-laid-out cells in their grids: the
/// scene tiles side by side in the matrix (not each stretched over it by
/// its fill anchors), one song track header per row, the song page
/// filling its tab, mixer strips as tall as their scroller.
#[test]
fn resized_window_keeps_cells_in_their_grids() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(dreist_formats::Node::new("root", None))) else { return };
    for (w, h) in [crate::screens::RESIZED, (1500, 820), (1400, 850)] {
        ed.app.resize(w, h);
        for tab in 0..7 {
            ed.model.editor_tab = tab;
            ed.sync();
            let _ = ed.render_frame(1.0);
        }
        let m = ed.app.root.find("ScenesPanel").expect("scene matrix");
        let tiles: Vec<dreist_gui::Rect> = m.children.iter().filter(|c| c.attr("cell").is_some()).map(|c| c.rect).collect();
        assert_eq!(tiles.len(), 16);
        for (i, a) in tiles.iter().enumerate() {
            assert!(a.w > 0 && a.h > 0 && a.x >= 0 && a.y >= 0 && a.x + a.w <= m.rect.w && a.y + a.h <= m.rect.h, "{w}x{h}: tile {i} {a:?} outside {:?}", m.rect);
            for b in &tiles[i + 1..] {
                assert!(a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y, "{w}x{h}: tiles {a:?} and {b:?} overlap");
            }
        }
        let hp = ed.app.root.find("TrackHeaderPanel").expect("song headers");
        let ys: Vec<(i32, i32)> = hp.children.iter().map(|c| (c.rect.y, c.rect.h)).collect();
        assert_eq!(ys.len(), crate::model::ENGINES);
        for p in ys.windows(2) {
            assert_eq!(p[1].0, p[0].0 + p[0].1, "{w}x{h}: song headers {ys:?} not one per row");
        }
        assert!(ys.last().map(|(y, h)| y + h <= hp.rect.h).unwrap_or(false), "{w}x{h}: song headers {ys:?} below {:?}", hp.rect);
        let host = ed.app.ctrl(&ed.song.as_ref().expect("song").page).expect("song tab");
        let root = host.children.first().expect("song page").rect;
        assert_eq!(root, dreist_gui::Rect::new(0, 0, host.rect.w, host.rect.h), "{w}x{h}: the song page does not fill its tab");
        let mut strips = 0;
        ed.app.root.walk_mut(&mut |c| {
            if c.name == "ChannelScroller" && c.visible {
                for s in &c.children {
                    assert_eq!(s.rect.h, c.rect.h, "{w}x{h}: mixer strip {:?} in {:?}", s.rect, c.rect);
                    strips += 1;
                }
            }
        });
        assert!(strips > 0);
    }
}

/// The engine chain on a tall global mixer with these effect types (slot
/// order), and each card's path.
fn fx_cards(kinds: &[usize]) -> Option<(Editor, Vec<Vec<usize>>)> {
    let mut ed = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())).ok()?;
    ed.app.resize(1600, 1000);
    ed.model.editor_tab = 5;
    let chain = ed.model.engine_mut(0).child_mut_or_insert("EffectChain", "EffectChain");
    chain.children.retain(|c| c.class != "Effect");
    for (slot, k) in kinds.iter().enumerate() {
        let mut fx = dreist_formats::Node::new("Effect", Some(&format!("Effect{slot}")));
        fx.set("EffectType", dreist_formats::params::EFFECT_TYPES[*k]).set("IsActive", "true");
        chain.children.push(fx);
    }
    ed.sync();
    fn panels(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.attr("fxSlot").is_some() {
            out.push(path.clone());
            return;
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            panels(k, path, out);
            path.pop();
        }
    }
    let mut out = Vec::new();
    panels(&ed.app.root, &mut Vec::new(), &mut out);
    Some((ed, out))
}

/// The EQ / filter cards plot their response curves (one point per pixel
/// of the plot, coloured per band, with the frequency grid), following
/// the parameters; other cards have no plot.
#[test]
fn effect_plots_show_the_response_curves() {
    let Some((mut ed, cards)) = fx_cards(&[3, 4, 5, 6, 28, 1]) else { return };
    assert_eq!(cards.len(), 6);
    let curves = |ed: &Editor, k: usize| ed.app.ctrl(&cards[k]).and_then(|c| c.find("Display")).and_then(|p| p.attr("curves")).map(str::to_string);
    let colours = |a: &str| a.split(';').map(|c| c.split('|').next().unwrap().to_string()).collect::<Vec<_>>();
    for (k, n) in [(0, 2), (1, 3), (2, 1), (3, 2), (4, 2)] {
        let a = curves(&ed, k).expect("a plot with curves");
        assert_eq!(colours(&a), (1..=n).map(|i| format!("EQBand{i}Colour")).collect::<Vec<_>>());
        let plot = ed.app.ctrl(&cards[k]).unwrap().find("Display").unwrap();
        assert_eq!(a.split(';').next().unwrap().split(' ').count(), plot.rect.w as usize);
        assert!(plot.attr("gridX").is_some_and(|g| g.split(',').count() == 25));
    }
    assert!(ed.app.ctrl(&cards[5]).unwrap().find("Display").is_none());
    // L Gain up: the Parametric EQ's first band changes.
    let before = curves(&ed, 0).unwrap();
    let chain = ed.model.engine_mut(0).child_mut_or_insert("EffectChain", "EffectChain");
    chain.children.iter_mut().find(|c| c.name.as_deref() == Some("Effect0")).unwrap().set("Lowgain", "0.9");
    ed.sync();
    assert_ne!(curves(&ed, 0).unwrap(), before);
}

/// The dynamics cards' meters follow the effect's control output and rise
/// by 0.01 a tick while it stays the same; the header names the type and a
/// non-default preset.
#[test]
fn effect_meters_follow_the_control_output() {
    let Some((mut ed, cards)) = fx_cards(&[8, 9, 10, 14, 1]) else { return };
    let meter = |ed: &Editor, k: usize| ed.app.ctrl(&cards[k]).and_then(|c| c.find("VUMeter")).map(|c| c.value);
    for k in 0..4 {
        assert_eq!(meter(&ed, k), Some(0.0), "card {k} has its meter");
    }
    assert!(meter(&ed, 4).is_none());
    let mut m = dreist_engine::Meters::default();
    m.fx_out.push(dreist_engine::FxOut { at: [0, -1, -1], slot: 1, value: 0.5 });
    ed.update_meters(&m);
    assert_eq!(meter(&ed, 1), Some(0.5));
    assert_eq!(meter(&ed, 0), Some(0.0));
    ed.update_meters(&m);
    assert!((meter(&ed, 1).unwrap() - 0.51).abs() < 1e-6, "unchanged: rises");
    m.fx_out[0].value = 0.3;
    ed.update_meters(&m);
    assert_eq!(meter(&ed, 1), Some(0.3));
    assert_eq!(ed.app.ctrl(&cards[1]).unwrap().display_name, "Bus Compressor");
    let chain = ed.model.engine_mut(0).child_mut_or_insert("EffectChain", "EffectChain");
    fxchain::set_effect_preset_name(chain.children.iter_mut().find(|c| c.name.as_deref() == Some("Effect1")).unwrap(), "/x/Bus Compressor/Gentle Glue On The Bus.fxpreset");
    ed.sync();
    assert_eq!(ed.app.ctrl(&cards[1]).unwrap().display_name, "Bus Compressor (Gentle Glue On )");
}

#[test]
fn the_performance_readout_repaints_only_itself() {
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    assert!(!ed.perf_shown());
    ed.performance(&dreist_gui::perf::Reading { dsp: Some(0.3), ..Default::default() });
    assert!(ed.app.root.children.iter().all(|c| c.name != dreist_gui::perf::NAME), "off by default");
    ed.modals.options.set(crate::editor::tools_menu::PERF_OPTION, true);
    ed.performance(&dreist_gui::perf::Reading::default());
    let _ = ed.render(1.0);
    for k in 0..3 {
        let r = dreist_gui::perf::Reading { dsp: Some(0.2 + 0.1 * k as f32), peak: Some(0.5 + 0.2 * k as f32), ui: Some(0.1), memory: Some(300 << 20), late: Some(k) };
        ed.performance(&r);
        assert!(!ed.app.dirty && ed.app.needs_redraw());
        let partial = ed.render_frame(1.0).clone();
        assert!(ed.app.frame_damage.as_ref().is_some_and(|d| d.iter().all(|r| r.h <= 32)), "{:?}", ed.app.frame_damage);
        let full = ed.render(1.0);
        let off = partial.data().chunks(4).zip(full.data().chunks(4)).filter(|(x, y)| x.iter().zip(y.iter()).take(3).any(|(p, q)| p.abs_diff(*q) > 1)).count();
        assert!(off * 1000 <= partial.data().len() / 4, "tick {k}: {off} pixels differ");
    }
}

/// The readout covers no control: two rows at the bottom of the browser's
/// list area, at each window size (the UI scale only scales the window).
#[test]
fn the_performance_readout_covers_no_control() {
    let p = demo("Presets/Hollow.geist");
    let Ok(proj) = dreist_formats::Project::load(&p) else { return };
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)) else { return };
    ed.modals.options.set(crate::editor::tools_menu::PERF_OPTION, true);
    let sizes: [Option<(i32, i32)>; 3] = [Some(dreist_gui::app::MIN_WINDOW), None, Some((1920, 1200))];
    for size in sizes {
        if let Some((w, h)) = size {
            ed.app.resize(w, h);
        }
        let _ = ed.render(1.0);
        ed.place_perf();
        dreist_gui::perf::update(&mut ed.app, &dreist_gui::perf::Reading { dsp: Some(0.31), peak: Some(0.58), ui: Some(0.14), memory: Some(351 << 20), late: Some(0) });
        let i = ed.app.root.children.iter().position(|c| c.name == dreist_gui::perf::NAME).expect("readout");
        let r = ed.app.root.children[i].rect;
        assert!(r.w > 0 && r.h == 32, "{size:?}: placed {r:?}");
        fn walk(app: &dreist_gui::app::App, path: &mut Vec<usize>, r: dreist_gui::Rect, skip: usize, out: &mut Vec<String>) {
            let Some(c) = app.ctrl(path) else { return };
            if !c.visible {
                return;
            }
            let leaf = c.children.is_empty() && !c.class.ends_with("Panel") && path.len() > 1;
            let a = app.abs_rect(path);
            if leaf && a.w > 0 && a.h > 0 && a.x < r.x + r.w && r.x < a.x + a.w && a.y < r.y + r.h && r.y < a.y + a.h {
                out.push(format!("{} '{}' {a:?}", c.class, c.name));
            }
            for k in 0..c.children.len() {
                if path.is_empty() && k == skip {
                    continue;
                }
                path.push(k);
                walk(app, path, r, skip, out);
                path.pop();
            }
        }
        let mut hits = Vec::new();
        walk(&ed.app, &mut Vec::new(), r, i, &mut hits);
        assert!(hits.is_empty(), "{size:?}: the readout {r:?} covers {hits:?}");
        // Nothing of the list area under it either.
        let page = ed.browser.as_ref().unwrap().page().to_vec();
        let list = [&page[..], &ed.app.ctrl(&page).unwrap().path_of("SplitView").unwrap()[..]].concat();
        let l = ed.app.abs_rect(&list);
        assert!(r.y >= l.y + l.h, "{size:?}: the readout {r:?} overlaps the list area {l:?}");
    }
    // Off: the list area gets its height back.
    let page = ed.browser.as_ref().unwrap().page().to_vec();
    let list = [&page[..], &ed.app.ctrl(&page).unwrap().path_of("SplitView").unwrap()[..]].concat();
    let h = ed.app.abs_rect(&list).h;
    ed.modals.options.set(crate::editor::tools_menu::PERF_OPTION, false);
    ed.place_perf();
    assert_eq!(ed.app.abs_rect(&list).h, h + dreist_gui::perf::STRIP);
    assert!(ed.app.root.children.iter().all(|c| c.name != dreist_gui::perf::NAME));
}

/// A sample loaded into an unsaved project (no samples folder) is found,
/// so the wave display shows it.
#[test]
fn unsaved_project_finds_layer_samples() {
    let mut model = Model::new(project::new_document());
    assert!(model.samples.is_none());
    let tmp = std::env::temp_dir().join(format!("dreist-unsaved-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let f = tmp.join("tone.wav");
    let tone: Vec<f32> = (0..4410).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
    dreist_engine::write_wav(&f, 44100, &tone, &tone).unwrap();
    assert!(crate::browser::load_sample_into_layer(&mut model, 0, 0, 0, &f));
    assert_eq!(model.layer_sample(0, 0, 0), Some(f));
    let _ = std::fs::remove_dir_all(&tmp);
}

/// A mini sequencer step change repaints the modulator slots (where the
/// sequencers are drawn), not only the source selector.
#[test]
fn sequencer_step_repaints_the_slots() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let Some(slots) = ed.transmod.slots_path().map(<[usize]>::to_vec) else { return };
    let want = ed.app.abs_rect(&slots);
    ed.app.dirty = false;
    let mut steps = [-1; 16];
    steps[0] = 3;
    ed.set_seq_steps(steps);
    assert!(ed.app.pending_damage().contains(&want), "{:?} not in {:?}", want, ed.app.pending_damage());
    let n = ed.app.pending_damage().len();
    ed.set_seq_steps(steps);
    assert_eq!(ed.app.pending_damage().len(), n, "an unchanged step repaints nothing");
}

/// The browser's code-drawn lists, headings and path repaint whole when a
/// repaint touches part of them after their drawing changed; the pattern
/// grid repaints only its playhead columns.
#[test]
fn browser_lists_repaint_whole() {
    let Ok(ed) = Editor::new(dreist_gui::skin::default_theme(), crate::model::Model::new(crate::project::new_document())) else { return };
    let mut found = Vec::new();
    fn walk(c: &dreist_gui::ctrl::Ctrl, found: &mut Vec<(String, bool)>) {
        if matches!(c.overload.as_str(), "BrowserSourceList" | "BrowserFileList" | "BrowserFileHeadings" | "BrowserPathNavigator") || c.overload == "PatternGrid" {
            found.push((c.overload.clone(), c.attr("optRepaintWhole") == Some("true")));
        }
        for k in &c.children {
            walk(k, found);
        }
    }
    walk(&ed.app.root, &mut found);
    found.sort();
    assert_eq!(found, [("BrowserFileHeadings", true), ("BrowserFileList", true), ("BrowserPathNavigator", true), ("BrowserSourceList", true), ("PatternGrid", false)].map(|(n, b)| (n.to_string(), b)));
}

/// The path of the first control with this overload class.
fn path_of_overload(c: &dreist_gui::ctrl::Ctrl, class: &str) -> Option<Vec<usize>> {
    for (i, ch) in c.children.iter().enumerate() {
        if ch.overload == class {
            return Some(vec![i]);
        }
        if let Some(mut p) = path_of_overload(ch, class) {
            p.insert(0, i);
            return Some(p);
        }
    }
    None
}

/// Dreist #187: the layer display shows a stereo sample in two lanes too.
#[test]
fn layer_display_draws_stereo_files_in_two_lanes() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    let dir = std::env::temp_dir().join(format!("dreist-layer-lanes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let (loud, quiet) = (dir.join("left only.wav"), dir.join("quiet.wav"));
    let left: Vec<f32> = (0..44100).map(|i| (i as f32 * 0.05).sin() * 0.9).collect();
    dreist_engine::write_wav(&loud, 44100, &left, &vec![0.0; 44100]).unwrap();
    dreist_engine::write_wav(&quiet, 44100, &vec![0.0; 44100], &vec![0.0; 44100]).unwrap();
    let e = ed.model.engine;
    let shot = |ed: &mut Editor, f: &std::path::Path| {
        ed.model.layer_mut(e, 0, 0).set("AudioFileName", f.to_string_lossy());
        ed.sync();
        ed.app.dirty = true;
        ed.render_frame(1.0).clone()
    };
    let silent = shot(&mut ed, &quiet);
    let sound = shot(&mut ed, &loud);
    let wp = path_of_overload(&ed.app.root, "LayerWaveDisplay").expect("layer wave display");
    let r = ed.app.abs_rect(&wp);
    let top = r.y + crate::timeline::WAVE_TOP as i32;
    let lane = (r.y + r.h - top) / 2;
    let changed = |y0: i32, y1: i32| {
        let mut n = 0;
        for y in y0..y1 {
            for x in (r.x + 8)..(r.x + r.w - 8) {
                if sound.pixel(x as u32, y as u32) != silent.pixel(x as u32, y as u32) {
                    n += 1;
                }
            }
        }
        n
    };
    let (upper, lower) = (changed(top, top + lane), changed(top + lane, top + 2 * lane));
    assert!(upper > 500, "the left channel fills the upper lane: {upper}");
    assert!(lower * 10 < upper, "the silent right channel leaves the lower lane as it was: {lower} vs {upper}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Pressing an envelope handle keeps the layer display's scale: the
/// envelopes do not jump when the start marker is past the file's start.
#[test]
fn envelope_handle_press_keeps_the_display() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = demo_editor("Presets/Hollow.geist") else { return };
    ed.model.samples = Some(dreist_formats::model::samples_dir(&demo("Presets/Hollow.geist")));
    ed.sync();
    let wp = path_of_overload(&ed.app.root, "LayerWaveDisplay").expect("layer wave display");
    let r = ed.app.ctrl(&wp).unwrap().rect;
    let tip = |ed: &Editor, x: f32, y: f32| ed.inspector.wave_tooltip(&ed.app, &ed.model, &wp, x, y, true).filter(|t| t.contains("Envelope"));
    let mut handles = Vec::new();
    for yi in (0..r.h).step_by(2) {
        for xi in (0..r.w).step_by(2) {
            if let Some(t) = tip(&ed, xi as f32, yi as f32) {
                handles.push((xi as f32, yi as f32, t));
            }
        }
    }
    let (x, y, t) = handles.iter().find(|(_, _, t)| t.starts_with("Amp Envelope")).cloned().expect("an amp envelope handle");
    ed.handle(&UiEvent::Mouse { path: wp.clone(), overload: "LayerWaveDisplay".into(), kind: MouseKind::Down, x, y });
    for (hx, hy, ht) in &handles {
        assert_eq!(tip(&ed, *hx, *hy).as_ref(), Some(ht), "after pressing {t}, the handle at ({hx}, {hy}) moved");
    }
    ed.handle(&UiEvent::Mouse { path: wp.clone(), overload: "LayerWaveDisplay".into(), kind: MouseKind::Up, x, y });
}

/// Dreist #198: the pattern grid lists the bank's pads bottom-up, the
/// first pad on the bottom row ([re:3fa719] [re:a0c126]), with an opened
/// track's graph rows right below it, the last lane nearest ([re:df544e]).
#[test]
fn pattern_rows_list_the_first_pad_at_the_bottom() {
    use dreist_gui::app::MouseKind;
    let Some(mut ed) = blank_editor() else { return };
    let (first, count) = ed.model.visible_pads();
    let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    assert_eq!(lay.tracks, count, "the bank fits");
    assert_eq!((lay.track(0), lay.track(count - 1)), (first + count - 1, first), "highest pad on top, first pad at the bottom");
    let bottom = lay.row_y(count - 1) + 2.0;
    assert_eq!(lay.hit(lay.step_x(3) + 2.0, bottom), Some((first, 3)));
    assert_eq!(lay.hit(lay.step_x(3) + 2.0, lay.row_y(0) + 2.0), Some((first + count - 1, 3)));
    // A press on the bottom row sets the first pad's step.
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    for kind in [MouseKind::Down, MouseKind::Up] {
        ed.handle(&UiEvent::Mouse { path: grid.clone(), overload: "PatternGrid".into(), kind, x: lay.step_x(3) + 2.0, y: bottom });
    }
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    assert!(ed.model.pattern(e, cur).tracks[first].steps[3].on);
    assert!(!ed.model.pattern(e, cur).tracks[first + count - 1].steps[3].on);
    // The track controls follow: the bottom row is the first pad's.
    ed.sync();
    let mut tracks = Vec::new();
    fn rows(c: &dreist_gui::ctrl::Ctrl, out: &mut Vec<(i32, usize)>) {
        if let (Some(_), Some(t)) = (c.attr("trackRow"), c.attr("track").and_then(|t| t.parse().ok())) {
            out.push((c.rect.y, t));
        }
        c.children.iter().for_each(|ch| rows(ch, out));
    }
    rows(&ed.app.root, &mut tracks);
    tracks.sort();
    assert_eq!(tracks.first().map(|r| r.1), Some(first + count - 1));
    assert_eq!(tracks.last().map(|r| r.1), Some(first));
    // MultiTrack: graph rows sit under their track, the last lane nearest.
    let p = ed.pattern.as_mut().unwrap();
    p.multi = true;
    let top = first + count - 1;
    let lanes = |t: usize| if t == top { vec![2, 5] } else { Vec::new() };
    let lay = crate::pattern::GridLayout::compute_multi(&ed.model, &ed.model.pattern(e, cur), 800, 2000, &lanes);
    let r = lay.row_of(top);
    assert_eq!((r, lay.track(r)), (0, top));
    let below: Vec<_> = lay.graphs.iter().map(|g| (g.track, g.slot, g.lane)).collect();
    assert_eq!(below, vec![(top, 1, 5), (top, 0, 2)], "last lane nearest the track");
    assert!(lay.graphs[0].y == lay.row_y(r) + lay.row_h, "graphs directly below their track");
    assert_eq!((lay.track(r + 1), lay.row_y(r + 1)), (top - 1, lay.graphs[1].y + lay.graphs[1].h), "the next lower pad follows");
}

#[test]
fn multitrack_scrolling_stops_at_the_last_track() {
    let mut ed = synthetic_pattern_editor();
    let e = ed.model.engine;
    ed.model.pattern_view[e].v_zoom = 2.0;
    ed.model.pattern_view[e].multi_scroll = pattern::MultiScroll::Bottom;
    let first = ed.model.visible_pads().0;
    let lay = ed.pattern.as_ref().unwrap().layout_for(&ed.model, 800, 400);
    // 50 px rows: 8 fit, so scrolling stops 8 rows down, with tracks 7 to
    // 0 shown (the first pad at the bottom).
    assert_eq!((lay.first_row, lay.first_track, lay.track(0), lay.track(7)), (8, first, first + 7, first));
    ed.model.pattern_view[e].multi_scroll = pattern::MultiScroll::Row { row: 3, inset: 0 };
    let lay = ed.pattern.as_ref().unwrap().layout_for(&ed.model, 800, 400);
    assert_eq!((lay.first_row, lay.track(0), lay.track(7)), (3, first + 12, first + 5));
    // Everything fits: no scrolling.
    ed.model.pattern_view[e].v_zoom = 1.0;
    ed.model.pattern_view[e].multi_scroll = pattern::MultiScroll::Bottom;
    assert_eq!(ed.pattern.as_ref().unwrap().layout_for(&ed.model, 800, 400).first_track, first);
}

/// A right click anywhere, on every page: a menu for a large area (a grid,
/// a list, the song or a mixer body) opens at the pointer, sized to its
/// items, and no right-click menu is wider than 400 px.
#[test]
fn right_click_menus_open_at_the_pointer() {
    use dreist_gui::app::MouseButton;
    let mut ed = demo_editor("Presets/Hollow.geist").unwrap_or_else(|| Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())).unwrap());
    let mut bad = Vec::new();
    let mut seen = 0;
    for (tab, utility) in [(0, 0), (1, 1), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0)] {
        ed.model.editor_tab = tab;
        ed.model.utility_tab = utility;
        ed.sync();
        let _ = ed.render(1.0);
        let (rw, rh) = ed.app.size();
        for y in (4..rh).step_by(19) {
            for x in (4..rw).step_by(23) {
                let (px, py) = (x as f32, y as f32);
                for e in ed.app.mouse_move(px, py) {
                    ed.handle(&e);
                }
                for e in ed.app.mouse_down(MouseButton::Right) {
                    ed.handle(&e);
                }
                for e in ed.app.mouse_up(MouseButton::Right) {
                    ed.handle(&e);
                }
                let _ = ed.take_commands();
                let Some(m) = ed.app.menu.take() else { continue };
                seen += 1;
                let anchor = ed.app.ctrl(&m.anchor).cloned().unwrap_or_default();
                let at = dreist_gui::app::menu_origin((px, py), (m.w, m.height()), (rw as f32, rh as f32));
                let wide = m.w > 400.0;
                let away = dreist_gui::app::menu_at_pointer(&anchor) && (m.x, m.y) != at;
                if wide || away {
                    bad.push(format!("tab {tab} at ({x},{y}): menu {:?} {}x? at ({},{}) for {} {:?} {:?}", m.items.first(), m.w, m.x, m.y, anchor.name, anchor.class, anchor.rect));
                }
                // Out of any modal state the menu left.
                for e in ed.app.mouse_move(1.0, 1.0) {
                    ed.handle(&e);
                }
                ed.sync();
            }
        }
    }
    assert!(seen > 0, "no right click opened a menu");
    bad.dedup_by(|a, b| a.split(": ").nth(1) == b.split(": ").nth(1));
    assert!(bad.is_empty(), "{} menus:\n{}", bad.len(), bad.join("\n"));
}

/// Dragging a part: the part buttons (previous / next / select pattern) in
/// the anchor part's top-right corner do not stay behind at the press
/// position, and every drag frame equals a full render.
#[test]
fn song_part_buttons_do_not_stay_behind_a_drag() {
    use dreist_gui::app::MouseButton;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.editor_tab = 2;
    ed.sync();
    let body = ed.app.root.path_of("SongBody").unwrap();
    let (bx, by) = ed.app.origin(&body);
    let (bx, by) = (bx as f32, by as f32);
    let send = |ed: &mut Editor, evs: Vec<UiEvent>| {
        for e in evs {
            ed.handle(&e);
        }
        let _ = ed.take_commands();
    };
    // A part on track 1, widened to two bars, then clicked: the anchor.
    let ev = ed.app.mouse_move(bx + 5.0, by + 30.0);
    send(&mut ed, ev);
    let ev = ed.app.mouse_down(MouseButton::Left);
    send(&mut ed, ev);
    let ev = ed.app.mouse_up(MouseButton::Left);
    send(&mut ed, ev);
    let song = |ed: &Editor| ed.model.doc.children.iter().find(|c| c.class == "SongSequencer").map(dreist_engine::song::Song::from_node).unwrap();
    let part_end = |ed: &Editor| {
        let p = song(ed).tracks[0][0].clone();
        bx + ((p.start + p.length) * 16.0) as f32
    };
    let end = part_end(&ed);
    let ev = ed.app.mouse_move(end - 1.0, by + 30.0);
    send(&mut ed, ev);
    let ev = ed.app.mouse_down(MouseButton::Left);
    send(&mut ed, ev);
    let ev = ed.app.mouse_move(end + 64.0, by + 30.0);
    send(&mut ed, ev);
    let ev = ed.app.mouse_up(MouseButton::Left);
    send(&mut ed, ev);
    let ev = ed.app.mouse_move(bx + 10.0, by + 30.0);
    send(&mut ed, ev);
    let ev = ed.app.mouse_down(MouseButton::Left);
    send(&mut ed, ev);
    let ev = ed.app.mouse_up(MouseButton::Left);
    send(&mut ed, ev);
    ed.sync();
    let buttons = |ed: &Editor| ed.app.root.find("PartSelectPatternButton").filter(|c| c.visible).map(|c| c.rect);
    let at_rest = buttons(&ed).expect("the clicked part shows its buttons");
    let _ = ed.render(1.0);
    // Drag it right step by step: the buttons follow the part or hide.
    let ev = ed.app.mouse_move(bx + 10.0, by + 30.0);
    send(&mut ed, ev);
    let ev = ed.app.mouse_down(MouseButton::Left);
    send(&mut ed, ev);
    for k in 1..=6 {
        let ev = ed.app.mouse_move(bx + 10.0 + k as f32 * 16.0, by + 30.0);
        send(&mut ed, ev);
        ed.animate();
        let partial = ed.render_frame(1.0).clone();
        let full = ed.render(1.0);
        // Equal but for rounding where an edge is drawn twice.
        let off = partial.data().iter().zip(full.data()).filter(|(a, b)| a.abs_diff(**b) > 2).count();
        assert_eq!(off, 0, "drag step {k}: the frame differs from a full render");
        if let Some(r) = buttons(&ed) {
            assert!(r.x != at_rest.x, "drag step {k}: the part buttons stay at the press position");
        }
    }
    let ev = ed.app.mouse_up(MouseButton::Left);
    send(&mut ed, ev);
}

/// Song timeline: a press jumps the song there, playing or stopped. While
/// it plays a drag moves the marker only and the release jumps once.
#[test]
fn song_timeline_jumps_while_playing() {
    use dreist_engine::binding::id;
    use dreist_gui::app::MouseButton;
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    if let Some(n) = ed.model.doc.children.iter_mut().find(|c| c.class == "SongSequencer") {
        n.set("SongActive", 1);
    } else {
        let mut n = dreist_formats::Node::new("SongSequencer", None);
        n.set("SongActive", 1);
        ed.model.doc.children.push(n);
    }
    ed.model.editor_tab = 2;
    ed.sync();
    let body = ed.app.root.path_of("SongBody").unwrap();
    let (bx, by) = ed.app.origin(&body);
    let (bx, by) = (bx as f32, by as f32);
    let jumps = |ed: &mut Editor, evs: Vec<UiEvent>| -> Vec<f32> {
        let mut out = Vec::new();
        for e in evs {
            ed.handle(&e);
        }
        for c in ed.take_commands() {
            if let Command::Message(m) = c {
                if m.kind == id::SET_CURRENT_TIME {
                    out.push(m.value[0]);
                }
            }
        }
        out
    };
    for playing in [true, false] {
        ed.model.playing = playing;
        let ev = ed.app.mouse_move(bx + 64.0, by + 4.0);
        jumps(&mut ed, ev);
        let ev = ed.app.mouse_down(MouseButton::Left);
        assert_eq!(jumps(&mut ed, ev).len(), 1, "playing {playing}: the press jumps");
        let mut dragged = 0;
        for k in 1..=4 {
            let ev = ed.app.mouse_move(bx + 64.0 + k as f32 * 64.0, by + 4.0);
            dragged += jumps(&mut ed, ev).len();
        }
        let ev = ed.app.mouse_up(MouseButton::Left);
        let up = jumps(&mut ed, ev);
        if playing {
            assert_eq!(dragged, 0, "no jump per drag step while playing");
            assert_eq!(up.len(), 1, "the release jumps once");
            assert!(up[0] > 4.0, "to the dragged position: {up:?}");
        } else {
            assert!(dragged > 0, "stopped: the drag moves the current time");
            assert!(up.is_empty());
        }
    }
    // A press and release in place while playing: one jump only.
    ed.model.playing = true;
    let ev = ed.app.mouse_move(bx + 128.0, by + 4.0);
    jumps(&mut ed, ev);
    let ev = ed.app.mouse_down(MouseButton::Left);
    assert_eq!(jumps(&mut ed, ev).len(), 1);
    let ev = ed.app.mouse_up(MouseButton::Left);
    assert!(jumps(&mut ed, ev).is_empty());
}

/// "Open parent folder in browser" shows the layer sample's folder on the
/// Browser tab.
#[test]
fn pad_menu_opens_the_samples_folder_in_the_browser() {
    let Some(mut ed) = blank_editor() else { return };
    let dir = std::env::temp_dir().join(format!("dreist-parent-{}", std::process::id())).join("Loops (128 BPM)");
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("a.wav");
    std::fs::write(&wav, b"").unwrap();
    let e = ed.model.engine;
    ed.model.layer_mut(e, 0, 0).set("AudioFileName", wav.to_string_lossy().as_ref());
    ed.model.utility_tab = 1;
    ed.sync();
    let path = pad_menu_pick(&mut ed, 0, "Open parent folder in browser... ▸");
    let items = ed.app.menu.as_ref().expect("layer menu").items.clone();
    let i = items.iter().position(|s| !s.starts_with('(') && !s.is_empty()).unwrap_or_else(|| panic!("{items:?}"));
    ed.handle(&UiEvent::MenuSelected { anchor: path, name: "EditorPad".into(), index: i });
    assert_eq!(ed.browser.as_ref().unwrap().dir.as_deref(), Some(dir.as_path()));
    assert_eq!(ed.model.utility_tab, 0);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

/// A plugin window closed and opened again shows the same tabs, pad and
/// browser folder, with the browser's toggles as they were.
#[test]
fn a_new_window_restores_the_last_view() {
    let Some(mut ed) = blank_editor() else { return };
    let root = std::env::temp_dir().join(format!("dreist-view-{}", std::process::id()));
    let dir = root.join(".ACS1 Loops (128 BPM)");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("b.wav"), b"").unwrap();
    std::fs::write(dir.join("a.wav"), b"").unwrap();
    ed.browser.as_mut().unwrap().browse(root.clone());
    ed.browser.as_mut().unwrap().browse(dir.clone());
    {
        let b = ed.browser.as_mut().unwrap();
        (b.auto_load, b.slice_mode, b.preview_mode) = (true, true, true);
    }
    ed.model.editor_tab = 2;
    ed.model.pad[0] = 5;
    let v = ed.view_state();
    let Some(mut fresh) = blank_editor() else { return };
    fresh.restore_view(&v);
    assert_eq!(fresh.model.editor_tab, 2);
    assert_eq!(fresh.model.pad[0], 5);
    let b = fresh.browser.as_ref().unwrap();
    assert_eq!(b.dir.as_deref(), Some(dir.as_path()));
    assert_eq!(b.previous_location(), Some(root.as_path()));
    assert_eq!(b.entries.len(), 2);
    assert!(b.auto_load && b.slice_mode && b.preview_mode);
    let _ = std::fs::remove_dir_all(root);
}

/// The browser opens where any browser was last and keeps the Preview,
/// Auto load and Slice buttons ([re:291f90] [re:26dff0]); all three
/// start off until changed.
#[test]
fn browsers_start_where_the_last_one_was() {
    let Some(mut ed) = blank_editor() else { return };
    {
        let b = ed.browser.as_ref().unwrap();
        assert!(!b.preview_mode && !b.slice_mode && !b.auto_load);
    }
    let dir = std::env::temp_dir().join(format!("dreist-last-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    ed.browser.as_mut().unwrap().browse(dir.clone());
    let page = ed.browser.as_ref().unwrap().page().to_vec();
    let button = ed.app.ctrl(&page).and_then(|c| c.path_of("AutoAllocateButton")).map(|p| [page.clone(), p].concat()).unwrap();
    ed.handle(&UiEvent::Clicked { path: button, name: "AutoAllocateButton".into(), id: 0, on: true });
    let Some(next) = blank_editor() else { return };
    let b = next.browser.as_ref().unwrap();
    assert_eq!(b.dir.as_deref(), Some(dir.as_path()));
    assert!(b.auto_load);
    let _ = std::fs::remove_dir_all(dir);
}

/// Dreist #168: a folder whose name starts with a dot is listed on Windows
/// unless Windows marks it hidden; elsewhere dot names stay hidden, as in
/// the original.
#[test]
fn browser_hides_what_the_system_hides() {
    let dir = std::env::temp_dir().join(format!("dreist-hidden-{}", std::process::id()));
    let dot = dir.join(".ACS1 Loops (128 BPM)");
    std::fs::create_dir_all(&dot).unwrap();
    std::fs::create_dir_all(dir.join("Kicks")).unwrap();
    assert!(!browser::hidden(&dir.join("Kicks")));
    assert_eq!(browser::hidden(&dot), !cfg!(windows));
    // macOS metadata stays out everywhere (a `._` file is no audio file).
    for name in ["._Kick 1.wav", ".DS_Store"] {
        std::fs::write(dir.join(name), b"").unwrap();
        assert!(browser::mac_metadata(name) && browser::hidden(&dir.join(name)), "{name}");
    }
    assert!(!browser::mac_metadata(".ACS1 Loops (128 BPM)") && !browser::mac_metadata("Kick 1.wav"));
    #[cfg(windows)]
    {
        let ok = std::process::Command::new("attrib").arg("+h").arg(dir.join("Kicks")).status().is_ok_and(|s| s.success());
        assert!(!ok || browser::hidden(&dir.join("Kicks")), "hidden attribute");
    }
    let _ = std::fs::remove_dir_all(dir);
}

// FORK(Bilduks): content-independent automation checks — see FORK_CHANGES.md
fn synthetic_pattern_editor() -> Editor {
    let mut model = Model::new(project::new_document());
    model.editor_tab = 0;
    let e = model.engine;
    let cur = model.current_pattern(e);
    let engine = model.engine_mut(e);
    let pad = engine.child_mut_or_insert("Pad", "Pad0");
    pad.set("PadColour", "221, 102, 51, 255");
    for l in 0..2 {
        pad.child_mut_or_insert("Layer", &format!("Layer{l}")).set("Gain", 0.75);
    }
    let pat = engine.child_mut_or_insert("StepPattern", &format!("StepPattern{cur}"));
    for (t, len) in [(0, 5), (1, 15)] {
        let tr = pat.child_mut_or_insert("Track", &format!("Track{t}"));
        tr.set("TrackLength", len);
        tr.child_mut_or_insert("Step", "Step0").set("State", true).set("Velocity", 0.75);
    }
    let mut ed = Editor::new(dreist_gui::skin::default_theme(), model).expect("synthetic editor");
    ed.pattern.as_mut().unwrap().multi = true;
    ed.sync();
    ed
}

#[test]
fn multitrack_bottom_includes_the_last_lane_even_on_a_tall_track() {
    let mut model = Model::new(project::new_document());
    let e = model.engine;
    let first = model.visible_pads().0;
    let pat = model.pattern(e, model.current_pattern(e));
    model.pattern_view[e].multi_scroll = pattern::MultiScroll::Bottom;
    for (h, lanes, neighbour) in [(110, 3, 0), (304, 1, 0), (303, 3, 2), (303, 0, 0)] {
        let lay = pattern::GridLayout::compute_multi(&model, &pat, 800, h, &|t| {
            (0..if t == first {
                lanes
            } else if t == first + 1 {
                neighbour
            } else {
                0
            })
                .collect()
        });
        assert_eq!(lay.first_track, first);
        if lanes > 0 {
            let g = lay.graphs.last().unwrap();
            assert_eq!(g.y + g.h, h as f32, "lanes={lanes}, neighbour={neighbour}");
            assert_eq!(lay.graph_at(h as f32 - 1.0).unwrap().slot, 0);
        } else {
            assert_eq!(lay.hit(2.0, lay.row_y(lay.tracks - 1) + 1.0), Some((first, 0)));
        }
    }
}

#[test]
#[ignore = "local timing probe, run alone with --nocapture"]
fn e1_live_cost() {
    let mut ed = synthetic_pattern_editor();
    let mut live = dreist_engine::livemod::LiveSnapshot { view: ed.live_view(), ..Default::default() };
    let start = std::time::Instant::now();
    ed.render_frame(1.0);
    eprintln!("first frame {:?}", start.elapsed());
    for period in [0, 10, 1] {
        for _ in 0..5 {
            let start = std::time::Instant::now();
            for frame in 0..30 {
                if period > 0 && frame % period == 0 {
                    live.layers[0].fill((frame + 1) as f32 / 31.0);
                }
                ed.set_live(&live);
                std::hint::black_box(ed.render_frame(1.0));
            }
            eprintln!("live period {period} x30 {:?}", start.elapsed());
        }
    }
}

/// Encode step identities in the MIDI velocities so the sequencer can be
/// observed through the same public interface as a host.
#[test]
fn e1_short_track_trace() {
    let mut ed = synthetic_pattern_editor();
    let e = ed.model.engine;
    let cur = ed.model.current_pattern(e);
    let pat = ed.model.engine_mut(e).child_mut_or_insert("StepPattern", &format!("StepPattern{cur}"));
    pat.set("PatternSteps", 16);
    pat.children.retain(|n| n.name.as_deref() != Some("Track1"));
    let tr = pat.child_mut_or_insert("Track", "Track0");
    for i in 0..5 {
        tr.child_mut_or_insert("Step", &format!("Step{i}")).set("State", 1).set("Velocity", (i + 1) as f32 / 6.0);
    }
    ed.sync();
    let pp = ed.pattern.as_ref().unwrap();
    pp.begin_frame();
    let snapshot = ed.model.pattern(e, cur);
    let grid = ed.app.ctrl(&ed.app.root.path_of("PatternGrid").unwrap()).unwrap();
    let lay = pp.layout(&ed.app, &ed.model).unwrap();
    assert_eq!(lay.first_track, 0);
    for mode in ["free", "loop", "seek"] {
        let mut g = dreist_engine::Dreist::from_document(&ed.model.doc, std::path::Path::new("."), 48000.0, Default::default(), &mut Default::default()).unwrap();
        g.send_notes = true;
        let mut hits = Vec::new();
        let mut columns = Vec::new();
        let mut grid_steps = Vec::new();
        for step in 0..64 {
            let mut displayed = None;
            for b in 0..25 {
                let at = match mode {
                    "loop" => step % 16,
                    "seek" if step >= 32 => step - 25,
                    _ => step,
                };
                let pos = (at as f64 + b as f64 / 25.0) / 4.0;
                g.set_host_loop((mode == "loop").then_some((0.0, 4.0)));
                g.set_transport(true, 120.0, (mode != "free").then_some(pos));
                g.process(&mut [0.0; 240], &mut [0.0; 240]);
                if b == 4 {
                    displayed = g.current_step(e);
                }
                for (_, d) in &g.midi_out {
                    if d[0] & 0xf0 == 0x90 && d[2] > 0 {
                        hits.push((step, (d[2] as f32 * 6.0 / 127.0).round() as i32 - 1));
                    }
                }
            }
            let pos = displayed.unwrap();
            let cols = pp.position_columns(&ed.model, grid, Some(pos), Some(pos));
            columns.push((cols[0].0 / lay.step_w).round() as usize);
            grid_steps.push(pattern::play_column(&snapshot, 0, Some(pos)));
        }
        eprintln!("{mode} MIDI {hits:?} columns {columns:?} grid {grid_steps:?}");
        assert_eq!(hits.len(), 64);
        assert!(hits.iter().enumerate().all(|(i, &(s, v))| i == s && (0..5).contains(&v)));
        // Baseline for the phase investigation. The host gives the UI only
        // the limited pattern step. Do not prescribe a future sync rule.
        eprintln!("{mode} first differing hit {:?}", hits.iter().find(|&&(s, v)| grid_steps[s] != v as usize));
        assert_eq!(columns, grid_steps);
    }
}

fn graph_control(ed: &Editor, slot: Option<usize>, name: &str) -> Vec<usize> {
    let mut path = if let Some(slot) = slot {
        let mut path = ed.app.root.path_of("ControlsScrollView").unwrap();
        let i = ed.app.ctrl(&path).unwrap().children.iter().position(|row| row.attr("autoTrack") == Some("0") && row.attr("autoSlot") == Some(slot.to_string().as_str())).unwrap();
        path.push(i);
        path
    } else {
        ed.app.root.path_of("SingleAutoControl").unwrap()
    };
    path.extend(ed.app.ctrl(&path).unwrap().path_of(name).unwrap());
    path
}

fn graph_click(ed: &mut Editor, path: Vec<usize>) {
    let name = ed.app.ctrl(&path).unwrap().name.clone();
    ed.handle(&UiEvent::Clicked { path, name, id: 0, on: false });
}

#[test]
fn multitrack_pattern_views_copy_and_roundtrip() {
    use pattern::LaneView;
    let mut ed = synthetic_pattern_editor();
    let e = ed.model.engine;
    let p = ed.model.current_pattern(e);
    let view = LaneView { open: true, lanes: vec![2, 7, 5] };
    view.save(&mut ed.model, 0);
    ed.model.pattern_view[e].multi_scroll = pattern::MultiScroll::Bottom;
    ed.sync();
    let layout = |ed: &Editor| ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    let toggle = |ed: &mut Editor| {
        let lay = layout(ed);
        let mut path = ed.app.root.path_of("ControlsScrollView").unwrap();
        path.push(lay.row_of(0));
        path.extend(ed.app.ctrl(&path).unwrap().path_of("AutomateButton").unwrap());
        graph_click(ed, path);
    };
    let lanes = |ed: &Editor| layout(ed).graphs.iter().map(|g| g.lane).collect::<Vec<_>>();
    assert_eq!(lanes(&ed), [5, 7, 2]);
    let original = ed.model.pattern(e, p);
    toggle(&mut ed);
    assert!(lanes(&ed).is_empty());
    let closed = LaneView::read(&ed.model, 0);
    assert!(!closed.open);
    assert_eq!(closed.lanes, view.lanes);
    let q = pattern::copy_to_next(&mut ed.model, e).unwrap();
    assert_eq!(LaneView::read(&ed.model, 0), closed);
    ed.sync();
    toggle(&mut ed);
    assert_eq!(lanes(&ed), [5, 7, 2]);
    let remove = graph_control(&ed, Some(1), "RemoveButton");
    graph_click(&mut ed, remove);
    assert_eq!(lanes(&ed), [5, 2]);
    for (name, want) in [("UndoButton", vec![5, 7, 2]), ("RedoButton", vec![5, 2])] {
        let path = ed.app.root.path_of(name).unwrap();
        graph_click(&mut ed, path);
        assert_eq!(lanes(&ed), want);
    }
    pattern::set_current_pattern(&mut ed.model, e, p);
    ed.sync();
    assert_eq!(LaneView::read(&ed.model, 0), closed);
    toggle(&mut ed);
    assert_eq!(lanes(&ed), [5, 7, 2]);
    let copy = patmenu::pattern_or_empty(&ed.model, e, p);
    patmenu::put_pattern(&mut ed.model, e, q, copy);
    pattern::set_current_pattern(&mut ed.model, e, q);
    assert_eq!(LaneView::read(&ed.model, 0), view);
    let fx = LaneView { open: true, lanes: vec![42, 1] };
    fx.save(&mut ed.model, 1);
    let xml = ed.model.doc.to_xml();
    let model = Model::new(dreist_formats::Node::parse(&xml).unwrap());
    assert_eq!(LaneView::read(&model, 0), view);
    assert_eq!(LaneView::read(&model, 1), fx);
    assert_eq!(model.pattern(e, p).tracks[0].steps[0].lanes, original.tracks[0].steps[0].lanes);
    let mut restored = Editor::new(dreist_gui::skin::default_theme(), model).unwrap();
    restored.pattern.as_mut().unwrap().multi = true;
    restored.model.pattern_view[e].multi_scroll = pattern::MultiScroll::Bottom;
    restored.sync();
    assert_eq!(layout(&restored).graphs.iter().filter(|g| g.track == 0).count(), 3);
}

#[test]
fn graph_knob_mouse_starts_at_the_visible_value() {
    use dreist_gui::app::MouseButton;
    for multi in [false, true] {
        let mut ed = synthetic_pattern_editor();
        let e = ed.model.engine;
        ed.pattern.as_mut().unwrap().multi = multi;
        ed.model.pad[e] = if multi { 1 } else { 0 };
        ed.model.pattern_view[e].lane = 1;
        pattern::LaneView { open: true, lanes: vec![0, 1] }.save(&mut ed.model, 0);
        ed.model.pattern_view[e].multi_scroll = pattern::MultiScroll::Bottom;
        ed.sync();
        let slot = multi.then_some(1);
        for (i, name) in ["ScaleKnob", "CompKnob", "RandKnob", "VarianceKnob"].into_iter().enumerate() {
            let path = graph_control(&ed, slot, name);
            let c = ed.app.ctrl(&path).unwrap();
            assert_eq!(c.value, 0.5, "{name}");
            let (x, y) = ed.app.origin(&path);
            let (x, y) = (x as f32 + c.rect.w as f32 / 2.0, y as f32 + c.rect.h as f32 / 2.0);
            let before = ed.model.doc.clone();
            for ev in ed.app.mouse_move(x, y) {
                ed.handle(&ev);
            }
            for ev in ed.app.mouse_down(MouseButton::Left) {
                ed.handle(&ev);
            }
            assert_eq!(ed.model.doc, before, "{name} press");
            let dy = if i % 2 == 0 { -3.0 } else { 3.0 };
            for ev in ed.app.mouse_move(x, y + dy) {
                ed.handle(&ev);
            }
            let v = ed.app.ctrl(&path).unwrap().value;
            assert!((v - 0.5).abs() < 0.1 && (0.5 - v) * dy > 0.0, "multi={multi} {name} {v}");
            for ev in ed.app.mouse_up(MouseButton::Left) {
                ed.handle(&ev);
            }
            ed.sync();
            assert_eq!(ed.model.pad[e], if multi { 1 } else { 0 });
            if name == "VarianceKnob" {
                assert!((ed.app.ctrl(&path).unwrap().value - v).abs() < 1e-5);
                let model = Model::new(dreist_formats::Node::parse(&ed.model.doc.to_xml()).unwrap());
                let pat = model.pattern(e, model.current_pattern(e));
                assert!((pat.tracks[0].rand[1] - v).abs() < 1e-5);
                assert_eq!(pat.tracks[1].rand[1], 0.5);
                assert_eq!(pat.tracks[0].rand[0], 0.5);
                ed.handle(&UiEvent::DoubleClicked { path: path.clone(), name: name.into() });
            }
            assert_eq!(ed.app.ctrl(&path).unwrap().value, 0.5);
        }
    }
}

/// Only the grid and lane controls are fingerprinted. Outside them the
/// browser, disk names and user settings are machine dependent.
#[test]
fn multitrack_synthetic_frames() {
    use dreist_gui::tiny_skia::IntRect;
    use dreist_testkit::{Golden, fnv_bytes};
    // Both Linux runners agree on all 16 frames. Six scaled open
    // frames rasterise differently on Windows. Keep exact checks on both.
    let mut golden = Golden::open(if cfg!(target_os = "linux") { "automation-linux" } else { "automation" });
    let mut count = 0;
    for (w, h) in [dreist_gui::app::MIN_WINDOW, (1400, 850)] {
        let mut ed = synthetic_pattern_editor();
        let e = ed.model.engine;
        ed.app.resize(w, h);
        let grid = ed.app.root.path_of("PatternGrid").unwrap();
        let left = ed.app.root.path_of("ControlsScrollView").unwrap();
        ed.model.bank = 4;
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for open in [true, false] {
                pattern::LaneView { open, lanes: vec![2, 7, 5] }.save(&mut ed.model, 0);
                ed.model.pattern_view[e].multi_scroll = pattern::MultiScroll::Bottom;
                ed.sync();
                let partial = ed.render_frame(scale).clone();
                let full = ed.render(scale);
                let lay = ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
                let (x, _) = ed.app.origin(&left);
                let (gx, y) = ed.app.origin(&grid);
                let rect = ed.app.ctrl(&grid).unwrap().rect;
                let px = |v: i32| (v as f32 * scale).round() as i32;
                let area = IntRect::from_ltrb(px(x), px(y), px(gx + rect.w), px(y + rect.h)).unwrap();
                let frame = full.clone_rect(area).unwrap();
                let patch = partial.clone_rect(area).unwrap();
                let key = format!("{w}-{}-{open}", px(100));
                let dir = std::env::temp_dir().join("dreist-automation");
                if std::env::var_os("UPDATE_GOLDEN").is_some() || frame.data() != patch.data() {
                    std::fs::create_dir_all(&dir).unwrap();
                    frame.save_png(dir.join(format!("{key}.png"))).unwrap();
                }
                if frame.data() != patch.data() {
                    let mut diff = frame.clone();
                    for (a, b) in diff.data_mut().as_chunks_mut::<4>().0.iter_mut().zip(patch.data().as_chunks::<4>().0) {
                        if a == b {
                            a.fill(0);
                        }
                    }
                    diff.save_png(dir.join(format!("{key}-diff.png"))).unwrap();
                    panic!("partial frame differs: {key}");
                }
                if open {
                    let last = lay.graphs.last().unwrap();
                    assert_eq!(lay.graphs.len(), ((rect.h as f32 / last.h).ceil() as usize).min(3));
                    assert_eq!(last.slot, 0);
                    assert_eq!(last.y + last.h, rect.h as f32);
                    if w == 1400 {
                        assert_eq!(lay.graphs.len(), 3);
                    }
                    for pair in lay.graphs.windows(2) {
                        let row = (((y as f32 + pair[1].y + 0.5) * scale).floor()) as u32;
                        let at = |x: i32, r| full.pixel(px(x) as u32, r).unwrap();
                        let edge = at(gx + 7, row);
                        if scale.fract() == 0.0 {
                            assert_eq!(edge, at(x + 3, row), "{key}");
                        }
                        assert_ne!(at(x + 3, row), at(x + 3, row + 3), "{key}");
                        assert_ne!(edge, at(gx + 7, row + 3), "{key}");
                    }
                } else {
                    assert!(lay.graphs.is_empty());
                }
                golden.check(&key, fnv_bytes(frame.data()), &[]);
                count += 1;
            }
        }
    }
    assert_eq!(count, 16);
    golden.finish();
}

#[test]
fn multitrack_scrollbar_and_wheel_share_coordinates() {
    let mut ed = synthetic_pattern_editor();
    ed.app.resize(dreist_gui::app::MIN_WINDOW.0, dreist_gui::app::MIN_WINDOW.1);
    let e = ed.model.engine;
    let grid = ed.app.root.path_of("PatternGrid").unwrap();
    let bar = ed.app.root.path_of("VScrollBar").unwrap();
    for track in [0, 1] {
        pattern::LaneView { open: true, lanes: vec![0, 1, 2] }.save(&mut ed.model, track);
    }
    ed.sync();
    let layout = |ed: &Editor| ed.pattern.as_ref().unwrap().layout(&ed.app, &ed.model).unwrap();
    for value in [0.0, 0.2, 0.4, 0.7, 0.95, 1.0] {
        ed.handle(&UiEvent::ValueChanged { path: bar.clone(), name: "VScrollBar".into(), id: 0, value });
        let lay = layout(&ed);
        for y in 0..ed.app.ctrl(&grid).unwrap().rect.h {
            let y = y as f32;
            assert_ne!(lay.hit(3.0, y).is_some(), lay.graph_at(y).is_some());
        }
    }
    let bottom = layout(&ed);
    assert_eq!(bottom.graphs.last().unwrap().slot, 0);
    for dy in [1.0, -1.0] {
        ed.handle(&UiEvent::Wheel { path: grid.clone(), overload: "PatternGrid".into(), dy, dx: 0.0 });
        let lay = layout(&ed);
        assert_eq!(lay.graphs.last().unwrap().y, bottom.graphs.last().unwrap().y + if dy > 0.0 { bottom.row_h } else { 0.0 });
    }
    ed.app.resize(1400, 850);
    ed.model.pattern_view[e].v_zoom = 2.0;
    ed.sync();
    let last = *layout(&ed).graphs.last().unwrap();
    assert_eq!(last.y + last.h, ed.app.ctrl(&grid).unwrap().rect.h as f32);
}

#[test]
fn multitrack_pattern_menu_and_drag_keep_the_view() {
    use pattern::LaneView;
    let mut ed = synthetic_pattern_editor();
    let e = ed.model.engine;
    let view = LaneView { open: false, lanes: vec![2, 7, 5, 42] };
    view.save(&mut ed.model, 0);
    ed.sync();
    let key = |ed: &Editor, n: usize| {
        let mut path = ed.app.root.path_of("Selectors").unwrap();
        path.extend(ed.app.ctrl(&path).unwrap().path_of(&format!("Key{n}")).unwrap());
        path
    };
    let choose = |ed: &mut Editor, n: usize, action: &str, dest: Option<usize>| {
        let path = key(ed, n);
        let name = format!("Key{n}");
        ed.handle(&UiEvent::RightClicked { path: path.clone(), name: name.clone() });
        let menu = ed.app.menu.take().unwrap();
        let index = menu.items.iter().position(|label| label == action).unwrap();
        ed.handle(&UiEvent::MenuSelected { anchor: path.clone(), name: name.clone(), index });
        if let Some(index) = dest {
            ed.app.menu.take().unwrap();
            ed.handle(&UiEvent::MenuSelected { anchor: path, name, index });
        }
    };
    choose(&mut ed, 0, "Copy", None);
    choose(&mut ed, 1, "Paste", None);
    choose(&mut ed, 0, "Copy to... ▸", Some(2));
    for n in [1, 2] {
        pattern::set_current_pattern(&mut ed.model, e, n);
        assert_eq!(LaneView::read(&ed.model, 0), view);
    }
    for (from, to, shift) in [(1, 3, false), (2, 4, true)] {
        ed.app.mods.alt = true;
        ed.app.mods.shift = shift;
        ed.handle(&UiEvent::Dropped { from: key(&ed, from), to: key(&ed, to), x: 0.0, y: 0.0 });
        ed.app.mods = Default::default();
        assert_eq!(ed.model.current_pattern(e), to);
        assert_eq!(LaneView::read(&ed.model, 0), view);
        pattern::set_current_pattern(&mut ed.model, e, from);
        assert_eq!(LaneView::read(&ed.model, 0).lanes.is_empty(), shift);
    }
}
