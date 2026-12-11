//! UI regression suite: the editor driven through the window's pointer and
//! key calls, every frame checked against a complete fresh frame
//! (`dreist_gui::uicheck`). Runs on synthetic content, so it needs no
//! factory content and runs in CI.

use crate::Editor;
use crate::model::Model;
use dreist_gui::Ctrl;
use dreist_gui::app::{App, UiEvent};
use dreist_gui::keys::Target;
use dreist_gui::tiny_skia::Pixmap;
use dreist_gui::uicheck::{Driver, Subject};

/// The editor as the window host drives it (`window::Hosted`): commands go
/// out after each event and each frame. With `playing`, each frame moves
/// the playhead a step, as the engine's feed does.
struct Hosted {
    ed: Editor,
    playing: bool,
    step: u32,
}

impl Target for Hosted {
    fn app(&mut self) -> &mut App {
        &mut self.ed.app
    }
    fn event(&mut self, ev: &UiEvent) {
        self.ed.handle(ev);
        let _ = self.ed.take_commands();
    }
}

impl Subject for Hosted {
    fn frame(&mut self) {
        self.ed.poll_waveforms();
        let _ = self.ed.take_commands();
        if self.playing {
            self.step = (self.step + 1) % 16;
            self.ed.set_playback(true, [Some(self.step); 8], Some(self.step as f64 / 4.0));
        }
    }
    fn render(&mut self, scale: f32) -> &Pixmap {
        self.ed.render_frame(scale)
    }
}

fn driver(scale: f32) -> Option<Driver<Hosted>> {
    let ed = Editor::new(dreist_gui::skin::default_theme(), Model::new(crate::project::new_document())).ok()?;
    Some(Driver::new(Hosted { ed, playing: false, step: 0 }, scale))
}

/// Controls a sweep leaves alone.
fn skip(_: &Ctrl) -> bool {
    false
}

/// Clicks every control of the main window outside the tab pages, then
/// presses Escape (`Driver::sweep`).
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn sweep_the_window() {
    let Some(mut d) = driver(1.0) else { return };
    d.sweep(&[], true, &skip);
    d.assert_clean();
}

/// Clicks every control of one tab page (`group`: the pages and their tab
/// buttons). One test a page, so the pages run in parallel.
fn sweep_page(group: (&str, &str), i: usize) {
    let Some(mut d) = driver(1.0) else { return };
    let count = d.app().root.find(group.1).map_or(0, |b| b.children.len());
    assert!(i < count, "{} has {count} tabs", group.1);
    d.sweep_tab(group.0, group.1, i, true, &skip);
    d.assert_clean();
}

const PAGES: (&str, &str) = ("EditorTabPanel", "EditorTabButtons");
const UTILITIES: (&str, &str) = ("UtilityTabPanel", "UtilityTabButtonGroup");

macro_rules! sweeps {
    ($group:ident: $($name:ident $i:literal),*) => {
        $(
            #[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
            fn $name() {
                sweep_page($group, $i);
            }
        )*
    };
}

sweeps!(PAGES: sweep_page_0 0, sweep_page_1 1, sweep_page_2 2, sweep_page_3 3, sweep_page_4 4, sweep_page_5 5, sweep_page_6 6);
sweeps!(UTILITIES: sweep_utility_0 0, sweep_utility_1 1);

/// The sweeps above cover every tab.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn sweeps_cover_every_tab() {
    let Some(mut d) = driver(1.0) else { return };
    for (group, n) in [(PAGES, 7), (UTILITIES, 2)] {
        assert_eq!(d.app().root.find(group.1).map_or(0, |b| b.children.len()), n, "{}", group.1);
    }
}

/// Dreist #200: the envelopes' Hold faders say what the hold does (time
/// at the sustain level), each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn hold_faders_explain_the_hold() {
    let Some(mut d) = driver(1.0) else { return };
    for name in ["AmpEnvHold", "FreeEnvHold"] {
        let Some(p) = d.app().root.path_of(name) else { panic!("{name} fader") };
        assert!(d.app().shown(&p), "{name} is on screen");
        let (x, y) = d.centre(&p);
        d.step(format!("hover {name}"));
        d.move_to(x, y);
        let tip = d.app().tooltip.as_ref().map(|t| t.text.clone()).unwrap_or_default();
        let note = crate::tooltips::hold_note(&crate::tooltips::layer_mode(&d.s.ed.model));
        assert!(tip.contains("Hold") && tip.contains(note), "{name}: {tip:?}");
        // Dragging the fader reads out the value alone.
        d.step(format!("drag {name}"));
        d.press(dreist_gui::app::MouseButton::Left);
        d.move_to(x, y - 20.0);
        let tip = d.app().tooltip.as_ref().map(|t| t.text.clone()).unwrap_or_default();
        assert!(!tip.contains(note.trim()), "{name} while dragging: {tip:?}");
        d.release(dreist_gui::app::MouseButton::Left);
        d.move_to(x, y + 200.0);
    }
    d.assert_clean();
}

/// Clicks the open menu's item starting with `label`.
fn pick(d: &mut Driver<Hosted>, label: &str) {
    use dreist_gui::app::MouseButton;
    let m = d.app().menu.clone().unwrap_or_else(|| panic!("a menu with {label}"));
    let i = m.items.iter().position(|s| s.starts_with(label)).unwrap_or_else(|| panic!("{label} in {:?}", m.items));
    let h = m.height() / m.items.len() as f32;
    d.step(format!("pick {label}"));
    d.click_at(m.x + 10.0, m.y + h * (i as f32 + 0.5), MouseButton::Left);
}

/// The pad menu's layer sub menus open at the pointer, over the item that
/// opened them, not back under the pad.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn pad_layer_menus_open_at_the_pointer() {
    use dreist_gui::keys::Key;
    let (dir, files) = samples("pad-submenus");
    let Some(mut d) = driver(1.0) else { return };
    let pad = d.app().root.path_of("PadsMatrix").map(|m| [m, vec![0]].concat()).expect("pads");
    let (x, y) = d.centre(&pad);
    d.step("drop a sample on a pad");
    d.drop_files(x, y, vec![files[0].clone()]);
    for item in ["Clear pad layer", "Copy sample path", "Open parent folder in browser", "Save layer sample"] {
        d.step("right click the pad");
        d.right_click(&pad);
        pick(&mut d, item);
        assert!(d.app().menu.is_some(), "{item} opens a sub menu");
        d.key(Key::Named("Escape"));
    }
    let _ = std::fs::remove_dir_all(&dir);
    d.assert_clean();
}

/// Dreist engine names: renaming an engine shows the name on its button,
/// cut without "..." to fit; resetting it brings the number back. Each
/// frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn engine_buttons_show_renamed_engines() {
    use dreist_gui::keys::Key;
    let Some(mut d) = driver(1.0) else { return };
    let base = d.s.ed.header.selectors.clone().expect("engine selectors");
    let button = |d: &mut Driver<Hosted>, e: usize| {
        let s = [base.clone(), vec![e]].concat();
        let k = d.app().ctrl(&s).and_then(|c| c.children.iter().position(|k| k.name == "EngineSelectionButton")).expect("a selection button");
        [s, vec![k]].concat()
    };
    let label = |d: &mut Driver<Hosted>, e: usize| d.app().ctrl(&base).and_then(|c| c.children[e].find("NameLabel")).map(|l| l.text.clone()).unwrap_or_default();
    assert_eq!(label(&mut d, 6), "7");
    for (e, name) in [(6usize, "Whistle"), (1, "Pops"), (6, "Supercalifragilistic")] {
        let b = button(&mut d, e);
        d.step(format!("rename engine {} to {name}", e + 1));
        d.right_click(&b);
        pick(&mut d, "Rename engine");
        d.cmd_key("a");
        d.type_text(name);
        d.key(Key::Named("Enter"));
        let shown = label(&mut d, e);
        assert!(!shown.is_empty() && name.starts_with(&shown) && !shown.contains("..."), "{name} shows as {shown}");
    }
    assert_eq!(label(&mut d, 1), "Pops");
    assert!(label(&mut d, 6).len() < "Supercalifragilistic".len(), "a long name is cut: {}", label(&mut d, 6));
    let b = button(&mut d, 6);
    d.step("reset engine 7");
    d.right_click(&b);
    pick(&mut d, "Reset engine");
    d.settle(4);
    assert_eq!(label(&mut d, 6), "7");
    d.assert_clean();
}

