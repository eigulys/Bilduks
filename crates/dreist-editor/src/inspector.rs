//! Pad inspector ([re:8a338a]): pad header ([re:a94707]),
//! layer list ([re:ecfa09] rows in `LayerTable`) and the layer
//! panel ([re:c9e31a] with the wave display and `LayerParams.skin`).
//!
//! - [re:f38cd2]: vertical gradient
//!   colFill → colAltFill (at the middle) → colFill.
//! - [re:d2ec05]: centre line at α0.5, then per
//!   pixel column the min/max envelope in `colLine`.
//! - [re:335a01]: start/end markers as 2 px lines
//!   in colStartMarker/colEndMarker with a round handle (black centre).
//! - [re:e0ce2b]: body in colFill,
//!   header strip in colAltFill with the display name in colText.
//!
//! Knobs/sliders in `LayerParams` are named after the layer parameters
//! (`Cutoff`, `Resonance` and `PreDelayTime` alias `FilterCutoff`,
//! `FilterResonance`, `PreDelay`) and post `e_setLayerParameter` 0x66.

use std::cell::RefCell;
use std::path::PathBuf;

use dreist_engine::binding::id;
use dreist_engine::peaks::PeaksCache;
use dreist_formats::LayerParam;
use dreist_gui::app::{App, UiEvent};
use dreist_gui::paint::{Painter, RectF};
use dreist_gui::render::Renderer;
use dreist_gui::{Colour, Ctrl, Rect, Skin};

use crate::command::{Command, msg};
use crate::model::{LAYERS, Model};
use crate::{EditorError, err};

const WAVE_STYLE: &str = "WaveDisplayStyle";

/// The layer panel's transmod controls: the curve knobs and the A / D / H
/// / S / R sliders, which take the selected source's depth like the knobs
/// ([re:654080] [re:e0f4a6]).
fn is_transmod(c: &Ctrl) -> bool {
    matches!(c.class.as_str(), "CtrlTransmodKnob" | "CtrlTransmodSlider")
}

/// The layer settings behind the LayerParams toggles: Reverse
/// `IsReversed`, Phase `PhasePosition` < 0, Env Mode `EnvTracksPitch`,
/// LayerMode `SynthesisMode` = VintageSampler.
pub fn layer_toggle_state(node: Option<&dreist_formats::Node>, name: &str) -> Option<bool> {
    let truthy = |k: &str| node.is_some_and(|n| n.truthy(k));
    Some(match name {
        "Reverse" => truthy("IsReversed"),
        "Phase" => node.and_then(|n| n.f32("PhasePosition")).is_some_and(|v| v < 0.0),
        "EnvMode" => truthy("EnvTracksPitch"),
        "LayerMode" => node.and_then(|n| n.attr("SynthesisMode")).is_some_and(|v| v.trim() == "VintageSampler"),
        _ => return None,
    })
}

/// Which LayerParams controls are live for the selected layer.
/// As in the original's layer panel: the filter knobs and both filter
/// menus follow Filter Active (always live in MIDI learn), and the loop
/// knobs with Release / Alternate are live only in the Looping mode.
pub fn layer_enables(c: &mut Ctrl, model: &Model, learning: bool) {
    let e = model.engine;
    let (p, l) = (model.pad[e], model.layer[e]);
    let filter = learning || model.layer_param(e, p, l, LayerParam::FilterActive) >= 0.5;
    let mode = model.layer_node(e, p, l).and_then(|n| n.attr("PlaybackMode")).map(str::trim).map(dreist_dsp::voice::PlaybackMode::from_name);
    let looping = matches!(mode, Some(dreist_dsp::voice::PlaybackMode::Looping));
    fn walk(c: &mut Ctrl, filter: bool, looping: bool) {
        for k in &mut c.children {
            match k.name.as_str() {
                "Cutoff" | "Resonance" | "FilterDrive" | "FilterAlgorithm" | "FilterType" => k.enabled = filter,
                "SampleLoopStartPoint" | "SampleLoopEndPoint" | "XFadeLoopTime" | "XFadeLoopCurve" | "LoopInRelease" | "AltLoopMode" => k.enabled = looping,
                _ => {}
            }
            walk(k, filter, looping);
        }
    }
    walk(c, filter, looping);
}

pub fn param_for_control(name: &str) -> Option<LayerParam> {
    let n = match name {
        "Cutoff" => "FilterCutoff",
        "Resonance" => "FilterResonance",
        "PreDelayTime" => "PreDelay",
        n => n,
    };
    LayerParam::from_name(n)
}

impl Inspector {
    /// Show waveforms whose background decode finished: the zoom follows
    /// the new sample's length and the inspector repaints. True when it
    /// repainted.
    pub(crate) fn poll_waveforms(&mut self, app: &mut App, model: &Model) -> bool {
        if !self.peaks.get_mut().poll() {
            return false;
        }
        self.sync(app, model);
        if let Some(h) = self.host.clone() {
            let r = app.abs_rect(&h);
            app.invalidate_rect(r);
        }
        true
    }
}

impl crate::Editor {
    /// Per frame: repaint waveforms decoded in the background.
    pub fn poll_waveforms(&mut self) -> bool {
        self.end_cancelled_rename();
        self.tick_undo_popup();
        // Every frame: a slicer drag released without an event (nothing
        // changed on release) still extracts to the pads.
        if self.slicer.pending() && !self.app.pressing() {
            self.slicer.flush(&mut self.model, &mut self.outbox);
            self.sync();
        }
        self.inspector.poll_waveforms(&mut self.app, &self.model)
    }

    /// Decode waveforms off the UI thread from now on (a live window;
    /// it calls [`Self::poll_waveforms`] every frame).
    pub fn decode_waveforms_in_background(&self) {
        dreist_engine::peaks::decode_in_background();
    }
}

/// Marker frames of a layer: (frames, start, end, loop start, loop end,
/// looping).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaveMarkers {
    pub frames: u32,
    pub start: u32,
    pub end: u32,
    pub loop_start: u32,
    pub loop_end: u32,
    pub looping: bool,
}

/// The layer's [re:f79f64] (whole file when absent).
pub fn wave_markers(model: &Model, e: usize, p: usize, l: usize, frames: u32) -> WaveMarkers {
    let n = model.layer_node(e, p, l);
    let mk = |name: &str| n.and_then(|n| n.child("AudioFileMarkers", name)).map(|m| (m.u32("StartSample").unwrap_or(0), m.u32("EndSample").unwrap_or(frames)));
    let (start, end) = mk("StartEndMarkers").unwrap_or((0, frames));
    let (loop_start, loop_end) = mk("LoopMarkers").unwrap_or((start, end));
    let looping = n.and_then(|n| n.attr("PlaybackMode")).map(dreist_dsp::voice::PlaybackMode::canonical) == Some("Looping");
    WaveMarkers { frames, start: start.min(frames), end: end.min(frames), loop_start: loop_start.min(frames), loop_end: loop_end.min(frames), looping }
}

/// [re:808270] snapping: the nearest zero crossing within
/// `range` frames.
pub fn snap_zero(zeros: &[u32], f: u32, range: u32) -> u32 {
    let i = zeros.partition_point(|&z| z < f);
    let best = [i.checked_sub(1), Some(i)].into_iter().flatten().filter_map(|k| zeros.get(k)).min_by_key(|&&z| (z as i64 - f as i64).abs());
    match best {
        Some(&z) if (z as i64 - f as i64).unsigned_abs() < range as u64 => z,
        _ => f,
    }
}

/// [re:799c79]: the lines joining a big layer knob to the two small knobs
/// it belongs with, 2 px in light grey under the knobs. Tune: from its
/// rim at 120° and 60° (below, left and right) to the top of Octave and
/// Fine. Cutoff: from 35° below and 30° above its right side to the left
/// of Res and Drive, 20° above their centres.
fn draw_connectors(p: &mut Painter, c: &Ctrl) {
    // Centre and half size of a descendant, in the panel's coordinates.
    let at = |name: &str| -> Option<(f32, f32, f32, f32)> {
        let path = c.path_of(name)?;
        let (mut x, mut y, mut k) = (0, 0, c);
        for &i in &path {
            k = k.children.get(i)?;
            x += k.rect.x;
            y += k.rect.y;
        }
        let (rx, ry) = (k.rect.w as f32 / 2.0, k.rect.h as f32 / 2.0);
        Some((x as f32 + rx, y as f32 + ry, rx, ry))
    };
    let col = Colour::rgba(192, 192, 192, 255);
    let lines = if let Some((x, y, rx, ry)) = at("Cutoff") {
        let (Some(res), Some(drive)) = (at("Resonance"), at("FilterDrive")) else { return };
        let end = |(kx, ky, krx, kry): (f32, f32, f32, f32)| (kx - krx * 0.939_692_6, ky - kry * 0.342_020_4);
        [((x + rx * 0.819_152, y + ry * 0.573_576_5), end(res)), ((x + rx * 0.866_025_8, y - ry * 0.5), end(drive))]
    } else if let Some((x, y, rx, ry)) = at("CoarseTune") {
        let (Some(oct), Some(fine)) = (at("Octave"), at("FineTune")) else { return };
        let end = |(kx, ky, _, kry): (f32, f32, f32, f32)| (kx, ky - kry);
        [((x - rx * 0.5, y + ry * 0.866_025_4), end(oct)), ((x + rx * 0.5, y + ry * 0.866_025_4), end(fine))]
    } else {
        return;
    };
    for ((x0, y0), (x1, y1)) in lines {
        p.line(x0, y0, x1, y1, col, 2.0);
    }
}

pub struct Inspector {
    /// The [re:d46410] panel (the zoom bar's controls are searched under it).
    host: Option<Vec<usize>>,
    params: Option<Vec<usize>>,
    table: Option<Vec<usize>>,
    pad_header: Option<Vec<usize>>,
    peaks: RefCell<PeaksCache>,
    /// Marker drag: object 1 start, 2 end, 3 loop start, 4 loop end
    /// (the dragged object), and the markers when it started.
    drag: Option<(u8, WaveMarkers)>,
    /// Visible part of the file (start, length) as fractions.
    pub(crate) view: (f32, f32),
    /// Pad options panel ([re:fe83c5]).
    vsplit: crate::velsplit::VelSplit,
    /// Zoom slider drag (mode, last x).
    zoom_drag: Option<(u8, f32)>,
    /// Auto zoom mode (`AutoZoomGroup`, option `WaveDisplayZoomMode`).
    zoom_mode: i64,
    /// The layer and file the auto zoom last ran for.
    zoom_key: Option<(usize, usize, usize, PathBuf)>,
    /// Views zoomed by hand with the auto zoom off, per (engine, pad,
    /// layer) and the file shown ([re:1b1720]).
    zoom_memory: std::collections::HashMap<(usize, usize, usize), (PathBuf, (f32, f32))>,
    /// Envelope overlays (options `AmpEnvVisible` / `FreeEnvVisible`).
    env_visible: (bool, bool),
    /// Envelope handle drag: (Amp?, handle 0..7).
    env_drag: Option<(bool, usize)>,
    /// The selected layer's live loop start / end offsets ([re:9bdc60];
    /// None before the engine reported them).
    live_loop: Option<[f32; 2]>,
    /// The display span (frames) held while an envelope handle is dragged
    /// ([re:fe47ed]: set on the press, cleared on the release).
    span_freeze: Option<f32>,
    /// Timeline in Beats mode (option `PadEditWaveDisplayTimelineMode`).
    timeline_beats: bool,
    /// The timeline's Time / Beats menu is open on this control.
    timeline_menu: Option<Vec<usize>>,
}

impl Inspector {
    /// The app's menu closed without a pick (Escape, a click elsewhere):
    /// forget the menu kept open here, so a later pick in another menu is
    /// not taken for it.
    pub(crate) fn menu_dismissed(&mut self) {
        self.timeline_menu = None;
        self.vsplit.menu_dismissed();
    }
}

