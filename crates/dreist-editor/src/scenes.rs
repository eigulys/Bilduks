//! Scenes tab (`ScenePanel.skin`, [re:07e3d5]): 6 banks of
//! 16 [re:cfb303]s (`Scene.skin`) in the `ScenesPanel` matrix.
//!
//! - [re:4756be]: `SceneSelectedStyle` (selected),
//!   `SceneUsedStyle` (used) or `SceneButtonStyle`, with matching icon and
//!   name-label styles.
//! - [re:1b7c5f]: the select button shows the scene's MIDI
//!   key name ([re:8ad0c7], C-2 = scene 0).
//! - Trigger [re:3a4349] posts `e_sceneTrigger` 0x10a [scene, on],
//!   snapshot [re:d39e7a] `e_sceneSnapshot` 0x10d, clear
//!   [re:10dbd2] `e_sceneClear` 0x108.

use dreist_engine::binding::id;
use dreist_gui::app::{App, MouseKind, UiEvent};
use dreist_gui::{Ctrl, Rect, Skin};

use crate::command::{Command, msg};
use crate::model::Model;
use crate::{EditorError, err};

/// [re:8ad0c7]: note name and octave in the global numbering mode (C-2 =
/// scene 0 by default), naturals padded with a space ("C -2", "C#-2").
pub fn key_name(n: usize, mode: u8) -> String {
    crate::midiconsole::key_name(n.min(255) as u8, mode, false)
}

pub struct Scenes {
    pub(crate) page: Vec<usize>,
    matrix: Option<Vec<usize>>,
    bank: usize,
    selected: usize,
    held: Option<usize>,
    /// Scene clipboard (the engine keeps its own copy, messages 0x111..0x113).
    clipboard: Option<dreist_formats::Node>,
    /// Scene the context menu was opened on.
    menu: Option<usize>,
    /// Activity label per scene: (looping cue, alpha) — [re:8a7ff8]
    ///  [re:eeec50] ("...", repeats) / `StartActivated
    /// Animation` [re:9f501c] ("▶", once); `ATC_Tick` [re:cc15e0] lowers the alpha
    /// by 0.2 per tick.
    anim: Vec<Option<(bool, f32)>>,
    /// The details table's scroll offset (px) when its rows do not fit,
    /// and its last drawn height.
    details_scroll: std::cell::Cell<f32>,
    details_h: std::cell::Cell<f32>,
    last_tick: Option<std::time::Instant>,
    /// The MIDI note numbering option (`MIDINumbering`) the key names use.
    pub(crate) key_mode: u8,
}

impl Scenes {
    /// The app's menu closed without a pick (Escape, a click elsewhere):
    /// forget the menu kept open here, so a later pick in another menu is
    /// not taken for it.
    pub(crate) fn menu_dismissed(&mut self) {
        self.menu = None;
    }
}

/// Animation tick period: [re:cfb303] registers [re:5fc9f5]
/// (every tick of [re:6556de], whose event-loop timer runs at 1/30 s,
/// [re:6ae388]).
const ANIM_TICK: f32 = 1.0 / 30.0;
const MENU: [&str; 3] = ["Cut", "Copy", "Paste"];

fn find_path(root: &Ctrl, base: &[usize], name: &str) -> Option<Vec<usize>> {
    fn rec(c: &Ctrl, name: &str, path: &mut Vec<usize>) -> bool {
        for (i, ch) in c.children.iter().enumerate() {
            path.push(i);
            if ch.name == name || rec(ch, name, path) {
                return true;
            }
            path.pop();
        }
        false
    }
    let mut c = root;
    for &i in base {
        c = &c.children[i];
    }
    let mut p = base.to_vec();
    rec(c, name, &mut p).then_some(p)
}

/// Lay the scene cells out in the `ScenesPanel` matrix's grid
/// (`intNumberOfCols` x `intNumberOfRows`, `intIntraSpacing` apart): at
/// build and whenever the matrix changes size (a window resize).
fn layout_matrix(m: &mut Ctrl) {
    let (cols, rows) = (m.attr_i32("intNumberOfCols", 4).max(1), m.attr_i32("intNumberOfRows", 4).max(1));
    let sp = m.attr_i32("intIntraSpacing", 5);
    let top = m.attr_i32("intTopSpacing", 0);
    let w = ((m.rect.w - (cols - 1) * sp) / cols).max(0);
    let h = ((m.rect.h - top - (rows - 1) * sp) / rows).max(0);
    for s in &mut m.children {
        let Some(i) = s.attr("cell").and_then(|v| v.parse::<i32>().ok()) else { continue };
        // Rows stack bottom-up: a bank's first scene (C-2 on the first
        // bank) is the bottom-left cell, as on the pads.
        let row = rows - 1 - (i / cols).min(rows - 1);
        let r = Rect::new((i % cols) * (w + sp), top + row * (h + sp), w, h);
        if s.rect != r {
            s.set_rect(r);
        }
    }
}