/// Six short WAVs in a fresh folder.
fn samples(name: &str) -> (std::path::PathBuf, Vec<std::path::PathBuf>) {
    let dir = std::env::temp_dir().join(format!("dreist-uiregress-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut files = Vec::new();
    for (i, n) in [4410usize, 22050, 1000, 8000, 300, 2000].into_iter().enumerate() {
        let f = dir.join(format!("hit {i}.wav"));
        let v: Vec<f32> = (0..n).map(|k| (k as f32 * 0.05 * (i + 1) as f32).sin() * (1.0 - k as f32 / n as f32)).collect();
        dreist_engine::write_wav(&f, 44100, &v, &v).unwrap();
        files.push(f);
    }
    (dir, files)
}

/// The original's disabled states: the filter knobs and menus while the
/// filter is off (a click opens no menu), the loop knobs outside the
/// Looping mode, and an empty layer's strip in the Layer Mixer.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn disabled_controls_follow_the_layer() {
    let Some(mut d) = driver(1.0) else { return };
    d.frame();
    let path = |d: &mut Driver<Hosted>, n: &str| d.s.ed.app.root.path_of(n).unwrap();
    let enabled = |d: &mut Driver<Hosted>, n: &str| {
        let p = d.s.ed.app.root.path_of(n).unwrap();
        d.app().ctrl(&p).unwrap().enabled
    };
    for n in ["Cutoff", "Resonance", "FilterDrive", "FilterAlgorithm", "FilterType", "XFadeLoopTime", "SampleLoopStartPoint", "LoopInRelease"] {
        assert!(!enabled(&mut d, n), "{n} is live on a new layer");
    }
    assert!(enabled(&mut d, "VoiceGain"));
    let alg = path(&mut d, "FilterAlgorithm");
    assert!(d.app().shown(&alg));
    d.step("click the Algorithm menu with the filter off");
    d.click(&alg);
    assert!(d.s.ed.app.menu.is_none(), "a disabled menu opened");
    let (e, pad, l) = (d.s.ed.model.engine, d.s.ed.model.pad[0], d.s.ed.model.layer[0]);
    {
        let layer = d.s.ed.model.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{pad}")).child_mut_or_insert("Layer", &format!("Layer{l}"));
        layer.set("FilterActive", 1.0);
        layer.set("PlaybackMode", "Looping");
    }
    d.s.ed.sync();
    d.frame();
    for n in ["Cutoff", "FilterAlgorithm", "FilterType", "XFadeLoopTime", "AltLoopMode"] {
        assert!(enabled(&mut d, n), "{n} stays off");
    }
    d.step("click the Algorithm menu with the filter on");
    d.click(&alg);
    assert!(d.s.ed.app.menu.is_some(), "the Algorithm menu opens");
    d.s.ed.app.menu = None;
    // Layer Mixer: layer 0 holds a sample, layer 1 is empty.
    let (dir, files) = samples("disabled");
    d.s.ed.model.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{pad}")).child_mut_or_insert("Layer", "Layer0").set("AudioFileName", files[0].to_string_lossy());
    d.s.ed.model.editor_tab = 3;
    d.s.ed.sync();
    d.frame();
    let mut knobs = Vec::new();
    fn named(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.name == "PanKnob" && c.visible {
            out.push(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            named(k, path, out);
            path.pop();
        }
    }
    named(&d.app().root, &mut Vec::new(), &mut knobs);
    let knobs: Vec<Vec<usize>> = knobs.into_iter().filter(|p| d.app().shown(p)).collect();
    assert!(d.app().ctrl(&knobs[0]).unwrap().enabled, "a loaded layer's pan is live");
    let empty = knobs[1].clone();
    assert!(!d.app().ctrl(&empty).unwrap().enabled, "an empty layer's pan is disabled");
    let (x, y) = d.centre(&empty);
    d.step("drag an empty layer's pan knob");
    d.drag((x, y), (x, y - 40.0), 6);
    assert!((d.app().ctrl(&empty).unwrap().value - 0.5).abs() < 1e-3, "the disabled knob turned");
    let _ = std::fs::remove_dir_all(dir);
    d.assert_clean();
}

/// Dreist #186: dragging a Layer Mixer pan knob turns the knob (each
/// frame checked), and the knob shows the layer's stored pan.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn layer_mixer_pan_knob_follows_the_drag() {
    let Some(mut d) = driver(1.0) else { return };
    d.step("Layer Mixer tab");
    // An empty layer's strip is disabled: layer 0 holds a sample.
    let (dir, files) = samples("pan");
    let (e, pad) = (d.s.ed.model.engine, d.s.ed.model.pad[d.s.ed.model.engine]);
    d.s.ed.model.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{pad}")).child_mut_or_insert("Layer", "Layer0").set("AudioFileName", files[0].to_string_lossy());
    d.s.ed.model.editor_tab = 3;
    d.s.ed.sync();
    d.frame();
    let mut knobs = Vec::new();
    fn named(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if c.name == "PanKnob" && c.visible {
            out.push(path.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            path.push(i);
            named(k, path, out);
            path.pop();
        }
    }
    named(&d.app().root, &mut Vec::new(), &mut knobs);
    let knob = knobs.into_iter().find(|p| d.app().shown(p)).expect("a layer pan knob");
    let (x, y) = d.centre(&knob);
    d.step("drag the first layer's pan knob up");
    d.drag((x, y), (x, y - 40.0), 6);
    let v = d.app().ctrl(&knob).map(|c| c.value).unwrap_or(0.5);
    assert!(v > 0.55, "the knob turned: {v}");
    let (e, pad) = (d.s.ed.model.engine, d.s.ed.model.pad[d.s.ed.model.engine]);
    let stored = d.s.ed.model.layer_node(e, pad, 0).and_then(|n| n.f32("LayerPan")).unwrap_or(0.5);
    assert!((stored - v).abs() < 1e-3, "the knob shows the stored pan: {v} vs {stored}");
    let _ = std::fs::remove_dir_all(dir);
    d.assert_clean();
}

/// Dreist #199: dragging a step down past its row and out of the grid
/// takes its velocity (and the pan lane) all the way to 0 and back up to
/// full, each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn step_drags_reach_the_whole_range() {
    use dreist_engine::pattern::lane;
    let Some(mut d) = driver(1.0) else { return };
    let grid = d.app().root.path_of("PatternGrid").expect("pattern grid");
    let lay = d.s.ed.pattern.as_ref().unwrap().layout(&d.s.ed.app, &d.s.ed.model).unwrap();
    let r = d.app().abs_rect(&grid);
    let (t, s) = (lay.track(1), lay.first_step + 4);
    let (x, y) = (r.x as f32 + lay.step_x(s) + 3.0, r.y as f32 + lay.row_y(1) + lay.row_h / 2.0);
    let e = d.s.ed.model.engine;
    let cur = d.s.ed.model.current_pattern(e);
    for (l, name) in [(lane::VELOCITY, "velocity"), (dreist_formats::params::step_lane_index("Pan").expect("the pan lane"), "pan")] {
        d.s.ed.model.pattern_view[e].drag_lane = l;
        for (dy, want) in [(250.0f32, 0.0f32), (-250.0, 1.0)] {
            d.step(format!("drag the {name} of a step {dy} px"));
            d.drag((x, y), (x, y + dy), 25);
            let v = d.s.ed.model.pattern(e, cur).tracks[t].steps[s].lanes[l];
            assert!((v - want).abs() < 1e-4, "{name}: dragging {dy} px gives {v} (want {want})");
        }
    }
    d.assert_clean();
}

/// Dreist #199: dragging the velocity of two selected steps down out of
/// the grid takes both to 0 and back up to full, each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn selected_step_drags_reach_the_whole_range() {
    use dreist_engine::pattern::lane;
    use dreist_gui::app::MouseButton;
    let Some(mut d) = driver(1.0) else { return };
    let grid = d.app().root.path_of("PatternGrid").expect("pattern grid");
    let lay = d.s.ed.pattern.as_ref().unwrap().layout(&d.s.ed.app, &d.s.ed.model).unwrap();
    let r = d.app().abs_rect(&grid);
    let row = lay.tracks - 1;
    let t = lay.track(row);
    let at = |s: usize| (r.x as f32 + lay.step_x(lay.first_step + s) + 3.0, r.y as f32 + lay.row_y(row) + lay.row_h / 2.0);
    let e = d.s.ed.model.engine;
    let cur = d.s.ed.model.current_pattern(e);
    d.s.ed.model.pattern_view[e].drag_lane = lane::VELOCITY;
    for s in [3, 5] {
        d.step(format!("set step {s}"));
        let (x, y) = at(s);
        d.click_at(x, y, MouseButton::Left);
    }
    d.step("select both with a Shift band");
    d.app().mods.shift = true;
    d.drag(at(2), at(6), 6);
    d.app().mods.shift = false;
    let (x, y) = at(3);
    for (dy, want) in [(300.0f32, 0.0f32), (-300.0, 1.0)] {
        d.step(format!("drag the selection {dy} px"));
        // A few pixels within the row first: a value drag, not a move.
        d.move_to(x, y);
        d.press(MouseButton::Left);
        d.move_to(x, y + dy.signum() * 4.0);
        for k in 1..=30 {
            d.move_to(x, y + dy * k as f32 / 30.0);
        }
        d.release(MouseButton::Left);
        for s in [3, 5] {
            let v = d.s.ed.model.pattern(e, cur).tracks[t].steps[lay.first_step + s].lanes[lane::VELOCITY];
            assert!((v - want).abs() < 1e-4, "step {s}: dragging {dy} px gives {v} (want {want})");
        }
    }
    d.assert_clean();
}

/// A selection move shows live while dragging, as in the original
/// ([re:9a41d7]): the steps travel with the pointer, back to where they
/// were when it returns, and the whole drag is one undo step. Shift on a
/// step that is on selects it and drags it.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn selection_moves_show_while_dragging() {
    use dreist_gui::app::MouseButton;
    let Some(mut d) = driver(1.0) else { return };
    let grid = d.app().root.path_of("PatternGrid").expect("pattern grid");
    let lay = d.s.ed.pattern.as_ref().unwrap().layout(&d.s.ed.app, &d.s.ed.model).unwrap();
    let r = d.app().abs_rect(&grid);
    let row = lay.tracks - 1;
    let t = lay.track(row);
    let at = |s: usize| (r.x as f32 + lay.step_x(lay.first_step + s) + 3.0, r.y as f32 + lay.row_y(row) + lay.row_h / 2.0);
    let e = d.s.ed.model.engine;
    let cur = d.s.ed.model.current_pattern(e);
    let on = |d: &mut Driver<Hosted>| -> Vec<usize> {
        let pat = d.s.ed.model.pattern(e, cur);
        (0..8).filter(|&s| pat.tracks[t].steps[lay.first_step + s].on).collect()
    };
    for s in [1, 3] {
        d.step(format!("set step {s}"));
        let (x, y) = at(s);
        d.click_at(x, y, MouseButton::Left);
    }
    d.step("select both with a Shift band");
    d.app().mods.shift = true;
    d.drag(at(0), at(4), 6);
    d.app().mods.shift = false;
    let undo = d.s.ed.history.labels(false).len();
    d.step("press on the selection and drag it");
    let (x, y) = at(1);
    d.move_to(x, y);
    d.press(MouseButton::Left);
    for (s, want) in [(2, [2, 4]), (4, [4, 6]), (1, [1, 3]), (3, [3, 5])] {
        let (x, y) = at(s);
        d.move_to(x, y);
        assert_eq!(on(&mut d), want, "pointer on step {s}, button held");
    }
    d.release(MouseButton::Left);
    assert_eq!(on(&mut d), [3, 5]);
    let sel: Vec<_> = d.s.ed.pattern.as_ref().unwrap().selection.iter().copied().collect();
    assert_eq!(sel, [(t, lay.first_step + 3), (t, lay.first_step + 5)]);
    assert_eq!(d.s.ed.history.labels(false).len(), undo + 1, "one undo step for the drag");
    d.step("click an empty step: the selection clears");
    let (x, y) = at(0);
    d.click_at(x, y, MouseButton::Left);
    assert!(d.s.ed.pattern.as_ref().unwrap().selection.is_empty());
    assert_eq!(on(&mut d), [3, 5]);
    d.step("Shift-drag one step that is not selected");
    let (x, y) = at(5);
    d.move_to(x, y);
    d.app().mods.shift = true;
    d.press(MouseButton::Left);
    let sel: Vec<_> = d.s.ed.pattern.as_ref().unwrap().selection.iter().copied().collect();
    assert_eq!(sel, [(t, lay.first_step + 5)], "Shift on a step selects it alone");
    let (x, y) = at(7);
    d.move_to(x, y);
    assert_eq!(on(&mut d), [3, 7], "it moves with the pointer");
    d.release(MouseButton::Left);
    d.app().mods.shift = false;
    assert_eq!(on(&mut d), [3, 7]);
    d.assert_clean();
}