/// Visit the controls tagged `layerZoom` (the layer wave display's zoom bar).
fn walk_tagged(c: &mut Ctrl, f: &mut dyn FnMut(&mut Ctrl)) {
    for k in &mut c.children {
        if k.attr("layerZoom").is_some() {
            f(k);
        }
        walk_tagged(k, f);
    }
}

fn find_tagged<'a>(c: &'a Ctrl, name: &str) -> Option<&'a Ctrl> {
    c.children.iter().find_map(|k| if k.attr("layerZoom").is_some() && k.name == name { Some(k) } else { find_tagged(k, name) })
}

impl Inspector {
    pub fn build(skin: &mut Skin, root: &mut Ctrl) -> Result<Inspector, EditorError> {
        let Some(host) = root.find_mut("PadInspector") else {
            return Ok(Inspector {
                host: None,
                params: None,
                table: None,
                pad_header: None,
                peaks: RefCell::default(),
                drag: None,
                view: (0.0, 1.0),
                vsplit: Default::default(),
                zoom_drag: None,
                zoom_mode: 0,
                zoom_key: None,
                zoom_memory: Default::default(),
                env_visible: (true, true),
                env_drag: None,
                span_freeze: None,
                live_loop: None,
                timeline_beats: crate::timeline::beats_mode("PadEdit"),
                timeline_menu: None,
            });
        };
        skin.mount(host, "PadInspector.skin").map_err(err)?;
        if let Some(lp) = host.find_mut("LayerPanel") {
            if lp.children.is_empty() {
                skin.mount(lp, "LayerPanel.skin").map_err(err)?;
            }
        }
        if let Some(sc) = host.find_mut("ParamScroller") {
            let rel = skin.find("LayerParams.skin").unwrap_or_else(|| "Pad Editor/LayerParams.skin".into());
            let p = skin.load_skin(&rel).map_err(err)?;
            for mut c in p.children {
                let h = sc.rect.h.min(c.rect.h).max(c.rect.h.min(sc.rect.h));
                let w = c.rect.w;
                c.set_rect(Rect::new(0, 0, w, h));
                sc.children.push(c);
            }
            // [re:3c0f5e]: the parameter row scrolls sideways.
            sc.set_attr("scrollAxes", "h".into());
            dreist_gui::scroll::place(sc);
        }
        // The layer wave display's zoom bar (tagged so the slicer's
        // identically named controls are left alone).
        for n in ["WaveZoomSlider", "ZoomInButton", "ZoomOutButton", "AutoZoomGroup", "ShowAmpEnvButton", "ShowFreeEnvButton"] {
            if let Some(c) = host.find_mut(n) {
                c.set_attr("layerZoom", "true".into());
            }
        }
        if let Some(ps) = host.find_mut("PadSelButton") {
            skin.mount(ps, "PadSelectionButton.skin").map_err(err)?;
        }
        if let Some(t) = host.find_mut("LayerTable") {
            let rel = skin.find("LayerSelectionButton.skin").unwrap_or_else(|| "Pad Editor/LayerSelectionButton.skin".into());
            if let Some(row) = skin.load_skin(&rel).ok().and_then(|r| r.children.into_iter().next()) {
                let w = t.rect.w;
                for l in 0..LAYERS {
                    let mut r = row.clone();
                    r.overload = "LayerRow".into();
                    r.set_attr("layer", l.to_string());
                    let y = l as i32 * (row.rect.h + 1);
                    r.set_rect(Rect::new(0, y, w, row.rect.h));
                    // Keep the row where it is when the table is resized.
                    r.anchors[1].1 = y as f32;
                    if let Some(n) = r.find_mut("SampleName") {
                        n.passive = true;
                    }
                    t.children.push(r);
                }
            }
        }
        let vsplit = crate::velsplit::VelSplit::build(skin, root)?;
        Ok(Inspector {
            host: root.path_of("PadInspector"),
            params: root.path_of("LayerParams"),
            table: root.path_of("LayerTable"),
            pad_header: root.path_of("PadSelButton"),
            peaks: RefCell::default(),
            drag: None,
            view: (0.0, 1.0),
            vsplit,
            zoom_drag: None,
            zoom_mode: crate::options::Options::load().int("WaveDisplayZoomMode", 0),
            zoom_key: None,
            zoom_memory: Default::default(),
            env_visible: {
                let o = crate::options::Options::load();
                (o.bool("AmpEnvVisible", true), o.bool("FreeEnvVisible", true))
            },
            env_drag: None,
            span_freeze: None,
            live_loop: None,
            timeline_beats: crate::timeline::beats_mode("PadEdit"),
            timeline_menu: None,
        })
    }

    /// Cursor for the pointer over the layer wave display (a marker:
    /// [re:840c1e] → left / right when
    /// one is under it) or its zoom slider.
    pub fn hover_cursor(&self, app: &App, model: &Model, path: &[usize], overload: &str, x: f32, y: f32) -> Option<dreist_gui::cursor::Cursor> {
        use dreist_gui::cursor::Cursor;
        let (w, h) = app.ctrl(path).map(|c| (c.rect.w as f32, c.rect.h as f32))?;
        match overload {
            "WaveDisplayZoomSlider" if app.ctrl(path).is_some_and(|c| c.attr("layerZoom").is_some()) => {
                Some(if crate::zoomslider::over_edge(self.view, w, h, x, y) { Cursor::LeftRight } else { Cursor::Arrow })
            }
            "LayerWaveDisplay" => {
                let e = model.engine;
                let (p, l) = (model.pad[e], model.layer[e]);
                let (_, frames) = self.layer_frames(model)?;
                let m = wave_markers(model, e, p, l, frames);
                let span = self.span(model, frames, self.layer_rate(model)?);
                let (v0, vl) = self.view;
                let to_x = |f: u32| ((f as f32 / span) - v0) / vl * w;
                let mut cands = vec![m.start, m.end];
                if m.looping {
                    cands.extend([m.loop_start, m.loop_end]);
                }
                Some(if cands.into_iter().any(|f| (to_x(f) - x).abs() < 4.0) { Cursor::LeftRight } else { Cursor::Arrow })
            }
            _ => None,
        }
    }

    /// The wave display's tooltip at (x, y) ([re:583792]
    ///  [re:49ff99]): an envelope handle — "Amp Envelope " /
    /// "Free Envelope " and its stage ("Attack: 0.25 sec", "Decay: … sec,
    /// Sustain: 050%" when the sustain handle is hidden, curves "Attack
    /// Curve: +20%") — else the marker under the pointer.
    pub fn wave_tooltip(&self, app: &App, model: &Model, path: &[usize], x: f32, y: f32, hints: bool) -> Option<String> {
        let e = model.engine;
        let (p, l) = (model.pad[e], model.layer[e]);
        let c = app.ctrl(path)?;
        let w = c.rect.w as f32;
        let file = model.layer_sample(e, p, l)?;
        let mut cache = self.peaks.borrow_mut();
        let pk = cache.get(&file)?;
        let frames = pk.frames as u32;
        let (v0, vl) = self.view;
        let m = wave_markers(model, e, p, l, frames);
        let span = self.span(model, frames, pk.rate);
        let h = c.rect.h as f32 - crate::timeline::WAVE_TOP;
        let geo = EnvGeo { w, y0: crate::timeline::WAVE_TOP, h, v0, vl, span, rate: pk.rate, start: m.start, end: m.end };
        if let Some((amp, k)) = env_hit(model, e, p, l, self.env_visible, &geo, x, y) {
            let v = |i: usize| model.layer_param(e, p, l, env_param(amp, i));
            let secs = |i: usize, max: f32| v(i).powi(4) * max;
            let sus = (v(2) * 100.0) as i64;
            let mode = model.layer_node(e, p, l).and_then(|n| n.attr("PlaybackMode")).map_or("OneShot", dreist_dsp::voice::PlaybackMode::canonical).to_string();
            let (ay, ah) = geo.area(amp, self.env_visible)?;
            let sustain_shown = env_handles(model, e, p, l, amp, &mode, &geo, ay, ah).iter().any(|(i, _)| *i == 2);
            let curve = |i: usize| (v(i) * 200.0 - 100.0) as i64;
            // #200: what the hold does, while hovering with hints on.
            let hold_note = if app.dragging || !hints { "" } else { crate::tooltips::hold_note(&mode) };
            let stage = match k {
                0 => format!("Attack: {:.2} sec", secs(0, 10.0)),
                1 if !sustain_shown => format!("Decay: {:.2} sec, Sustain: {sus:03}%", secs(1, 10.0)),
                1 => format!("Decay: {:.2} sec", secs(1, 10.0)),
                2 => format!("Sustain: {sus:03}%"),
                3 if !sustain_shown => format!("Hold{}: {:.2} sec, Sustain: {sus:03}%", hold_note, secs(3, 60.0)),
                3 => format!("Hold{}: {:.2} sec", hold_note, secs(3, 60.0)),
                4 => format!("Release: {:.2} sec", secs(4, 15.0)),
                5 => format!("Attack Curve: {:+3}%", curve(5)),
                6 => format!("Decay Curve: {:+3}%", curve(6)),
                _ => format!("Release Curve: {:+3}%", curve(7)),
            };
            return Some(format!("{}{stage}", if amp { "Amp Envelope " } else { "Free Envelope " }));
        }
        let to_x = |f: u32| ((f as f32 / span) - v0) / vl * w;
        let mut cands = vec![(m.start, "Start marker"), (m.end, "End marker")];
        if m.looping {
            cands.extend([(m.loop_start, "Loop start marker"), (m.loop_end, "Loop end marker")]);
        }
        cands.into_iter().find(|(f, _)| (to_x(*f) - x).abs() < 4.0).map(|(_, n)| n.to_string())
    }

    /// Frames of the selected layer's sample (peaks cache).
    fn layer_frames(&self, model: &Model) -> Option<(PathBuf, u32)> {
        let e = model.engine;
        let file = model.layer_sample(e, model.pad[e], model.layer[e])?;
        let mut cache = self.peaks.borrow_mut();
        let frames = cache.get(&file)?.frames as u32;
        Some((file, frames))
    }

    /// Sample rate of the selected layer's sample (peaks cache).
    fn layer_rate(&self, model: &Model) -> Option<f32> {
        let e = model.engine;
        let file = model.layer_sample(e, model.pad[e], model.layer[e])?;
        let mut cache = self.peaks.borrow_mut();
        Some(cache.get(&file)?.rate)
    }

    /// The layer display's span in frames: the file, or longer to fit the
    /// shown envelopes ([re:fe47ed], [re:9e6001]). The view fractions and
    /// every time → x mapping of the display are fractions of it.
    fn span(&self, model: &Model, frames: u32, rate: f32) -> f32 {
        let e = model.engine;
        let (p, l) = (model.pad[e], model.layer[e]);
        let m = wave_markers(model, e, p, l, frames);
        display_span(frames, rate, m.start, m.end, &layer_env_times(model, e, p, l, self.env_visible), self.span_freeze).max(1.0)
    }

    /// Apply the auto zoom mode to the selected layer's markers (its
    /// fractions of the file, scaled to the display span).
    fn apply_auto_zoom(&mut self, model: &Model) {
        let e = model.engine;
        let (p, l) = (model.pad[e], model.layer[e]);
        let Some((_, frames)) = self.layer_frames(model) else { return };
        let span = self.layer_rate(model).map_or(frames as f32, |r| self.span(model, frames, r));
        let m = wave_markers(model, e, p, l, frames);
        if let Some(v) = crate::zoomslider::auto_zoom(self.zoom_mode, frames, m.start, m.end) {
            self.view = scale_view(v, frames as f32 / span.max(1.0));
        }
    }

