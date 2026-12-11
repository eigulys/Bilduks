//! The editor's view of the project: the `.geist` document tree (the same
//! tree the engine saves), plus GUI-only selection state.

use dreist_formats::Node;

pub const ENGINES: usize = 8;
pub const PADS: usize = 64;
pub const LAYERS: usize = 8;

#[derive(Clone, Debug, Default)]
pub struct LayerFlags {
    pub present: bool,
    pub valid: bool,
    pub mute: bool,
    pub solo: bool,
}

#[derive(Clone, Debug)]
pub struct Model {
    pub doc: Node,
    pub engine: usize,
    /// Selected pad per engine.
    pub pad: [usize; ENGINES],
    /// Visible pad bank: 0..3 = A..D (16 pads), 4 = all 64.
    pub bank: usize,
    pub playing: bool,
    /// Current (limited) step per engine, from the audio thread.
    pub steps: [Option<u32>; ENGINES],
    /// Mini sequencer playing step per transmod slot (−1: none), from the
    /// audio thread ([re:0440ca]).
    pub seq_steps: [i32; 16],
    /// Project name (file stem) for the header.
    pub name: Option<String>,
    /// Selected page of the editor tab panel (`EditorTabButtons` ids:
    /// 0 pattern, 1 scenes, 2 song, 3 layer mix, 4 pad mix, 5 mixer, 6 map).
    pub editor_tab: usize,
    /// Utility tab: 0 browser, 1 transmod.
    pub utility_tab: usize,
    /// Selected layer per engine (pad inspector).
    pub layer: [usize; ENGINES],
    /// The project's `.samples` folder (for waveforms).
    pub samples: Option<std::path::PathBuf>,
    /// Selected transmod source (0 = the parameters themselves).
    pub source: usize,
    /// Sampler state from the audio thread ([re:090c66]).
    pub sampler: SamplerView,
    /// Song position (quarter notes) while playing, from the audio thread.
    pub song_pos: Option<f64>,
    /// The host reports a loop ([re:a26535]).
    pub host_loop: bool,
    /// Decoded sample bytes the engine holds (the memory readout), once
    /// the plugin has built an engine.
    pub memory: Option<u64>,
    /// Option `PatternEditorFollow`: the pattern editor and the song
    /// scroll to keep the playback position in view.
    pub follow_playback: bool,
    /// `e_setModifiers` 0x26 ([re:6f7056] / [re:80578e], not saved):
    /// actions apply to all layers / all pads.
    pub all_layers: bool,
    pub all_pads: bool,
    /// Engine multi-selection (`e_setEngineSelections` 0x43, the original
    /// [re:1b20b6]; not saved — loading selects only `CurrentEngine`).
    pub engine_sel: u8,
    /// Pattern editor scroll / zoom per engine.
    pub pattern_view: [crate::pattern::PatternView; ENGINES],
    /// Inspector wave display in sampling mode (live / last take).
    pub sampling: Option<Sampling>,
    /// A pattern grew since the commands were last taken: the engine needs
    /// a rebuild for the step storage (see [`Model::apply`]).
    pub(crate) pattern_grown: bool,
}

pub use dreist_editor_core::knob::{bind_knob, knob_value, modulation_mask};
pub use dreist_editor_core::sampling::{LIVE_BUCKET, LiveTake, SamplerView, Sampling, bucket};

/// Mark a transmod control's modulation state for the renderer: `modulated`
/// (any source has a depth on it; [re:3d71a8] `SetIsModulated`) and `polar`
/// (the selected source is bipolar; [re:b80c4e] `SetPolarState`).
pub fn mark_modulation(c: &mut dreist_gui::Ctrl, modulated: bool, polar: bool) {
    for (k, on) in [("modulated", modulated), ("polar", polar)] {
        if on {
            c.set_attr(k, "true".into());
        } else {
            c.remove_attr(k);
        }
    }
}

/// [re:c9b4e9]: a transmod control's live modulation mark. A negative
/// value (nothing played yet) shows the control's base value when
/// `fallback`, else 0 (the layer panel clamps it); the control repaints
/// only when the mark moves by 1e−6 or more. Returns whether it changed.
pub fn set_mod_position(c: &mut dreist_gui::Ctrl, v: f32, fallback: bool) -> bool {
    if !matches!(c.class.as_str(), "CtrlTransmodKnob" | "CtrlTransmodSlider") {
        return false;
    }
    let base = || c.attr("baseValue").filter(|_| c.attr("editingDepth") == Some("true")).and_then(|b| b.parse::<f32>().ok()).unwrap_or(c.value);
    let v = if v < 0.0 && fallback { base() } else { v }.clamp(0.0, 1.0);
    let old = c.attr("modPosition").and_then(|o| o.parse::<f32>().ok());
    if old.is_some_and(|o| (o - v).abs() < 1e-6) {
        return false;
    }
    c.set_attr("modPosition", v.to_string());
    true
}