/// Runs the slicer's slide in to its end, as the window host does: at
/// least 600 ms, and on until the slice view stops moving (a slow machine
/// draws fewer, longer frames; 15 s at most).
fn slide_slicer_in(d: &mut Driver<Hosted>) {
    let t = std::time::Instant::now();
    let mut last = None;
    loop {
        for ev in d.app().animate() {
            d.s.ed.handle(&ev);
        }
        d.frame();
        // The slice view, which slides with its panel.
        let now = find(d, "SliceWaveEditor").map(|w| d.app().abs_rect(&w));
        let settled = now.is_some() && now == last;
        last = now;
        if (t.elapsed() >= std::time::Duration::from_millis(600) && settled) || t.elapsed() >= std::time::Duration::from_secs(15) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Points spread over the control at `path` (`cols` x `rows`, inside it).
fn lattice(d: &mut Driver<Hosted>, path: &[usize], cols: usize, rows: usize) -> Vec<(f32, f32)> {
    let r = d.app().abs_rect(path);
    let mut out = Vec::new();
    for j in 0..rows {
        for i in 0..cols {
            out.push((r.x as f32 + r.w as f32 * (i as f32 + 0.5) / cols as f32, r.y as f32 + r.h as f32 * (j as f32 + 0.5) / rows as f32));
        }
    }
    out
}

/// Dreist #197: with a long hold the drawn amp envelope peaks under its
/// attack handle, also after dragging the handle (each frame checked).
/// With no decay nothing of the envelope rises above the sustain level
/// right of the handle.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn envelope_attack_meets_its_handle() {
    let (dir, _) = samples("envelope-attack");
    // 10 s, so the end marker stays clear of the handle.
    let f = dir.join("quiet.wav");
    dreist_engine::write_wav(&f, 44100, &vec![0.0; 441_000], &vec![0.0; 441_000]).unwrap();
    let Some(mut d) = driver(1.0) else { return };
    // A wide window: the old drawing put the peak about W / 150 px late.
    d.step("a wide window");
    d.resize(2400, 1000);
    d.step("a layer with a long hold and no decay");
    let e = d.s.ed.model.engine;
    d.s.ed
        .model
        .layer_mut(e, 0, 0)
        .set("AudioFileName", f.to_string_lossy())
        .set("AmpEnvAttack", 0.3)
        .set("AmpEnvDecay", 0.0)
        .set("AmpEnvSustain", 0.2)
        .set("AmpEnvHold", 1.0)
        .set("AmpEnvRelease", 0.8);
    d.s.ed.sync();
    d.app().dirty = true;
    d.frame();
    let wp = find(&mut d, "LayerWaveDisplay").expect("layer wave display");
    let r = d.app().abs_rect(&wp);
    let attack_handle = |d: &mut Driver<Hosted>| {
        let mut hit = Vec::new();
        for yi in 0..r.h {
            for xi in 0..r.w {
                let ed = &d.s.ed;
                if ed.inspector.wave_tooltip(&ed.app, &ed.model, &wp, xi as f32, yi as f32, true).is_some_and(|t| t.starts_with("Amp Envelope Attack")) {
                    hit.push((xi, yi));
                }
            }
        }
        assert!(!hit.is_empty(), "an amp attack handle");
        let (x0, x1) = (hit.iter().map(|h| h.0).min().unwrap(), hit.iter().map(|h| h.0).max().unwrap());
        let (y0, y1) = (hit.iter().map(|h| h.1).min().unwrap(), hit.iter().map(|h| h.1).max().unwrap());
        (r.x + x0, r.x + x1, r.y + (y0 + y1) / 2)
    };
    let check = |d: &mut Driver<Hosted>, what: &str| {
        let (_, right, peak_y) = attack_handle(d);
        let img = d.s.ed.render_frame(1.0).clone();
        let top = r.y + crate::timeline::WAVE_TOP as i32;
        // Amp on the upper half: level 0.6 sits 40% down it; the hold
        // (level 0.2) far right shows the background there.
        let half = (r.y + r.h - top) / 2;
        let y = top + half * 2 / 5;
        assert!(peak_y <= top + 6, "{what}: the handle sits at the peak ({peak_y} vs {top})");
        let bg = img.pixel((r.x + r.w - 40) as u32, y as u32).unwrap();
        for x in (right + 2)..(right + 12) {
            let p = img.pixel(x as u32, y as u32).unwrap();
            let diff = [p.red().abs_diff(bg.red()), p.green().abs_diff(bg.green()), p.blue().abs_diff(bg.blue())].into_iter().max().unwrap();
            assert!(diff <= 8, "{what}: the envelope still rises {} px right of the attack handle", x - right);
        }
    };
    check(&mut d, "loaded");
    let (left, right, peak_y) = attack_handle(&mut d);
    let x = (left + right) as f32 / 2.0;
    d.step("drag the attack handle right");
    d.drag((x, peak_y as f32), (x + 4.0, peak_y as f32), 4);
    check(&mut d, "dragged");
    d.assert_clean();
    let _ = std::fs::remove_dir_all(&dir);
}

fn by_overload(c: &Ctrl, overload: &str, path: &mut Vec<usize>) -> Option<Vec<usize>> {
    if c.overload == overload && c.visible {
        return Some(path.clone());
    }
    for (i, k) in c.children.iter().enumerate() {
        path.push(i);
        if let Some(p) = by_overload(k, overload, path) {
            return Some(p);
        }
        path.pop();
    }
    None
}

fn find(d: &mut Driver<Hosted>, overload: &str) -> Option<Vec<usize>> {
    by_overload(&d.app().root, overload, &mut Vec::new())
}

/// Every step of everyday work on synthetic content: samples dropped on
/// pads, pads played, steps set and cleared (stopped and playing), the
/// grid's menu, knob drags, the browser's list by mouse, keys and wheel.
fn everyday_work(d: &mut Driver<Hosted>, dir: &std::path::Path, files: &[std::path::PathBuf]) {
    use dreist_gui::app::MouseButton;
    use dreist_gui::keys::Key;
    // Samples onto the first pads, then each pad clicked.
    let pads: Vec<Vec<usize>> = {
        let app = d.app();
        app.root.path_of("PadsMatrix").map(|m| (0..app.ctrl(&m).map_or(0, |c| c.children.len())).map(|i| [m.clone(), vec![i]].concat()).collect()).unwrap_or_default()
    };
    assert!(pads.len() >= 4, "pads");
    for (pad, file) in pads.iter().zip(files).take(4) {
        let (x, y) = d.centre(pad);
        d.step(format!("drop {} on a pad", file.display()));
        d.drop_files(x, y, vec![file.clone()]);
    }
    for pad in pads.iter().take(6) {
        d.step("click a pad");
        d.click(pad);
    }
    // Steps set, then cleared, stopped and playing.
    let grid = find(d, "PatternGrid").expect("pattern grid");
    let points = lattice(d, &grid, 8, 4);
    for playing in [false, true] {
        d.s.playing = playing;
        for &(x, y) in points.iter().chain(&points) {
            d.step(format!("click step at {x},{y} (playing {playing})"));
            d.click_at(x, y, MouseButton::Left);
        }
    }
    d.s.playing = false;
    d.s.ed.set_playback(false, [None; 8], None);
    d.frame();
    // A painted row of steps, the grid's menu, the wheel.
    let (a, b) = (points[0], points[7]);
    d.step("paint steps by dragging");
    d.drag(a, b, 6);
    d.step("right click the grid");
    d.click_at(points[9].0, points[9].1, MouseButton::Right);
    d.key(Key::Named("Escape"));
    d.step("wheel over the grid");
    d.move_to(points[10].0, points[10].1);
    d.wheel(0.0, -2.0);
    d.wheel(0.0, 2.0);
    // Knob drags.
    let knobs: Vec<Vec<usize>> = {
        let all = d.controls(&[]);
        let app = d.app();
        all.into_iter().filter(|p| app.ctrl(p).is_some_and(|c| c.class.contains("Knob") || c.class.contains("Slider"))).step_by(5).take(12).collect()
    };
    for k in knobs {
        let label = d.describe(&k);
        let (x, y) = d.centre(&k);
        d.step(format!("drag {label}"));
        d.drag((x, y), (x + 3.0, y - 40.0), 4);
        d.drag((x, y), (x, y + 20.0), 2);
    }
    // The browser: a folder of samples, rows clicked, keys, the wheel.
    // (The folder opened as a typed path would open it.)
    d.step("browse the samples folder");
    if let Some(b) = d.s.ed.browser.as_mut() {
        b.browse(dir.to_path_buf());
    }
    d.s.ed.sync();
    d.frame();
    if let Some(list) = find(d, "BrowserFileList") {
        let r = d.app().abs_rect(&list);
        for row in 0..files.len() {
            let (x, y) = (r.x as f32 + 30.0, r.y as f32 + 8.0 + 16.0 * row as f32);
            d.step(format!("click browser row {row}"));
            d.click_at(x, y, MouseButton::Left);
        }
        for k in ["Up", "Up", "Down", "Down", "Down"] {
            d.step(format!("browser {k}"));
            d.key(Key::Named(k));
        }
        d.step("browser wheel");
        d.wheel(0.0, -3.0);
        d.wheel(-2.0, 0.0);
        d.wheel(2.0, 3.0);
    }
    // Undo and redo of all that.
    for _ in 0..3 {
        d.step("undo");
        d.cmd_key("z");
    }
}

/// Dreist #198: the pattern grid lists the pads bottom-up. A click on the
/// bottom row sets the bank's first pad, one on the top row its highest,
/// in Tracks and MultiTrack view, each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn pattern_rows_run_bottom_up() {
    use dreist_gui::app::MouseButton;
    for scale in [1.0f32, 1.5] {
        let Some(mut d) = driver(scale) else { return };
        let grid = find(&mut d, "PatternGrid").expect("pattern grid");
        let (first, count) = d.s.ed.model.visible_pads();
        let e = d.s.ed.model.engine;
        for multi in [false, true] {
            d.step(format!("MultiTrack {multi}"));
            d.s.ed.pattern.as_mut().unwrap().multi = multi;
            d.s.ed.sync();
            d.frame();
            let lay = d.s.ed.pattern.as_ref().unwrap().layout(&d.s.ed.app, &d.s.ed.model).expect("layout");
            let r = d.app().abs_rect(&grid);
            let step = if multi { 6 } else { 2 };
            let at = |row: usize| (r.x as f32 + lay.step_x(step) + 2.0, r.y as f32 + lay.row_y(row) + 2.0);
            let (bottom, top) = (lay.row_of(first), lay.row_of(first + count - 1));
            assert_eq!((top, lay.track(top), lay.track(bottom)), (0, first + count - 1, first), "highest pad on top");
            for (row, track) in [(bottom, first), (top, first + count - 1)] {
                let (x, y) = at(row);
                d.step(format!("click row {row} step {step}"));
                d.click_at(x, y, MouseButton::Left);
                let cur = d.s.ed.model.current_pattern(e);
                assert!(d.s.ed.model.pattern(e, cur).tracks[track].steps[step].on, "row {row} sets track {track}");
            }
        }
        d.assert_clean();
    }
}