    /// [re:1b1720]: a view zoomed by hand with the auto zoom off is kept
    /// for the selected layer.
    fn remember_view(&mut self) {
        if self.zoom_mode == 0 {
            if let Some((e, p, l, f)) = &self.zoom_key {
                self.zoom_memory.insert((*e, *p, *l), (f.clone(), self.view));
            }
        }
    }

    /// SP / EP / LS / LE (the toolbar names PS / PE / LS / LE):
    /// hidden, shown only in MIDI learn mode ([re:7fd1e4]
    /// [re:cca449]) as learn targets for the markers.
    pub fn learn_buttons(&self, app: &mut App, model: &Model, learning: bool) {
        let Some(c) = self.params.as_ref().and_then(|p| app.ctrl_mut(p)) else { return };
        layer_enables(c, model, learning);
        fn walk(c: &mut Ctrl, on: bool) {
            for k in &mut c.children {
                if matches!(k.name.as_str(), "PS" | "PE" | "LS" | "LE") && k.class == "CtrlButton" {
                    k.visible = on;
                    k.enabled = on;
                }
                walk(k, on);
            }
        }
        walk(c, learning);
    }

    /// The marker message a learn press on SP / EP / LS / LE binds
    /// ([re:ad8531]: 0x7a..0x7d "Play Start", "Play End",
    /// "Loop Start", "Loop End").
    pub fn marker_learn(&self, app: &App, path: &[usize]) -> Option<(u32, &'static str)> {
        if !self.params.as_ref().is_some_and(|p| path.starts_with(p)) {
            return None;
        }
        use dreist_engine::binding::id;
        match app.ctrl(path)?.name.as_str() {
            "PS" => Some((id::SET_LAYER_START_SAMPLE01, "Play Start")),
            "PE" => Some((id::SET_LAYER_END_SAMPLE01, "Play End")),
            "LS" => Some((id::SET_LAYER_LOOP_START_SAMPLE01, "Loop Start")),
            "LE" => Some((id::SET_LAYER_LOOP_END_SAMPLE01, "Loop End")),
            _ => None,
        }
    }

    /// [re:c4583c]: the layer panel's transmod knobs and sliders show the
    /// selected layer's live values (−1, nothing played yet, as 0). Returns
    /// the controls whose mark moved.
    pub fn live_marks(&mut self, app: &mut App, model: &Model, live: &dreist_engine::livemod::LiveSnapshot) -> Vec<Vec<usize>> {
        let e = model.engine;
        let Some(pp) = self.params.clone() else { return Vec::new() };
        if live.view.engine != e || live.view.pad != model.pad[e] {
            return Vec::new();
        }
        let Some(vals) = live.layers.get(model.layer[e]) else { return Vec::new() };
        let mut out = crate::model::mark_under(app, &pp, &mut |c| param_for_control(&c.name).and_then(|p| vals.get(p as usize)).map(|v| (*v, false)));
        // [re:9bdc60]: the loop offset bars follow the live offsets.
        let lp = [vals[LayerParam::SampleLoopStartPoint as usize], vals[LayerParam::SampleLoopEndPoint as usize]];
        let lp = lp.iter().all(|v| *v >= 0.0).then_some(lp);
        let moved = match (lp, self.live_loop) {
            (Some(a), Some(b)) => a.iter().zip(&b).any(|(x, y)| (x - y).abs() >= 1e-6),
            (a, b) => a.is_some() != b.is_some(),
        };
        if moved {
            self.live_loop = lp;
            if let Some(w) = self.host.as_ref().and_then(|h| app.ctrl(h).and_then(|c| c.path_of("WaveDisplay")).map(|p| [h.clone(), p].concat())) {
                out.push(w);
            }
        }
        out
    }