/// Walk the controls under `root` and set each one's mark from `value`
/// (`None` leaves it), returning the paths of the marks that moved.
pub fn mark_under(app: &mut dreist_gui::app::App, root: &[usize], value: &mut dyn FnMut(&dreist_gui::Ctrl) -> Option<(f32, bool)>) -> Vec<Vec<usize>> {
    fn walk(c: &mut dreist_gui::Ctrl, path: &mut Vec<usize>, value: &mut dyn FnMut(&dreist_gui::Ctrl) -> Option<(f32, bool)>, out: &mut Vec<Vec<usize>>) {
        if let Some((v, fallback)) = value(c) {
            if set_mod_position(c, v, fallback) {
                out.push(path.clone());
            }
        }
        for (i, k) in c.children.iter_mut().enumerate() {
            path.push(i);
            walk(k, path, value, out);
            path.pop();
        }
    }
    let mut out = Vec::new();
    if let Some(c) = app.ctrl_mut(root) {
        walk(c, &mut root.to_vec(), value, &mut out);
    }
    out
}

/// Whether transmod source `source` (index into `TransmodSource::ALL`) is
/// bipolar: its `Polar_<source>` document flag is false (unipolar is the
/// default).
pub fn source_bipolar(model: &Model, source: usize) -> bool {
    source != 0 && dreist_formats::TransmodSource::ALL.get(source).is_some_and(|s| model.doc.bool(&format!("Polar_{}", s.name())) == Some(false))
}

/// The (source, value) edits to send for transmod knob `c` moved to `v`
/// while `source` is selected: a primary (centre) drag edits the base; an
/// option-drag of the base keeps the modulation end ([re:081d3e]:
/// `dragEnd`), so the source's depth (the knob's value) changes with it,
/// in the same event (one undo step).
pub fn knob_edits(c: Option<&dreist_gui::Ctrl>, source: usize, v: f32) -> Vec<(usize, f32)> {
    let Some(c) = c.filter(|c| c.attr("dragPart") == Some("primary")) else { return vec![(source, knob_value(source, v))] };
    let mut out = vec![(0, v)];
    if source != 0 && c.attr("dragEnd").is_some() {
        out.push((source, knob_value(source, c.value)));
    }
    out
}

impl Default for Model {
    fn default() -> Model {
        Model::new(Node::new("root", None))
    }
}

impl Model {
    /// Rebuild the engine from the current document (structural edits).
    pub fn rebuild_command(&mut self) -> crate::command::Command {
        self.fill_load_holds();
        crate::command::Command::Rebuild { doc: Box::new(self.doc.clone()), samples: self.samples.clone() }
    }

    /// [re:87acba]: layers saved without a hold (or with a negative one,
    /// the attribute's default being −1) and pre-3000 layers get the hold
    /// the engine works out on load, from the sample's region with pitch
    /// compensation, so the layer panel and the wave display show (and the
    /// project saves) the envelope that plays.
    pub fn fill_load_holds(&mut self) {
        for e in 0..ENGINES {
            for p in 0..PADS {
                for l in 0..LAYERS {
                    let Some(n) = self.layer_node(e, p, l) else { continue };
                    if !n.attr("AudioFileName").is_some_and(|f| !f.is_empty()) || !dreist_engine::hold::needs_reset_on_load(n) {
                        continue;
                    }
                    let Some((frames, sr)) = self.layer_sample(e, p, l).and_then(|f| dreist_engine::audio::info(&f)) else { continue };
                    let m = crate::inspector::wave_markers(self, e, p, l, frames as u32);
                    let c = n.clone();
                    let get = |q: dreist_formats::LayerParam| c.f32(q.name()).unwrap_or(q.default_value()).clamp(0.0, 1.0);
                    let h = dreist_engine::hold::reset_hold_time(&get, false, (m.end - m.start.min(m.end)) as f64, frames as f64, sr, true);
                    self.layer_mut(e, p, l).set("AmpEnvHold", h).set("FreeEnvHold", h);
                }
            }
        }
    }

    /// Editable nodes (created on demand): engine, pad, layer.
    pub fn engine_mut(&mut self, e: usize) -> &mut Node {
        self.doc.child_mut_or_insert("Engine", &format!("Engine{e}"))
    }

    pub fn pad_mut(&mut self, e: usize, p: usize) -> &mut Node {
        self.engine_mut(e).child_mut_or_insert("Pad", &format!("Pad{p}"))
    }

