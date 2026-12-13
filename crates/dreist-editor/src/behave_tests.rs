//! Control interactions as the original's stock controls behave: the
//! steps buttons' modifiers, the tempo box's drag / tap / double-click
//! edit, control-click menus and transmod knob wheel steps.
use super::*;
use dreist_engine::binding::id;
use dreist_gui::app::{MouseButton, UiEvent};

fn hollow() -> Option<Editor> {
    let proj = dreist_formats::Project::load(&dreist_formats::legacy::demo("Presets/Hollow.geist")).ok()?;
    let mut ed = Editor::new(dreist_gui::skin::default_theme(), Model::new(proj.raw)).ok()?;
    ed.sync();
    Some(ed)
}

fn feed(ed: &mut Editor, evs: Vec<UiEvent>) {
    for ev in evs {
        ed.handle(&ev);
    }
}

/// Move to the centre of the shown control `name` (offset by `dx`).
fn point_at(ed: &mut Editor, name: &str, dx: f32) -> Vec<usize> {
    let p = ed.app.root.path_of(name).unwrap_or_else(|| panic!("{name}"));
    let r = ed.app.abs_rect(&p);
    let ev = ed.app.mouse_move(r.x as f32 + r.w as f32 / 2.0 + dx, r.y as f32 + r.h as f32 / 2.0);
    feed(ed, ev);
    p
}

fn click(ed: &mut Editor) {
    let ev = ed.app.mouse_down(MouseButton::Left);
    feed(ed, ev);
    let ev = ed.app.mouse_up(MouseButton::Left);
    feed(ed, ev);
}

fn values(ed: &mut Editor, kind: u32) -> Vec<f32> {
    ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { (m.kind == kind).then_some(m.value[0]) } else { None }).collect()
}

#[test]
fn steps_buttons_take_shift_and_option() {
    let Some(mut ed) = hollow() else { return };
    let lb = ed.app.root.path_of("LengthBox").unwrap();
    // (steps before, steps sent)
    let press = |ed: &mut Editor, name: &str, shift: bool, alt: bool| {
        let n: f32 = ed.app.ctrl(&lb).unwrap().text.parse().unwrap();
        point_at(ed, name, 0.0);
        ed.app.mods = dreist_gui::app::Mods { shift, alt, ..Default::default() };
        ed.take_commands();
        // Apart from the previous press (no double click).
        std::thread::sleep(std::time::Duration::from_millis(410));
        click(ed);
        ed.app.mods = Default::default();
        ed.sync();
        (n, values(ed, id::SET_PATTERN_STEP_COUNT))
    };
    let (n, v) = press(&mut ed, "PlusButton", false, false);
    assert_eq!(v, vec![n + 1.0]);
    let (n, v) = press(&mut ed, "PlusButton", true, false);
    assert_eq!(v, vec![n + 8.0]);
    let (n, v) = press(&mut ed, "PlusButton", false, true);
    assert_eq!(v, vec![2.0 * n]);
    let (n, v) = press(&mut ed, "MinusButton", true, false);
    assert_eq!(v, vec![n - 8.0]);
    let (n, v) = press(&mut ed, "MinusButton", false, true);
    assert_eq!(v, vec![n - (n as i32 / 2) as f32]);
    // Shift wins over option on minus.
    let (n, v) = press(&mut ed, "MinusButton", true, true);
    assert_eq!(v, vec![n - 8.0]);
}