    pub fn sync(&mut self, app: &mut App, model: &Model) {
        self.vsplit.sync(app, model);
        // [re:87b7a3]: a new layer / file gets the auto zoom
        // (or the whole file when the mode is off).
        {
            let e = model.engine;
            let key = self.layer_frames(model).map(|(f, _)| (e, model.pad[e], model.layer[e], f));
            if key != self.zoom_key {
                self.zoom_key = key;
                self.view = (0.0, 1.0);
                self.apply_auto_zoom(model);
                // [re:a29974]: with the auto zoom off the layer's own view
                // comes back; a new sample in the pad or layer starts from
                // the whole file again ([re:4de987]).
                if let Some((e, p, l, f)) = self.zoom_key.as_ref().filter(|_| self.zoom_mode == 0) {
                    if let Some((_, v)) = self.zoom_memory.get(&(*e, *p, *l)).filter(|(mf, _)| mf == f) {
                        self.view = *v;
                    }
                }
            }
        }
        // Zoom bar states: the mode group, and Zoom in only while the
        // thumb is wider than 20 px.
        let mode = self.zoom_mode;
        let view = self.view;
        let env = self.env_visible;
        if let Some(host) = self.host.as_ref().and_then(|h| app.ctrl_mut(h)) {
            let w = find_tagged(host, "WaveZoomSlider").map(|c| c.rect.w as f32);
            walk_tagged(host, &mut |c: &mut Ctrl| match c.name.as_str() {
                "ShowAmpEnvButton" => c.on = env.0,
                "ShowFreeEnvButton" => c.on = env.1,
                "AutoZoomGroup" => {
                    for (i, b) in c.children.iter_mut().enumerate() {
                        b.on = i as i64 == mode;
                    }
                }
                "ZoomInButton" => {
                    if let Some(w) = w {
                        c.enabled = view.1 * w > 20.0;
                    }
                }
                _ => {}
            });
        }
        let e = model.engine;
        let p = model.pad[e];
        let l = model.layer[e];
        if let Some(pp) = &self.params {
            if let Some(c) = app.ctrl_mut(pp) {
                let source = model.source;
                let src = dreist_formats::TransmodSource::ALL.get(source).copied().unwrap_or(dreist_formats::TransmodSource::ActualParameter);
                let node = model.layer_node(e, p, l);
                let polar = crate::model::source_bipolar(model, source);
                fn walk(c: &mut Ctrl, f: &dyn Fn(&mut Ctrl)) {
                    for k in &mut c.children {
                        f(k);
                        walk(k, f);
                    }
                }
                walk(c, &|k: &mut Ctrl| {
                    // [re:ca7824] toggles
                    // (states from the layer settings).
                    if k.class == "CtrlButton" {
                        if let Some(on) = layer_toggle_state(node, &k.name) {
                            k.on = on;
                            return;
                        }
                    }
                    let Some(par) = param_for_control(&k.name) else { return };
                    let base = model.layer_param(e, p, l, par);
                    match k.class.as_str() {
                        "CtrlTransmodKnob" | "CtrlTransmodSlider" => {
                            crate::model::mark_modulation(k, crate::model::modulation_mask(node, par.name()) != 0, polar);
                            let depth = src.attr(par.name()).and_then(|a| node.and_then(|n| n.f32(&a))).unwrap_or(0.0);
                            crate::model::bind_knob(k, source, base, depth);
                        }
                        "CtrlKnob" | "CtrlSlider" => k.value = base,
                        "CtrlButton" => k.on = base >= 0.5,
                        _ => {}
                    }
                });
            }
        }
        if let Some(hp) = &self.pad_header {
            let name = model.pad_name(e, p).unwrap_or_else(|| format!("Pad {}", p + 1));
            let (m, s) = (model.pad_mute(e, p), model.pad_solo(e, p));
            if let Some(h) = app.ctrl_mut(hp) {
                for c in h.children.iter_mut().flat_map(|c| c.children.iter_mut()) {
                    match c.name.as_str() {
                        "PadName" => c.text = name.clone(),
                        "Mute" => c.on = m,
                        "Solo" => c.on = s,
                        "AllPads" => c.on = model.all_pads,
                        "AllLayers" => c.on = model.all_layers,
                        _ => {}
                    }
                }
            }
        }
        if let Some(tp) = &self.table {
            let (_, lmask) = crate::multipad::layer_selection(model, e, p);
            let _ = l;
            let rows: Vec<(bool, String, bool, bool)> = (0..LAYERS)
                .map(|li| {
                    let f = model.layer(e, p, li);
                    (f.valid, if f.valid { model.layer_name(e, p, li).unwrap_or_default() } else { String::new() }, f.mute, f.solo)
                })
                .collect();
            if let Some(t) = app.ctrl_mut(tp) {
                for r in &mut t.children {
                    let Some(li) = r.attr("layer").and_then(|v| v.parse::<usize>().ok()) else { continue };
                    let (valid, name, m, s) = &rows[li.min(LAYERS - 1)];
                    let selected = lmask & (1u8 << li.min(7)) != 0;
                    r.set_attr("selected", selected.to_string());
                    for c in &mut r.children {
                        match c.name.as_str() {
                            "SampleName" => {
                                c.text = if name.is_empty() { c.attr("placeholder").unwrap_or("").to_string() } else { name.clone() };
                                // Light on the dark table, dark on the selected
                                // row; an empty slot's placeholder is dimmer.
                                c.style = if selected {
                                    "DarkTextInvisibleEditBoxStyle"
                                } else if *valid {
                                    "LightTextInvisibleEditBoxStyle"
                                } else {
                                    "EmptyLayerTextStyle"
                                }
                                .into();
                            }
                            "Mute" => {
                                c.on = *m;
                                c.visible = *valid;
                            }
                            "Solo" => {
                                c.on = *s;
                                c.visible = *valid;
                            }
                            "VUMeter" => c.visible = *valid,
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    pub fn handle(&mut self, app: &mut App, model: &mut Model, ev: &UiEvent, out: &mut Vec<Command>) -> bool {
        if self.vsplit.handle(app, model, ev, out) {
            return true;
        }
        let e = model.engine;
        let p = model.pad[e];
        let l = model.layer[e];
        let idx = [e as i32, p as i32, l as i32];
        match ev {
            UiEvent::Mouse { path, overload, kind, x, .. } if overload == "LayerWaveDisplay" => {
                let Some(w) = app.ctrl(path).map(|c| c.rect.w as f32) else { return false };
                let Some(file) = model.layer_sample(e, p, l) else { return false };
                let mut cache = self.peaks.borrow_mut();
                let Some(pk) = cache.get(&file) else { return false };
                let frames = pk.frames as u32;
                let rate = pk.rate;
                let span = self.span(model, frames, rate);
                let (v0, vl) = self.view;
                let to_frame = |x: f32| ((((x / w.max(1.0)) * vl + v0).max(0.0) * span) as u32).min(frames.saturating_sub(1));
                let to_x = |f: u32| ((f as f32 / span) - v0) / vl * w;
                // Envelope handles ([re:b4faea],
                // [re:86bd9d]) come first.
                let h = app.ctrl(path).map(|c| c.rect.h as f32).unwrap_or(0.0) - crate::timeline::WAVE_TOP;
                let geo = EnvGeo { w, y0: crate::timeline::WAVE_TOP, h, v0, vl, span, rate: pk.rate, start: wave_markers(model, e, p, l, frames).start, end: wave_markers(model, e, p, l, frames).end };
                let y = match ev {
                    UiEvent::Mouse { y, .. } => *y,
                    _ => 0.0,
                };
                // [re:f61cab]: on the timeline
                // strip, the Time / Beats check items.
                if *kind == dreist_gui::app::MouseKind::RightDown && y < crate::timeline::STRIP {
                    let items = ["Time", "Beats"].iter().enumerate().map(|(i, t)| if (i == 1) == self.timeline_beats { format!("✓ {t}") } else { t.to_string() }).collect();
                    let path = path.clone();
                    drop(cache);
                    app.open_menu(&path, items, None);
                    self.timeline_menu = Some(path);
                    return true;
                }
                match kind {
                    dreist_gui::app::MouseKind::Down => {
                        if let Some(hit) = env_hit(model, e, p, l, self.env_visible, &geo, *x, y) {
                            self.env_drag = Some(hit);
                            // [re:fe47ed]: the span holds until the release
                            // (it grows with the envelopes, never shrinks).
                            // It starts at the span shown, so the press
                            // leaves the display where it is.
                            self.span_freeze = Some(span);
                            return true;
                        }
                    }
                    dreist_gui::app::MouseKind::Drag if self.env_drag.is_some() => {
                        let (amp, handle) = self.env_drag.unwrap();
                        for (param, v) in env_drag_values(model, e, p, l, amp, handle, self.env_visible, &geo, *x, y, app.mods.shift) {
                            out.push(msg(id::SET_LAYER_PARAMETER, &idx, &[param as f32, v, 0.0]));
                        }
                        return true;
                    }
                    dreist_gui::app::MouseKind::Up if self.env_drag.is_some() => {
                        self.env_drag = None;
                        self.span_freeze = None;
                        return true;
                    }
                    _ => {}
                }
                match kind {
                    dreist_gui::app::MouseKind::Down => {
                        // The dragged object: a marker within 4 px.
                        let m = wave_markers(model, e, p, l, frames);
                        let mut cands = vec![(1u8, m.start), (2, m.end)];
                        if m.looping {
                            cands.push((3, m.loop_start));
                            cands.push((4, m.loop_end));
                        }
                        let hit = cands.into_iter().map(|(o, f)| (o, (to_x(f) - x).abs())).filter(|(_, d)| *d < 4.0).min_by(|a, b| a.1.total_cmp(&b.1));
                        self.drag = hit.map(|(o, _)| (o, m));
                        self.drag.is_some()
                    }
                    dreist_gui::app::MouseKind::Drag => {
                        let Some((obj, m0)) = self.drag else { return false };
                        let mut f = to_frame(*x);
                        // Snap to a zero crossing within 20 px unless shift.
                        if !app.mods.shift {
                            let range = to_frame(20.0).saturating_sub(to_frame(0.0)).max(1);
                            f = snap_zero(&pk.zeros, f, range);
                        }
                        let kinds = [id::SET_LAYER_START_SAMPLE, id::SET_LAYER_END_SAMPLE, id::SET_LAYER_LOOP_START_SAMPLE, id::SET_LAYER_LOOP_END_SAMPLE];
                        let orig = [m0.start, m0.end, m0.loop_start, m0.loop_end];
                        let k = (obj - 1) as usize;
                        out.push(msg(kinds[k], &idx, &[f as f32]));
                        // Dragged past the display's edge: the view widens to
                        // the marker at once (the original waits for the
                        // release's auto zoom).
                        let at = f as f32 / span;
                        if at < v0 || at > v0 + vl {
                            self.view = widen_view(self.view, at);
                            if let (0, Some((e, p, l, f))) = (self.zoom_mode, &self.zoom_key) {
                                self.zoom_memory.insert((*e, *p, *l), (f.clone(), self.view));
                            }
                        }
                        // Alt moves the pair together (start/end, loop start/end).
                        if app.mods.alt {
                            let other = k ^ 1;
                            let moved = (orig[other] as i64 + f as i64 - orig[k] as i64).clamp(0, frames as i64 - 1) as u32;
                            out.push(msg(kinds[other], &idx, &[moved as f32]));
                        }
                        true
                    }
                    // Release [re:9718db]: the auto zoom follows the markers.
                    dreist_gui::app::MouseKind::Up => {
                        let was = self.drag.take().is_some();
                        if was {
                            let m = wave_markers(model, e, p, l, frames);
                            if let Some(v) = crate::zoomslider::auto_zoom(self.zoom_mode, frames, m.start, m.end) {
                                self.view = scale_view(v, frames as f32 / span);
                            }
                        }
                        was
                    }
                    dreist_gui::app::MouseKind::RightDown => false,
                }
            }
            UiEvent::MenuSelected { anchor, index, .. } if self.timeline_menu.as_ref() == Some(anchor) => {
                self.timeline_menu = None;
                self.timeline_beats = *index == 1;
                crate::timeline::save_mode("PadEdit", self.timeline_beats);
                true
            }
            // [re:7197ba]: ZoomIn ×2 / ×0.5 about the
            // sample under the mouse (its fraction of the file).
            UiEvent::Wheel { path, overload, dy, .. } if overload == "LayerWaveDisplay" => {
                let Some(w) = app.ctrl(path).map(|c| c.rect.w as f32) else { return false };
                let Some((_, frames)) = self.layer_frames(model) else { return false };
                let frames = self.layer_rate(model).map_or(frames, |r| self.span(model, frames, r) as u32);
                let mx = (app.mouse_pos().0 - app.origin(path).0 as f32) / w.max(1.0);
                let at = (self.view.0 + mx * self.view.1).clamp(0.0, 1.0);
                let tw = find_tagged(&app.root, "WaveZoomSlider").map(|c| c.rect.w as f32).unwrap_or(w);
                self.view = crate::zoomslider::zoom_in(self.view, if *dy > 0.0 { 2.0 } else { 0.5 }, at, tw, frames);
                self.remember_view();
                true
            }
            // Zoom bar (zoom in by 2 / 0.5 around 0.5).
            UiEvent::Clicked { path, name, .. } if (name == "ZoomInButton" || name == "ZoomOutButton") && app.ctrl(path).is_some_and(|c| c.attr("layerZoom").is_some()) => {
                let Some((_, frames)) = self.layer_frames(model) else { return true };
                let frames = self.layer_rate(model).map_or(frames, |r| self.span(model, frames, r) as u32);
                let tw = find_tagged(&app.root, "WaveZoomSlider").map(|c| c.rect.w as f32).unwrap_or(1.0);
                self.view = crate::zoomslider::zoom_in(self.view, if name == "ZoomInButton" { 2.0 } else { 0.5 }, 0.5, tw, frames);
                self.remember_view();
                true
            }
            // A / F: [re:682bc8] reads `AmpEnvVisible` /
            // `FreeEnvVisible` (default on).
            UiEvent::Clicked { path, name, on, .. } if (name == "ShowAmpEnvButton" || name == "ShowFreeEnvButton") && app.ctrl(path).is_some_and(|c| c.attr("layerZoom").is_some()) => {
                let key = if name == "ShowAmpEnvButton" { "AmpEnvVisible" } else { "FreeEnvVisible" };
                if name == "ShowAmpEnvButton" {
                    self.env_visible.0 = *on
                } else {
                    self.env_visible.1 = *on
                }
                let mut o = crate::options::Options::load();
                o.set(key, *on);
                o.save();
                true
            }
            // Zoom mode buttons: store the mode and apply it.
            UiEvent::Clicked { path, .. } if path.len() > 1 && app.ctrl(&path[..path.len() - 1]).is_some_and(|c| c.name == "AutoZoomGroup" && c.attr("layerZoom").is_some()) => {
                self.zoom_mode = path[path.len() - 1] as i64;
                let mut o = crate::options::Options::load();
                o.set("WaveDisplayZoomMode", self.zoom_mode);
                o.save();
                self.apply_auto_zoom(model);
                true
            }
            UiEvent::Mouse { path, overload, kind, x, y } if overload == "WaveDisplayZoomSlider" && app.ctrl(path).is_some_and(|c| c.attr("layerZoom").is_some()) => {
                let Some((tw, h)) = app.ctrl(path).map(|c| (c.rect.w as f32, c.rect.h as f32)) else { return false };
                let min = self.layer_frames(model).map(|(_, n)| (64.0 / self.layer_rate(model).map_or(n as f32, |r| self.span(model, n, r)).max(1.0)).min(1.0)).unwrap_or(1.0);
                match kind {
                    dreist_gui::app::MouseKind::Down => {
                        self.zoom_drag = crate::zoomslider::hit(self.view, tw, h, *x, *y).map(|m| (m, *x));
                        self.zoom_drag.is_some()
                    }
                    dreist_gui::app::MouseKind::Drag => {
                        let Some((mode, last)) = self.zoom_drag else { return false };
                        self.view = crate::zoomslider::drag(self.view, tw, mode, last, *x, min);
                        self.zoom_drag = Some((mode, *x));
                        self.remember_view();
                        true
                    }
                    dreist_gui::app::MouseKind::Up => self.zoom_drag.take().is_some(),
                    dreist_gui::app::MouseKind::RightDown => false,
                }
            }
            // Double click [re:009295]: the whole file.
            UiEvent::DoubleClicked { path, .. } if app.ctrl(path).is_some_and(|c| c.overload == "WaveDisplayZoomSlider" && c.attr("layerZoom").is_some()) => {
                self.view = (0.0, 1.0);
                self.remember_view();
                true
            }
            // Wheel [re:207f1c]: the thumb moves 5 px.
            UiEvent::Wheel { path, overload, dy, .. } if overload == "WaveDisplayZoomSlider" && app.ctrl(path).is_some_and(|c| c.attr("layerZoom").is_some()) => {
                let Some(tw) = app.ctrl(path).map(|c| c.rect.w as f32) else { return false };
                self.view = crate::zoomslider::clamp((self.view.0 + (if *dy > 0.0 { 5.0 } else { -5.0 }) / tw.max(1.0), self.view.1));
                self.remember_view();
                true
            }
            UiEvent::ValueChanged { path, name, value, .. } => {
                let Some(pp) = &self.params else { return false };
                if !path.starts_with(pp) {
                    return false;
                }
                let Some(par) = param_for_control(name) else { return false };
                let is_tm = app.ctrl(path).is_some_and(is_transmod);
                for (src, v) in crate::model::knob_edits(app.ctrl(path), if is_tm { model.source } else { 0 }, *value) {
                    out.push(msg(id::SET_LAYER_PARAMETER, &idx, &[par as u8 as f32, v, src as f32]));
                }
                true
            }
            UiEvent::Mouse { path, overload, kind: dreist_gui::app::MouseKind::Down, .. } if overload == "LayerRow" => {
                let Some(li) = app.ctrl(path).and_then(|r| r.attr("layer")).and_then(|v| v.parse::<usize>().ok()) else { return false };
                let (cmd, shift) = (app.mods.cmd, app.mods.shift);
                out.push(crate::multipad::select_layer(model, e, li, cmd, shift));
                true
            }
            UiEvent::Clicked { path, name, on, .. } => {
                if let Some(tp) = &self.table {
                    if path.starts_with(tp) && path.len() > tp.len() + 1 {
                        let Some(li) = app.ctrl(&path[..tp.len() + 1]).and_then(|r| r.attr("layer")).and_then(|v| v.parse::<i32>().ok()) else { return false };
                        let kind = match name.as_str() {
                            "Mute" => id::SET_LAYER_MUTE,
                            "Solo" => id::SET_LAYER_SOLO,
                            _ => return false,
                        };
                        out.push(msg(kind, &[e as i32, p as i32, li], &[*on as i32 as f32]));
                        return true;
                    }
                }
                if let Some(hp) = &self.pad_header {
                    if path.starts_with(hp) && matches!(name.as_str(), "AllPads" | "AllLayers") {
                        // [re:281f54]: `e_setModifiers`
                        // 0x26 [all layers, all pads, false].
                        if name == "AllPads" {
                            model.all_pads = *on;
                        } else {
                            model.all_layers = *on;
                        }
                        out.push(msg(id::SET_MODIFIERS, &[], &[model.all_layers as i32 as f32, model.all_pads as i32 as f32, 0.0]));
                        return true;
                    }
                    if path.starts_with(hp) {
                        let kind = match name.as_str() {
                            "Mute" => id::MUTE_PAD,
                            "Solo" => id::SOLO_PAD,
                            _ => return false,
                        };
                        out.push(msg(kind, &[e as i32, p as i32], &[*on as i32 as f32]));
                        return true;
                    }
                }
                if let Some(pp) = &self.params {
                    if path.starts_with(pp) {
                        // Reverse 0x6e, Phase 0x6f, Env Mode 0x70 (bool) and
                        // Vintage / LayerMode 0x6b (the state as an int).
                        let kind = match name.as_str() {
                            "Reverse" => Some(id::SET_LAYER_REVERSE_STATUS),
                            "Phase" => Some(id::SET_LAYER_PHASE_POSITION),
                            "EnvMode" => Some(id::SET_LAYER_ENVELOPE_TRACKING),
                            "LayerMode" => Some(id::SET_LAYER_SYNTHESIS_MODE),
                            _ => None,
                        };
                        if let Some(kind) = kind {
                            out.push(msg(kind, &idx, &[*on as i32 as f32]));
                            return true;
                        }
                        // Toggles only: the Algorithm and Type popups set
                        // their parameter from the menu pick.
                        if let Some(par) = param_for_control(name).filter(|_| app.ctrl(path).is_some_and(|c| c.class == "CtrlButton")) {
                            out.push(msg(id::SET_LAYER_PARAMETER, &idx, &[par as u8 as f32, if *on { 1.0 } else { 0.0 }, 0.0]));
                            return true;
                        }
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// The transmod sources (bit per source 1..=28) modulating the layer
    /// parameter of the knob at `path` (the parameter's modulation bit
    /// field), None off the layer knobs.
    pub fn modulation_mask(&self, app: &App, model: &Model, path: &[usize]) -> Option<u32> {
        if !self.params.as_ref().is_some_and(|pp| path.starts_with(pp)) {
            // [re:fe83c5]: v2a ([re:fadd5a]).
            let e = model.engine;
            return self
                .vsplit
                .reset_value(path, app.ctrl(path).map(|c| c.name.as_str()).unwrap_or(""))
                .map(|_| crate::model::modulation_mask(model.pad_node(e, model.pad[e]), dreist_formats::PadParam::V2A.name()));
        }
        let c = app.ctrl(path)?;
        if !is_transmod(c) {
            return None;
        }
        let par = param_for_control(&c.name)?;
        let e = model.engine;
        Some(crate::model::modulation_mask(model.layer_node(e, model.pad[e], model.layer[e]), par.name()))
    }

    /// The layer parameter of the layer panel control at `path`.
    pub fn layer_param_at(&self, path: &[usize], name: &str) -> Option<LayerParam> {
        self.params.as_ref().filter(|pp| path.starts_with(pp)).and_then(|_| param_for_control(name))
    }

    /// The velocity split editor's tooltip.
    pub fn vsplit_tooltip(&self, model: &Model, c: &Ctrl) -> Option<String> {
        self.vsplit.tooltip(model, c)
    }

    /// Whether `path` is the velocity split's v2a knob.
    pub fn is_v2a(&self, path: &[usize], name: &str) -> bool {
        self.vsplit.reset_value(path, name).is_some()
    }

    /// The conversion of a layer knob's typed edit.
    pub fn edit_curve(&self, path: &[usize], name: &str) -> Option<dreist_formats::params::Curve> {
        if self.params.as_ref().is_some_and(|pp| path.starts_with(pp)) {
            return param_for_control(name).map(|p| p.curve());
        }
        self.vsplit.reset_value(path, name).map(|_| dreist_formats::PadParam::V2A.curve())
    }

    /// [re:efb170] "Remove all modulation from this control"
    /// ([re:bed354]): 0x68 per source; port: the parameter's depth 0 for
    /// sources 1..=28.
    pub fn remove_modulation(&self, app: &App, model: &Model, path: &[usize]) -> Vec<Command> {
        if !self.params.as_ref().is_some_and(|pp| path.starts_with(pp)) || !app.ctrl(path).is_some_and(is_transmod) {
            return Vec::new();
        }
        let Some(par) = app.ctrl(path).and_then(|c| param_for_control(&c.name)) else { return Vec::new() };
        let e = model.engine;
        let idx = [e as i32, model.pad[e] as i32, model.layer[e] as i32];
        (1..=28).map(|s| msg(id::SET_LAYER_PARAMETER, &idx, &[par as u8 as f32, 0.0, s as f32])).collect()
    }

    /// A knob double click's reset value ([re:ed3c05]
    /// [re:f0ac00]: [re:6b28ff], the base
    /// value whatever transmod source is shown; the velocity split's v2a).
    pub fn reset_value(&self, path: &[usize], name: &str) -> Option<f32> {
        if self.params.as_ref().is_some_and(|pp| path.starts_with(pp)) {
            // Hold's −1 ("off") is 0 on the knob.
            return param_for_control(name).map(|p| p.default_value().max(0.0));
        }
        self.vsplit.reset_value(path, name)
    }

    pub fn draw(&self, model: &Model, r: &Renderer, p: &mut Painter, c: &Ctrl) -> bool {
        if self.vsplit.draw(model, r, p, c) {
            return true;
        }
        match c.overload.as_str() {
            "LayerWaveDisplay" => {
                self.draw_wave(model, r, p, c);
                true
            }
            "WaveDisplayZoomSlider" if c.attr("layerZoom").is_some() => {
                let e = model.engine;
                let mut cache = self.peaks.borrow_mut();
                let overview = model.layer_sample(e, model.pad[e], model.layer[e]).and_then(|f| cache.get(&f)).map_or(&[][..], |pk| pk.left());
                crate::zoomslider::draw(p, r.styles, "WaveDisplayZoomSliderStyle", c.rect.w as f32, c.rect.h as f32, self.view, overview);
                true
            }
            "LayerDrawPanel" => {
                draw_connectors(p, c);
                true
            }
            "LayerRow" => {
                if c.attr("selected") == Some("true") {
                    let col = r.styles.colour("InspectorTableStyle", "colRowSelection", Colour::WHITE);
                    p.fill_rect(RectF::new(0.0, 0.0, c.rect.w as f32, c.rect.h as f32), col);
                }
                true
            }
            _ => false,
        }
    }

    fn draw_wave(&self, model: &Model, r: &Renderer, p: &mut Painter, c: &Ctrl) {
        let s = r.styles;
        let (w, h) = (c.rect.w as f32, c.rect.h as f32);
        let purple = Colour::rgba(128, 0, 128, 255);
        let top = s.colour(WAVE_STYLE, "colFill", purple);
        let mid = s.colour(WAVE_STYLE, "colAltFill", purple);
        // Vertical gradient top → middle → bottom, drawn as bands.
        let bands = (h as usize).max(1);
        for i in 0..bands {
            let t = i as f32 / (bands - 1).max(1) as f32;
            let k = 1.0 - (t - 0.5).abs() * 2.0;
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
            p.fill_rect(RectF::new(0.0, i as f32, w, 1.0), Colour::rgba(mix(top.r, mid.r), mix(top.g, mid.g), mix(top.b, mid.b), 255));
        }
        let e = model.engine;
        let (pad, l) = (model.pad[e], model.layer[e]);
        if let Some(sm) = &model.sampling {
            draw_sampling(sm, r, p, w, h);
            return;
        }
        // Areas [re:d9085e]: timeline 0..15, marker strip
        // 15..30, the waveform below.
        let (wy, full_h) = (crate::timeline::WAVE_TOP, h);
        let h = (full_h - wy).max(1.0);
        let centre = s.colour(WAVE_STYLE, "colCenterLine", purple);
        let centre_line = |p: &mut Painter, y: f32, lh: f32| p.line(0.0, y + (lh / 2.0).floor() + 0.5, w, y + (lh / 2.0).floor() + 0.5, centre.with_alpha(0.5), 1.0);
        let Some(path) = model.layer_sample(e, pad, l) else {
            centre_line(p, wy, h);
            p.fill_rect(RectF::new(0.0, 0.0, w, wy), s.colour(WAVE_STYLE, "colTimelineBackground", purple));
            return;
        };
        let mut cache = self.peaks.borrow_mut();
        let Some(pk) = cache.get(&path) else {
            centre_line(p, wy, h);
            return;
        };
        // One lane per channel, left above right, each the waveform height
        // over the channel count (integer division, no gap; [re:3ce5a0],
        // [re:3ce420], [re:36cf20]).
        let lanes = pk.channels.len().max(1);
        let lane_h = if lanes > 1 { ((h as i32) / lanes as i32) as f32 } else { h };
        for k in 0..lanes {
            centre_line(p, wy + k as f32 * lane_h, lane_h);
        }
        let line = s.colour(WAVE_STYLE, "colLine", purple);
        let disabled = s.colour(WAVE_STYLE, "colLineDisabled", line);
        let looping_col = s.colour(WAVE_STYLE, "colLineLooping", line);
        let m = wave_markers(model, e, pad, l, pk.frames as u32);
        // [re:fe47ed]: the display spans the file, or longer to fit the
        // shown envelopes, the waveform then ending before the right edge.
        let span = self.span(model, pk.frames as u32, pk.rate);
        let cols = w as usize;
        let (v0, vl) = self.view;
        // Frame at column edge x, in f64: a long file has more frames than
        // f32 resolves.
        let frame_of = |x: f32| (v0 as f64 + x as f64 / w.max(1.0) as f64 * vl as f64) * span as f64;
        for k in 0..lanes {
            let ly = wy + k as f32 * lane_h;
            for x in 0..cols {
                let fa = frame_of(x as f32);
                let fb = frame_of(x as f32 + 1.0);
                let Some((lo, hi)) = pk.range(k, fa, fb) else { break };
                let frame = fa as u32;
                let line = if frame < m.start || frame >= m.end {
                    disabled
                } else if m.looping && frame >= m.loop_start && frame < m.loop_end {
                    looping_col
                } else {
                    line
                };
                let y0 = ly + lane_h / 2.0 - hi.clamp(-1.0, 1.0) * lane_h / 2.0;
                let y1 = ly + lane_h / 2.0 - lo.clamp(-1.0, 1.0) * lane_h / 2.0;
                p.fill_rect(RectF::new(x as f32, y0, 1.0, (y1 - y0).max(1.0)), line);
            }
        }
        // Timeline ([re:ad103f]) and the marker strip, over the span
        // ([re:e08975]).
        let frames = span;
        {
            let rate = pk.rate.max(1.0) as f64;
            let x_of = |t: f64| ((t * rate) as f32 / frames - v0) / vl * w;
            let (start_s, len_s) = ((v0 * frames) as f64 / rate, (vl * frames) as f64 / rate);
            crate::timeline::draw(p, s, WAVE_STYLE, w, h, start_s, len_s, m.start as f64 / rate, self.timeline_beats, model.tempo(), &x_of);
        }
        // Markers (start / end and loop markers →
        // [re:25235f]): a 2 px line from the marker strip down and
        // a 12 px disc (15·0.75 rounded up to even) with a black inset at
        // the top of the strip.
        let marker = |p: &mut Painter, f: u32, col: Colour| {
            let x = ((f as f32 / frames - v0) / vl * w).round();
            if x < -6.0 || x > w + 6.0 {
                return;
            }
            let top = crate::timeline::STRIP;
            p.fill_rect(RectF::new(x - 1.0, top, 2.0, full_h - 1.0 - top), col);
            let d = 12.0;
            p.fill_ellipse(RectF::new(x - d / 2.0, top, d, d), col);
            p.fill_ellipse(RectF::new(x - d / 2.0 + 2.0, top + 2.0, d - 4.0, d - 4.0), Colour::BLACK);
        };
        marker(p, m.start, s.colour(WAVE_STYLE, "colStartMarker", purple));
        marker(p, m.end.min(pk.frames as u32 - 1), s.colour(WAVE_STYLE, "colEndMarker", purple));
        if m.looping {
            marker(p, m.loop_start, s.colour(WAVE_STYLE, "colLoopStartMarker", purple));
            marker(p, m.loop_end.min(pk.frames as u32 - 1), s.colour(WAVE_STYLE, "colLoopEndMarker", purple));
            // [re:9bdc60]: the crossfades as curves from the wave's foot
            // to its centre line (the loop start marker's colour) and back
            // (the loop end marker's), and the loop start / end offsets as
            // 6 px bars at alpha 0.4 from each crossfade's end to where the
            // (live) offset moves the loop point; a bar shows only with its
            // crossfade.
            let base = |p: LayerParam| model.layer_param(e, pad, l, p);
            let node = model.layer_node(e, pad, l);
            let reversed = node.is_some_and(|n| n.truthy("IsReversed"));
            let alt = base(LayerParam::AltLoopMode) >= 0.5;
            let view = (v0 * frames, (v0 + vl) * frames);
            let fades = loop_fades(m.start as f32, m.loop_start as f32, m.loop_end as f32, base(LayerParam::XFadeLoopTime), alt, reversed, view);
            let exponent = fade_exponent(base(LayerParam::XFadeLoopCurve));
            let [ls_off, le_off] = self.live_loop.unwrap_or([base(LayerParam::SampleLoopStartPoint), base(LayerParam::SampleLoopEndPoint)]);
            let x_of = |f: f32| (f / frames - v0) / vl * w;
            let (mid, foot) = (wy + (h as i32 / 2) as f32, wy + h - 1.0);
            let sides = [(ls_off, wy + 3.0, "colLoopStartMarker", true), (le_off, wy + h - 6.0, "colLoopEndMarker", false)];
            for (k, (fade, (v, top, col, start_side))) in fades.into_iter().zip(sides).enumerate() {
                let Some(f) = fade else { continue };
                let c = s.colour(WAVE_STYLE, col, purple);
                let (xa, xb) = (x_of(f.from), x_of(f.to));
                let (ia, ib) = (xa as i32, xb as i32);
                if ib - ia <= 0 {
                    // No span: a straight line.
                    if k == 0 {
                        p.line(ia as f32, foot, xb, mid, c, 1.0);
                    } else {
                        p.line(xb, foot, xa, mid, c, 1.0);
                    }
                } else {
                    let step = 1.0 / (ib - ia) as f32;
                    let mut pb = dreist_gui::tiny_skia::PathBuilder::new();
                    let mut t = 0.0f32;
                    for x in ia..=ib {
                        let y = fade_y(t, exponent, f.rising, mid, foot);
                        if x == ia {
                            pb.move_to(x as f32, y);
                        } else {
                            pb.line_to(x as f32, y);
                        }
                        t += step;
                    }
                    if let Some(path) = pb.finish() {
                        p.stroke_path(&path, c, 1.0);
                    }
                }
                let Some(to) = loop_offset_frame(v, m.start as f32, (m.end.max(1) - 1) as f32, m.loop_start as f32, m.loop_end as f32, start_side) else { continue };
                p.line(xb, top, x_of(to), top, c.with_alpha(0.4), 6.0);
            }
        }
        // [re:c29608]: Amp (top half when both
        // show) and Free envelopes over the waveform.
        let (amp, free) = self.env_visible;
        let mode = model.layer_node(e, pad, l).and_then(|n| n.attr("PlaybackMode")).map_or("OneShot", dreist_dsp::voice::PlaybackMode::canonical).to_string();
        {
            let x_of = |t: f32| ((t * pk.rate) / frames - v0) / vl * w;
            let start_t = m.start as f32 / pk.rate;
            let end_t = (m.end.max(1) - 1) as f32 / pk.rate;
            let half = h / 2.0;
            let areas: Vec<(bool, f32, f32)> = match (amp, free) {
                (true, true) => vec![(true, wy, half), (false, wy + half, half)],
                (true, false) => vec![(true, wy, h)],
                (false, true) => vec![(false, wy, h)],
                _ => Vec::new(),
            };
            for (is_amp, y, ah) in areas {
                let pts = envelope_points(model, e, pad, l, is_amp, &mode, start_t, end_t);
                let mut poly: Vec<(f32, f32)> = pts.iter().map(|&(t, v)| (x_of(t), y + ah * (1.0 - v.clamp(0.0, 1.0)))).collect();
                if poly.len() < 2 {
                    continue;
                }
                let line_pts = poly.clone();
                poly.push((poly.last().unwrap().0, y + ah));
                poly.insert(0, (poly[0].0, y + ah));
                // The fill colour carries its own alpha (the original: 0.2).
                p.fill_polygon(&poly, s.colour(WAVE_STYLE, "colEnvelopeBack", Colour::rgba(255, 192, 203, 51)));
                p.polyline(&line_pts, s.colour(WAVE_STYLE, "colEnvelopeLine", Colour::rgba(255, 192, 203, 255)), 1.0);
                let geo = EnvGeo { w, y0: wy, h, v0, vl, span: frames, rate: pk.rate, start: m.start, end: m.end };
                let grabbed = self.env_drag.filter(|d| d.0 == is_amp).map(|d| d.1);
                let handles = if mode == "OneShotLengthBound" { Vec::new() } else { env_handles(model, e, pad, l, is_amp, &mode, &geo, y, ah) };
                for (k, r) in handles {
                    p.fill_rect(r, Colour::WHITE);
                    let inner = RectF::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0);
                    let col = if grabbed == Some(k) { s.colour(WAVE_STYLE, "colEnvelopeGrab", Colour::BLACK) } else { Colour::BLACK };
                    p.fill_rect(inner, col);
                }
                // Title box: "AMP ENVELOPE" / "FREE ENVELOPE", centred 10 px down.
                let label = if is_amp { "AMP ENVELOPE" } else { "FREE ENVELOPE" };
                let font = s.font(WAVE_STYLE);
                let (mw, mh) = p.fonts.measure(&font, label);
                let (tw, th) = (mw + 10.0, mh + 10.0);
                let bx = ((w - tw) / 2.0).floor();
                p.fill_rounded(RectF::new(bx, y + 10.0, tw, th), 3.0, [true; 4], Colour::rgba(64, 64, 64, 255).with_alpha(0.5));
                p.text(RectF::new(bx, y + 10.0, tw, th), label, s.colour(WAVE_STYLE, "colText", Colour::WHITE), &font, dreist_gui::style::HAlign::Center, dreist_gui::style::VAlign::Center);
            }
        }
    }
}

/// [re:9bdc60]: one loop crossfade on the wave display, in frames, and
/// whether it rises (from the foot to the centre line) or falls.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LoopFade {
    from: f32,
    to: f32,
    rising: bool,
}

/// [re:9bdc60]: the loop start's and the loop end's crossfades. The time X
/// is half the crossfade amount of the loop (loop start to the frame before
/// the loop end), at most the frames before the loop start. Forward loops
/// fade in before the loop start and out before the loop end, reversed ones
/// after each; alternate loops fade around the loop end (around the loop
/// start when reversed). Except for a plain forward loop, each shows only
/// while its end is in the view (`view`, frames).
fn loop_fades(start: f32, loop_start: f32, loop_end: f32, xfade: f32, alt: bool, reversed: bool, view: (f32, f32)) -> [Option<LoopFade>; 2] {
    let (a, b) = (loop_start, loop_end - 1.0);
    let x = (0.5 * xfade * (b - a)).min(a - start);
    let f = |from: f32, to: f32, rising: bool| LoopFade { from, to, rising };
    let fades = match (alt, reversed) {
        (false, false) => return [Some(f(a - x, a, true)), Some(f(b - x, b, false))],
        (false, true) => [f(a, a + x, true), f(b, b + x, false)],
        (true, false) => [f(b, b + x, false), f(b - x, b, false)],
        (true, true) => [f(a - x, a, true), f(a, a + x, false)],
    };
    fades.map(|fd| (view.0 <= fd.to && fd.to < view.1).then_some(fd))
}

/// [re:9bdc60]: the crossfade curve's exponent from XFadeLoopCurve: 1 at
/// the centre (within 1e−6), c + 0.5 below, 4c − 1 above.
fn fade_exponent(c: f32) -> f32 {
    if (c - 0.5).abs() <= 1e-6 {
        1.0
    } else if c >= 0.5 {
        c * 4.0 - 1.0
    } else {
        c + 0.5
    }
}

/// A crossfade's height at `t` (0..1 across it): t^exponent of the way from
/// the foot up to the centre line (rising) or down from it.
fn fade_y(t: f32, exponent: f32, rising: bool, mid: f32, foot: f32) -> f32 {
    let k = t.powf(exponent);
    if rising { foot - k * (foot - mid) } else { mid + k * (foot - mid) }
}

/// [re:9bdc60]: where a loop start (`start_side`) or end offset `v` moves
/// the loop point, in frames: d = 2v − 1, none when |d| < 1e−6; the start
/// moves towards the end marker (d ≥ 0) or the start marker, the end towards
/// the end marker or to 64 frames past the loop start, by |d|³ (from
/// below, (1 − |d|)³ of the way back).
fn loop_offset_frame(v: f32, start: f32, last: f32, loop_start: f32, loop_end: f32, start_side: bool) -> Option<f32> {
    let d = v * 2.0 - 1.0;
    if d.abs() < 1e-6 {
        return None;
    }
    let (a, b, k) = match (start_side, d >= 0.0) {
        (true, true) => (loop_start, last, d * d * d),
        (true, false) => (start, loop_start, (1.0 - d.abs()).powi(3)),
        (false, true) => (loop_end, last, d * d * d),
        (false, false) => (loop_start + 64.0, loop_end, (1.0 - d.abs()).powi(3)),
    };
    Some((a + (b - a) * k).floor())
}

/// The wave display's mapping for the envelope handles.
struct EnvGeo {
    w: f32,
    /// Top and height of the waveform area.
    y0: f32,
    h: f32,
    v0: f32,
    vl: f32,
    /// The display span in frames ([re:fe47ed]).
    span: f32,
    rate: f32,
    start: u32,
    end: u32,
}

impl EnvGeo {
    fn x_of(&self, t: f32) -> f32 {
        ((t * self.rate) / self.span - self.v0) / self.vl * self.w
    }
    fn t_of(&self, x: f32) -> f32 {
        (self.v0 + x / self.w.max(1.0) * self.vl) * self.span / self.rate
    }
    fn start_t(&self) -> f32 {
        self.start as f32 / self.rate
    }
    fn end_t(&self) -> f32 {
        (self.end.max(1) - 1) as f32 / self.rate
    }
    /// (y, height) of the Amp / Free area.
    fn area(&self, amp: bool, vis: (bool, bool)) -> Option<(f32, f32)> {
        match (vis, amp) {
            ((true, true), true) => Some((self.y0, self.h / 2.0)),
            ((true, true), false) => Some((self.y0 + self.h / 2.0, self.h / 2.0)),
            ((true, false), true) | ((false, true), false) => Some((self.y0, self.h)),
            _ => None,
        }
    }
}

/// Attack, decay, hold and release (seconds) of the shown envelopes
/// (Amp, Free), and whether the layer plays in a one-shot mode (One shot,
/// Length bound).
fn layer_env_times(model: &Model, e: usize, p: usize, l: usize, vis: (bool, bool)) -> EnvTimes {
    let mode = model.layer_node(e, p, l).and_then(|n| n.attr("PlaybackMode")).map_or("OneShot", dreist_dsp::voice::PlaybackMode::canonical).to_string();
    let times = |amp: bool| {
        let v = |k: usize| model.layer_param(e, p, l, env_param(amp, k)).powi(4);
        [v(0) * 10.0, v(1) * 10.0, v(3) * 60.0, v(4) * 15.0]
    };
    EnvTimes { one_shot: matches!(mode.as_str(), "OneShot" | "OneShotLengthBound"), amp: vis.0.then(|| times(true)), free: vis.1.then(|| times(false)) }
}

/// The shown envelopes' times ([`layer_env_times`]).
struct EnvTimes {
    one_shot: bool,
    amp: Option<[f32; 4]>,
    free: Option<[f32; 4]>,
}

/// [re:9e6001]: the later end (seconds from the file start) of the shown
/// envelopes, 0 with none: s + A + D + H + R in one-shot modes,
/// max(s + A + D, (end − 1) / rate) + R in gated / looping modes, s the
/// start marker.
fn env_end_secs(rate: f32, start: u32, end: u32, t: &EnvTimes) -> f64 {
    let rate = rate.max(1.0);
    let s = start as f32 / rate;
    let end_s = end.saturating_sub(1) as f32 / rate;
    let one = |[a, d, h, r]: [f32; 4]| if t.one_shot { s + a + d + h + r } else { (s + a + d).max(end_s) + r };
    t.amp.map_or(0.0, one).max(t.free.map_or(0.0, one)) as f64
}

/// [re:fe47ed]: the layer display's span in frames, max(file, (envelope
/// end − start marker), the span held during a handle drag). The original
/// subtracts the start marker, so the span grows only when the envelope is
/// longer than the whole file.
fn display_span(frames: u32, rate: f32, start: u32, end: u32, t: &EnvTimes, freeze: Option<f32>) -> f32 {
    let env = env_end_secs(rate, start, end, t);
    let len = if env > 0.0 { ((env - start as f64 / rate.max(1.0) as f64) * rate as f64) as f32 } else { 0.0 };
    (frames as f32).max(len).max(freeze.unwrap_or(-1.0))
}

/// The view (start, size) widened to reach `at` (a fraction of the
/// display span), within 0..1.
fn widen_view((v0, vl): (f32, f32), at: f32) -> (f32, f32) {
    let at = at.clamp(0.0, 1.0);
    let (a, b) = (v0.min(at), (v0 + vl).max(at).min(1.0));
    (a, (b - a).max(vl.min(1.0 - a)))
}

/// A view (start, size) in fractions of the file as fractions of the
/// display span (`k` = file / span).
fn scale_view(v: (f32, f32), k: f32) -> (f32, f32) {
    (v.0 * k, v.1 * k)
}

fn env_param(amp: bool, k: usize) -> dreist_formats::LayerParam {
    dreist_formats::LayerParam::ALL[14 + if amp { 0 } else { 8 } + k]
}

/// Envelope positions [re:b1431d]: x of start, A, D, H / note-off, R end
/// and the sustain level.
fn env_xs(model: &Model, e: usize, p: usize, l: usize, amp: bool, gated: bool, g: &EnvGeo) -> ([f32; 5], f32) {
    let v = |k: usize| model.layer_param(e, p, l, env_param(amp, k));
    let p4 = |x: f32| x * x * x * x;
    let st = g.start_t();
    let ta = st + p4(v(0)) * 10.0;
    let td = ta + p4(v(1)) * 10.0;
    let th = if gated { td.max(g.end_t()) } else { td + p4(v(3)) * 60.0 };
    let tr = th + p4(v(4)) * 15.0;
    ([g.x_of(st), g.x_of(ta), g.x_of(td), g.x_of(th), g.x_of(tr)], v(2))
}

/// Envelope handles [re:be46a1] + curve visibility
/// [re:0f85ea]: the visible 10 × 10 handles — 0 attack peak, 1 decay end, 2
/// sustain (mid of the sustain line), 3 hold end (one-shot modes), 4
/// release end, 5 / 6 / 7 the attack / decay / release curves.
fn env_handles(model: &Model, e: usize, p: usize, l: usize, amp: bool, mode: &str, g: &EnvGeo, ay: f32, ah: f32) -> Vec<(usize, RectF)> {
    let gated = matches!(mode, "Gated" | "Looping");
    let (x, s) = env_xs(model, e, p, l, amp, gated, g);
    let cv = |k: usize| model.layer_param(e, p, l, env_param(amp, k));
    let sy = ay + ah * (1.0 - s);
    let clampy = |y: f32| y.min(ay + ah - 10.0).max(ay);
    let r = |x: f32, y: f32| RectF::new(x, y, 10.0, 10.0);
    let hs = [
        r(x[1] - 5.0, ay),
        r(x[2] - 5.0, (sy - 5.0).max(ay)),
        r(x[2] + (x[3] - x[2] - 10.0) / 2.0, (sy - 5.0).max(ay)),
        r(x[3] - 5.0, (sy - 5.0).max(ay)),
        r(x[4] - 5.0, ay + ah - 10.0),
        r(x[0] - 5.0 + (x[1] - x[0]) / 2.0, clampy(ay - 5.0 + ah * (1.0 - cv(5)))),
        r(x[1] - 5.0 + (x[2] - x[1]) / 2.0, clampy(ay - 5.0 + (sy - ay) * (1.0 - cv(6)))),
        r(x[3] - 5.0 + (x[4] - x[3]).abs() / 2.0, clampy(sy - 5.0 + (ay + ah - sy) * (1.0 - cv(7)))),
    ];
    let mut vis = [true; 8];
    vis[3] = !gated;
    if hs[0].x < hs[5].x + 5.0 {
        vis[5] = false;
    }
    if hs[7].x <= hs[3].x + 5.0 {
        vis[7] = false;
    }
    if hs[3].x - hs[1].x - 10.0 < 10.0 {
        vis[2] = false;
    }
    if hs[1].x - hs[0].x - 10.0 < 10.0 {
        vis[6] = false;
    }
    (0..8).filter(|&k| vis[k]).map(|k| (k, hs[k])).collect()
}

/// The handle under the mouse: (Amp?, handle), Amp first.
fn env_hit(model: &Model, e: usize, p: usize, l: usize, vis: (bool, bool), g: &EnvGeo, x: f32, y: f32) -> Option<(bool, usize)> {
    let mode = model.layer_node(e, p, l).and_then(|n| n.attr("PlaybackMode")).map_or("OneShot", dreist_dsp::voice::PlaybackMode::canonical).to_string();
    if mode == "OneShotLengthBound" {
        return None;
    }
    for amp in [true, false] {
        let Some((ay, ah)) = g.area(amp, vis) else { continue };
        if let Some((k, _)) = env_handles(model, e, p, l, amp, &mode, g, ay, ah).into_iter().find(|(_, r)| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h) {
            return Some((amp, k));
        }
    }
    None
}

/// Envelope drag [re:86bd9d]: the layer parameter values for a handle
/// dragged to (x, y) — times from x (`((t − base)/range)^¼`, A / D 10 s, H
/// 60 s, R 15 s), sustain / curves from y; dragging the decay or hold
/// handle also sets the sustain from y unless shift is held.
fn env_drag_values(model: &Model, e: usize, p: usize, l: usize, amp: bool, handle: usize, vis: (bool, bool), g: &EnvGeo, x: f32, y: f32, shift: bool) -> Vec<(u8, f32)> {
    let Some((ay, ah)) = g.area(amp, vis) else { return Vec::new() };
    let mode = model.layer_node(e, p, l).and_then(|n| n.attr("PlaybackMode")).map_or("OneShot", dreist_dsp::voice::PlaybackMode::canonical).to_string();
    let gated = matches!(mode.as_str(), "Gated" | "Looping");
    let v = |k: usize| model.layer_param(e, p, l, env_param(amp, k));
    let p4 = |x: f32| x * x * x * x;
    let t = g.t_of(x);
    let st = g.start_t();
    let time = |base: f32, range: f32| ((t.clamp(base, base + range) - base) / range).powf(0.25);
    let sustain = |y: f32| (1.0 - (y - ay) / ah.max(1.0)).clamp(0.0, 1.0);
    let mut out = Vec::new();
    let value = match handle {
        0 => time(st, 10.0),
        1 => {
            if !shift {
                out.push((env_param(amp, 2) as u8, sustain(y)));
            }
            time(st + p4(v(0)) * 10.0, 10.0)
        }
        2 | 5 => sustain(y),
        3 => {
            if !shift {
                out.push((env_param(amp, 2) as u8, sustain(y)));
            }
            time(st + p4(v(0)) * 10.0 + p4(v(1)) * 10.0, 60.0)
        }
        4 => {
            let td = st + p4(v(0)) * 10.0 + p4(v(1)) * 10.0;
            let base = if gated { td.max(g.end_t()) } else { td + p4(v(3)) * 60.0 };
            time(base, 15.0)
        }
        6 => {
            let sy = ah * (1.0 - v(2));
            1.0 - (y - ay) / sy.max(1.0)
        }
        _ => {
            let sy = ay + ah * (1.0 - v(2));
            1.0 - (y - sy) / (ay + ah - sy).max(1.0)
        }
    };
    out.push((env_param(amp, handle) as u8, value.clamp(0.0, 1.0)));
    out
}

/// Envelope curve points (time in seconds, level) for the layer's Amp or
/// Free envelope, run through the engine's `Envelope` ([re:a4c7b1] /
/// [re:b1431d]: A, D to sustain, then hold
/// in one-shot modes or sustain until the end marker in gated / looping
/// modes, then the release), starting at the start marker.
fn envelope_points(model: &Model, e: usize, p: usize, l: usize, amp: bool, mode: &str, start_t: f32, end_t: f32) -> Vec<(f32, f32)> {
    use dreist_formats::LayerParam as LP;
    let lp = |a: LP, f: LP| model.layer_param(e, p, l, if amp { a } else { f });
    let params = dreist_dsp::envelope::EnvelopeParams {
        attack: lp(LP::AmpEnvAttack, LP::FreeEnvAttack),
        decay: lp(LP::AmpEnvDecay, LP::FreeEnvDecay),
        sustain: lp(LP::AmpEnvSustain, LP::FreeEnvSustain),
        hold: lp(LP::AmpEnvHold, LP::FreeEnvHold),
        release: lp(LP::AmpEnvRelease, LP::FreeEnvRelease),
        attack_curve: lp(LP::AmpEnvAttackCurve, LP::FreeEnvAttackCurve),
        decay_curve: lp(LP::AmpEnvDecayCurve, LP::FreeEnvDecayCurve),
        release_curve: lp(LP::AmpEnvReleaseCurve, LP::FreeEnvReleaseCurve),
    };
    // Length-bound envelope: the AHR envelope laid over the played
    // part (start..end marker).
    if mode == "OneShotLengthBound" {
        let n = 600u32;
        let mut env = dreist_dsp::envelope::AhrEnvelope::default();
        env.initialize(&params, n, 1, 1.0);
        env.note_on();
        let mut buf = vec![0.0f32; n as usize + 1];
        env.process(&mut buf);
        let span = (end_t - start_t).max(1e-6);
        return buf.iter().enumerate().map(|(i, v)| (start_t + span * i as f32 / n as f32, *v)).collect();
    }
    let p4 = |x: f32| x * x * x * x;
    let (a, d, hold, r) = (p4(params.attack) * 10.0, p4(params.decay) * 10.0, p4(params.hold) * 60.0, p4(params.release) * 15.0);
    let gated = matches!(mode, "Gated" | "Looping");
    let sustain_end = if gated { (start_t + a + d).max(end_t) - start_t } else { a + d + hold };
    let total = (sustain_end + r).max(1e-3);
    // Run the envelope finely enough that its 4-sample minimum attack and
    // whole-sample segment lengths stay far below a pixel (#197), then keep
    // about 600 points plus every corner.
    let steps = 600usize;
    let sr = (steps as f32 / total).max(1000.0).min(200_000.0 / total);
    let n = (total * sr).ceil() as usize;
    let mut env = dreist_dsp::envelope::Envelope::new(sr);
    env.initialize(&params, !gated, 1.0);
    env.note_on();
    let mut buf = vec![0.0f32; n + 1];
    let off = gated.then(|| ((sustain_end * sr).ceil() as usize).clamp(1, n));
    match off {
        Some(k) => {
            env.process(&mut buf[..k]);
            env.note_off();
            env.process(&mut buf[k..]);
        }
        None => {
            env.process(&mut buf);
        }
    }
    let ai = (a * sr).floor().max(4.0) as usize;
    let di = ai + (d * sr).floor() as usize;
    let corners = [Some(ai), Some(di), (!gated).then(|| (di as f32 + hold * sr).ceil() as usize), off];
    let stride = (n / steps).max(1);
    let corner = |i: usize| corners.iter().flatten().any(|&c| i + 1 >= c && i <= c);
    buf.iter().enumerate().filter(|&(i, _)| i % stride == 0 || i == n || corner(i)).map(|(i, v)| (start_t + i as f32 / sr, *v)).collect()
}

/// Sampling mode: the whole take fills the display (the take's start and
/// end markers sit at its edges, [re:05551e]).
fn draw_sampling(sm: &crate::model::Sampling, r: &Renderer, p: &mut Painter, w: f32, h: f32) {
    let s = r.styles;
    let purple = Colour::rgba(128, 0, 128, 255);
    let line = s.colour(WAVE_STYLE, "colLine", purple);
    let n = sm.buckets.len();
    if n == 0 {
        return;
    }
    let cols = w.max(1.0) as usize;
    for x in 0..cols {
        let a = (x * n / cols).min(n - 1);
        let b = ((x + 1) * n / cols).max(a + 1).min(n);
        let (lo, hi) = sm.buckets[a..b].iter().fold((f32::MAX, f32::MIN), |(l0, h0), (l1, h1)| (l0.min(*l1), h0.max(*h1)));
        let y0 = h / 2.0 - hi.clamp(-1.0, 1.0) * h / 2.0;
        let y1 = h / 2.0 - lo.clamp(-1.0, 1.0) * h / 2.0;
        p.fill_rect(RectF::new(x as f32, y0, 1.0, (y1 - y0).max(1.0)), line);
    }
    for (x, col) in [(0.0, "colStartMarker"), (w - 1.0, "colEndMarker")] {
        p.fill_rect(RectF::new((x - 1.0f32).max(0.0), 0.0, 2.0, h), s.colour(WAVE_STYLE, col, purple));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn envelope_handles_and_drag() {
        use dreist_formats::Node;
        let mut doc = Node::new("root", None);
        let mut eng = Node::new("Engine", Some("Engine0"));
        let mut pad = Node::new("Pad", Some("Pad0"));
        let mut l = Node::new("Layer", Some("Layer0"));
        l.set("AmpEnvAttack", 0.5).set("AmpEnvDecay", 0.5).set("AmpEnvSustain", 0.5).set("AmpEnvHold", 0.3).set("AmpEnvRelease", 0.5);
        pad.children.push(l);
        eng.children.push(pad);
        doc.children.push(eng);
        let model = Model::new(doc);
        let g = EnvGeo { w: 1000.0, y0: 0.0, h: 200.0, v0: 0.0, vl: 1.0, span: 44100.0 * 20.0, rate: 44100.0, start: 0, end: 44100 * 20 };
        let hs = env_handles(&model, 0, 0, 0, true, "OneShot", &g, 0.0, 100.0);
        let (_, a) = hs.iter().find(|(k, _)| *k == 0).copied().unwrap();
        // Attack 0.5 → 0.625 s → x = 31.25 px.
        assert!((a.x + 5.0 - 31.25).abs() < 0.5, "{a:?}");
        assert_eq!(env_hit(&model, 0, 0, 0, (true, true), &g, a.x + 5.0, a.y + 5.0), Some((true, 0)));
        // Dragging it to 2.5 s gives (2.5/10)^¼.
        let vals = env_drag_values(&model, 0, 0, 0, true, 0, (true, true), &g, 125.0, 0.0, false);
        let (pid, v) = *vals.last().unwrap();
        assert_eq!(pid, dreist_formats::LayerParam::AmpEnvAttack as u8);
        assert!((v - 0.25f32.powf(0.25)).abs() < 1e-3, "{v}");
        // The decay handle also sets the sustain from y (not with shift).
        assert_eq!(env_drag_values(&model, 0, 0, 0, true, 1, (true, true), &g, 125.0, 25.0, false).len(), 2);
        assert_eq!(env_drag_values(&model, 0, 0, 0, true, 1, (true, true), &g, 125.0, 25.0, true).len(), 1);
    }

    /// #197: with a long hold or release the drawn attack still peaks
    /// where its handle sits.
    #[test]
    fn envelope_curve_meets_the_attack_handle() {
        use dreist_formats::Node;
        for (mode, attack, hold, release) in [("OneShot", 0.3f32, 1.0f32, 0.8f32), ("OneShot", 0.5, 0.9, 1.0), ("Gated", 0.3, 0.0, 1.0), ("OneShot", 0.6, 0.0, 0.0)] {
            let mut doc = Node::new("root", None);
            let mut eng = Node::new("Engine", Some("Engine0"));
            let mut pad = Node::new("Pad", Some("Pad0"));
            let mut l = Node::new("Layer", Some("Layer0"));
            l.set("AmpEnvAttack", attack).set("AmpEnvDecay", 0.5).set("AmpEnvSustain", 0.5).set("AmpEnvHold", hold).set("AmpEnvRelease", release);
            pad.children.push(l);
            eng.children.push(pad);
            doc.children.push(eng);
            let model = Model::new(doc);
            let pts = envelope_points(&model, 0, 0, 0, true, mode, 1.0, 40.0);
            let a = attack.powi(4) * 10.0;
            let peak = pts.iter().find(|p| p.1 >= 1.0).expect("the curve reaches the peak").0 - 1.0;
            assert!((peak - a).abs() < 0.01, "{mode} attack {attack}: peak at {peak} s, handle at {a} s");
            assert!(pts.len() < 700, "{}", pts.len());
        }
    }

    use super::*;

    #[test]
    fn widen_view_reaches_the_marker() {
        assert_eq!(widen_view((0.2, 0.3), 0.8), (0.2, 0.6));
        assert_eq!(widen_view((0.5, 0.25), 0.1), (0.1, 0.65));
        assert_eq!(widen_view((0.5, 0.5), 1.5), (0.5, 0.5));
    }

    #[test]
    fn display_span_fits_the_envelopes() {
        let rate = 1000.0;
        let frames = 10_000; // 10 s
        let times = |one_shot: bool, a: f32, d: f32, h: f32, r: f32| EnvTimes { one_shot, amp: Some([a, d, h, r]), free: None };
        // One-shot, shorter than the file: the file.
        assert_eq!(display_span(frames, rate, 0, frames, &times(true, 1.0, 1.0, 2.0, 1.0), None), 10_000.0);
        // One-shot, longer: A + D + H + R from the start marker on.
        assert_eq!(display_span(frames, rate, 0, frames, &times(true, 1.0, 1.0, 8.0, 5.0), None), 15_000.0);
        // The start marker is not added: 2 s in, a 12 s envelope ends at
        // 14 s but the span is 12 s.
        assert_eq!(display_span(frames, rate, 2000, frames, &times(true, 1.0, 1.0, 5.0, 5.0), None), 12_000.0);
        // Gated, shorter: max(s + A + D, end) + R stays inside the file.
        assert_eq!(display_span(frames, rate, 0, 6001, &times(false, 0.5, 0.5, 60.0, 2.0), None), 10_000.0);
        // Gated, longer: the release past the end marker (hold ignored).
        assert_eq!(display_span(frames, rate, 0, 9001, &times(false, 0.5, 0.5, 60.0, 4.0), None), 13_000.0);
        assert_eq!(display_span(frames, rate, 0, 1001, &times(false, 9.0, 3.0, 0.0, 1.0), None), 13_000.0);
        // The later of Amp and Free, none shown: the file.
        let both = EnvTimes { one_shot: true, amp: Some([1.0, 0.0, 0.0, 0.0]), free: Some([0.0, 0.0, 20.0, 0.0]) };
        assert_eq!(display_span(frames, rate, 0, frames, &both, None), 20_000.0);
        assert_eq!(display_span(frames, rate, 0, frames, &EnvTimes { one_shot: true, amp: None, free: None }, None), 10_000.0);
        // A drag holds the span.
        assert_eq!(display_span(frames, rate, 0, frames, &times(true, 0.0, 0.0, 0.0, 0.0), Some(17_000.0)), 17_000.0);
    }

    /// [re:9bdc60]: which side of the loop points the crossfades sit on.
    #[test]
    fn loop_fade_sides() {
        let all = (0.0, 10_000.0);
        let f = |from: f32, to: f32, rising: bool| Some(LoopFade { from, to, rising });
        // X = min(0.5 · 0.5 · (799 − 200), 200 − 100) = 100.
        assert_eq!(loop_fades(100.0, 200.0, 800.0, 0.5, false, false, all), [f(100.0, 200.0, true), f(699.0, 799.0, false)]);
        assert_eq!(loop_fades(100.0, 200.0, 800.0, 0.5, false, true, all), [f(200.0, 300.0, true), f(799.0, 899.0, false)]);
        assert_eq!(loop_fades(100.0, 200.0, 800.0, 0.5, true, false, all), [f(799.0, 899.0, false), f(699.0, 799.0, false)]);
        assert_eq!(loop_fades(100.0, 200.0, 800.0, 0.5, true, true, all), [f(100.0, 200.0, true), f(200.0, 300.0, false)]);
        // Short fades: a quarter of the loop.
        assert_eq!(loop_fades(0.0, 200.0, 801.0, 0.25, false, false, all)[0], f(125.0, 200.0, true));
        // Out of view: only a plain forward loop keeps both.
        let view = (0.0, 500.0);
        assert_eq!(loop_fades(100.0, 200.0, 800.0, 0.5, false, false, view), [f(100.0, 200.0, true), f(699.0, 799.0, false)]);
        assert_eq!(loop_fades(100.0, 200.0, 800.0, 0.5, false, true, view), [f(200.0, 300.0, true), None]);
        assert_eq!(loop_fades(100.0, 200.0, 800.0, 0.5, true, false, view), [None, None]);
    }

    #[test]
    fn fade_curves() {
        assert_eq!(fade_exponent(0.5), 1.0);
        assert_eq!(fade_exponent(0.0), 0.5);
        assert_eq!(fade_exponent(1.0), 3.0);
        // Rising from the foot (100) to the centre (50), falling back.
        assert_eq!(fade_y(0.0, 1.0, true, 50.0, 100.0), 100.0);
        assert_eq!(fade_y(1.0, 1.0, true, 50.0, 100.0), 50.0);
        assert_eq!(fade_y(0.5, 2.0, false, 50.0, 100.0), 62.5);
    }

    /// [re:9bdc60]: the loop offsets' cubic mapping.
    #[test]
    fn loop_offsets() {
        // Centre: no bar.
        assert_eq!(loop_offset_frame(0.5, 0.0, 999.0, 200.0, 600.0, true), None);
        // Start offset full up: the last frame; half up: 1/8 of the way.
        assert_eq!(loop_offset_frame(1.0, 0.0, 999.0, 200.0, 600.0, true), Some(999.0));
        assert_eq!(loop_offset_frame(0.75, 0.0, 999.0, 200.0, 600.0, true), Some(200.0 + (799.0f32 * 0.125).floor()));
        // Full down: the start marker; end offset full down: loop start + 64.
        assert_eq!(loop_offset_frame(0.0, 100.0, 999.0, 200.0, 600.0, true), Some(100.0));
        assert_eq!(loop_offset_frame(0.0, 100.0, 999.0, 200.0, 600.0, false), Some(264.0));
        assert_eq!(loop_offset_frame(1.0, 100.0, 999.0, 200.0, 600.0, false), Some(999.0));
    }

    #[test]
    fn zero_crossing_snap() {
        let z = [10, 50, 200];
        assert_eq!(snap_zero(&z, 45, 20), 50);
        assert_eq!(snap_zero(&z, 120, 20), 120);
        assert_eq!(snap_zero(&z, 14, 20), 10);
    }
}