    pub fn layer_mut(&mut self, e: usize, p: usize, l: usize) -> &mut Node {
        self.pad_mut(e, p).child_mut_or_insert("Layer", &format!("Layer{l}"))
    }

    pub fn set_pad_name(&mut self, e: usize, p: usize, name: &str) {
        self.pad_mut(e, p).child_mut_or_insert("FixedString", "PadName").set("string", name);
    }

    pub fn set_layer_name(&mut self, e: usize, p: usize, l: usize, name: &str) {
        self.layer_mut(e, p, l).child_mut_or_insert("FixedString", "LayerName").set("string", name);
    }

    pub fn set_pattern_name(&mut self, e: usize, pat: usize, name: &str) {
        let sp = self.engine_mut(e).child_mut_or_insert("StepPattern", &format!("StepPattern{pat}"));
        sp.child_mut_or_insert("VFixedString_64", "PatternName").set("string", name);
    }

    /// Scene `scene`'s name (`VFixedString_64 name`); empty when unset.
    pub fn scene_name(&self, scene: usize) -> String {
        let mgr = self.doc.children.iter().find(|c| c.class == "SceneManager");
        mgr.and_then(|m| m.child("Scene", &format!("Scene{scene}"))).and_then(|s| s.child("VFixedString_64", "name")).and_then(|n| n.attr("string")).unwrap_or("").to_string()
    }

    pub fn set_scene_name(&mut self, scene: usize, name: &str) {
        let mgr = self.doc.child_mut_or_insert("SceneManager", "Scenes");
        let sc = mgr.child_mut_or_insert("Scene", &format!("Scene{scene}"));
        sc.child_mut_or_insert("VFixedString_64", "name").set("string", name);
    }

    pub fn new(doc: Node) -> Model {
        let engine = doc.attr("CurrentEngine").and_then(|v| v.trim().parse().ok()).unwrap_or(0usize).min(ENGINES - 1);
        Model {
            doc,
            engine,
            pad: [0; ENGINES],
            bank: 0,
            playing: false,
            steps: [None; ENGINES],
            seq_steps: [-1; 16],
            name: None,
            editor_tab: 0,
            utility_tab: 0,
            layer: [0; ENGINES],
            samples: None,
            source: 0,
            sampler: SamplerView::default(),
            song_pos: None,
            host_loop: false,
            memory: None,
            follow_playback: crate::options::Options::load().bool("PatternEditorFollow", false),
            all_layers: false,
            all_pads: false,
            engine_sel: 0,
            pattern_view: Default::default(),
            sampling: None,
            pattern_grown: false,
        }
    }

    pub fn engine_node(&self, e: usize) -> Option<&Node> {
        self.doc.child("Engine", &format!("Engine{e}"))
    }

    pub fn pad_node(&self, e: usize, p: usize) -> Option<&Node> {
        self.engine_node(e).and_then(|n| n.child("Pad", &format!("Pad{p}")))
    }

    pub fn engine_name(&self, e: usize) -> String {
        self.engine_node(e).and_then(|n| n.attr("Name")).map(str::to_string).unwrap_or_else(|| format!("Engine {}", e + 1))
    }

    pub fn engine_mute(&self, e: usize) -> bool {
        self.engine_node(e).is_some_and(|n| n.truthy("Mute"))
    }

    pub fn engine_solo(&self, e: usize) -> bool {
        self.engine_node(e).is_some_and(|n| n.truthy("Solo"))
    }

    pub fn tempo(&self) -> f64 {
        self.doc.child("TimeInfo", "TimeInfo").and_then(|t| t.attr("Tempo")).and_then(|v| v.trim().parse().ok()).unwrap_or(120.0)
    }

    pub fn pattern_power(&self, e: usize) -> bool {
        self.engine_node(e).and_then(|n| n.child("EngineState", "EngineState")).map(|s| s.attr("PatternPower").map(str::trim) != Some("false")).unwrap_or(true)
    }

    /// Apply an edit to the document as the engine does.
    pub fn apply(&mut self, c: &crate::Command) {
        match c {
            crate::Command::Message(m) => {
                // The audio thread lengthens a pattern only within the step
                // storage it has (it does not allocate).
                if m.kind == dreist_engine::binding::id::SET_PATTERN_STEP_COUNT && m.index[0] >= 0 {
                    let e = m.index[0] as usize;
                    let p = usize::try_from(m.index[3]).unwrap_or_else(|_| self.current_pattern(e));
                    self.pattern_grown |= m.value[0] as u32 > self.pattern_node(e, p).and_then(|n| n.u32("PatternSteps")).unwrap_or(16);
                }
                dreist_engine::engine::doc::mirror_message(&mut self.doc, m)
            }
            crate::Command::SongTracks(t) => dreist_engine::engine::doc::mirror_song_tracks(&mut self.doc, t),
            crate::Command::SwingTemplate(e, n, _) => dreist_engine::engine::doc::mirror_swing_template(&mut self.doc, *e, n),
            _ => {}
        }
    }