#[test]
fn tempo_box_drags_taps_and_edits_on_double_click() {
    let Some(mut ed) = hollow() else { return };
    let t0 = ed.model.tempo() as f32;
    // A press on the left half and a 10 px drag up: the whole part.
    point_at(&mut ed, "BPMTextBox", -8.0);
    let ev = ed.app.mouse_down(MouseButton::Left);
    feed(&mut ed, ev);
    assert!(!ed.app.is_editing());
    let (x, y) = ed.app.mouse_pos();
    let ev = ed.app.mouse_move(x, y - 10.0);
    feed(&mut ed, ev);
    let ev = ed.app.mouse_up(MouseButton::Left);
    feed(&mut ed, ev);
    let sent = values(&mut ed, id::SET_TEMPO);
    let want = (((t0 - 20.0) / 230.0 + 10.0 / 200.0) * 230.0 + 20.0).floor() + t0.fract();
    assert!(sent.last().is_some_and(|v| (v - want).abs() < 1e-3), "{sent:?} {want}");
    // Option-clicks tap: four taps 0.25 s apart give 240 BPM.
    point_at(&mut ed, "BPMTextBox", 0.0);
    ed.app.mods.alt = true;
    for i in 0..4 {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        click(&mut ed);
    }
    ed.app.mods.alt = false;
    let sent = values(&mut ed, id::SET_TEMPO);
    assert_eq!(sent.len(), 1, "{sent:?}");
    // Wall-clock taps: a loaded machine oversleeps, so only a slower tempo
    // than 240 is tolerated.
    assert!(sent[0] <= 255.0 && sent[0] >= 120.0, "{sent:?}");
    assert!(!ed.app.is_editing());
    // A double click edits.
    std::thread::sleep(std::time::Duration::from_millis(410));
    click(&mut ed);
    let ev = ed.app.mouse_down(MouseButton::Left);
    feed(&mut ed, ev);
    assert!(ed.app.is_editing());
}

#[test]
fn control_click_opens_the_knob_menu() {
    let Some(mut ed) = hollow() else { return };
    point_at(&mut ed, "Macro0", 0.0);
    ed.app.mods.ctrl = true;
    let ev = ed.app.mouse_down(MouseButton::Left);
    assert!(ev.iter().any(|e| matches!(e, UiEvent::RightClicked { name, .. } if name == "Macro0")), "{ev:?}");
    feed(&mut ed, ev);
    let ev = ed.app.mouse_up(MouseButton::Left);
    feed(&mut ed, ev);
    assert!(ed.app.menu.as_ref().is_some_and(|m| m.items.iter().any(|i| i == "Reset")));
}

#[test]
fn transmod_knobs_take_wheel_steps() {
    let Some(mut ed) = hollow() else { return };
    // A layer knob with no transmod source selected.
    ed.model.source = 0;
    ed.sync();
    let p = point_at(&mut ed, "VoicePan", 0.0);
    let v0 = ed.app.ctrl(&p).unwrap().value;
    ed.take_commands();
    let ev = ed.app.mouse_scroll(0.0, 1.0, true);
    feed(&mut ed, ev);
    let v1 = ed.app.ctrl(&p).unwrap().value;
    assert!((v1 - (v0 + 1.0 / 150.0).min(1.0)).abs() < 1e-5, "{v0} {v1}");
    assert!(!ed.take_commands().is_empty());
}

/// [re:081d3e]: option-dragging a modulated knob's centre moves the base
/// and keeps the modulation end, sending the base and the source's depth
/// together; one undo step restores both.
#[test]
fn option_drag_of_the_base_keeps_the_modulation_end() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(project::new_document())) else { return };
    ed.model.source = 5;
    ed.sync();
    let Some(k) = ed.app.root.path_of("VoicePan") else { return };
    let orig = ed.model.doc.clone();
    let c = ed.app.ctrl(&k).unwrap();
    let (b0, end) = (c.attr_f32("baseValue", 0.0), c.attr_f32("baseValue", 0.0) + c.value * 2.0 - 1.0);
    let r = ed.app.abs_rect(&k);
    let (x, y) = (r.x as f32 + r.w as f32 / 2.0, r.y as f32 + r.h as f32 / 2.0);
    let ev = ed.app.mouse_move(x, y);
    feed(&mut ed, ev);
    ed.app.mods.alt = true;
    ed.take_commands();
    let ev = ed.app.mouse_down(MouseButton::Left);
    feed(&mut ed, ev);
    // 40 px up: 0.2, less the snap's 0.1 lag off the end.
    let ev = ed.app.mouse_move(x, y - 40.0);
    feed(&mut ed, ev);
    let ev = ed.app.mouse_up(MouseButton::Left);
    feed(&mut ed, ev);
    ed.app.mods.alt = false;
    let sent: Vec<[f32; 3]> =
        ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { (m.kind == id::SET_LAYER_PARAMETER).then(|| [m.value[0], m.value[1], m.value[2]]) } else { None }).collect();
    let base = sent.iter().rfind(|m| m[2] == 0.0).expect("base edit")[1];
    let depth = sent.iter().rfind(|m| m[2] == 5.0).expect("depth edit")[1];
    assert!((base - (b0 + 0.1).min(1.0)).abs() < 1e-5, "{sent:?}");
    assert!((base + depth - end).abs() < 1e-5, "end kept: {sent:?}");
    ed.sync();
    let c = ed.app.ctrl(&k).unwrap();
    assert!((c.attr_f32("baseValue", 0.0) - base).abs() < 1e-5 && (c.attr_f32("modDepth", 0.0) - depth).abs() < 1e-5);
    assert_ne!(ed.model.doc, orig);
    // One undo step for both.
    let undo = ed.app.root.path_of("UndoButton").unwrap();
    ed.handle(&UiEvent::Clicked { path: undo, name: "UndoButton".into(), id: 0, on: false });
    assert_eq!(ed.model.doc, orig);
}