/// Rename engine: the name is edited in place in the engine's circle with
/// the label's look (no text box), the typing shows as it is typed, Enter
/// renames the engine and Escape leaves the name as it was.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn engine_rename_edits_the_name_in_place() {
    use crate::editor::engine_menu::ENGINE_NAME_EDIT;
    use dreist_gui::keys::Key;
    for (e, commit) in [(0usize, true), (1, false), (7, true)] {
        let Some(mut d) = driver(1.0) else { return };
        let base = d.s.ed.header.selectors.clone().expect("engine selectors");
        let cell = [base.clone(), vec![e]].concat();
        let b = d.app().ctrl(&cell).and_then(|c| c.children.iter().position(|k| k.name == "EngineSelectionButton")).expect("selector");
        let l = d.app().ctrl(&cell).and_then(|c| c.children.iter().position(|k| k.name == "NameLabel")).expect("label");
        let (button, label) = ([cell.clone(), vec![b]].concat(), [cell.clone(), vec![l]].concat());
        let before = d.s.ed.model.engine_name(e);
        d.step(format!("right click engine {}", e + 1));
        d.right_click(&button);
        let m = d.app().menu.clone().expect("engine menu");
        d.app().menu = None;
        d.step("Rename engine");
        d.s.event(&UiEvent::MenuSelected { anchor: m.anchor.clone(), name: "EngineSelectionButton".into(), index: 0 });
        d.frame();
        d.type_text("Kit");
        d.frame();
        let edit = d.app().root.path_of(ENGINE_NAME_EDIT).expect("name edit");
        let (er, lr) = (d.app().abs_rect(&edit), d.app().abs_rect(&label));
        assert_eq!(er, lr, "the edit takes the label's place");
        let (es, ls) = (d.app().ctrl(&edit).map(|c| c.style.clone()), d.app().ctrl(&label).map(|c| c.style.clone()));
        assert_eq!(es, ls, "the edit has the label's look, no box");
        assert!(d.app().ctrl(&label).is_some_and(|c| !c.visible), "the label hides while it is edited");
        assert_eq!(d.app().hit((er.x + er.w / 2) as f32, (er.y + er.h / 2) as f32), edit, "the edit is on top");
        assert!(d.app().ctrl(&edit).is_some_and(|c| c.text.ends_with("Kit")), "the typing shows");
        if commit {
            d.key(Key::Named("Enter"));
        } else {
            d.key(Key::Named("Escape"));
        }
        d.frame();
        if commit {
            assert!(d.s.ed.model.engine_name(e).ends_with("Kit"));
        } else {
            assert_eq!(d.s.ed.model.engine_name(e), before, "Escape keeps the name");
        }
        assert!(d.app().root.path_of(ENGINE_NAME_EDIT).is_none(), "the edit is gone");
        assert!(d.app().ctrl(&label).is_some_and(|c| c.visible), "the label shows again");
        d.assert_clean();
    }
}

/// Renames are undo steps named "Rename <old> to <new>"; undo and redo
/// put the name back and show "Undo - <name>" / "Redo - <name>" in the
/// middle of the window, which fades away ([re:5d3e71]).
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn renames_undo_with_a_named_popup() {
    use crate::editor::undo_popup::UNDO_DISPLAY;
    use dreist_gui::keys::Key;
    type Get = fn(&Editor) -> String;
    let cases: [(&str, &str, Get); 4] = [
        ("PatternNameBox", "Pattern 1", |ed| ed.model.pattern_name(0, ed.model.current_pattern(0))),
        ("PadName", "Pad 1", |ed| ed.model.pad_name(0, 0).unwrap_or_default()),
        ("NameTextBox", "Scene 1", |ed| ed.model.scene_name(0)),
        ("Engine", "Engine 1", |ed| ed.model.engine_name(0)),
    ];
    for (bx, old, get) in cases {
        let Some(mut d) = driver(1.0) else { return };
        let before = get(&d.s.ed);
        d.step(format!("rename with {bx}"));
        if bx == "Engine" {
            let base = d.s.ed.header.selectors.clone().expect("engine selectors");
            let cell = [base, vec![0]].concat();
            let b = d.app().ctrl(&cell).and_then(|c| c.children.iter().position(|k| k.name == "EngineSelectionButton")).expect("selector");
            d.right_click(&[cell, vec![b]].concat());
            let m = d.app().menu.clone().expect("engine menu");
            d.app().menu = None;
            d.s.event(&UiEvent::MenuSelected { anchor: m.anchor.clone(), name: "EngineSelectionButton".into(), index: 0 });
        } else {
            let p = d.s.ed.app.root.path_of(bx).expect("name box");
            d.app().begin_edit(&p);
        }
        d.frame();
        d.type_text("Zed");
        d.key(Key::Named("Enter"));
        d.frame();
        assert_eq!(get(&d.s.ed), "Zed", "{bx} renames");
        let want = format!("Rename {old} to Zed");
        assert_eq!(d.s.ed.history.labels(false).first().copied(), Some(want.as_str()), "{bx}: the step's name");
        let popup = |d: &mut Driver<Hosted>| d.app().root.children.iter().find(|c| c.name == UNDO_DISPLAY).filter(|c| c.visible).map(|c| c.text.clone());
        d.step("Undo");
        let u = d.s.ed.app.root.path_of("UndoButton").expect("undo");
        d.click(&u);
        assert_eq!(get(&d.s.ed), before, "{bx}: undo puts the name back");
        assert_eq!(popup(&mut d), Some(format!("Undo - {want}")), "{bx}: the undo popup");
        d.step("Redo");
        let r = d.s.ed.app.root.path_of("RedoButton").expect("redo");
        d.click(&r);
        assert_eq!(get(&d.s.ed), "Zed", "{bx}: redo renames again");
        assert_eq!(popup(&mut d), Some(format!("Redo - {want}")), "{bx}: the redo popup");
        d.assert_clean();
    }
    // The popup fades and goes.
    let Some(mut d) = driver(1.0) else { return };
    let p = d.s.ed.app.root.path_of("PadName").expect("pad name");
    d.app().begin_edit(&p);
    d.type_text("Zed");
    d.key(Key::Named("Enter"));
    let u = d.s.ed.app.root.path_of("UndoButton").expect("undo");
    d.click(&u);
    let t = std::time::Instant::now();
    let mut faded = false;
    while t.elapsed() < std::time::Duration::from_millis(2300) {
        d.frame();
        faded |= d.app().root.children.iter().any(|c| c.name == UNDO_DISPLAY && c.visible && c.attr_f32("alpha", 1.0) < 1.0);
        std::thread::sleep(std::time::Duration::from_millis(30));
    }
    assert!(faded, "the popup fades");
    assert!(d.app().root.children.iter().any(|c| c.name == UNDO_DISPLAY && !c.visible), "the popup is gone");
    d.assert_clean();
}

/// Window size (`None`: the editor's own), display scale, UI scale.
type Config = (Option<(i32, i32)>, f32, i32);

/// The scene matrix runs bottom-up: a click on the bottom-left cell selects
/// the bank's first scene (C-2), one on the top-left cell the first scene of
/// the top row, each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn scene_matrix_runs_bottom_up() {
    use dreist_gui::app::MouseButton;
    for scale in [1.0f32, 1.5] {
        let Some(mut d) = driver(scale) else { return };
        let Some(m) = open_tab_with(&mut d, "EditorScene").and_then(|p| d.app().root.path_of("ScenesPanel").filter(|m| p.starts_with(m))) else { return };
        let r = d.app().abs_rect(&m);
        let (cols, rows) = {
            let c = d.app().ctrl(&m).unwrap();
            (c.attr_i32("intNumberOfCols", 4), c.attr_i32("intNumberOfRows", 4))
        };
        let (cw, ch) = (r.w as f32 / cols as f32, r.h as f32 / rows as f32);
        for (row_from_top, scene) in [(rows - 1, 0usize), (0, ((rows - 1) * cols) as usize)] {
            d.step(format!("click the left cell of row {row_from_top} from the top"));
            d.click_at(r.x as f32 + cw * 0.5, r.y as f32 + ch * (row_from_top as f32 + 0.15), MouseButton::Left);
            d.frame();
            let sel = d.app().ctrl(&m).unwrap().children.iter().find(|c| c.style == "SceneSelectedStyle").and_then(|c| c.attr("scene")).and_then(|v| v.parse::<usize>().ok());
            assert_eq!(sel, Some(scene), "row {row_from_top} from the top holds scene {scene}");
        }
        d.assert_clean();
    }
}

/// Dreist #187: a stereo file in the slice view (two lanes) zoomed in
/// and out and played through, each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn slicer_stereo_lanes_repaint() {
    let (dir, _) = samples("stereo-lanes");
    let f = dir.join("left only.wav");
    let left: Vec<f32> = (0..22050).map(|i| (i as f32 * 0.05).sin() * 0.9).collect();
    dreist_engine::write_wav(&f, 44100, &left, &vec![0.0; 22050]).unwrap();
    let Some(mut d) = driver(1.0) else { return };
    d.step("open the slicer on a stereo file");
    assert!(d.s.ed.open_slicer(&f));
    slide_slicer_in(&mut d);
    let ov = d.app().root.path_of("SlicerOverlay").expect("slicer");
    for (name, times) in [("ZoomInButton", 3), ("ZoomOutButton", 4)] {
        let Some(rel) = d.app().ctrl(&ov).and_then(|c| c.path_of(name)) else { continue };
        let b = [ov.clone(), rel].concat();
        for _ in 0..times {
            d.step(format!("click {name}"));
            d.click(&b);
        }
    }
    if let Some(b) = d.s.ed.browser.as_mut() {
        b.previewed = Some((0x1000, f.clone()));
    }
    for k in 0..12u32 {
        d.step(format!("play position {}", k * 2000));
        d.s.ed.set_preview_position(Some((0x1000, k * 2000)));
        d.frame();
    }
    d.s.ed.set_preview_position(None);
    d.frame();
    d.assert_clean();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The mouse wheel over the slicer's waveform zooms in and out about the