impl Scenes {
    pub fn build(skin: &mut Skin, root: &mut Ctrl, page: &[usize]) -> Result<Scenes, EditorError> {
        {
            let mut host = &mut *root;
            for &i in page {
                host = &mut host.children[i];
            }
            skin.mount(host, "ScenePanel.skin").map_err(err)?;
            if let Some(s) = host.find_mut("Selectors") {
                if s.children.is_empty() {
                    skin.mount(s, "PatternSelectors.skin").map_err(err)?;
                }
            }
            let rel = skin.find("Scene.skin").unwrap_or_else(|| "Scene/Scene.skin".into());
            let tpl = skin.load_skin(&rel).ok().and_then(|r| r.children.into_iter().next());
            if let (Some(m), Some(mut t)) = (host.find_mut("ScenesPanel"), tpl) {
                t.overload = "EditorScene".into();
                for c in t.children.iter_mut() {
                    if matches!(c.name.as_str(), "NameLabel" | "ActivityLabel") {
                        c.passive = true;
                    }
                }
                // The matrix lays its cells out itself (below), so the
                // cells' own fill anchors must not stretch them over it.
                t.anchors = Default::default();
                let cells = (m.attr_i32("intNumberOfCols", 4) * m.attr_i32("intNumberOfRows", 4)).max(0);
                for i in 0..cells {
                    let mut s = t.clone();
                    s.set_attr("cell", i.to_string());
                    m.children.push(s);
                }
                layout_matrix(m);
            }
        }
        let matrix = find_path(root, page, "ScenesPanel");
        if let Some(t) = find_path(root, page, "DetailsTable") {
            let mut c = &mut *root;
            for &i in &t {
                c = &mut c.children[i];
            }
            c.overload = "SceneDetailsTable".into();
            c.children.clear();
        }
        Ok(Scenes {
            page: page.to_vec(),
            matrix,
            bank: 0,
            selected: 0,
            held: None,
            clipboard: None,
            menu: None,
            anim: vec![None; 96],
            last_tick: None,
            details_scroll: Default::default(),
            details_h: Default::default(),
            key_mode: 1,
        })
    }

    /// Follow a resize of the scene matrix (cheap when unchanged).
    fn layout(&self, app: &mut App) {
        if let Some(m) = self.matrix.as_ref().and_then(|mp| app.ctrl_mut(mp)) {
            layout_matrix(m);
        }
    }

    pub fn sync(&mut self, app: &mut App, model: &Model) {
        self.layout(app);
        // The scene panel's pattern selectors (`ScenePanel.skin` Selectors,
        // a [re:6f2709]): same keys as the pattern panel's.
        if let Some(sp) = find_path(&app.root, &self.page, "Selectors") {
            crate::pattern::sync_selectors(app, model, &sp);
        }
        let scenes = dreist_engine::scene::SceneManager::from_node(model.doc.children.iter().find(|c| c.class == "SceneManager").unwrap_or(&dreist_formats::Node::new("SceneManager", None)));
        let _current = scenes.current;
        if let Some(bp) = find_path(&app.root, &self.page, "BankButtons") {
            if let Some(g) = app.ctrl_mut(&bp) {
                for (i, b) in g.children.iter_mut().enumerate() {
                    b.on = i == self.bank;
                }
            }
        }
        let sel = self.selected;
        if let Some(mp) = &self.matrix {
            if let Some(m) = app.ctrl_mut(mp) {
                for c in &mut m.children {
                    let Some(cell) = c.attr("cell").and_then(|v| v.parse::<usize>().ok()) else { continue };
                    let n = self.bank * 16 + cell;
                    let sc = scenes.scenes.get(n).copied().unwrap_or_default();
                    let is_sel = n == sel;
                    c.set_attr("scene", n.to_string());
                    c.style = if is_sel {
                        "SceneSelectedStyle"
                    } else if sc.used {
                        "SceneUsedStyle"
                    } else {
                        "SceneButtonStyle"
                    }
                    .into();
                    for k in &mut c.children {
                        match k.name.as_str() {
                            "SelectButton" => k.text = key_name(n, self.key_mode),
                            "NameLabel" => {
                                k.text = model.scene_name(n);
                                k.style = if is_sel { "SceneSelectedNameLabelStyle" } else { "SceneNameLabelStyle" }.into();
                            }
                            "ActivityLabel" => match self.anim.get(n).copied().flatten() {
                                Some((cue, a)) => {
                                    k.text = if cue { "..." } else { "\u{25b6}" }.into();
                                    k.set_attr("textAlpha", a.to_string());
                                }
                                None => k.text = String::new(),
                            },
                            "SnapshotButton" | "ClearButton" => k.style = if is_sel { "SceneSelectedIconButtonStyle" } else { "SceneIconButtonStyle" }.into(),
                            _ => {}
                        }
                    }
                }
            }
        }
        let selected = scenes.scenes.get(sel).copied().unwrap_or_default();
        if let Some(p) = find_path(&app.root, &self.page, "NameTextBox") {
            if let Some(c) = app.ctrl_mut(&p) {
                c.text = model.scene_name(sel);
            }
        }
        if let Some(p) = find_path(&app.root, &self.page, "StartModeButtonGroup") {
            if let Some(g) = app.ctrl_mut(&p) {
                let mode = selected.start as usize;
                for (i, b) in g.children.iter_mut().enumerate() {
                    b.on = i == mode;
                }
            }
        }
    }

