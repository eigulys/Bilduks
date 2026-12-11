//! The undo / redo popup ([re:5d3e71]): "Undo - <name>" or "Redo - <name>"
//! centred in the window, a black rounded box (radius 5) with white text,
//! held 30 ticks, then faded by 0.035 a tick and removed. Steps without a
//! name show nothing. Renames are named "Rename <old> to <new>" (the
//! original's names are generic, such as "changed engine name").

use crate::*;

/// The overlay control's name and overload.
pub(crate) const UNDO_DISPLAY: &str = "UndoDisplay";
/// Ticks a second (the popup's timer).
const TICK_HZ: f32 = 30.0;
const HOLD_TICKS: f32 = 30.0;
const FADE_PER_TICK: f32 = 0.035;

/// The popup's overlay: drawn over everything, never hit.
pub(crate) fn overlay() -> Ctrl {
    Ctrl {
        class: "CtrlPanel".into(),
        name: UNDO_DISPLAY.into(),
        overload: UNDO_DISPLAY.into(),
        style: "InvisibleStyle".into(),
        zorder: 3001,
        visible: false,
        enabled: true,
        passive: true,
        ..Ctrl::default()
    }
}

/// The popup's opacity `secs` after it showed; `None` once it is gone.
pub(crate) fn alpha_at(secs: f32) -> Option<f32> {
    let a = 1.0 - (secs * TICK_HZ - HOLD_TICKS).max(0.0).floor() * FADE_PER_TICK;
    (a > 0.0).then_some(a)
}

/// Draw the popup filling `c` ([re:5d3e71] `Draw`).
pub(crate) fn draw(r: &dreist_gui::render::Renderer, p: &mut dreist_gui::paint::Painter, c: &Ctrl) -> bool {
    use dreist_gui::paint::RectF;
    let b = RectF::new(0.0, 0.0, c.rect.w as f32, c.rect.h as f32);
    p.fill_rounded(b, 5.0, [true; 4], dreist_gui::Colour::BLACK);
    let font = r.styles.font("ApplicationStyle");
    p.text(b, &c.text, dreist_gui::Colour::WHITE, &font, dreist_gui::style::HAlign::Center, dreist_gui::style::VAlign::Center);
    true
}

/// "Rename <old> to <new>" for the one name a committed text changed.
pub(crate) fn rename_label(before: &[String], after: &[String]) -> Option<String> {
    let mut changed = before.iter().zip(after).filter(|(a, b)| a != b);
    let (old, new) = changed.next()?;
    if changed.next().is_some() {
        return None;
    }
    Some(format!("Rename {old} to {new}"))
}

impl Editor {
    /// Every name a text box renames, as shown (a default when unnamed):
    /// engines, the current engine's pattern, pads and the selected pad's
    /// layers, scenes and auxes.
    pub(crate) fn shown_names(&self) -> Vec<String> {
        let m = &self.model;
        let e = m.engine;
        let or = |s: String, d: String| if s.trim().is_empty() { d } else { s };
        let mut v: Vec<String> = (0..model::ENGINES).map(|k| m.engine_name(k)).collect();
        let cur = m.current_pattern(e);
        v.push(or(m.pattern_name(e, cur), format!("Pattern {}", cur + 1)));
        v.extend((0..model::PADS).map(|p| m.pad_name(e, p).unwrap_or_else(|| format!("Pad {}", p + 1))));
        let pad = m.pad[e];
        v.extend((0..model::LAYERS).map(|l| m.layer_name(e, pad, l).unwrap_or_else(|| format!("Layer {}", l + 1))));
        v.extend((0..128).map(|s| or(m.scene_name(s), format!("Scene {}", s + 1))));
        for c in m.doc.children.iter().filter(|c| c.class == "GlobalAux") {
            v.push(or(c.attr("AuxName").unwrap_or("").to_string(), c.name.clone().unwrap_or_default()));
        }
        v
    }

    /// Show "Undo - <name>" (or Redo) for a step that has a name.
    pub(crate) fn show_undo_popup(&mut self, redo: bool, name: &str) {
        if name.is_empty() {
            return;
        }
        let text = format!("{} - {name}", if redo { "Redo" } else { "Undo" });
        let font = self.app.skin.styles.font("ApplicationStyle");
        let (tw, th) = self.app.fonts.measure(&font, &text);
        let win = self.app.root.rect;
        let (w, h) = (tw.ceil() as i32 + 30, th.ceil() as i32 + 15);
        let rect = dreist_gui::Rect::new((win.w - w) / 2, (win.h - h) / 2, w, h);
        self.hide_undo_popup();
        if let Some(o) = self.app.root.children.iter_mut().find(|c| c.name == UNDO_DISPLAY) {
            o.text = text;
            o.rect = rect;
            o.visible = true;
            o.set_attr("alpha", "1".into());
        }
        self.app.invalidate_rect(rect);
        self.undo_popup = Some(std::time::Instant::now());
    }

    fn hide_undo_popup(&mut self) {
        if let Some(o) = self.app.root.children.iter_mut().find(|c| c.name == UNDO_DISPLAY && c.visible) {
            o.visible = false;
            let r = o.rect;
            self.app.invalidate_rect(r);
        }
    }

    /// Per frame: fade the popup and take it away at zero.
    pub(crate) fn tick_undo_popup(&mut self) {
        let Some(t) = self.undo_popup else { return };
        match alpha_at(t.elapsed().as_secs_f32()) {
            Some(a) => {
                let mut dirty = None;
                if let Some(o) = self.app.root.children.iter_mut().find(|c| c.name == UNDO_DISPLAY) {
                    let s = format!("{a:.3}");
                    if o.attr("alpha") != Some(s.as_str()) {
                        o.set_attr("alpha", s);
                        dirty = Some(o.rect);
                    }
                }
                if let Some(r) = dirty {
                    self.app.invalidate_rect(r);
                }
            }
            None => {
                self.undo_popup = None;
                self.hide_undo_popup();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popup_holds_then_fades() {
        assert_eq!(alpha_at(0.0), Some(1.0));
        assert_eq!(alpha_at(0.99), Some(1.0), "held 30 ticks");
        assert!(alpha_at(1.5).is_some_and(|a| a < 1.0 && a > 0.0), "fading");
        assert_eq!(alpha_at(2.0), None, "gone after about 29 fading ticks");
    }

    #[test]
    fn renames_name_the_old_and_new_name() {
        let a = vec!["Engine 1".to_string(), "Pad 1".into()];
        let b = vec!["Drums".to_string(), "Pad 1".into()];
        assert_eq!(rename_label(&a, &b).as_deref(), Some("Rename Engine 1 to Drums"));
        assert_eq!(rename_label(&a, &a), None);
    }
}