/// pointer, and with Shift scrolls the view, as the original's wave
/// display does. Each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn slicer_wheel_zooms_and_scrolls_the_wave() {
    let (dir, _) = samples("wheel-zoom");
    let f = dir.join("ten seconds.wav");
    let left: Vec<f32> = (0..441000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
    dreist_engine::write_wav(&f, 44100, &left, &left).unwrap();
    let Some(mut d) = driver(1.0) else { return };
    d.step("open the slicer");
    assert!(d.s.ed.open_slicer(&f));
    slide_slicer_in(&mut d);
    let ov = d.app().root.path_of("SlicerOverlay").expect("slicer");
    fn by(c: &Ctrl, o: &str, p: &mut Vec<usize>) -> Option<Vec<usize>> {
        if c.overload == o {
            return Some(p.clone());
        }
        for (i, k) in c.children.iter().enumerate() {
            p.push(i);
            if let Some(r) = by(k, o, p) {
                return Some(r);
            }
            p.pop();
        }
        None
    }
    let wave = [ov.clone(), by(d.app().ctrl(&ov).unwrap(), "SliceWaveEditor", &mut Vec::new()).expect("wave")].concat();
    let r = d.app().abs_rect(&wave);
    let full = d.s.ed.slicer.view();
    assert_eq!(full, (0, 441000));
    d.step("wheel up over the left quarter");
    d.move_to(r.x as f32 + r.w as f32 * 0.25, r.y as f32 + r.h as f32 / 2.0);
    d.wheel(0.0, 1.0);
    let (a, b) = d.s.ed.slicer.view();
    assert!(b - a < 441000 * 6 / 10 && b - a > 441000 * 4 / 10, "zoomed in by 2: {a}..{b}");
    assert!(a > 0 && a < 441000 / 4 && b > 441000 / 4, "about the pointer: {a}..{b}");
    d.step("shift-wheel scrolls the view");
    d.app().mods.shift = true;
    d.wheel(0.0, 1.0);
    d.app().mods.shift = false;
    let (a2, b2) = d.s.ed.slicer.view();
    assert!(a2 > a && (b2 - a2).abs_diff(b - a) <= 1, "scrolled right, same size: {a}..{b} -> {a2}..{b2}");
    d.step("wheel up at 90% of the view keeps the frame under the pointer");
    let px = r.x as f32 + r.w as f32 * 0.9;
    d.move_to(px, r.y as f32 + r.h as f32 / 2.0);
    let under = a2 as f32 + (b2 - a2) as f32 * 0.9;
    d.wheel(0.0, 1.0);
    let (a4, b4) = d.s.ed.slicer.view();
    assert!(b4 - a4 < (b2 - a2) * 6 / 10, "zoomed in again: {a4}..{b4}");
    let at = (under - a4 as f32) / (b4 - a4) as f32;
    assert!((at - 0.9).abs() < 0.03, "frame {under} sits at {at} of {a4}..{b4}, not under the pointer");
    let (a2, b2) = (a4, b4);
    d.step("wheel down zooms back out");
    d.wheel(0.0, -1.0);
    let (a3, b3) = d.s.ed.slicer.view();
    assert!(b3 - a3 > b2 - a2, "zoomed out: {a3}..{b3}");
    d.assert_clean();
    let _ = std::fs::remove_dir_all(&dir);
}

fn run_configs(name: &str, configs: &[Config]) {
    for (k, &(size, scale, ui)) in configs.iter().enumerate() {
        let (dir, files) = samples(&format!("{name}-{k}"));
        let Some(mut d) = driver(scale) else { return };
        d.s.ed.modals.options.set("LastEditorScaleFactor", ui);
        d.s.ed.sync();
        d.step(format!("UI scale {ui}%"));
        d.frame();
        if let Some((w, h)) = size {
            d.resize(w, h);
        }
        everyday_work(&mut d, &dir, &files);
        song_work(&mut d);
        let _ = std::fs::remove_dir_all(&dir);
        let f = d.take_failures();
        assert!(f.is_empty(), "size {size:?}, scale {scale}, UI scale {ui}%:\n{}", f.iter().map(|f| format!("  {f}")).collect::<Vec<_>>().join("\n"));
    }
}

/// The global mixer's engine and aux strips read "Master" when unrouted and
/// their output menus start at Master; a pick routes the strip, each frame
/// checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn global_mixer_outputs_read_master() {
    for scale in [1.0f32, 1.5] {
        let Some(mut d) = driver(scale) else { return };
        d.step("open the global mixer");
        d.s.ed.model.editor_tab = 5;
        d.s.ed.sync();
        d.frame();
        fn shown(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            if !c.visible {
                return;
            }
            if c.name == "OutputCombo" {
                out.push(path.clone());
            }
            for (i, k) in c.children.iter().enumerate() {
                path.push(i);
                shown(k, path, out);
                path.pop();
            }
        }
        let mut combos = Vec::new();
        shown(&d.app().root, &mut Vec::new(), &mut combos);
        assert!(!combos.is_empty(), "output menus shown");
        for c in &combos {
            assert_eq!(d.app().ctrl(c).unwrap().text, "Master");
        }
        d.step("open the first engine's output menu");
        d.click(&combos[0]);
        assert_eq!(d.app().menu.as_ref().and_then(|m| m.items.first().cloned()).as_deref(), Some("Master"));
        d.step("pick S 1");
        d.s.ed.handle(&UiEvent::MenuSelected { anchor: combos[0].clone(), name: "OutputCombo".into(), index: 1 });
        d.app().menu = None;
        d.s.ed.sync();
        d.frame();
        assert_eq!(d.app().ctrl(&combos[0]).unwrap().text, "S 1");
        d.assert_clean();
    }
}

/// Dreist #173: with Slice and Preview on, browser presses open the slicer
/// and play the file; further presses switch the open slicer to them.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn slicer_follows_browser_presses() {
    use dreist_gui::app::MouseButton;
    use dreist_gui::keys::Key;
    let (dir, files) = samples("slice-press");
    let Some(mut d) = driver(1.0) else { return };
    d.step("browse the samples folder");
    if let Some(b) = d.s.ed.browser.as_mut() {
        b.browse(dir.clone());
    }
    d.s.ed.sync();
    d.frame();
    let page = d.s.ed.browser.as_ref().expect("browser").page().to_vec();
    for name in ["SliceModeButton", "PreviewButton"] {
        let rel = d.app().ctrl(&page).and_then(|c| c.path_of(name)).unwrap_or_else(|| panic!("{name}"));
        d.step(format!("click {name}"));
        d.click(&[page.clone(), rel].concat());
    }
    let list = find(&mut d, "BrowserFileList").expect("file list");
    let r = d.app().abs_rect(&list);
    for row in [1usize, 3, 0] {
        d.step(format!("press browser row {row}"));
        d.click_at(r.x as f32 + 30.0, r.y as f32 + 8.0 + 16.0 * row as f32, MouseButton::Left);
        d.settle(30);
        assert!(d.s.ed.slicer.open, "the slicer is open after row {row}");
        let name = d.s.ed.slicer.file.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy().into_owned());
        let want = d.s.ed.browser.as_ref().unwrap().entry_paths()[row].file_name().map(|n| n.to_string_lossy().into_owned());
        assert_eq!(name, want, "the slicer shows row {row}'s file");
    }
    let _ = files;
    d.step("Escape");
    d.key(Key::Named("Escape"));
    d.settle(30);
    d.assert_clean();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The song page: headers show the engine names and follow a rename,
/// sectioned parts (bottom strip and grip) and narrow ones repaint cleanly
/// while selected and moved, each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn song_headers_and_part_strips() {
    use dreist_gui::app::MouseButton;
    for scale in [1.0f32, 1.5] {
        let Some(mut d) = driver(scale) else { return };
        {
            let m = &mut d.s.ed.model;
            m.engine_mut(2).set("Name", "Vocals");
            if !m.doc.children.iter().any(|c| c.class == "SongSequencer") {
                m.doc.children.push(dreist_formats::Node::new("SongSequencer", Some("SongSequencer")));
            }
            let mut song = m.doc.children.iter().find(|c| c.class == "SongSequencer").map(dreist_engine::song::Song::from_node).unwrap();
            song.add_part(2, dreist_engine::song::SongPart { start: 4.0, length: 16.0, pattern: 0, phase: 2.0, mute: false });
            song.add_part(3, dreist_engine::song::SongPart { start: 0.0, length: 0.5, pattern: 0, phase: 0.0, mute: false });
            if let Some(seq) = m.doc.children.iter_mut().find(|c| c.class == "SongSequencer") {
                song.write_tracks(seq);
                seq.set("SongActive", "true");
            }
        }
        let Some(body) = open_tab_with(&mut d, "SongBody") else { return };
        d.s.ed.sync();
        d.frame();
        let label = |d: &mut Driver<Hosted>, t: usize| {
            let hp = d.app().root.find("TrackHeaderPanel").expect("song headers");
            hp.children.get(t).and_then(|h| h.find("TrackNumberLabel")).map(|l| l.text.clone()).unwrap_or_default()
        };
        assert_eq!(label(&mut d, 2), "Vocals");
        assert_eq!(label(&mut d, 0), "Engine 1");
        d.step("rename engine 1");
        d.s.ed.model.engine_mut(0).set("Name", "Rev");
        d.s.ed.sync();
        d.frame();
        assert_eq!(label(&mut d, 0), "Rev");
        let r = d.app().abs_rect(&body);
        let rh = ((r.h as f32 - 20.0) / 8.0).floor();
        let y = r.y as f32 + 20.0 + 2.5 * rh;
        d.step("select the sectioned part");
        d.click_at(r.x as f32 + 10.0 * 16.0, y, MouseButton::Left);
        d.step("select the narrow part");
        d.click_at(r.x as f32 + 4.0, y + rh, MouseButton::Left);
        d.assert_clean();
    }
}