    pub fn pad_mode(&self, e: usize) -> dreist_engine::live::PadMode {
        dreist_engine::live::PadMode::from_name(self.engine_node(e).and_then(|n| n.attr("EnginePadMode")).unwrap_or("Normal"))
    }

    /// [re:e78221]; `None` when unset.
    pub fn pad_name(&self, e: usize, p: usize) -> Option<String> {
        let n = self.pad_node(e, p)?;
        let s = n.child("FixedString", "PadName")?.attr("string")?;
        (!s.is_empty()).then(|| s.to_string())
    }

    /// [re:d2541e]: no layer with a sample plays Gated / Looping
    /// (no pad counts as one-shot).
    pub fn pad_one_shot(&self, e: usize, p: usize) -> bool {
        !(0..LAYERS).any(|l| self.layer_node(e, p, l).is_some_and(|n| n.attr("AudioFileName").is_some_and(|f| !f.is_empty()) && matches!(n.attr("PlaybackMode"), Some("Gated" | "Looping"))))
    }

    pub fn pad_mute(&self, e: usize, p: usize) -> bool {
        self.pad_node(e, p).is_some_and(|n| n.truthy("Mute"))
    }

    pub fn pad_solo(&self, e: usize, p: usize) -> bool {
        self.pad_node(e, p).is_some_and(|n| n.truthy("Solo"))
    }

    pub fn layer_node(&self, e: usize, p: usize, l: usize) -> Option<&Node> {
        self.pad_node(e, p).and_then(|n| n.child("Layer", &format!("Layer{l}")))
    }

    /// Normalised layer parameter as [re:87acba] loads it.
    pub fn layer_param(&self, e: usize, p: usize, l: usize, param: dreist_formats::LayerParam) -> f32 {
        self.layer_node(e, p, l).and_then(|n| n.f32(param.name()).or_else(|| n.f32(param.enum_name()))).unwrap_or(param.default_value()).clamp(0.0, 1.0)
    }

    /// [re:4b2956], else the sample file stem.
    pub fn layer_name(&self, e: usize, p: usize, l: usize) -> Option<String> {
        let n = self.layer_node(e, p, l)?;
        if let Some(s) = n.child("FixedString", "LayerName").and_then(|c| c.attr("string")).filter(|s| !s.is_empty()) {
            return Some(s.to_string());
        }
        n.attr("AudioFileName").map(|f| f.replace('\\', "/")).and_then(|f| std::path::Path::new(&f).file_stem().map(|s| s.to_string_lossy().into_owned()))
    }

    /// Absolute path of the layer's sample.
    pub fn layer_sample(&self, e: usize, p: usize, l: usize) -> Option<std::path::PathBuf> {
        let f = self.layer_node(e, p, l)?.attr("AudioFileName")?;
        // An unsaved project has no samples folder: resolve against the
        // current folder, as the engine does.
        let samples = self.samples.as_deref().unwrap_or(std::path::Path::new("."));
        Some(dreist_formats::model::resolve_sample(samples, f))
    }

    pub fn layer(&self, e: usize, p: usize, l: usize) -> LayerFlags {
        let Some(n) = self.pad_node(e, p).and_then(|n| n.child("Layer", &format!("Layer{l}"))) else { return LayerFlags::default() };
        LayerFlags { present: true, valid: n.attr("AudioFileName").is_some_and(|f| !f.is_empty()), mute: n.truthy("Mute"), solo: n.truthy("Solo") }
    }

    pub fn current_pattern(&self, e: usize) -> usize {
        self.engine_node(e).and_then(|n| n.child("EngineState", "EngineState")).and_then(|s| s.attr("CurrentPattern")).and_then(|v| v.trim().parse().ok()).unwrap_or(0)
    }

    pub fn pattern_node(&self, e: usize, p: usize) -> Option<&Node> {
        self.engine_node(e).and_then(|n| n.child("StepPattern", &format!("StepPattern{p}")))
    }

    /// The pattern's step length (`RESOLUTION_NAMES` index) without parsing
    /// its steps.
    pub fn pattern_resolution(&self, e: usize, p: usize) -> usize {
        self.pattern_node(e, p).and_then(|n| n.attr("Resolution")).map(dreist_engine::pattern::resolution_index).unwrap_or(8)
    }