/// [re:9c68e5] / [re:e72b4d]: the pad mode menu opens on the press; a
/// press on an item picks nothing until its release, and a drag from the
/// opening press picks the item it is released over.
#[test]
fn menu_items_are_picked_on_release() {
    let Some(mut ed) = hollow() else { return };
    let pad_mode = |ed: &Editor| ed.model.pad_mode(ed.model.engine);
    let normal = pad_mode(&ed);
    let row = |ed: &Editor, i: usize| {
        let m = ed.app.menu.as_ref().expect("menu open");
        (m.x + 20.0, m.y + 3.0 + 18.0 * (i as f32 + 0.5))
    };
    // Click the button: the menu opens and stays.
    point_at(&mut ed, "PadMode", 0.0);
    click(&mut ed);
    assert!(ed.app.menu.is_some());
    // A press on "Chromatic": nothing yet.
    let (x, y) = row(&ed, 1);
    let ev = ed.app.mouse_move(x, y);
    feed(&mut ed, ev);
    let ev = ed.app.mouse_down(MouseButton::Left);
    assert!(!ev.iter().any(|e| matches!(e, UiEvent::MenuSelected { .. })));
    feed(&mut ed, ev);
    assert_eq!(pad_mode(&ed), normal);
    assert!(ed.app.menu.is_some());
    // Its release picks it.
    let ev = ed.app.mouse_up(MouseButton::Left);
    feed(&mut ed, ev);
    assert_eq!(pad_mode(&ed), dreist_engine::live::PadMode::Chromatic);
    assert!(ed.app.menu.is_none());
    // Press on the button, drag to the first item, release: picked.
    std::thread::sleep(std::time::Duration::from_millis(410));
    point_at(&mut ed, "PadMode", 0.0);
    let ev = ed.app.mouse_down(MouseButton::Left);
    feed(&mut ed, ev);
    assert!(ed.app.menu.is_some(), "opens on the press");
    let (x, y) = row(&ed, 0);
    let ev = ed.app.mouse_move(x, y);
    feed(&mut ed, ev);
    let ev = ed.app.mouse_up(MouseButton::Left);
    feed(&mut ed, ev);
    assert_eq!(pad_mode(&ed), normal);
    assert!(ed.app.menu.is_none());
}