/// Dreist #173: an extraction, then another file pressed in the browser
/// while the slicer is open, then Cancel: the document goes back to how it
/// was before the slicer opened (each frame checked).
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn slicer_cancel_after_switching_files_undoes_extractions() {
    use dreist_gui::app::MouseButton;
    let (dir, _files) = samples("slice-cancel");
    let Some(mut d) = driver(1.0) else { return };
    if let Some(b) = d.s.ed.browser.as_mut() {
        b.browse(dir.clone());
    }
    d.s.ed.sync();
    d.frame();
    let page = d.s.ed.browser.as_ref().expect("browser").page().to_vec();
    let rel = d.app().ctrl(&page).and_then(|c| c.path_of("SliceModeButton")).expect("Slice");
    d.step("click SliceModeButton");
    d.click(&[page.clone(), rel].concat());
    let before = d.s.ed.model.doc.clone();
    let list = find(&mut d, "BrowserFileList").expect("file list");
    let r = d.app().abs_rect(&list);
    // Real-time panel slides, each frame checked.
    let slide = |d: &mut Driver<Hosted>| {
        let t = std::time::Instant::now();
        while t.elapsed() < std::time::Duration::from_millis(600) {
            for ev in d.app().animate() {
                d.s.ed.handle(&ev);
            }
            d.frame();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    };
    let press = |d: &mut Driver<Hosted>, row: usize| {
        d.step(format!("press browser row {row}"));
        d.click_at(r.x as f32 + 30.0, r.y as f32 + 8.0 + 16.0 * row as f32, MouseButton::Left);
        slide(d);
        assert!(d.s.ed.slicer.open, "the slicer is open after row {row}");
    };
    let button = |d: &mut Driver<Hosted>, name: &str| {
        let ov = d.app().root.path_of("SlicerOverlay").expect("slicer");
        let rel = d.app().ctrl(&ov).and_then(|c| c.path_of(name)).unwrap_or_else(|| panic!("{name}"));
        d.step(format!("click {name}"));
        d.click(&[ov, rel].concat());
        slide(d);
    };
    press(&mut d, 1);
    button(&mut d, "BothButton");
    assert!(d.s.ed.model.doc != before, "the extraction changed the document");
    press(&mut d, 3);
    button(&mut d, "CancelButton");
    assert!(!d.s.ed.slicer.open, "Cancel closes the slicer");
    assert!(d.s.ed.model.doc == before, "Cancel undoes the extraction made before the switch");
    d.assert_clean();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pattern grid shows the play column on step 1 while stopped and on
/// the playing step while playing, each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn pattern_play_column_shows_when_stopped() {
    let Some(mut d) = driver(1.0) else { return };
    let grid = find(&mut d, "PatternGrid").expect("pattern grid");
    d.frame();
    let lay = d.s.ed.pattern.as_ref().unwrap().layout(&d.s.ed.app, &d.s.ed.model).expect("layout");
    let r = d.app().abs_rect(&grid);
    let (first, _) = d.s.ed.model.visible_pads();
    let at = |d: &mut Driver<Hosted>, step: usize| {
        let (x, y) = (r.x as f32 + lay.step_x(step) + lay.step_w / 2.0, r.y as f32 + lay.row_y(lay.row_of(first + 5)) + lay.row_h / 2.0);
        d.s.ed.app.dirty = true;
        d.s.ed.render_frame(1.0).pixel(x as u32, y as u32).unwrap()
    };
    assert_ne!(at(&mut d, 0), at(&mut d, 1), "stopped: column on step 1");
    d.step("play a step");
    d.s.playing = true;
    d.frame();
    assert_ne!(at(&mut d, 1), at(&mut d, 0), "playing: column on step 2");
    assert_eq!(at(&mut d, 0), at(&mut d, 2), "the stopped column has gone");
    d.step("stop");
    d.s.playing = false;
    d.s.ed.set_playback(false, [None; 8], None);
    d.frame();
    assert_ne!(at(&mut d, 0), at(&mut d, 1), "stopped again: column back on step 1");
    d.assert_clean();
}

#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn everyday_work_at_the_default_size() {
    run_configs("default", &[(None, 1.0, 100), (None, 2.0, 100)]);
}

#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn everyday_work_small_and_large() {
    run_configs("sizes", &[(Some(dreist_gui::app::MIN_WINDOW), 2.0, 100), (Some((1920, 1200)), 1.0, 100)]);
}

#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn everyday_work_at_fractional_ui_scales() {
    run_configs("ui-scales", &[(None, 1.0, 125), (Some((1300, 800)), 2.0, 150), (None, 1.0, 75)]);
}

/// Mapping tab: a master gain binding shows its Min/Max as integer
/// steppers (−100 and 6 dB), and dragging Max down changes it, each frame
/// checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn mapping_min_max_are_integer_steppers() {
    let Some(mut d) = driver(1.0) else { return };
    let proto = dreist_engine::binding::Message::new(0xa5, &[], &[0.0]);
    crate::midimap::add_binding(&mut d.s.ed.model.doc, true, 0, 7, &proto, 0, "Global", "Master Level", "Continuous");
    let table = open_tab_with(&mut d, "MIDIMapTable").expect("mapping table");
    let row = crate::midimap::rows(&d.s.ed.model.doc)[0].clone();
    assert_eq!((crate::midimap::binding_text(&row, row.min).as_str(), crate::midimap::binding_text(&row, row.max).as_str()), ("-100", "6"));
    let r = d.app().abs_rect(&table);
    // Max: the 6th column, after Clear 40, Locale 170, Path, Name 170, Min 90.
    let max_x = {
        let mut x = r.x as f32;
        let w = d.s.ed.midimap.as_ref().map(|m| m.column_widths()).unwrap_or_default();
        for cw in w.iter().take(5) {
            x += cw;
        }
        x + 20.0
    };
    let y = r.y as f32 + 30.0;
    d.step("drag Max down");
    d.drag((max_x, y), (max_x, y + 40.0), 4);
    let row = crate::midimap::rows(&d.s.ed.model.doc)[0].clone();
    assert!(row.max < 1.0, "Max moved: {}", row.max);
    d.assert_clean();
}

/// The slicer's play position (#165): a browser preview of the slicer's
/// file moves the marker frame by frame, another sample or the end of the
/// preview takes it away, and each move repaints only its strips.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn slicer_play_position_repaints() {
    for scale in [1.0f32, 2.0, 1.5] {
        let (dir, files) = samples(&format!("slicer-play-{scale}"));
        let Some(mut d) = driver(scale) else { return };
        let file = files[1].clone();
        d.step("open the slicer on a sample");
        assert!(d.s.ed.open_slicer(&file), "slicer opens");
        slide_slicer_in(&mut d);
        let wave = find(&mut d, "SliceWaveEditor").expect("slice view");
        assert!(d.app().shown(&wave) && d.app().abs_rect(&wave).y >= 0, "the slice view has slid in");
        let ptr = 0x1000usize;
        if let Some(b) = d.s.ed.browser.as_mut() {
            b.previewed = Some((ptr, file.clone()));
        }
        for f in (0..24000u32).step_by(700) {
            d.step(format!("preview at frame {f}"));
            d.s.ed.set_preview_position(Some((ptr, f)));
            d.frame();
            assert_eq!(d.s.ed.slicer.play, Some(f), "marker at {f}");
        }
        d.step("another sample previews");
        d.s.ed.set_preview_position(Some((ptr + 8, 500)));
        d.frame();
        d.step("back to the slicer's sample");
        d.s.ed.set_preview_position(Some((ptr, 900)));
        d.frame();
        d.step("the preview ends");
        d.s.ed.set_preview_position(None);
        d.frame();
        let _ = std::fs::remove_dir_all(&dir);
        d.assert_clean();
    }
}

/// Layer Mixer effects: an empty chain shows six Add slots as in the
/// original; adding an effect from the fourth puts it in slot 3, each
/// frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn effect_chain_shows_six_slots() {
    let Some(mut d) = driver(1.0) else { return };
    d.s.ed.model.editor_tab = 3;
    d.s.ed.sync();
    d.frame();
    let mg = d.s.ed.app.root.path_of("ModeGroup").expect("mode group");
    let last = d.app().ctrl(&mg).unwrap().children.len() - 1;
    d.step("Effects mode");
    d.click(&[mg, vec![last]].concat());
    let adds = |d: &mut Driver<Hosted>| {
        let mut v = Vec::new();
        fn rec(c: &Ctrl, path: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            if c.attr("emptySlot").is_some() {
                if let Some(i) = c.children.iter().position(|k| k.name == "AddButton") {
                    out.push([path.clone(), vec![i]].concat());
                }
            }
            for (i, k) in c.children.iter().enumerate() {
                path.push(i);
                rec(k, path, out);
                path.pop();
            }
        }
        rec(&d.app().root, &mut Vec::new(), &mut v);
        v.retain(|p| d.app().shown(p));
        v
    };
    let a = adds(&mut d);
    assert_eq!(a.len(), 6, "six slots");
    d.step("Add in the fourth slot");
    d.click(&a[3]);
    pick_menu(&mut d, "Distortion ▸");
    pick_menu(&mut d, "");
    let e = d.s.ed.model.engine;
    let t = crate::fxchain::Target::Layer(e, d.s.ed.model.pad[e], d.s.ed.model.layer[e]);
    assert_eq!(crate::fxchain::effects(&d.s.ed.model, t).iter().map(|f| f.0).collect::<Vec<_>>(), [3]);
    d.frame();
    assert_eq!(adds(&mut d).len(), 5);
    d.assert_clean();
}

/// Any part of the window repainted alone gives the pixels a whole frame
/// gives, at whole and fractional scales.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn repainted_areas_match_whole_frames() {
    for scale in [1.0f32, 2.0, 0.75, 1.25, 1.5, 1.75, 2.5, 3.0] {
        let Some(mut d) = driver(scale) else { return };
        let (w, h) = d.app().size();
        for k in 0..60 {
            let r = dreist_gui::Rect::new((k * 97) % (w - 100), (k * 53) % (h - 60), 20 + (k * 31) % 300, 8 + (k * 17) % 120);
            d.step(format!("repaint {r:?} at scale {scale}"));
            d.app().invalidate_rect(r);
            d.frame();
        }
        d.assert_clean();
    }
}

/// The browser lists files without their extension and project sample
/// folders (`.samples`) as folders, as the original does; each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn browser_lists_names_as_the_original() {
    use dreist_gui::app::MouseButton;
    let (dir, files) = samples("listing");
    std::fs::create_dir_all(dir.join("Kit.samples")).unwrap();
    std::fs::write(dir.join("Kit.geist"), b"").unwrap();
    let Some(mut d) = driver(1.0) else { return };
    d.step("browse the folder");
    if let Some(b) = d.s.ed.browser.as_mut() {
        b.browse(dir.clone());
    }
    d.s.ed.sync();
    d.frame();
    let shown = d.s.ed.browser.as_ref().expect("browser").shown_names();
    assert_eq!(shown.first().map(String::as_str), Some("Kit.samples"), "the sample folder is listed first: {shown:?}");
    assert!(shown.iter().any(|n| n == "Kit"), "the project without .geist: {shown:?}");
    assert!(shown.iter().all(|n| !n.ends_with(".wav") && !n.ends_with(".geist")), "no extensions: {shown:?}");
    let list = find(&mut d, "BrowserFileList").expect("file list");
    let r = d.app().abs_rect(&list);
    for row in 0..3 {
        d.step(format!("click browser row {row}"));
        d.click_at(r.x as f32 + 30.0, r.y as f32 + 8.0 + 16.0 * row as f32, MouseButton::Left);
    }
    d.assert_clean();
    let _ = files;
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dreist #196: Tools › Show hints turned off from the menu (each frame
/// checked): hovering a button shows nothing, a knob still reads out its
/// value; turned back on, the button's hint returns.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn hints_can_be_turned_off() {
    use dreist_gui::keys::Key;
    let Some(mut d) = driver(1.0) else { return };
    d.s.ed.modals.options.set(crate::editor::tools_menu::HINTS_OPTION, true);
    let tools = d.app().root.path_of("ToolButton").expect("Tools");
    let toggle = |d: &mut Driver<Hosted>| {
        d.step("open Tools");
        d.click(&tools);
        let m = d.app().menu.clone().expect("Tools menu");
        let i = m.items.iter().position(|s| s.ends_with("Show hints")).expect("Show hints");
        d.step(format!("pick {}", m.items[i]));
        d.app().menu = None;
        d.s.event(&UiEvent::MenuSelected { anchor: m.anchor.clone(), name: "ToolButton".into(), index: i });
        d.frame();
    };
    let hover = |d: &mut Driver<Hosted>, name: &str| {
        let p = d.app().root.path_of(name).unwrap_or_else(|| panic!("{name}"));
        let (x, y) = d.centre(&p);
        d.step(format!("hover {name}"));
        d.move_to(x, y);
        let t = d.app().tooltip.as_ref().map(|t| t.text.clone());
        d.move_to(x, y + 300.0);
        t
    };
    assert!(hover(&mut d, "PlayButton").is_some(), "the Play button's hint shows");
    toggle(&mut d);
    assert_eq!(hover(&mut d, "PlayButton"), None, "no hint with hints off");
    assert!(hover(&mut d, "GlobalGain").is_some_and(|t| t.contains(':')), "the master knob still reads out its value");
    toggle(&mut d);
    assert!(hover(&mut d, "PlayButton").is_some(), "hints back on");
    d.key(Key::Named("Escape"));
    d.assert_clean();
}