    /// The pattern's step count without parsing its steps.
    pub fn pattern_steps(&self, e: usize, p: usize) -> u32 {
        self.pattern_node(e, p).and_then(|n| n.u32("PatternSteps")).unwrap_or(16).max(1)
    }

    /// The pattern as the sequencer reads it (defaults filled in).
    pub fn pattern(&self, e: usize, p: usize) -> dreist_engine::pattern::PatternData {
        self.pattern_node(e, p).map(dreist_engine::pattern::PatternData::from_node).unwrap_or_else(dreist_engine::pattern::PatternData::empty)
    }

    pub fn pattern_name(&self, e: usize, p: usize) -> String {
        self.pattern_node(e, p).and_then(|n| n.children.iter().find(|c| c.name.as_deref() == Some("PatternName"))).and_then(|c| c.attr("string")).unwrap_or("").to_string()
    }

    /// Patterns that hold any step (for the selector keys).
    pub fn pattern_used(&self, e: usize, p: usize) -> bool {
        self.pattern_node(e, p).is_some_and(|n| n.children.iter().any(|t| t.children.iter().any(|s| s.attr("State").map(str::trim) == Some("true"))))
    }

    pub fn pad_gain(&self, e: usize, p: usize) -> f32 {
        self.pad_node(e, p).and_then(|n| n.f32("Gain")).unwrap_or(0.5)
    }

    /// Pads shown by the matrix: (first, count).
    pub fn visible_pads(&self) -> (usize, usize) {
        if self.bank < 4 { (self.bank * 16, 16) } else { (0, 64) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Repro: the call a new take starts in keeps that take's first pair;
    /// only the previous take's go.
    #[test]
    fn new_take_keeps_its_first_pair() {
        let mut lt = LiveTake::default();
        let mut out = Vec::with_capacity(16);
        let old = vec![-1.0f32; 600];
        lt.poll(Some((&old, &[])), &mut out);
        assert_eq!(out.len(), 2);
        let new = vec![0.5f32; 300];
        assert!(lt.poll(Some((&new, &[])), &mut out), "a new take restarts the display");
        assert_eq!(out, vec![(0.0, 0.5)], "only the new take's first pair");
    }

    #[test]
    fn live_take_appends_and_restarts() {
        let mut lt = LiveTake::default();
        let mut out = Vec::with_capacity(16);
        let l: Vec<f32> = (0..600).map(|i| if i < 256 { 0.5 } else { -0.25 }).collect();
        assert!(lt.poll(Some((&l[..300], &[])), &mut out), "first take starts the display");
        assert_eq!(out, vec![(0.0, 0.5)]);
        assert!(!lt.poll(Some((&l, &[])), &mut out));
        assert_eq!(out.len(), 2);
        assert_eq!(out[1], (-0.25, 0.0));
        assert!(!lt.poll(None, &mut out));
        assert!(lt.poll(Some((&l[..10], &[])), &mut out), "next take restarts");
    }

    /// [re:87acba]: a layer saved without a hold gets the hold the engine
    /// works out on load; a saved hold stays.
    #[test]
    fn load_holds_fill_missing_holds() {
        let dir = std::env::temp_dir().join(format!("dreist-editor-hold-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dreist_engine::write_wav(&dir.join("a.wav"), 44_100, &vec![0.1; 88_200], &vec![0.1; 88_200]).unwrap();
        let xml = r#"<root version="3000"><Engine name="Engine0"><Pad name="Pad0"><Layer name="Layer0" AudioFileName="a.wav" /><Layer name="Layer1" AudioFileName="a.wav" AmpEnvHold="0.3" FreeEnvHold="0.3" /></Pad></Engine></root>"#;
        let mut m = Model::new(Node::parse(xml).unwrap());
        m.samples = Some(dir.clone());
        assert_eq!(m.layer_param(0, 0, 0, dreist_formats::LayerParam::AmpEnvHold), 0.0);
        m.fill_load_holds();
        let p = |q: dreist_formats::LayerParam| q.default_value().clamp(0.0, 1.0);
        let want = dreist_engine::hold::reset_hold_time(&p, false, 88_200.0, 88_200.0, 44_100.0, true);
        assert!(want > 0.3);
        for q in [dreist_formats::LayerParam::AmpEnvHold, dreist_formats::LayerParam::FreeEnvHold] {
            assert!((m.layer_param(0, 0, 0, q) - want).abs() < 1e-6, "{q:?}");
            assert_eq!(m.layer_param(0, 0, 1, q), 0.3, "{q:?}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