/// The layer panel's Algorithm and Type menus list the selected
/// algorithm's filter types and send the picked one as the layer's
/// `FilterAlgorithm` / `FilterType`.
#[test]
fn filter_algorithm_and_type_menus() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(crate::project::new_document())) else { return };
    crate::tests::filter_on(&mut ed);
    let alg = ed.app.root.path_of("FilterAlgorithm").expect("layer panel");
    let ty = ed.app.root.path_of("FilterType").unwrap();
    // Default 0.3: the SVF, lowpass.
    assert_eq!(ed.app.ctrl(&alg).unwrap().text, "SVF");
    assert_eq!(ed.app.ctrl(&ty).unwrap().text, "LPF 2 pole");
    let pick = |ed: &mut Editor, path: &[usize], name: &str, index: usize| {
        ed.take_commands();
        ed.handle(&UiEvent::Clicked { path: path.to_vec(), name: name.into(), id: 0, on: false });
        let items = ed.app.menu.as_ref().expect("menu open").items.len();
        ed.app.menu = None;
        // Opening the menu changes nothing.
        assert!(ed.take_commands().is_empty(), "{name}: the click sent a change");
        ed.handle(&UiEvent::MenuSelected { anchor: path.to_vec(), name: name.into(), index });
        ed.sync();
        let sent: Vec<[f32; 3]> =
            ed.take_commands().into_iter().filter_map(|c| if let Command::Message(m) = c { (m.kind == id::SET_LAYER_PARAMETER).then(|| [m.value[0], m.value[1], m.value[2]]) } else { None }).collect();
        (items, sent)
    };
    let (n, sent) = pick(&mut ed, &ty, "FilterType", 2);
    assert_eq!(n, 10);
    assert_eq!(sent, vec![[dreist_formats::LayerParam::FilterType as u8 as f32, 2.0 / 9.0, 0.0]]);
    assert_eq!(ed.app.ctrl(&ty).unwrap().text, "HPF 2 pole");
    let (n, sent) = pick(&mut ed, &alg, "FilterAlgorithm", 2);
    assert_eq!(n, 4);
    assert_eq!(sent, vec![[dreist_formats::LayerParam::FilterAlgorithm as u8 as f32, 2.0 / 3.0, 0.0]]);
    assert_eq!(ed.app.ctrl(&alg).unwrap().text, "MS20");
    let (n, _) = pick(&mut ed, &ty, "FilterType", 3);
    assert_eq!(n, 4);
    assert_eq!(ed.app.ctrl(&ty).unwrap().text, "Notch");
    // Opening the Algorithm menu again keeps MS20.
    let (_, sent) = pick(&mut ed, &alg, "FilterAlgorithm", 2);
    assert_eq!(sent.len(), 1);
    assert_eq!(ed.app.ctrl(&alg).unwrap().text, "MS20");
    // Help text over both popups.
    assert_eq!(ed.tooltip_text(&alg).map(|t| t.0).as_deref(), Some("Filter Algorithm: MS20"));
    assert_eq!(ed.tooltip_text(&ty).map(|t| t.0).as_deref(), Some("Filter Type: Notch"));
    // Comb: Positive (0) and Negative (1), Negative shown from 0.5.
    pick(&mut ed, &alg, "FilterAlgorithm", 3);
    let (n, sent) = pick(&mut ed, &ty, "FilterType", 1);
    assert_eq!(n, 2);
    assert_eq!(sent, vec![[dreist_formats::LayerParam::FilterType as u8 as f32, 1.0, 0.0]]);
    assert_eq!(ed.app.ctrl(&ty).unwrap().text, "Negative");
    pick(&mut ed, &ty, "FilterType", 0);
    assert_eq!(ed.app.ctrl(&ty).unwrap().text, "Positive");
}

/// The Playback and Choke popups show and store what they picked from the
/// first program start, on an empty layer too (no layer node saved yet).
#[test]
fn playback_and_choke_menus_work_on_a_fresh_editor() {
    let Ok(mut ed) = Editor::new(dreist_gui::skin::default_theme(), Model::new(crate::project::new_document())) else { return };
    ed.sync();
    let e = ed.model.engine;
    let (p, l) = (ed.model.pad[e], ed.model.layer[e]);
    for (name, index, key, want, kind) in [("PlayMode", 3usize, "PlaybackMode", "Looping", id::SET_LAYER_PLAY_MODE), ("Choke", 2, "CutMode", "Pad", id::SET_LAYER_CUT_MODE)] {
        let path = ed.app.root.path_of(name).unwrap_or_else(|| panic!("{name}"));
        ed.take_commands();
        ed.handle(&UiEvent::Clicked { path: path.clone(), name: name.into(), id: 0, on: false });
        assert!(ed.app.menu.is_some(), "{name} opens its menu");
        ed.app.menu = None;
        ed.handle(&UiEvent::MenuSelected { anchor: path.clone(), name: name.into(), index });
        // The engine gets the pick, and the document (the popup's label)
        // follows without another control having created the layer first.
        assert_eq!(values(&mut ed, kind), vec![index as f32], "{name} sent");
        ed.sync();
        let stored = ed.model.layer_node(e, p, l).and_then(|n| n.attr(key)).map(str::to_string);
        assert_eq!(stored.as_deref(), Some(want), "{name} stored");
        assert_eq!(ed.app.ctrl(&path).unwrap().text, want, "{name} shows the pick");
    }
}