/// The modulation source buttons cut a long name at the end without "...",
/// as the original's "end" shortening does ("Low Pa" for "Low Pass").
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn source_buttons_cut_names_without_an_ellipsis() {
    let Some(mut d) = driver(1.0) else { return };
    d.step("name macro 1");
    d.s.ed.model.doc.set("Macro0Name", "Low Pass Filter Sweep");
    d.s.ed.sync();
    // The name was set on the model, not through the rename field.
    let all = d.app().root.rect;
    d.app().invalidate_rect(all);
    d.frame();
    let path = d.app().root.path_of("Src21").expect("macro 1 source button");
    let c = d.app().ctrl(&path).expect("button").clone();
    assert_eq!(c.text, "Low Pass Filter Sweep");
    let app = d.app();
    let styles = &app.skin.styles;
    assert_eq!(styles.shorten(&c.style), dreist_gui::style::Shorten::End, "{} shortens at the end", c.style);
    let font = styles.font(&c.style);
    let shown = app.fonts.shorten(&font, &c.text, c.rect.w as f32, styles.shorten(&c.style));
    assert!(!shown.contains("..."), "no ellipsis: {shown:?}");
    assert!(!shown.is_empty() && c.text.starts_with(&shown) && shown.len() < c.text.len(), "the name's start: {shown:?}");
    d.assert_clean();
}

/// Dreist #172: Tools › Keep slice info in the settings folder, picked
/// from the menu (each frame checked), shows its check mark; the slicer's
/// Done then saves into that folder, not next to the sample.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn slice_info_folder_option() {
    use dreist_gui::keys::Key;
    let (dir, files) = samples("slice-info");
    let store = dir.join("Slice Info Store");
    let places = dreist_engine::gsa::Places { folder: Some(store.clone()), keep: true };
    dreist_engine::gsa::with_places(places.clone(), || {
        let Some(mut d) = driver(1.0) else { return };
        let tools = d.app().root.path_of("ToolButton").expect("Tools");
        let label = "Keep slice info in the settings folder";
        let item = |d: &mut Driver<Hosted>| {
            d.step("open Tools");
            d.click(&tools);
            let m = d.app().menu.clone().expect("Tools menu");
            let i = m.items.iter().position(|s| s.ends_with(label)).expect("menu item");
            (m, i)
        };
        let (m, i) = item(&mut d);
        assert_eq!(m.items[i], label, "off by default");
        d.step("pick it");
        d.app().menu = None;
        d.s.event(&UiEvent::MenuSelected { anchor: m.anchor.clone(), name: "ToolButton".into(), index: i });
        d.frame();
        let (m, i) = item(&mut d);
        assert!(m.items[i].starts_with(dreist_gui::menu::CHECK), "checked: {:?}", m.items[i]);
        d.key(Key::Named("Escape"));
        d.frame();
        d.step("open the slicer and press Done");
        assert!(d.s.ed.open_slicer(&files[1]));
        d.settle(30);
        let ov = d.app().root.path_of("SlicerOverlay").expect("slicer");
        let done = [ov.clone(), d.app().ctrl(&ov).and_then(|c| c.path_of("DoneButton")).expect("Done")].concat();
        d.s.event(&UiEvent::Clicked { path: done, name: "DoneButton".into(), id: 0, on: false });
        d.settle(30);
        assert!(places.stored(&files[1]).is_some_and(|p| p.is_file()), "saved in the folder");
        assert!(!files[1].with_extension("gsa").exists(), "nothing next to the sample");
        d.assert_clean();
    });
    let _ = std::fs::remove_dir_all(&dir);
}

/// Check boxes draw their tick through the check-box renderer, and the
/// slicer shows Bars / Beats with two decimals, as the original does; each
/// frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn checkboxes_tick_and_slicer_bars_show_decimals() {
    use dreist_gui::app::MouseButton;
    let (dir, files) = samples("slicer-boxes");
    let Some(mut d) = driver(1.0) else { return };
    d.step("browse the samples folder");
    if let Some(b) = d.s.ed.browser.as_mut() {
        b.browse(dir.clone());
    }
    d.s.ed.sync();
    d.frame();
    let page = d.s.ed.browser.as_ref().expect("browser").page().to_vec();
    let rel = d.app().ctrl(&page).and_then(|c| c.path_of("SliceModeButton")).expect("Slice");
    d.step("click Slice");
    d.click(&[page, rel].concat());
    let list = find(&mut d, "BrowserFileList").expect("file list");
    let r = d.app().abs_rect(&list);
    d.step("press browser row 1");
    d.click_at(r.x as f32 + 30.0, r.y as f32 + 8.0 + 16.0 * 1.0, MouseButton::Left);
    d.settle(30);
    assert!(d.s.ed.slicer.open, "the slicer is open");
    let auto = d.app().root.path_of("AutoDetect").expect("Auto");
    assert_eq!(d.app().ctrl(&auto).and_then(|c| c.attr("renderer")), Some("CheckBoxButtonRenderer"));
    d.step("click Auto");
    d.click(&auto);
    d.settle(10);
    for name in ["BarsBox", "BeatsBox"] {
        let p = d.app().root.path_of(name).expect(name);
        let t = d.app().ctrl(&p).expect(name).text.clone();
        let (_, frac) = t.split_once('.').unwrap_or_else(|| panic!("{name} {t:?} has decimals"));
        assert_eq!(frac.len(), 2, "{name} {t:?}");
    }
    d.assert_clean();
    let _ = files;
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dreist #184: scenes launched while the song plays (not recording) leave
/// the song view as it was; each frame checked while it plays on.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn scene_launches_leave_the_song_view_alone() {
    use dreist_engine::songrec::SongEvent;
    let run = |scenes: bool| {
        let mut d = driver(1.0)?;
        let body = open_tab_with(&mut d, "SongBody").expect("song view");
        d.s.playing = true;
        for k in 0..24 {
            if scenes && k == 4 {
                d.step("launch a scene on every track");
                let starts: Vec<SongEvent> = (0..8).map(|t| SongEvent::Started { track: t, pattern: t, time: 1.0, recording: false, phase: 0.0 }).collect();
                d.s.ed.song_events(&starts);
            }
            if scenes && k == 12 {
                d.step("the next scene stops every track's pattern");
                let stops: Vec<SongEvent> = (0..8).map(|t| SongEvent::Stopped { track: t, pattern: t, time: 3.0, recording: false }).collect();
                d.s.ed.song_events(&stops);
            }
            d.step(format!("song plays, frame {k}"));
            d.frame();
        }
        d.assert_clean();
        let r = d.app().abs_rect(&body);
        d.s.ed.app.dirty = true;
        let px = d.s.ed.render_frame(1.0).clone();
        Some((r.y..r.y + r.h).flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y))).map(|(x, y)| px.pixel(x as u32, y as u32)).collect::<Vec<_>>())
    };
    let (Some(plain), Some(with_scenes)) = (run(false), run(true)) else { return };
    assert!(plain == with_scenes, "the song view shows no parts for scene launches");
}

/// Opens the editor tab whose page holds a control with `overload`.
fn open_tab_with(d: &mut Driver<Hosted>, overload: &str) -> Option<Vec<usize>> {
    let buttons = d.app().root.path_of("EditorTabButtons")?;
    let n = d.app().ctrl(&buttons)?.children.len();
    for i in 0..n {
        let b = [buttons.clone(), vec![i]].concat();
        d.step(format!("open tab {i}"));
        d.click(&b);
        if let Some(p) = find(d, overload).filter(|p| d.app().shown(p)) {
            return Some(p);
        }
    }
    None
}

/// The song view: parts made by clicks, moved, resized and phased by drags
/// (each drag step checked), the parts' and the empty space's menus.
fn song_work(d: &mut Driver<Hosted>) {
    use dreist_gui::app::MouseButton;
    use dreist_gui::keys::Key;
    let body = open_tab_with(d, "SongBody").expect("song view");
    let r = d.app().abs_rect(&body);
    // Rows start below the 20 px timeline; parts go on the first rows.
    let row = |k: usize| r.y as f32 + 20.0 + 10.0 + 30.0 * k as f32;
    let col = |k: usize| r.x as f32 + 15.0 + r.w as f32 * 0.12 * k as f32;
    for (rk, ck) in [(0, 0), (0, 2), (1, 1), (2, 3)] {
        d.step(format!("new part at row {rk}, column {ck}"));
        d.click_at(col(ck), row(rk), MouseButton::Left);
    }
    // Move, resize from the end, move again (several moves each).
    for (from, to) in [((col(0) + 8.0, row(0)), (col(1) + 30.0, row(1))), ((col(2) + 8.0, row(0)), (col(2) + 60.0, row(0))), ((col(3) + 8.0, row(2)), (col(0) + 8.0, row(2) + 3.0))] {
        d.step(format!("drag a part from {from:?} to {to:?}"));
        d.drag(from, to, 8);
    }
    // Parts dragged up and down across rows (the selected lane follows),
    // then out over the track headers.
    for (from, to) in [((col(1) + 30.0, row(1)), (col(1) + 30.0, row(3))), ((col(1) + 30.0, row(3)), (col(1) + 30.0, row(0))), ((col(1) + 30.0, row(0)), (r.x as f32 - 40.0, row(2)))] {
        d.step(format!("drag a part across rows from {from:?} to {to:?}"));
        d.drag(from, to, 10);
    }
    // A part dragged out past each edge of the grid (over the track
    // headers, the ruler, below and to the right) and back.
    let part = (col(1) + 30.0, row(1));
    let (x0, y0, x1, y1) = (r.x as f32, r.y as f32, (r.x + r.w) as f32, (r.y + r.h) as f32);
    for out in [(x0 - 80.0, part.1), (part.0, y0 - 40.0), (x1 + 60.0, part.1), (part.0, y1 + 40.0)] {
        d.step(format!("drag a part out to {out:?} and back"));
        d.move_to(part.0, part.1);
        d.press(MouseButton::Left);
        for (k, (x, y)) in (1..=10).map(|k| k as f32 / 10.0).map(|t| (part.0 + (out.0 - part.0) * t, part.1 + (out.1 - part.1) * t)).enumerate() {
            d.step(format!("drag out step {k} at {x},{y}"));
            d.move_to(x, y);
        }
        d.step("drag back");
        d.move_to(part.0, part.1);
        d.release(MouseButton::Left);
    }
    for (x, y) in [(col(1) + 30.0, row(1)), (col(4), row(3))] {
        d.step(format!("right click the song at {x},{y}"));
        d.click_at(x, y, MouseButton::Right);
        d.key(Key::Named("Escape"));
    }
    d.step("undo the song edits");
    for _ in 0..8 {
        d.cmd_key("z");
    }
}