    /// `e_sceneChangeCued` / `Activated` / `ChangesCleared` from the engine.
    pub fn event(&mut self, ev: dreist_engine::scene::SceneEvent) {
        use dreist_engine::scene::SceneEvent;
        match ev {
            SceneEvent::Cued(n) => {
                if let Some(a) = self.anim.get_mut(n) {
                    *a = Some((true, 1.0));
                }
            }
            SceneEvent::Activated(n) => {
                if let Some(a) = self.anim.get_mut(n) {
                    *a = Some((false, 1.0));
                }
            }
            SceneEvent::Selected(n) => self.selected = n.min(95),
            SceneEvent::Cleared => self.anim.iter_mut().for_each(|a| *a = None),
        }
    }

    /// Advance the activity animations; returns whether anything changed.
    pub fn animate(&mut self) -> bool {
        let now = std::time::Instant::now();
        let dt = self.last_tick.map(|t| now.duration_since(t).as_secs_f32()).unwrap_or(0.0);
        if !self.anim.iter().any(Option::is_some) {
            self.last_tick = None;
            return false;
        }
        let ticks = (dt / ANIM_TICK).floor();
        if ticks < 1.0 {
            self.last_tick.get_or_insert(now);
            return false;
        }
        self.last_tick = Some(now);
        for a in &mut self.anim {
            if let Some((cue, alpha)) = a {
                if *alpha <= 0.0 {
                    if *cue {
                        *alpha = 1.0;
                    } else {
                        *a = None;
                    }
                } else {
                    *alpha = (*alpha - 0.2 * ticks).max(0.0);
                }
            }
        }
        true
    }

    /// [re:02f079] into the `DetailsTable`
    /// (columns Engine 40, Pattern 189, Power 50; rows 1..8): for a used
    /// scene "n: name" and On/Off per engine.
    pub fn draw(&self, model: &Model, r: &dreist_gui::render::Renderer, p: &mut dreist_gui::paint::Painter, c: &Ctrl) -> bool {
        use dreist_gui::paint::RectF;
        use dreist_gui::style::{HAlign, VAlign};
        if c.overload != "SceneDetailsTable" {
            return false;
        }
        let s = r.styles;
        let (w, h) = (c.rect.w as f32, c.rect.h as f32);
        let (st, hs) = ("DefaultTableViewStyle", "DefaultTableViewHeaderStyle");
        p.fill_rect(RectF::new(0.0, 0.0, w, h), s.colour(st, "colFill", dreist_gui::Colour::TRANSPARENT));
        // Rows shrink to 14 px; below that the table scrolls under its
        // header (a row per wheel line).
        let row_h = (h / 9.0).floor().max(14.0);
        self.details_h.set(h);
        let max = (9.0 * row_h - h).max(0.0);
        let off = self.details_scroll.get().clamp(0.0, max);
        self.details_scroll.set(off);
        let cols = [(0.0, 40.0), (40.0, 189.0), (229.0, 50.0)];
        p.fill_rect(RectF::new(0.0, 0.0, w, row_h), s.colour(hs, "colFill", dreist_gui::Colour::rgba(200, 200, 200, 255)));
        let font = s.font(st);
        let hfont = s.font(hs);
        let htext = s.colour(hs, "colText", dreist_gui::Colour::BLACK);
        let text = s.colour(st, "colText", dreist_gui::Colour::BLACK);
        let alt = s.colour(st, "colAltFill", dreist_gui::Colour::TRANSPARENT);
        let div = s.colour(st, "colColDivider", s.colour(hs, "colAltBorder", dreist_gui::Colour::BLACK));
        for ((x, cw), name) in cols.iter().zip(["Engine", "Pattern", "Power"]) {
            p.text(RectF::new(x + 3.0, 0.0, cw - 6.0, row_h), name, htext, &hfont, HAlign::Left, VAlign::Center);
        }
        let scenes = dreist_engine::scene::SceneManager::from_node(model.doc.children.iter().find(|c| c.class == "SceneManager").unwrap_or(&dreist_formats::Node::new("SceneManager", None)));
        let sc = scenes.scenes.get(self.selected).cloned().unwrap_or_default();
        let clip = p.push_clip(p.tx as i32, (p.ty + row_h) as i32, w as i32, (h - row_h).max(0.0) as i32);
        for e in 0..8 {
            let y = row_h * (e + 1) as f32 - off;
            if e % 2 == 1 {
                p.fill_rect(RectF::new(0.0, y, w, row_h), alt);
            }
            let (pat, pow) = if sc.used {
                let se = sc.engines[e];
                (format!("{}: {}", se.pattern + 1, model.pattern_name(e, se.pattern)), if se.power { "On" } else { "Off" }.to_string())
            } else {
                (String::new(), String::new())
            };
            for ((x, cw), t) in cols.iter().zip([(e + 1).to_string(), pat, pow]) {
                p.text(RectF::new(x + 3.0, y, cw - 6.0, row_h), &t, text, &font, HAlign::Left, VAlign::Center);
            }
        }
        p.pop_clip(clip);
        for (x, _) in cols.iter().skip(1) {
            p.line(x + 0.5, 0.0, x + 0.5, h, div, 1.0);
        }
        true
    }

    /// The details table's scroll offset (px).
    #[cfg(test)]
    pub fn details_scroll(&self) -> f32 {
        self.details_scroll.get()
    }

    fn scene_of(app: &App, path: &[usize]) -> Option<usize> {
        (0..=path.len()).rev().find_map(|n| app.ctrl(&path[..n])?.attr("scene")?.parse().ok())
    }

    pub fn handle(&mut self, app: &mut App, model: &mut Model, ev: &UiEvent, out: &mut Vec<Command>) -> bool {
        // [re:6f2709] key → `e_selectPattern` for the current engine.
        if let UiEvent::Clicked { path, name, .. } = ev {
            if let (Some(n), Some(sp)) = (name.strip_prefix("Key").and_then(|n| n.parse::<i32>().ok()), find_path(&app.root, &self.page, "Selectors")) {
                if path.starts_with(&sp) && (0..24).contains(&n) {
                    let e = model.engine;
                    out.push(crate::command::msg(dreist_engine::binding::id::SELECT_PATTERN, &[e as i32, -1, -1, n], &[0.0]));
                    crate::pattern::set_current_pattern(model, e, n as usize);
                    return true;
                }
            }
        }
        if let UiEvent::MenuSelected { index, .. } = ev {
            if let Some(n) = self.menu.take() {
                // [re:341343] → `OnCut/Copy/PasteScene
                // ...Clipboard` [re:1e957d] / [re:03355d] / [re:6aafb3].
                let node = |model: &Model| model.doc.children.iter().find(|c| c.class == "SceneManager").and_then(|m| m.child("Scene", &format!("Scene{n}"))).cloned();
                match index {
                    0 | 1 => {
                        self.clipboard = Some(node(model).unwrap_or_else(|| dreist_formats::Node::new("Scene", Some(&format!("Scene{n}")))));
                        out.push(msg(if *index == 0 { id::SCENE_CUT } else { id::SCENE_COPY }, &[], &[n as f32]));
                    }
                    _ => {
                        if let Some(mut c) = self.clipboard.clone() {
                            c.name = Some(format!("Scene{n}"));
                            if !model.doc.children.iter().any(|c| c.class == "SceneManager") {
                                model.doc.children.push(dreist_formats::Node::new("SceneManager", Some("Scenes")));
                            }
                            if let Some(mgr) = model.doc.children.iter_mut().find(|c| c.class == "SceneManager") {
                                match mgr.children.iter_mut().find(|k| k.class == "Scene" && k.name.as_deref() == Some(&format!("Scene{n}"))) {
                                    Some(k) => *k = c,
                                    None => mgr.children.push(c),
                                }
                            }
                            out.push(msg(id::SCENE_PASTE, &[], &[n as f32]));
                        }
                    }
                }
                return true;
            }
        }
        match ev {
            UiEvent::Pressed { path, name } if path.starts_with(&self.page) && matches!(name.as_str(), "TriggerNextSceneButton" | "TriggerPrevSceneButton") => {
                let k = if name == "TriggerNextSceneButton" { id::SCENE_TRIGGER_NEXT } else { id::SCENE_TRIGGER_PREV };
                out.push(msg(k, &[], &[1.0]));
                true
            }
            UiEvent::Clicked { path, name, .. } if path.starts_with(&self.page) && matches!(name.as_str(), "TriggerNextSceneButton" | "TriggerPrevSceneButton") => {
                let k = if name == "TriggerNextSceneButton" { id::SCENE_TRIGGER_NEXT } else { id::SCENE_TRIGGER_PREV };
                out.push(msg(k, &[], &[0.0]));
                if let Some(c) = app.ctrl_mut(path) {
                    c.on = false;
                }
                true
            }
            UiEvent::Wheel { overload, dy, .. } if overload == "SceneDetailsTable" => {
                let h = self.details_h.get();
                let row_h = (h / 9.0).floor().max(14.0);
                let max = (9.0 * row_h - h).max(0.0);
                self.details_scroll.set((self.details_scroll.get() - dy * row_h).clamp(0.0, max));
                true
            }
            UiEvent::Mouse { path, overload, kind: MouseKind::RightDown, .. } if overload == "EditorScene" => {
                let Some(n) = Self::scene_of(app, path) else { return false };
                let mut items: Vec<String> = MENU.iter().map(|s| s.to_string()).collect();
                if self.clipboard.is_none() {
                    items[2] = "(Paste)".into();
                }
                app.open_menu(path, items, None);
                self.menu = Some(n);
                true
            }
            UiEvent::Mouse { path, overload, kind, .. } if overload == "EditorScene" => {
                let Some(n) = Self::scene_of(app, path) else { return false };
                match kind {
                    MouseKind::Down => {
                        self.selected = n;
                        self.held = Some(n);
                        out.push(msg(id::SCENE_TRIGGER, &[], &[n as f32, 1.0]));
                        true
                    }
                    MouseKind::Up => {
                        if let Some(h) = self.held.take() {
                            out.push(msg(id::SCENE_TRIGGER, &[], &[h as f32, 0.0]));
                        }
                        false
                    }
                    _ => false,
                }
            }
            UiEvent::TextCommitted { path, name, text } if name == "NameTextBox" && path.starts_with(&self.page) => {
                model.set_scene_name(self.selected, text.trim());
                true
            }
            UiEvent::Clicked { path, name, .. } => {
                if !path.starts_with(&self.page) {
                    return false;
                }
                let parent = app.ctrl(&path[..path.len() - 1]).map(|c| c.name.clone()).unwrap_or_default();
                if parent == "BankButtons" {
                    self.bank = *path.last().unwrap();
                    return true;
                }
                if parent == "StartModeButtonGroup" {
                    out.push(msg(id::SCENE_SET_START_MODE, &[], &[self.selected as f32, *path.last().unwrap() as f32]));
                    return true;
                }
                let scene = Self::scene_of(app, path);
                match name.as_str() {
                    "SnapshotButton" => {
                        let n = scene.unwrap_or(self.selected);
                        self.selected = n;
                        out.push(msg(id::SCENE_SNAPSHOT, &[], &[n as f32]));
                        true
                    }
                    "ClearButton" => {
                        let n = scene.unwrap_or(self.selected);
                        self.selected = n;
                        out.push(msg(id::SCENE_CLEAR, &[], &[n as f32]));
                        true
                    }
                    "SelectButton" => {
                        if let Some(n) = scene {
                            self.selected = n;
                        }
                        true
                    }
                    "ClearAllButton" => {
                        for n in 0..96 {
                            out.push(msg(id::SCENE_CLEAR, &[], &[n as f32]));
                        }
                        true
                    }
                    "SnapshotToNextButton" => {
                        let doc = model.doc.children.iter().find(|c| c.class == "SceneManager");
                        let scenes = doc.map(dreist_engine::scene::SceneManager::from_node).unwrap_or_default();
                        if let Some(n) = scenes.scenes.iter().position(|s| !s.used) {
                            self.selected = n;
                            out.push(msg(id::SCENE_SNAPSHOT, &[], &[n as f32]));
                        }
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn key_names() {
        // Naturals padded with a space, as the original's key names.
        assert_eq!(super::key_name(0, 1), "C -2");
        assert_eq!(super::key_name(8, 1), "G#-2");
        assert_eq!(super::key_name(12, 1), "C -1");
        assert_eq!(super::key_name(60, 1), "C 3");
        assert_eq!(super::key_name(0, 2), "C -1");
    }
}