/// Picks the open menu's item ending with `label` (its first enabled item
/// for an empty `label`), as a click on it would.
fn pick_menu(d: &mut Driver<Hosted>, label: &str) {
    let Some(m) = d.app().menu.clone() else { panic!("no menu open for {label:?}") };
    let i = m.items.iter().position(|s| if label.is_empty() { !s.is_empty() && !s.starts_with('(') && !s.starts_with(dreist_gui::menu::DISABLED) } else { s.ends_with(label) });
    let i = i.unwrap_or_else(|| panic!("{label:?} in {:?}", m.items));
    let name = d.app().ctrl(&m.anchor).map(|c| c.overload.clone()).unwrap_or_default();
    d.step(format!("pick menu item {:?}", m.items[i]));
    d.app().menu = None;
    d.s.event(&UiEvent::MenuSelected { anchor: m.anchor, name, index: i });
    d.frame();
}

/// The browser control `name` on the browser page.
fn browser_ctrl(d: &mut Driver<Hosted>, name: &str) -> Vec<usize> {
    let page = d.s.ed.browser.as_ref().expect("browser").page().to_vec();
    let rel = d.app().ctrl(&page).and_then(|c| c.path_of(name)).unwrap_or_else(|| panic!("{name}"));
    [page, rel].concat()
}

/// The layer filter Type menu and its closed box show the original's type
/// names ("LPF 2 pole", not "L2") for the SVF and, after Algorithm, the
/// other cores, with the filter on. Each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn filter_type_box_shows_the_long_names() {
    use crate::popups::{MS20_TYPE_NAMES, SH101_TYPE_NAMES, SVF_TYPE_NAMES};
    let Some(mut d) = driver(1.0) else { return };
    // Filter Active on, so the filter's menus are live.
    let ed = &mut d.s.ed;
    let e = ed.model.engine;
    let (pad, l) = (ed.model.pad[e], ed.model.layer[e]);
    ed.model.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{pad}")).child_mut_or_insert("Layer", &format!("Layer{l}")).set("FilterActive", 1.0);
    ed.sync();
    d.frame();
    let ty = d.app().root.path_of("FilterType").expect("filter type");
    let alg = d.app().root.path_of("FilterAlgorithm").expect("filter algorithm");
    assert_eq!(d.app().ctrl(&ty).unwrap().text, "LPF 2 pole");
    for (a, names) in [(1usize, &SVF_TYPE_NAMES[..]), (0, &SH101_TYPE_NAMES[..]), (2, &MS20_TYPE_NAMES[..])] {
        d.step(format!("algorithm {a}"));
        d.click(&alg);
        let m = d.app().menu.clone().expect("algorithm menu");
        d.app().menu = None;
        d.s.event(&UiEvent::MenuSelected { anchor: m.anchor.clone(), name: "FilterAlgorithm".into(), index: a });
        d.frame();
        d.step("open the type menu");
        d.click(&ty);
        let m = d.app().menu.clone().expect("type menu");
        assert_eq!(m.items.iter().map(String::as_str).collect::<Vec<_>>(), names);
        d.app().menu = None;
        let i = names.len() - 1;
        d.step(format!("type {i}"));
        d.s.event(&UiEvent::MenuSelected { anchor: m.anchor.clone(), name: "FilterType".into(), index: i });
        d.frame();
        assert_eq!(d.app().ctrl(&ty).unwrap().text, names[i]);
    }
    d.assert_clean();
}

/// Dreist #166 / #170: a plugin window closed and opened again shows the
/// same browser folder, toggles and tab; the pad menu's "Open parent folder
/// in browser" shows the sample's folder.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn browser_view_survives_a_new_window() {
    use dreist_gui::app::MouseButton;
    let (dir, files) = samples("reopen");
    let Some(mut d) = driver(1.0) else { return };
    let pad = {
        let app = d.app();
        app.root.path_of("PadsMatrix").map(|m| [m, vec![0]].concat()).expect("pads")
    };
    let (x, y) = d.centre(&pad);
    d.step("drop a sample on pad 1");
    d.drop_files(x, y, vec![files[1].clone()]);
    d.step("pad menu");
    d.right_click(&pad);
    pick_menu(&mut d, "Open parent folder in browser... ▸");
    pick_menu(&mut d, "");
    assert_eq!(d.s.ed.browser.as_ref().unwrap().dir.as_deref(), Some(dir.as_path()), "the pad's folder");
    assert_eq!(d.s.ed.model.utility_tab, 0, "the Browser tab");
    for name in ["PreviewButton", "SliceModeButton"] {
        let b = browser_ctrl(&mut d, name);
        d.step(format!("click {name}"));
        d.click(&b);
    }
    let list = find(&mut d, "BrowserFileList").expect("file list");
    let r = d.app().abs_rect(&list);
    d.step("click browser row 2");
    d.click_at(r.x as f32 + 30.0, r.y as f32 + 8.0 + 16.0 * 2.0, MouseButton::Left);
    let view = d.s.ed.view_state();
    d.assert_clean();
    // The next window of the same instance.
    let Some(mut e) = driver(1.0) else { return };
    e.step("restore the last window's view");
    e.s.ed.restore_view(&view);
    e.frame();
    {
        let b = e.s.ed.browser.as_ref().unwrap();
        assert_eq!(b.dir.as_deref(), Some(dir.as_path()), "the folder");
        assert!(b.preview_mode && b.slice_mode, "the toggles");
        assert_eq!(b.selection(), vec![2], "the selected row");
    }
    for name in ["PreviewButton", "SliceModeButton"] {
        let b = browser_ctrl(&mut e, name);
        let on = e.app().ctrl(&b).is_some_and(|c| c.on);
        assert!(on, "{name} shows on");
    }
    let list = find(&mut e, "BrowserFileList").expect("file list");
    let r = e.app().abs_rect(&list);
    e.step("click browser row 0 in the new window");
    e.click_at(r.x as f32 + 30.0, r.y as f32 + 8.0, MouseButton::Left);
    e.assert_clean();
    let _ = std::fs::remove_dir_all(&dir);
}

/// A Sensitivity drag in the slicer with Auto load re-slices on every
/// step but leaves the pads and the pattern until the release, as the
/// original does ([re:3c6468]); each frame checked.
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn slicer_sensitivity_drag_loads_the_pads_on_release() {
    let (dir, _) = samples("sensitivity-drag");
    let f = dir.join("loop.wav");
    let v: Vec<f32> = (0..44100 * 2)
        .map(|k| {
            let ph = k % 5512;
            (k as f32 * 0.07).sin() * (-(ph as f32) / 600.0).exp() * (0.3 + 0.7 * ((k / 5512) % 3) as f32 / 2.0)
        })
        .collect();
    dreist_engine::write_wav(&f, 44100, &v, &v).unwrap();
    let Some(mut d) = driver(1.0) else { return };
    d.s.ed.browser.as_mut().expect("browser").auto_load = true;
    d.step("open the slicer with Auto load");
    assert!(d.s.ed.open_slicer(&f));
    slide_slicer_in(&mut d);
    let sl = d.app().root.path_of("Sensitivity").expect("slider");
    let r = d.app().abs_rect(&sl);
    let y = r.y as f32 + r.h as f32 / 2.0;
    let pads = |d: &Driver<Hosted>| (0..16).filter(|&p| d.s.ed.model.layer(0, p, 0).valid).count();
    d.step("press the Sensitivity slider and drag it");
    d.move_to(r.x as f32 + 2.0, y);
    d.press(dreist_gui::app::MouseButton::Left);
    let before = pads(&d);
    let mut moved = false;
    for k in 1..=10 {
        d.move_to(r.x as f32 + 2.0 + (r.w as f32 - 4.0) * k as f32 / 10.0, y);
        moved |= d.s.ed.slicer.pending();
        assert_eq!(pads(&d), before, "no pad loads while the slider is held (step {k})");
    }
    assert!(moved, "the drag changed the slices");
    d.step("release the slider");
    d.release(dreist_gui::app::MouseButton::Left);
    d.frame();
    assert!(!d.s.ed.slicer.pending(), "the release loads the pads");
    assert_eq!(pads(&d), d.s.ed.slicer.slices.len().min(16), "the pads hold the slices after the release");
    d.assert_clean();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The slicer's Tools buttons sit on the panel with 1 px gaps and no
/// frame around the group ([re:14f4ec]).
#[test]
#[ignore = "UI regression suite: cargo test --lib ui_regress -- --ignored"]
fn slicer_tools_have_no_frame() {
    let (dir, files) = samples("tools-frame");
    let Some(mut d) = driver(1.0) else { return };
    d.step("open the slicer");
    assert!(d.s.ed.open_slicer(&files[1]));
    slide_slicer_in(&mut d);
    let g = d.app().root.path_of("ToolsButton").expect("tools");
    let r = d.app().abs_rect(&g);
    let last = d.app().ctrl(&g).and_then(|c| c.children.last()).map(|c| c.rect.x + c.rect.w).expect("buttons");
    let pm = d.s.ed.render_frame(1.0).clone();
    let px = |x: i32, y: i32| pm.pixel(x as u32, y as u32).map(|p| (p.red(), p.green(), p.blue()));
    let bg = px(r.x - 3, r.y + r.h / 2);
    for gap in [20, 41, 62] {
        assert_eq!(px(r.x + gap, r.y + r.h / 2), bg, "the gap at {gap} shows the panel");
    }
    assert_eq!(px(r.x + last + 1, r.y + r.h / 2), bg, "nothing past the last button");
    d.assert_clean();
    let _ = std::fs::remove_dir_all(&dir);
}
