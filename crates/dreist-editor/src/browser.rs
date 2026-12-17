//! Browser (`Browser.skin` with `Header.skin` and `FileList.skin`): source
//! list, path navigator and file list.
//!
//! - Source list ([re:ab066b]):
//!   the categories of [re:74962a] (Content,
//!   Places, Drives, Favourites, Searches, Shortlists), 25 px rows in
//!   `BrowserSourceListItemStyle`.
//! - File list rows in `BrowserListItemStyle`.
//!
//! Loading (port): presets replace the project (`Command::LoadProject`);
//! kits replace the selected engine's pads and audio files the selected
//! layer's sample, as document edits followed by `Command::Rebuild`.

use std::path::{Path, PathBuf};

use dreist_formats::Node;
use dreist_gui::app::{App, MouseKind, UiEvent};
use dreist_gui::paint::{Painter, RectF};
use dreist_gui::render::Renderer;
use dreist_gui::style::{HAlign, VAlign};
use dreist_gui::{Colour, Ctrl, Skin};

use crate::command::Command;
use crate::model::Model;
use crate::{EditorError, err};

pub const CATEGORIES: [&str; 6] = ["Content", "Places", "Drives", "Favourites", "Searches", "Shortlists"];
const SOURCE_ROW: f32 = 25.0;
const FILE_ROW: f32 = 18.0;
/// The file list's name text left edge and sideways scroll step (px).
const NAME_X: f32 = 22.0;
const FILE_HSTEP: f32 = 20.0;
const ITEM_STYLE: &str = "BrowserListItemStyle";
const SOURCE_STYLE: &str = "BrowserSourceListItemStyle";
const LIST_STYLE: &str = "BrowserListViewStyle";
/// Source list items: a 16 px icon at x 16, the name after it.
const SOURCE_TEXT_X: f32 = 36.0;

/// Listed files besides projects, kits of every family and audio files.
const EXTENSIONS: [&str; 10] = ["patterntemplate", "rx2", "rex", "rcy", "rex2", "rcso", "gru", "kit", "g01", "g24"];

/// Whether the browser lists a file with extension `e`.
fn listed(e: &std::ffi::OsStr) -> bool {
    use dreist_formats::profile::{DocKind, doc_kind};
    let e = e.to_string_lossy();
    matches!(doc_kind(&e), Some(DocKind::Project | DocKind::Kit)) || dreist_engine::audio::is_supported(&e) || EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x))
}

#[derive(Clone, Debug)]
struct Source {
    label: String,
    path: Option<PathBuf>,
    header: bool,
    /// Its category ([re:1624e1]).
    cat: &'static str,
    /// Colour label index (0 = none).
    colour: usize,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub(crate) name: String,
    path: PathBuf,
    dir: bool,
    /// A file's size in bytes, read once when it is listed so the Size
    /// column and its sort never touch the disk; `None` for a folder or
    /// a file that cannot be read.
    size: Option<u64>,
}

impl Entry {
    /// One stat per listed path: folder or not, and a file's size.
    fn new(path: PathBuf) -> Entry {
        let meta = std::fs::metadata(&path).ok();
        let dir = meta.as_ref().is_some_and(|m| m.is_dir());
        Entry::with_meta(path, dir, meta)
    }

    /// A search hit, whose folder flag the scan already knows.
    fn scanned(path: PathBuf, dir: bool) -> Entry {
        let meta = if dir { None } else { std::fs::metadata(&path).ok() };
        Entry::with_meta(path, dir, meta)
    }

    /// The name the list shows: a file without its extension, a folder
    /// (`.samples` ones too) in full, as the original lists them.
    fn shown(&self) -> &str {
        match (self.dir, self.name.rfind('.')) {
            (false, Some(i)) if i > 0 => &self.name[..i],
            _ => &self.name,
        }
    }

    fn with_meta(path: PathBuf, dir: bool, meta: Option<std::fs::Metadata>) -> Entry {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let size = if dir { None } else { meta.map(|m| m.len()) };
        Entry { name, path, dir, size }
    }
}

/// File kinds the column headings' View menu shows or hides, and their
/// Type column names.
const VIEW_KINDS: [(&str, &str); 11] = [
    ("Audio", "Audio"),
    ("Presets", "Preset"),
    ("Engines", "Engine"),
    ("Kits", "Kit"),
    ("Patterns", "Pattern"),
    ("Pattern Banks", "Pattern Bank"),
    ("MIDI", "MIDI"),
    ("Guru Kit", "Guru Kit"),
    ("Guru Pattern", "Guru Pattern"),
    ("Guru Pattern Bank", "Guru Pattern Bank"),
    ("Folders", "Folder"),
];

/// The column headings bar's sort columns.
const SORT_COLUMNS: [&str; 3] = ["Name", "Type", "Size"];
/// Widths of the Type and Size columns.
const TYPE_W: f32 = 70.0;
const SIZE_W: f32 = 52.0;

/// The [`VIEW_KINDS`] index of an entry (none: always shown).
fn view_kind(en: &Entry) -> Option<usize> {
    use dreist_formats::profile::{DocKind, doc_kind};
    if en.dir {
        return Some(10);
    }
    let ext = en.path.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    if crate::search::is_audio(&ext) {
        return Some(0);
    }
    if let Some(k) = crate::guru::kind(&en.path) {
        return Some(match k {
            crate::guru::Kind::Kit => 7,
            crate::guru::Kind::Pattern => 8,
            crate::guru::Kind::Bank => 9,
            crate::guru::Kind::Preset => 1,
        });
    }
    if ext.eq_ignore_ascii_case("mid") || ext.eq_ignore_ascii_case("midi") {
        return Some(6);
    }
    if ext.eq_ignore_ascii_case("patterntemplate") {
        return Some(4);
    }
    match doc_kind(&ext)? {
        DocKind::Project => Some(1),
        DocKind::Engine => Some(2),
        DocKind::Kit => Some(3),
        DocKind::Pattern => Some(4),
        DocKind::Bank => Some(5),
        _ => None,
    }
}

/// The Type column's text.
fn type_text(en: &Entry) -> String {
    match view_kind(en) {
        Some(k) => VIEW_KINDS[k].1.to_string(),
        None => en.path.extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default(),
    }
}

fn file_size(en: &Entry) -> u64 {
    en.size.unwrap_or(0)
}

/// The Size column's text.
fn size_text(n: u64) -> String {
    match n {
        n if n < 1024 => format!("{n} B"),
        n if n < 1024 * 1024 => format!("{} KB", n.div_ceil(1024)),
        n => format!("{:.1} MB", n as f64 / (1024.0 * 1024.0)),
    }
}

/// The listing's order: folders first, then by the sort column
/// (0 name, 1 type, 2 size; names break ties).
fn sort_entries(v: &mut [Entry], column: usize, descending: bool) {
    let name = |e: &Entry| e.name.to_lowercase();
    v.sort_by(|a, b| {
        let key = match column {
            1 => type_text(a).cmp(&type_text(b)).then_with(|| name(a).cmp(&name(b))),
            2 => file_size(a).cmp(&file_size(b)).then_with(|| name(a).cmp(&name(b))),
            _ => name(a).cmp(&name(b)),
        };
        b.dir.cmp(&a.dir).then(if descending { key.reverse() } else { key })
    });
}

/// What the column headings bar shows: hidden kinds (bits of
/// [`VIEW_KINDS`]), the Type and Size columns, the sort column and
/// direction. Kept in the options.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListView {
    pub hidden: u32,
    pub type_column: bool,
    pub size_column: bool,
    pub sort: usize,
    pub descending: bool,
}

impl ListView {
    fn load() -> ListView {
        let o = crate::options::Options::load();
        ListView {
            hidden: o.int("BrowserHiddenTypes", 0) as u32,
            type_column: o.bool("BrowserTypeColumn", false),
            size_column: o.bool("BrowserSizeColumn", false),
            sort: (o.int("BrowserSortColumn", 0) as usize).min(2),
            descending: o.bool("BrowserSortDescending", false),
        }
    }

    fn save(&self) {
        let mut o = crate::options::Options::load();
        o.set("BrowserHiddenTypes", self.hidden);
        o.set("BrowserTypeColumn", self.type_column);
        o.set("BrowserSizeColumn", self.size_column);
        o.set("BrowserSortColumn", self.sort);
        o.set("BrowserSortDescending", self.descending);
        o.save();
    }

    fn shows(&self, en: &Entry) -> bool {
        view_kind(en).is_none_or(|k| self.hidden & (1 << k) == 0)
    }

    /// The headings menu: View, Columns and Sort by sections.
    fn menu(&self) -> Vec<String> {
        let check = |on: bool, t: &str| if on { format!("✓ {t}") } else { t.to_string() };
        let header = |t: &str| format!("{}{t}", dreist_gui::menu::DISABLED);
        let mut v = vec![header("View")];
        v.extend(VIEW_KINDS.iter().enumerate().map(|(k, (t, _))| check(self.hidden & (1 << k) == 0, t)));
        v.extend(["".into(), header("Columns"), check(self.type_column, "Type"), check(self.size_column, "Size"), "".into(), header("Sort by")]);
        v.extend(SORT_COLUMNS.iter().enumerate().map(|(k, t)| check(self.sort == k, t)));
        v
    }

    /// Apply headings menu item `i`; false for headers and separators.
    fn pick(&mut self, i: usize) -> bool {
        let n = VIEW_KINDS.len();
        match i {
            i if (1..=n).contains(&i) => self.hidden ^= 1 << (i - 1),
            i if i == n + 3 => self.type_column = !self.type_column,
            i if i == n + 4 => self.size_column = !self.size_column,
            i if (n + 7..n + 10).contains(&i) => self.sort = i - n - 7,
            _ => return false,
        }
        true
    }

    /// A click on column `k`'s heading: sort by it, again to reverse.
    fn click(&mut self, k: usize) {
        if self.sort == k {
            self.descending = !self.descending;
        } else {
            (self.sort, self.descending) = (k, false);
        }
    }

    /// The headings' columns: (sort column, x, width) for width `w`.
    fn columns(&self, w: f32) -> Vec<(usize, f32, f32)> {
        let mut x = w;
        let mut v = Vec::new();
        if self.size_column {
            x -= SIZE_W;
            v.push((2, x, SIZE_W));
        }
        if self.type_column {
            x -= TYPE_W;
            v.push((1, x, TYPE_W));
        }
        v.push((0, 0.0, x.max(0.0)));
        v.reverse();
        v
    }
}

/// Back-button places kept.
const HISTORY_KEPT: usize = 100;

/// How long a preview click waits for the decode before handing it to the
/// next frames (a local one-shot decodes in a few milliseconds; a file
/// still to be downloaded must not stall the editor). Tests wait longer, so
/// a busy test machine still decodes within the press.
const PREVIEW_WAIT: std::time::Duration = std::time::Duration::from_millis(if cfg!(test) { 250 } else { 8 });

/// The browser's place and toggles ([`Browser::view_state`]): a plugin
/// window closed and opened again shows the same folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrowserView {
    dir: Option<PathBuf>,
    history: Vec<PathBuf>,
    future: Vec<PathBuf>,
    selected: Option<usize>,
    scroll: usize,
    auto_load: bool,
    slice_mode: bool,
    preview_mode: bool,
    preview_volume: f32,
    preview_output: usize,
    folded: Vec<&'static str>,
}

pub struct Browser {
    page: Vec<usize>,
    sources: Vec<Source>,
    pub(crate) dir: Option<PathBuf>,
    pub(crate) entries: Vec<Entry>,
    /// The listing before the View filter.
    all: Vec<Entry>,
    /// Column headings: filter, columns and order.
    pub view: ListView,
    /// The column headings menu's anchor while open.
    headings_menu: Option<Vec<usize>>,
    selected: Option<usize>,
    /// Multiple selection (`CtrlTable` cmd / shift clicks); empty when
    /// only `selected` is.
    multi: Vec<usize>,
    /// Row to open when the press is released (second click, folders).
    pending_open: Option<usize>,
    /// The file being loaded and its progress ([re:1ae459]
    ///  [re:04782c], [re:60e1b2]
    ///  [re:12f2f4]).
    pub loading: Option<(std::path::PathBuf, f32)>,
    /// The listing is saved search results.
    saved: bool,
    /// A plain press on a row of a multiple selection: collapse to it on
    /// release unless it was dragged.
    collapse: Option<usize>,
    scroll: usize,
    /// The file list's sideways offset (px), its last drawn width and the
    /// widest name of the listing (measured when first drawn).
    hscroll: std::cell::Cell<f32>,
    list_w: std::cell::Cell<f32>,
    name_w: std::cell::Cell<Option<f32>>,
    /// The source list's scroll offset and last drawn height (px).
    source_scroll: std::cell::Cell<f32>,
    source_view_h: std::cell::Cell<f32>,
    history: Vec<PathBuf>,
    future: Vec<PathBuf>,
    pub(crate) auto_load: bool,
    /// `SliceModeButton`: audio files open the slicer instead of loading.
    pub(crate) slice_mode: bool,
    /// Audio file the slicer should open (taken by the editor).
    pub slice_request: Option<PathBuf>,
    /// `PreviewButton`: audio files preview when clicked.
    pub(crate) preview_mode: bool,
    preview_volume: f32,
    /// The listing is search results for these terms.
    search: Option<String>,
    /// Searches made this session (Searches source category).
    searches: Vec<String>,
    favourites: Vec<PathBuf>,
    /// Shortlists (name, files) and the one listed.
    shortlists: Vec<(String, Vec<PathBuf>)>,
    shortlist: Option<String>,
    /// The open context menu's selection is files only (shortlist items
    /// enabled).
    shortlist_ok: bool,
    /// Right-clicked entry with the file list menu open.
    menu_entry: Option<usize>,
    /// Actions of the open file list menu.
    menu: Vec<FileAction>,
    /// Header Options menu open ([re:5eecea]): 1 the
    /// menu, 2 its Preview output submenu.
    header_menu: u8,
    /// Preview output pair (1-based).
    pub preview_output: usize,
    /// Decodes previews off the editor thread and keeps the recent ones.
    previews: dreist_engine::preview::PreviewLoader,
    /// The audio last sent to the preview voice (its address) and its
    /// file; the file of a preview still decoding.
    pub(crate) previewed: Option<(usize, PathBuf)>,
    preview_pending: Option<PathBuf>,
    /// "Pads track browser location" (option `PadsTrackBrowser`).
    pub pads_track: bool,
    /// Search box menu and the advanced search pane.
    pane: crate::search::SearchPane,
    /// The open source list item menu: the item (source row) and actions.
    source_menu: Option<(usize, Vec<SourceAction>)>,
    /// Source row being renamed ("Set name...").
    renaming: Option<usize>,
    /// Source list categories folded by a click on their header.
    folded: std::collections::HashSet<&'static str>,
    /// Content pack artwork (`icon.png` in the pack folder) by pack.
    pack_icons: std::cell::RefCell<std::collections::HashMap<PathBuf, Option<dreist_gui::tiny_skia::Pixmap>>>,
    /// "Export to folder": the shortlist and whether to add the folder to
    /// the favourites, taken by the editor (folder dialog).
    pub export_request: Option<(String, bool)>,
    /// The navigator's buttons as last drawn (hit tests).
    nav: std::cell::RefCell<Vec<NavButton>>,
    /// Pressed navigator button.
    nav_pressed: Option<usize>,
    /// The open navigator menu: its folder and actions.
    nav_menu: Option<(PathBuf, Vec<NavAction>)>,
}

impl Browser {
    /// The app's menu closed without a pick (Escape, a click elsewhere):
    /// forget the menu kept open here, so a later pick in another menu is
    /// not taken for it.
    pub(crate) fn menu_dismissed(&mut self) {
        self.headings_menu = None;
        self.menu_entry = None;
        self.menu.clear();
        self.header_menu = 0;
        self.source_menu = None;
        self.nav_menu = None;
        self.pane.menu_dismissed();
    }
}

/// [re:2717b8] /
/// [re:970ae8]: lock everything unless everything is locked, then unlock.
pub fn toggle_lock_all(model: &mut Model, class: &str, count: usize) {
    let e = model.engine;
    let name = |i: usize| format!("{class}{i}");
    let all = (0..count).all(|i| {
        model.engine_node(e).and_then(|n| n.children.iter().find(|c| c.class == class && c.name.as_deref() == Some(&name(i)))).is_some_and(|n| n.attr("LockState").is_some_and(|v| v.trim() == "true"))
    });
    let eng = model.engine_mut(e);
    for i in 0..count {
        let n = eng.child_mut_or_insert(class, &name(i));
        if all {
            n.attrs.retain(|(k, _)| k != "LockState");
        } else {
            n.set("LockState", "true");
        }
    }
}

/// Whether every pad / pattern of the engine is locked (button state).
pub fn all_locked(model: &Model, class: &str, count: usize) -> bool {
    let e = model.engine;
    (0..count).all(|i| {
        model
            .engine_node(e)
            .and_then(|n| n.children.iter().find(|c| c.class == class && c.name.as_deref() == Some(&format!("{class}{i}"))))
            .is_some_and(|n| n.attr("LockState").is_some_and(|v| v.trim() == "true"))
    })
}

const HEADER_MENU: [&str; 9] = ["New shortlist", "New shortlist from selection", "", "Preview output ▸", "", "(Un)Lock all pads", "(Un)Lock all patterns", "", "Pads track browser location"];

/// File list context menu items ([re:05c1d3]
/// [re:9dbfe6]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum FileAction {
    SelectAll,
    SaveSearch,
    DeleteSliceInfo,
    DeleteAllSliceInfo,
    ConfirmDelete { all: bool },
    NoSlice(bool),
    Reveal,
    RevealFolder,
    ShortlistMenu,
    AddToShortlist(usize),
    AddToNewShortlist,
    RemoveFromShortlist,
    Favourite,
    FavouriteFolder,
    LoadRandom,
    None,
}

/// [re:5e37a7]: a [re:233db2] file
/// ("No slice") in a folder stops browser slicing there.
pub fn slicing_allowed(dir: &Path) -> bool {
    !dir.join(dreist_formats::legacy::NOSLICE_FILE).exists()
}

fn shortlists_path() -> Option<PathBuf> {
    crate::options::settings_dir().map(|d| d.join("Shortlists.txt"))
}

/// Shortlists file (the port's own; the original keeps `Shortlists.xml`):
/// `[name]` lines followed by file paths.
fn load_shortlists() -> Vec<(String, Vec<PathBuf>)> {
    parse_shortlists(&shortlists_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default())
}

fn parse_shortlists(text: &str) -> Vec<(String, Vec<PathBuf>)> {
    let mut v: Vec<(String, Vec<PathBuf>)> = Vec::new();
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(n) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            v.push((n.to_string(), Vec::new()));
        } else if let Some(last) = v.last_mut() {
            last.1.push(PathBuf::from(l));
        }
    }
    v
}

/// Saved search results ([re:5b9e85]): one
/// `<term>[ n].searchcache` per search, the result paths one per line.
fn searches_dir() -> Option<PathBuf> {
    crate::options::settings_dir().map(|d| d.join("Searches"))
}

fn load_saved_searches() -> Vec<String> {
    let Some(d) = searches_dir() else { return Vec::new() };
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "searchcache")).collect()).unwrap_or_default();
    v.sort();
    v.into_iter().map(|p| format!("cache:{}", p.display())).collect()
}

/// [re:c0f70d]: the first free
/// "<term>.searchcache" / "<term> <n>.searchcache".
fn save_search(term: &str, files: &[PathBuf]) -> Option<PathBuf> {
    let d = searches_dir()?;
    std::fs::create_dir_all(&d).ok()?;
    let safe: String = term.chars().map(|c| if c == '/' || c == ':' { '_' } else { c }).collect();
    let mut f = d.join(format!("{safe}.searchcache"));
    let mut n = 1;
    while f.exists() {
        f = d.join(format!("{safe} {n}.searchcache"));
        n += 1;
    }
    let text: String = files.iter().map(|p| format!("{}\n", p.display())).collect();
    dreist_formats::file::write_atomic(&f, text).ok()?;
    Some(f)
}

fn save_shortlists(v: &[(String, Vec<PathBuf>)]) {
    let Some(p) = shortlists_path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let mut text = String::new();
    for (n, files) in v {
        text.push_str(&format!("[{n}]\n"));
        for f in files {
            text.push_str(&format!("{}\n", f.display()));
        }
    }
    let _ = dreist_formats::file::write_atomic(p, text);
}

/// Up to 64 random audio files under `dir` ([re:64ec65],
/// "Load random sounds to pads").
pub fn random_sounds(dir: &Path, seed: u64) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in list(&d) {
            if e.dir {
                stack.push(e.path);
            } else if e.path.extension().is_some_and(|x| dreist_engine::audio::is_supported(&x.to_string_lossy())) {
                files.push(e.path);
            }
        }
        if files.len() > 20000 {
            break;
        }
    }
    let mut r = seed | 1;
    let mut out = Vec::new();
    while !files.is_empty() && out.len() < 64 {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        out.push(files.swap_remove((r % files.len() as u64) as usize));
    }
    out
}

/// Favourites file (the port's own; the original keeps
/// `<UserLocalSystem>/Favourites.xml`).
fn favourites_path() -> Option<PathBuf> {
    crate::options::settings_dir().map(|d| d.join("Favourites.txt"))
}

fn load_favourites() -> Vec<PathBuf> {
    favourites_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| t.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from).collect()).unwrap_or_default()
}

fn save_favourites(v: &[PathBuf]) {
    let Some(p) = favourites_path() else { return };
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let text: String = v.iter().map(|p| format!("{}\n", p.display())).collect();
    let _ = dreist_formats::file::write_atomic(p, text);
}

/// Source list item names and colour labels ([re:15ef1c];
/// the original keeps them in its Favourites / Searches /
/// Shortlists XML): the port's `SourceLabels.txt`, one
/// `key<TAB>name<TAB>colour index` line per item (key = its path).
fn labels_path() -> Option<PathBuf> {
    crate::options::settings_dir().map(|d| d.join("SourceLabels.txt"))
}

fn load_labels() -> Vec<(String, String, usize)> {
    let text = labels_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    text.lines()
        .filter_map(|l| {
            let mut it = l.split('\t');
            Some((it.next()?.to_string(), it.next().unwrap_or("").to_string(), it.next().and_then(|c| c.parse().ok()).unwrap_or(0)))
        })
        .collect()
}

/// An item's (name, colour index) labels.
fn label_of(labels: &[(String, String, usize)], path: &Path) -> (Option<String>, usize) {
    let key = path.to_string_lossy();
    labels.iter().find(|(k, _, _)| *k == key).map(|(_, n, c)| ((!n.is_empty()).then(|| n.clone()), *c)).unwrap_or((None, 0))
}

fn labels_get(path: &Path) -> (Option<String>, usize) {
    label_of(&load_labels(), path)
}

fn labels_set(path: &Path, name: Option<Option<&str>>, colour: Option<usize>) {
    let Some(f) = labels_path() else { return };
    let key = path.to_string_lossy().into_owned();
    let mut v = load_labels();
    let i = v.iter().position(|(k, _, _)| *k == key).unwrap_or_else(|| {
        v.push((key.clone(), String::new(), 0));
        v.len() - 1
    });
    if let Some(n) = name {
        v[i].1 = n.unwrap_or("").to_string();
    }
    if let Some(c) = colour {
        v[i].2 = c;
    }
    v.retain(|(_, n, c)| !n.is_empty() || *c != 0);
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let text: String = v.iter().map(|(k, n, c)| format!("{k}\t{n}\t{c}\n")).collect();
    let _ = dreist_formats::file::write_atomic(f, text);
}

/// Content packs removed from the source list ([re:3b2adc]
/// drops them from the content list; the folders
/// stay): `HiddenContent.txt`.
fn hidden_content() -> Vec<PathBuf> {
    crate::options::settings_dir().and_then(|d| std::fs::read_to_string(d.join("HiddenContent.txt")).ok()).map(|t| t.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect()).unwrap_or_default()
}

fn hide_content(p: &Path) {
    let Some(d) = crate::options::settings_dir() else { return };
    let mut v = hidden_content();
    v.push(p.to_path_buf());
    let _ = std::fs::create_dir_all(&d);
    let text: String = v.iter().map(|p| format!("{}\n", p.display())).collect();
    let _ = dreist_formats::file::write_atomic(d.join("HiddenContent.txt"), text);
}

/// A path navigator segment button ([re:68bb96]
/// [re:ef9964] / [re:22723d]).
#[derive(Clone, Debug, PartialEq)]
pub struct NavButton {
    pub x: f32,
    pub w: f32,
    pub label: String,
    /// Display name (its tooltip).
    pub display: String,
    /// Path index it navigates to: keeps that many
    /// + 1 components; -1 for the single non-path button.
    pub index: i32,
    pub last: bool,
}

/// Lay out the navigator for `parts` (path components, or one label for
/// search results / a shortlist when `path` is false) in `width`:
/// - Widths [re:b77cf0]: each part text width + 10, the last + 20 when
///   slicing is disallowed there.
/// - Fitting (total < width − 15): every part left to right.
/// - Else a ".." button (text width; "Navigate to parent folder", index
///   first − 1) then the tail parts that fit in width − 10 − w(".."); the
///   last one's display name gains " (No slice)" when slicing is
///   disallowed (only here: the fitting layout never adds it).
pub fn nav_layout(measure: &mut dyn FnMut(&str) -> f32, parts: &[String], path: bool, no_slice: bool, width: f32) -> Vec<NavButton> {
    if !path || parts.is_empty() {
        let label = parts.first().cloned().unwrap_or_else(|| "/".into());
        let w = measure(&label) + 5.0;
        return vec![NavButton { x: 0.0, w, display: label.clone(), label, index: -1, last: true }];
    }
    let mut widths: Vec<f32> = parts.iter().map(|p| measure(p) + 10.0).collect();
    if no_slice {
        *widths.last_mut().unwrap() += 20.0;
    }
    let total: f32 = widths.iter().sum();
    let n = parts.len();
    let mut out = Vec::new();
    let mut x = 0.0;
    if total < width - 15.0 {
        for i in 0..n {
            out.push(NavButton { x, w: widths[i], label: parts[i].clone(), display: parts[i].clone(), index: i as i32, last: i + 1 == n });
            x += widths[i];
        }
        return out;
    }
    let dots = measure("..");
    let first = if n < 2 {
        n - 1
    } else {
        let mut avail = width - 10.0 - dots;
        let mut k = n;
        loop {
            avail -= widths[k - 1];
            if avail < 0.0 || k <= 2 {
                break if avail < 0.0 { k } else { k - 2 };
            }
            k -= 1;
        }
    };
    out.push(NavButton { x: 0.0, w: dots, label: "..".into(), display: "Navigate to parent folder".into(), index: first as i32 - 1, last: false });
    x = dots;
    for i in first..n {
        let last = i + 1 == n;
        let display = if last && no_slice { format!("{} (No slice)", parts[i]) } else { parts[i].clone() };
        out.push(NavButton { x, w: widths[i], label: parts[i].clone(), display, index: i as i32, last });
        x += widths[i];
    }
    out
}

/// Path navigator segment menu ([re:1edecf]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum NavAction {
    DeleteSliceInfo,
    ConfirmDelete,
    NoSlice(bool),
    CopyPath,
    Reveal,
    Favourite,
    None,
}

/// Source list item menu actions ([re:4b8b2d]
/// [re:eee232]).
#[derive(Clone, Copy, Debug, PartialEq)]
enum SourceAction {
    Remove,
    ConfirmRemove,
    Reveal,
    SetName,
    ColourMenu,
    Colour(usize),
    Refresh,
    Export { favourite: bool },
    None,
}

pub const SOURCE_RENAME_EDIT: &str = "SourceNameEdit";

/// Options the browser keeps for every instance ([re:291f90]
/// [re:26dff0]): the folder shown last and the Preview, Auto load and Slice
/// buttons.
const LAST_PATH: &str = "BrowserLastPath";
const OPT_PREVIEW: &str = "AllocatorPlayPreview";
const OPT_AUTO_LOAD: &str = "AllocatorPreviewInPlace";
const OPT_SLICE: &str = "AllocatorAutoSlice";

/// The content packs: `DREIST_CONTENT`, else `Content` in the documents
/// folder.
pub fn content_dir() -> PathBuf {
    std::env::var_os("DREIST_CONTENT").map(PathBuf::from).unwrap_or_else(|| crate::options::documents_dir().join("Content"))
}

/// [re:5e37a7]: disallowing writes the no-slice file ("No slice") and
/// alerts when it cannot be created; allowing removes it, failures ignored.
fn change_noslice(app: &mut App, anchor: &[usize], dir: &Path, disallow: bool) {
    let f = dir.join(dreist_formats::legacy::NOSLICE_FILE);
    if !disallow {
        let _ = std::fs::remove_file(f);
    } else if std::fs::write(f, "No slice").is_err() {
        app.open_menu(anchor, vec!["Could not create no slice file in this location. Do you have right permission for this location?".into()], None);
    }
}

fn subdirs(p: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(p).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && !hidden(p)).collect()).unwrap_or_default();
    v.sort();
    v
}

thread_local! {
    static PINNED_DRIVES: std::cell::RefCell<Option<Vec<(String, PathBuf)>>> = const { std::cell::RefCell::new(None) };
}

/// List `drives` as the Drives category on this thread instead of the
/// machine's mounted volumes (the screens golden, which must not change
/// when a volume such as macOS's Recovery is mounted).
pub fn pin_drives(drives: Vec<(String, PathBuf)>) {
    PINNED_DRIVES.with(|d| *d.borrow_mut() = Some(drives));
}

/// The Drives category on Windows: the drive roots `A:` to `Z:`, network
/// drives among them.
#[cfg(windows)]
fn drives() -> Vec<(String, PathBuf)> {
    if let Some(v) = PINNED_DRIVES.with(|d| d.borrow().clone()) {
        return v;
    }
    (b'A'..=b'Z')
        .filter_map(|c| {
            let p = PathBuf::from(format!("{}:\\", c as char));
            // A mapped network drive is listed without being asked for an
            // answer: `is_dir` on a share that is not reachable waits for the
            // SMB timeout (three of them held the editor's first frame for
            // 21 s). Its contents wait for that when clicked.
            (win::is_remote(&p) || p.is_dir()).then(|| (format!("{}:", c as char), p))
        })
        .collect()
}

/// The Drives category elsewhere: the mounted volumes under `/`.
#[cfg(not(windows))]
fn drives() -> Vec<(String, PathBuf)> {
    if let Some(v) = PINNED_DRIVES.with(|d| d.borrow().clone()) {
        return v;
    }
    mounts(Path::new("/"), &std::env::var("USER").unwrap_or_default())
}

/// The drive roots on Windows.
#[cfg(windows)]
mod win {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    /// `GetDriveTypeW`: a network drive (the rest: fixed, removable, CD-ROM,
    /// RAM disk, 0 unknown, 1 no root — the one this asks about).
    const DRIVE_REMOTE: u32 = 4;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDriveTypeW(root_path_name: *const u16) -> u32;
    }

    /// Whether `root` is a network drive. The type comes from the local
    /// mapping table, so an unreachable share answers at once, where
    /// [`Path::is_dir`] would wait for it.
    pub fn is_remote(root: &Path) -> bool {
        let mut wide: Vec<u16> = root.as_os_str().encode_wide().collect();
        wide.push(0);
        // SAFETY: `wide` is a NUL-terminated UTF-16 path.
        unsafe { GetDriveTypeW(wide.as_ptr()) == DRIVE_REMOTE }
    }
}

/// The mounted volumes under `root`: macOS's `Volumes`, and Linux's
/// `media/<user>`, `run/media/<user>`, `media` and `mnt` (each once, the
/// user's own folder under `media` not as a volume).
#[cfg(not(windows))]
fn mounts(root: &Path, user: &str) -> Vec<(String, PathBuf)> {
    let mut v: Vec<PathBuf> = Vec::new();
    let user_media = root.join("media").join(user);
    for dir in [root.join("Volumes"), user_media.clone(), root.join("run/media").join(user), root.join("media"), root.join("mnt")] {
        for d in subdirs(&dir) {
            if !v.contains(&d) && (user.is_empty() || d != user_media) {
                v.push(d);
            }
        }
    }
    v.into_iter().filter_map(|p| Some((p.file_name()?.to_string_lossy().into_owned(), p))).collect()
}

/// Whether the browser leaves `p` out: Windows' hidden attribute and the
/// metadata macOS leaves on other drives there (a name may start with a
/// dot), a leading dot elsewhere.
pub(crate) fn hidden(p: &Path) -> bool {
    let Some(name) = p.file_name() else { return true };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        mac_metadata(&name.to_string_lossy()) || std::fs::metadata(p).is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
    }
    #[cfg(not(windows))]
    name.to_string_lossy().starts_with('.')
}

/// The files macOS writes next to others on drives without its metadata
/// (`._` resource forks, `.DS_Store`): not audio, though `._kick.wav`
/// looks like it.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn mac_metadata(name: &str) -> bool {
    name.starts_with("._") || name == ".DS_Store"
}

/// [re:5a7796]: the app's documents folder, its "Sampler Captures"
/// (where takes are saved), the user's Documents and Desktop, listed
/// whether they exist yet or not. The first is labelled with the app's
/// name, the others with their folder names.
fn places(home: &Path) -> Vec<(String, PathBuf)> {
    let docs = crate::options::documents_dir();
    vec![
        (dreist_formats::profile::get().product.to_string(), docs.clone()),
        ("Sampler Captures".to_string(), docs.join("Sampler Captures")),
        ("Documents".to_string(), home.join("Documents")),
        ("Desktop".to_string(), home.join("Desktop")),
    ]
}

fn sources(favourites: &[PathBuf], searches: &[String], shortlists: &[(String, Vec<PathBuf>)], folded: &std::collections::HashSet<&'static str>) -> Vec<Source> {
    let mut v = Vec::new();
    let home = dreist_formats::paths::home();
    let (labels, hidden) = (load_labels(), hidden_content());
    for cat in CATEGORIES {
        v.push(Source { label: cat.into(), path: None, header: true, cat, colour: 0 });
        if folded.contains(cat) {
            continue;
        }
        let items: Vec<(String, PathBuf)> = match cat {
            "Content" => subdirs(&content_dir()).into_iter().map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), p)).collect(),
            "Places" => places(&home),
            "Drives" => drives(),
            "Favourites" => favourites.iter().map(|p| (p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), p.clone())).collect(),
            // Searches carry the terms in a pseudo path.
            // (saved ones "cache:<file>").
            "Searches" => searches
                .iter()
                .map(|t| match t.strip_prefix("cache:") {
                    Some(f) => (Path::new(f).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), PathBuf::from(t)),
                    None => (t.clone(), PathBuf::from(format!("search:{t}"))),
                })
                .collect(),
            "Shortlists" => shortlists.iter().map(|(n, _)| (n.clone(), PathBuf::from(format!("shortlist:{n}")))).collect(),
            _ => Vec::new(),
        };
        for (label, path) in items {
            if cat == "Content" && hidden.contains(&path) {
                continue;
            }
            let (name, colour) = label_of(&labels, &path);
            v.push(Source { label: name.unwrap_or(label), path: Some(path), header: false, cat, colour });
        }
    }
    v
}

/// Search results as the file list shows them: it keeps only the items
/// it can open ([re:0d7c4e]: folders and the files the folder listing
/// shows), so a match of another type (a `.gsa`) is left out.
fn search_results(locs: &[(PathBuf, bool)], opts: &[crate::search::SearchOption], match_all: bool) -> Vec<Entry> {
    let mut v: Vec<Entry> = crate::search::scan(locs, opts, match_all).into_iter().filter(|(p, dir)| *dir || p.extension().is_some_and(listed)).map(|(p, dir)| Entry::scanned(p, dir)).collect();
    v.sort_by(|a, b| b.dir.cmp(&a.dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

fn list(dir: &Path) -> Vec<Entry> {
    let mut v: Vec<Entry> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| !hidden(p))
                // Folders (a project's `.samples` folder too, as the
                // original lists it) and the files the browser opens.
                .filter(|p| p.is_dir() || p.extension().is_some_and(listed))
                .map(Entry::new)
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.dir.cmp(&a.dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

/// Make every `AudioFileName` under `n` absolute against `samples`.
pub(crate) fn absolutise(n: &mut Node, samples: &Path) {
    if let Some((_, v)) = n.attrs.iter_mut().find(|(k, _)| k == "AudioFileName") {
        let rel = v.replace('\\', "/");
        if !Path::new(&rel).is_absolute() {
            *v = dreist_formats::model::resolve_sample(samples, &rel).to_string_lossy().into_owned();
        }
    }
    for c in &mut n.children {
        absolutise(c, samples);
    }
}

/// Put `file` into the selected layer of the document.
pub fn load_sample_into_doc(model: &mut Model, file: &Path) {
    let e = model.engine;
    let (p, l) = (model.pad[e], model.layer[e]);
    load_sample_into_layer(model, e, p, l, file);
}

/// A sample's name: the file stem (a REX ".truncated" suffix ignored).
pub fn sample_stem(file: &Path) -> String {
    let (f, _) = dreist_engine::rex::strip_truncated(file);
    f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Point layer (`e`, `p`, `l`) at an audio file
/// ([re:24af02]): nothing when the pad
/// or the layer is locked; the layer keeps its parameters unless the
/// `AllocatorClearLayersOnLoad` preference is on (then a fresh layer);
/// both envelope holds are set from the sample's length; the
/// pad is named "P<n> <file>" when its name is automatic (matches one of
/// its layers' files) or it has no samples, and it has at most one sample.
/// Returns whether the sample was loaded.
pub fn load_sample_into_layer(model: &mut Model, e: usize, p: usize, l: usize, file: &Path) -> bool {
    let locked = |n: Option<&Node>| n.is_some_and(Node::locked);
    if locked(model.pad_node(e, p)) || locked(model.layer_node(e, p, l)) {
        return false;
    }
    // [re:c5d89e]: a REX file loads as
    // "<file>.truncated" (slices at their musical positions, see
    // `dreist_engine::rex`).
    let rex_path;
    let file = if dreist_engine::rex::is_rex(file) && !dreist_engine::rex::strip_truncated(file).1 {
        rex_path = PathBuf::from(format!("{}.truncated", file.display()));
        rex_path.as_path()
    } else {
        file
    };
    let stem = sample_stem(file);
    // Pad name rule (before the new sample counts).
    let valid: Vec<String> = (0..crate::model::LAYERS)
        .filter_map(|k| model.layer_node(e, p, k).and_then(|n| n.attr("AudioFileName")).filter(|f| !f.is_empty()).map(|f| sample_stem(Path::new(&f.replace('\\', "/")))))
        .collect();
    let pad_name = model.pad_name(e, p).unwrap_or_default();
    let auto = valid.iter().any(|f| pad_name == format!("P{} {f}", p + 1));
    let rename = (auto || valid.is_empty()) && valid.len() < 2;
    let reset = crate::options::Options::load().bool("AllocatorClearLayersOnLoad", false);
    let eng = model.doc.child_mut_or_insert("Engine", &format!("Engine{e}"));
    let pad = eng.child_mut_or_insert("Pad", &format!("Pad{p}"));
    let layer = pad.child_mut_or_insert("Layer", &format!("Layer{l}"));
    if reset {
        *layer = Node::new("Layer", Some(&format!("Layer{l}")));
    }
    layer.children.retain(|c| c.class != "AudioFileMarkers");
    layer.set("AudioFileName", file.to_string_lossy());
    layer.child_mut_or_insert("FixedString", "LayerName").set("string", &stem);
    if let Some((frames, sr)) = dreist_engine::audio::info(file) {
        let n = layer.clone();
        let get = |q: dreist_formats::params::LayerParam| n.f32(q.name()).unwrap_or(q.default_value()).clamp(0.0, 1.0);
        let bound = n.attr("PlaybackMode").map(dreist_dsp::voice::PlaybackMode::canonical) == Some("OneShotLengthBound");
        let h = dreist_engine::hold::reset_hold_time(&get, bound, frames as f64, frames as f64, sr, false);
        layer.set("AmpEnvHold", h).set("FreeEnvHold", h);
    }
    if rename {
        pad.child_mut_or_insert("FixedString", "PadName").set("string", format!("P{} {stem}", p + 1));
    }
    true
}

/// Replace the selected engine's pads with a kit's.
pub fn load_kit_into_doc(model: &mut Model, kit: &Path) -> bool {
    let before = (!crate::project::restore_outputs()).then(|| model.doc.clone());
    let ok = load_kit_inner(model, kit);
    if let (true, Some(old)) = (ok, before) {
        crate::project::keep_outputs(&old, &mut model.doc);
    }
    ok
}

fn load_kit_inner(model: &mut Model, kit: &Path) -> bool {
    let Some(mut root) = crate::app::read_document(kit) else { return false };
    absolutise(&mut root, &dreist_formats::model::samples_dir(kit));
    let e = model.engine;
    let eng = model.doc.child_mut_or_insert("Engine", &format!("Engine{e}"));
    // [re:69fc26]: locked pads stay.
    let locked = |c: &Node| c.class == "Pad" && c.locked();
    let keep: Vec<String> = eng.children.iter().filter(|c| locked(c)).filter_map(|c| c.name.clone()).collect();
    eng.children.retain(|c| c.class != "Pad" || locked(c));
    eng.children.extend(root.children.into_iter().filter(|c| c.class == "Pad" && !c.name.as_ref().is_some_and(|n| keep.contains(n))));
    if let Some(stem) = kit.file_stem() {
        eng.set("KitName", stem.to_string_lossy());
    }
    true
}

impl Browser {
    pub fn build(skin: &mut Skin, root: &mut Ctrl, page: &[usize]) -> Result<Browser, EditorError> {
        let mut host = &mut *root;
        for &i in page {
            host = &mut host.children[i];
        }
        skin.mount(host, "Browser.skin").map_err(err)?;
        crate::search::SearchPane::mount(skin, host).map_err(err)?;
        if let Some(h) = host.find_mut("Header") {
            skin.mount(h, "Header.skin").map_err(err)?;
            // [re:9c477d]..[re:af9e3a]:
            // disabled: the Spinner (shown only while an
            // asynchronous search runs; the port's search is synchronous) and
            // LockPadsButton / LockPatternsButton (never shown again; the
            // Options menu has the (Un)Lock all items).
            for n in ["Spinner", "LockPadsButton", "LockPatternsButton"] {
                if let Some(c) = h.find_mut(n) {
                    c.visible = false;
                    c.enabled = false;
                }
            }
        }
        if let Some(b) = host.find_mut("Browser") {
            skin.mount(b, "FileList.skin").map_err(err)?;
        }
        // The code-drawn lists, headings and path change as a whole when
        // the folder changes: a repaint touching part of one repaints all
        // of it once its drawing changed (`optRepaintWhole`).
        host.walk_mut(&mut |c| {
            if matches!(c.overload.as_str(), "BrowserSourceList" | "BrowserFileList" | "BrowserFileHeadings" | "BrowserPathNavigator") {
                c.set_attr("optRepaintWhole", "true".into());
            }
        });
        // [re:291f90] / [re:297300]: the browser opens where it was last,
        // in any instance; else on the first content pack.
        let opts = crate::options::Options::load();
        let last = Some(PathBuf::from(opts.string(LAST_PATH, ""))).filter(|p| !p.as_os_str().is_empty() && p.is_dir());
        let start = last.or_else(|| subdirs(&content_dir()).into_iter().next());
        let mut b = Browser {
            page: page.to_vec(),
            sources: Vec::new(),
            dir: None,
            entries: Vec::new(),
            all: Vec::new(),
            view: ListView::load(),
            headings_menu: None,
            selected: None,
            multi: Vec::new(),
            saved: false,
            pending_open: None,
            loading: None,
            previews: Default::default(),
            previewed: None,
            preview_pending: None,
            collapse: None,
            scroll: 0,
            hscroll: Default::default(),
            list_w: Default::default(),
            name_w: Default::default(),
            source_scroll: Default::default(),
            source_view_h: Default::default(),
            history: Vec::new(),
            future: Vec::new(),
            auto_load: opts.bool(OPT_AUTO_LOAD, false),
            slice_mode: opts.bool(OPT_SLICE, false),
            slice_request: None,
            preview_mode: opts.bool(OPT_PREVIEW, false),
            preview_volume: 0.793_700_5,
            search: None,
            searches: Vec::new(),
            favourites: load_favourites(),
            shortlists: load_shortlists(),
            shortlist: None,
            shortlist_ok: false,
            menu_entry: None,
            menu: Vec::new(),
            header_menu: 0,
            pane: Default::default(),
            source_menu: None,
            renaming: None,
            folded: Default::default(),
            pack_icons: Default::default(),
            export_request: None,
            nav: Default::default(),
            nav_pressed: None,
            nav_menu: None,
            preview_output: 1,
            pads_track: crate::options::Options::load().bool("PadsTrackBrowser", false),
        };
        b.searches = load_saved_searches();
        b.sources = sources(&b.favourites, &b.searches, &b.shortlists, &b.folded);
        if let Some(d) = start {
            b.go(d, false);
        }
        Ok(b)
    }

    /// What the browser shows, for the next window of this plugin instance.
    pub fn view_state(&self) -> BrowserView {
        let mut folded: Vec<&'static str> = self.folded.iter().copied().collect();
        folded.sort_unstable();
        BrowserView {
            dir: self.dir.clone(),
            history: self.history.clone(),
            future: self.future.clone(),
            selected: self.selected,
            scroll: self.scroll,
            auto_load: self.auto_load,
            slice_mode: self.slice_mode,
            preview_mode: self.preview_mode,
            preview_volume: self.preview_volume,
            preview_output: self.preview_output,
            folded,
        }
    }

    /// Show what [`Browser::view_state`] kept.
    pub fn restore_view(&mut self, v: &BrowserView) {
        (self.auto_load, self.slice_mode, self.preview_mode) = (v.auto_load, v.slice_mode, v.preview_mode);
        (self.preview_volume, self.preview_output) = (v.preview_volume, v.preview_output);
        self.folded = v.folded.iter().copied().collect();
        self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
        if let Some(d) = &v.dir {
            self.go(d.clone(), false);
        }
        (self.history, self.future) = (v.history.clone(), v.future.clone());
        self.selected = v.selected.filter(|&i| i < self.entries.len());
        self.scroll = v.scroll.min(self.entries.len().saturating_sub(1));
    }

    /// Pads track browser: show `dir` unless it is already shown.
    pub fn follow(&mut self, dir: PathBuf) {
        if self.dir.as_ref() != Some(&dir) {
            self.go(dir, true);
        }
    }

    /// [re:971a71].
    pub fn previous_location(&self) -> Option<&Path> {
        self.history.last().map(PathBuf::as_path)
    }

    /// [re:ee28a0].
    pub fn next_location(&self) -> Option<&Path> {
        self.future.last().map(PathBuf::as_path)
    }

    /// Show a folder (pad menu "Open parent folder in browser").
    pub fn browse(&mut self, dir: PathBuf) {
        self.go(dir, true);
    }

    /// The Preview, Auto load and Slice buttons, for every later browser
    /// ([re:26dff0]).
    fn save_toggles(&self) {
        let mut o = crate::options::Options::load();
        o.set(OPT_PREVIEW, self.preview_mode);
        o.set(OPT_AUTO_LOAD, self.auto_load);
        o.set(OPT_SLICE, self.slice_mode);
        o.save();
    }

    fn go(&mut self, dir: PathBuf, record: bool) {
        if record {
            if let Some(d) = self.dir.take() {
                self.history.push(d);
                // A long browsing session keeps the recent places.
                if self.history.len() > HISTORY_KEPT {
                    self.history.remove(0);
                }
            }
            self.future.clear();
        }
        if let Some(t) = dir.to_str().and_then(|s| s.strip_prefix("search:")) {
            let t = t.to_string();
            self.run_search(&t);
            return;
        }
        if let Some(f) = dir.to_str().and_then(|s| s.strip_prefix("cache:")) {
            let text = std::fs::read_to_string(f).unwrap_or_default();
            let v = text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).map(Entry::new).collect();
            self.set_entries(v);
            self.search = Path::new(f).file_stem().map(|s| s.to_string_lossy().into_owned());
            self.shortlist = None;
            self.saved = true;
            self.selected = None;
            self.scroll = 0;
            self.multi.clear();
            return;
        }
        self.saved = false;
        if let Some(n) = dir.to_str().and_then(|s| s.strip_prefix("shortlist:")) {
            self.show_shortlist(n.to_string());
            return;
        }
        self.shortlist = None;
        // A favourite file: open its folder with it selected.
        let (dir, select) = if dir.is_file() { (dir.parent().map(Path::to_path_buf).unwrap_or(dir.clone()), Some(dir)) } else { (dir, None) };
        self.set_entries(list(&dir));
        if dir.is_dir() {
            let mut o = crate::options::Options::load();
            if o.string(LAST_PATH, "") != dir.to_string_lossy() {
                o.set(LAST_PATH, dir.to_string_lossy());
                o.save();
            }
        }
        self.dir = Some(dir);
        self.search = None;
        self.selected = select.and_then(|s| self.entries.iter().position(|e| e.path == s));
        self.scroll = 0;
        self.multi.clear();
    }

    /// A new listing: filtered and ordered by the column headings.
    fn set_entries(&mut self, v: Vec<Entry>) {
        self.all = v;
        self.hscroll.set(0.0);
        self.arrange();
    }

    /// Re-apply the View filter and the sort order, keeping the selected
    /// row's file selected.
    fn arrange(&mut self) {
        let keep = self.selected.and_then(|i| self.entries.get(i)).map(|e| e.path.clone());
        let mut v: Vec<Entry> = self.all.iter().filter(|e| self.view.shows(e)).cloned().collect();
        sort_entries(&mut v, self.view.sort, self.view.descending);
        self.entries = v;
        self.name_w.set(None);
        self.selected = keep.and_then(|p| self.entries.iter().position(|e| e.path == p));
        self.multi.clear();
    }

    /// [re:4f921b]: the shortlist's files.
    fn show_shortlist(&mut self, name: String) {
        let files = self.shortlists.iter().find(|(n, _)| *n == name).map(|(_, f)| f.clone()).unwrap_or_default();
        self.set_entries(files.into_iter().map(Entry::new).collect());
        self.shortlist = Some(name);
        self.search = None;
        self.selected = None;
        self.scroll = 0;
        self.multi.clear();
    }

    /// The navigator's parts: the folder's components, else one label
    /// ("Search Results", the shortlist's name).
    fn nav_parts(&self) -> (Vec<String>, bool) {
        if self.search.is_some() {
            return (vec!["Search Results".into()], false);
        }
        if let Some(n) = &self.shortlist {
            return (vec![n.clone()], false);
        }
        match &self.dir {
            Some(d) => (
                d.components()
                    .filter_map(|c| match c {
                        std::path::Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
                        _ => None,
                    })
                    .collect(),
                true,
            ),
            None => (Vec::new(), false),
        }
    }

    /// The folder button `index` navigates to.
    fn nav_target(&self, index: i32) -> Option<PathBuf> {
        let d = self.dir.as_ref()?;
        let (parts, path) = self.nav_parts();
        if !path || index < 0 {
            return None;
        }
        let keep = (index as usize + 1).min(parts.len());
        let mut p = PathBuf::from("/");
        for c in &parts[..keep] {
            p.push(c);
        }
        let _ = d;
        Some(p)
    }

    fn nav_hit(&self, x: f32) -> Option<usize> {
        self.nav.borrow().iter().position(|b| x >= b.x && x < b.x + b.w)
    }

    /// The navigator button under `x` (tooltips).
    pub fn nav_button_at(&self, x: f32) -> Option<NavButton> {
        self.nav_hit(x).and_then(|i| self.nav.borrow().get(i).cloned())
    }

    /// [re:1edecf]: the segment's folder menu.
    fn nav_items(&self, dir: &Path) -> Vec<(String, NavAction)> {
        let allowed = slicing_allowed(dir);
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "/".into());
        vec![
            ("Delete all slice information in this folder".into(), NavAction::DeleteSliceInfo),
            (if allowed { "Disallow slicing of files in this folder" } else { "Allow slicing of files in this folder" }.into(), NavAction::NoSlice(allowed)),
            (String::new(), NavAction::None),
            ("Copy path".into(), NavAction::CopyPath),
            ("Reveal in Finder".into(), NavAction::Reveal),
            (String::new(), NavAction::None),
            (format!("Add \"{name}\" to favourites"), NavAction::Favourite),
        ]
    }

    fn nav_action(&mut self, app: &mut App, anchor: &[usize], dir: PathBuf, a: NavAction) -> bool {
        match a {
            NavAction::DeleteSliceInfo => {
                let items = vec![
                    (dreist_gui::menu::item("Remove the slice information for all the files in this folder?", false), NavAction::None),
                    (dreist_gui::menu::item("This action cannot be undone!", false), NavAction::None),
                    (String::new(), NavAction::None),
                    ("Yes".to_string(), NavAction::ConfirmDelete),
                    ("No".into(), NavAction::None),
                ];
                let (labels, actions): (Vec<String>, Vec<NavAction>) = items.into_iter().unzip();
                self.nav_menu = Some((dir, actions));
                app.open_menu(anchor, labels, None);
                false
            }
            NavAction::ConfirmDelete => {
                let places = dreist_engine::gsa::places();
                for e in list(&dir).into_iter().filter(|e| !e.dir) {
                    for g in places.existing(&e.path) {
                        let _ = std::fs::remove_file(g);
                    }
                }
                true
            }
            NavAction::NoSlice(disallow) => {
                change_noslice(app, anchor, &dir, disallow);
                true
            }
            NavAction::CopyPath => {
                dreist_host::shell::copy_text(&dir.to_string_lossy());
                false
            }
            NavAction::Reveal => {
                dreist_host::shell::reveal(&[&dir]);
                false
            }
            NavAction::Favourite => {
                if !self.favourites.contains(&dir) {
                    self.favourites.push(dir);
                    save_favourites(&self.favourites);
                    self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
                }
                true
            }
            NavAction::None => false,
        }
    }

    /// The item menu [re:eee232] for source row `i` (category items only):
    /// Content — Remove, Reveal, colour; Places / Drives — Reveal;
    /// Favourites — Remove, Reveal, Set name, colour; Searches / Shortlists
    /// — Remove, Set name, colour, then Refresh search / Export to folder
    /// (and add as favourite).
    fn source_items(&self, i: usize) -> Vec<(String, SourceAction)> {
        let Some(src) = self.sources.get(i).filter(|s| !s.header) else { return Vec::new() };
        let cat = src.cat;
        let remove = !matches!(cat, "Places" | "Drives");
        let reveal = !matches!(cat, "Searches" | "Shortlists");
        let name = !matches!(cat, "Content" | "Places" | "Drives");
        let mut v = Vec::new();
        if remove {
            v.push((format!("Remove \"{}\"", src.label), SourceAction::Remove));
        }
        if reveal {
            v.push((format!("Reveal \"{}\" in Finder", src.label), SourceAction::Reveal));
        }
        if name || remove {
            v.push((String::new(), SourceAction::None));
        }
        if name {
            v.push(("Set name...".into(), SourceAction::SetName));
        }
        if remove {
            v.push(("Set colour label... ▸".into(), SourceAction::ColourMenu));
        }
        match cat {
            "Searches" => {
                v.push((String::new(), SourceAction::None));
                v.push(("Refresh search".into(), SourceAction::Refresh));
            }
            "Shortlists" => {
                v.push((String::new(), SourceAction::None));
                v.push(("Export to folder".into(), SourceAction::Export { favourite: false }));
                v.push(("Export to folder and add as favourite".into(), SourceAction::Export { favourite: true }));
            }
            _ => {}
        }
        v
    }

    fn source_action(&mut self, app: &mut App, anchor: &[usize], i: usize, a: SourceAction) -> bool {
        let Some(src) = self.sources.get(i).cloned() else { return false };
        let Some(path) = src.path.clone() else { return false };
        let open = |me: &mut Browser, app: &mut App, items: Vec<(String, SourceAction)>| {
            let (labels, actions): (Vec<String>, Vec<SourceAction>) = items.into_iter().unzip();
            me.source_menu = Some((i, actions));
            app.open_menu(anchor, labels, None);
        };
        match a {
            // Removing [re:95bd08] asks (Yes / No) first.
            SourceAction::Remove => {
                let q = format!("Are you sure you want to remove \"{}\". This action cannot be undone...", src.label);
                open(
                    self,
                    app,
                    vec![(dreist_gui::menu::item(q, false), SourceAction::None), (String::new(), SourceAction::None), ("Yes".into(), SourceAction::ConfirmRemove), ("No".into(), SourceAction::None)],
                );
                false
            }
            // [re:3b2adc]: favourites
            // leave the list, saved searches and shortlists lose their
            // files, content packs leave the content list.
            SourceAction::ConfirmRemove => {
                let key = path.to_string_lossy().into_owned();
                match src.cat {
                    "Favourites" => {
                        self.favourites.retain(|f| *f != path);
                        save_favourites(&self.favourites);
                    }
                    "Searches" => {
                        if let Some(f) = key.strip_prefix("cache:") {
                            let _ = std::fs::remove_file(f);
                        }
                        let term = key.strip_prefix("search:").unwrap_or(&key).to_string();
                        self.searches.retain(|t| *t != term && *t != key);
                    }
                    "Shortlists" => {
                        let n = key.strip_prefix("shortlist:").unwrap_or(&key).to_string();
                        self.shortlists.retain(|(s, _)| *s != n);
                        save_shortlists(&self.shortlists);
                        if self.shortlist.as_deref() == Some(n.as_str()) {
                            self.shortlist = None;
                            self.set_entries(Vec::new());
                        }
                    }
                    "Content" => hide_content(&path),
                    _ => return false,
                }
                labels_set(&path, Some(None), Some(0));
                self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
                true
            }
            SourceAction::Reveal => {
                dreist_host::shell::reveal(&[&path]);
                false
            }
            // [re:ecaf90]: an edit box over the row.
            SourceAction::SetName => {
                let Some(c) = app.ctrl(anchor).cloned() else { return false };
                let y = c.rect.y + (i as f32 * SOURCE_ROW - self.source_scroll.get()) as i32 + 2;
                let rect = dreist_gui::ctrl::Rect::new(c.rect.x + SOURCE_TEXT_X as i32 - 2, y, (c.rect.w - SOURCE_TEXT_X as i32 - 2).max(40), SOURCE_ROW as i32 - 4);
                app.open_edit_box(&anchor[..anchor.len() - 1], SOURCE_RENAME_EDIT, rect, src.label.clone());
                self.renaming = Some(i);
                true
            }
            SourceAction::ColourMenu => {
                self.source_menu = Some((i, (0..=crate::padmenu::COLOURS.len()).map(SourceAction::Colour).collect()));
                app.open_menu(anchor, vec![crate::padmenu::colour_grid_item()], None);
                false
            }
            // Colour label [re:86689a] (cell 0 = none).
            SourceAction::Colour(k) => {
                labels_set(&path, None, Some(k));
                self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
                true
            }
            // [re:51bf3d]: run it again.
            SourceAction::Refresh => {
                let key = path.to_string_lossy().into_owned();
                match key.strip_prefix("search:") {
                    Some(t) => {
                        let t = t.to_string();
                        self.run_search(&t);
                    }
                    None => self.go(path, true),
                }
                true
            }
            SourceAction::Export { favourite } => {
                let key = path.to_string_lossy().into_owned();
                self.export_request = key.strip_prefix("shortlist:").map(|n| (n.to_string(), favourite));
                false
            }
            SourceAction::None => false,
        }
    }

    /// [re:af0614]: the shortlist's
    /// files copied into `<dir>/<name>`, which joins the favourites when
    /// asked.
    pub fn export_shortlist(&mut self, name: &str, dir: &Path, favourite: bool) -> std::io::Result<PathBuf> {
        let to = dir.join(name);
        std::fs::create_dir_all(&to)?;
        let files = self.shortlists.iter().find(|(n, _)| n == name).map(|(_, f)| f.clone()).unwrap_or_default();
        for f in files {
            if let Some(n) = f.file_name() {
                if f.is_dir() {
                    continue;
                }
                std::fs::copy(&f, to.join(n))?;
            }
        }
        if favourite && !self.favourites.contains(&to) {
            self.favourites.push(to.clone());
            save_favourites(&self.favourites);
            self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
        }
        Ok(to)
    }

    /// The rename commit ([re:16e4b7] →
    /// [re:b5847b]): shortlists take the new name,
    /// other items show it.
    fn commit_source_name(&mut self, app: &mut App, path: &[usize], text: &str) {
        let parent = path[..path.len() - 1].to_vec();
        if let Some(c) = app.ctrl_mut(&parent) {
            c.children.retain(|k| k.name != SOURCE_RENAME_EDIT);
        }
        let Some(i) = self.renaming.take() else { return };
        let Some(src) = self.sources.get(i).cloned() else { return };
        let Some(p) = src.path else { return };
        let name = text.trim();
        if name.is_empty() {
            return;
        }
        if src.cat == "Shortlists" {
            let old = p.to_string_lossy().strip_prefix("shortlist:").unwrap_or_default().to_string();
            if !self.shortlists.iter().any(|(n, _)| n == name) {
                if let Some(s) = self.shortlists.iter_mut().find(|(n, _)| *n == old) {
                    s.0 = name.to_string();
                }
                save_shortlists(&self.shortlists);
                let colour = labels_get(&p).1;
                labels_set(&p, Some(None), Some(0));
                labels_set(&PathBuf::from(format!("shortlist:{name}")), None, Some(colour));
                if self.shortlist.as_deref() == Some(old.as_str()) {
                    self.shortlist = Some(name.to_string());
                }
            }
        } else {
            labels_set(&p, Some(Some(name)), None);
        }
        self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
    }

    /// [re:6fa118]: "Shortlist n".
    fn new_shortlist(&mut self, files: Vec<PathBuf>) -> usize {
        let n = (1..).find(|k| !self.shortlists.iter().any(|(s, _)| *s == format!("Shortlist {k}"))).unwrap_or(1);
        self.shortlists.push((format!("Shortlist {n}"), files));
        save_shortlists(&self.shortlists);
        self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
        self.shortlists.len() - 1
    }

    /// The file list context menu for entry `i` ([re:9dbfe6]): with two or
    /// more rows selected the reveal / shortlist / favourite items act on
    /// the whole selection.
    fn file_menu(&mut self, i: usize) -> Vec<(String, FileAction)> {
        use dreist_gui::menu::item;
        let entry = self.entries.get(i).cloned();
        let name = entry.as_ref().map(|e| e.name.clone()).unwrap_or_default();
        let sel: Vec<Entry> = self.selection().into_iter().filter_map(|k| self.entries.get(k).cloned()).collect();
        let many = sel.len() >= 2;
        let search = self.search.is_some();
        let listing = search || self.shortlist.is_some();
        let files_only = !sel.is_empty() && sel.iter().all(|e| !e.dir);
        let folders_only = !sel.is_empty() && sel.iter().all(|e| e.dir);
        let mut v = vec![("Select all".to_string(), FileAction::SelectAll), (String::new(), FileAction::None)];
        let gsa = entry.as_ref().is_some_and(|e| dreist_engine::gsa::places().find(&e.path).is_some());
        v.push((item("Delete slice information", gsa), FileAction::DeleteSliceInfo));
        v.push(("Delete all slice information in this folder".into(), FileAction::DeleteAllSliceInfo));
        if let (Some(d), false) = (&self.dir, listing) {
            let allowed = slicing_allowed(d);
            v.push((if allowed { "Disallow slicing of files in this folder" } else { "Allow slicing of files in this folder" }.into(), FileAction::NoSlice(allowed)));
        }
        v.push((String::new(), FileAction::None));
        v.push((if many { "Reveal selected items in Finder".to_string() } else { format!("Reveal \"{name}\" in Finder") }, FileAction::Reveal));
        v.push((item("Reveal current folder in Finder", !listing), FileAction::RevealFolder));
        v.push((String::new(), FileAction::None));
        let label = if many {
            "Add selected to shortlist ▸".to_string()
        } else {
            let stem = entry.as_ref().and_then(|e| e.path.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            format!("Add {stem} to shortlist ▸")
        };
        self.shortlist_ok = files_only;
        v.push((label, FileAction::ShortlistMenu));
        if self.shortlist.is_some() {
            v.push((if many { "Remove selected items from this shortlist".to_string() } else { format!("Remove \"{name}\" from this shortlist") }, FileAction::RemoveFromShortlist));
        }
        v.push((String::new(), FileAction::None));
        let fav = if many { "Add selected items to favourites".to_string() } else { format!("Add \"{name}\" to favourites") };
        v.push((item(fav, folders_only), FileAction::Favourite));
        if !listing {
            v.push(("Add current folder to favourites".into(), FileAction::FavouriteFolder));
        } else if search && !self.saved && self.shortlist.is_none() {
            v.push(("Save search results".into(), FileAction::SaveSearch));
        }
        v.push((String::new(), FileAction::None));
        v.push(("Load random sounds to pads".into(), FileAction::LoadRandom));
        v
    }

    /// The menu's target rows: the selection.
    fn menu_targets(&self) -> Vec<Entry> {
        self.selection().into_iter().filter_map(|k| self.entries.get(k).cloned()).collect()
    }

    fn file_action(&mut self, app: &mut App, anchor: &[usize], a: FileAction, model: &mut Model, out: &mut Vec<Command>) -> bool {
        let open = |items: Vec<(String, FileAction)>, app: &mut App, me: &mut Browser| {
            let (labels, actions): (Vec<String>, Vec<FileAction>) = items.into_iter().unzip();
            me.menu = actions;
            app.open_menu(anchor, labels, None);
        };
        match a {
            FileAction::SelectAll => {
                self.multi = (0..self.entries.len()).collect();
                if self.multi.len() < 2 {
                    self.selected = self.multi.pop();
                }
                true
            }
            // [re:d4b4cd] → [re:edf64c]
            // [re:fa659c]: the saved search joins the Searches category.
            FileAction::SaveSearch => {
                let files: Vec<PathBuf> = self.entries.iter().map(|e| e.path.clone()).collect();
                let term = self.search.clone().unwrap_or_default();
                if let Some(f) = save_search(&term, &files) {
                    self.searches.push(format!("cache:{}", f.display()));
                    self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
                }
                true
            }
            // Deleting the slice analysis [re:0b8b32] asks first.
            FileAction::DeleteSliceInfo | FileAction::DeleteAllSliceInfo => {
                let all = a == FileAction::DeleteAllSliceInfo;
                let q = if all { "Remove the slice information for all the files in this folder?" } else { "Remove the slice information for all the selected files?" };
                open(
                    vec![
                        (dreist_gui::menu::item(q, false), FileAction::None),
                        (dreist_gui::menu::item("This action cannot be undone!", false), FileAction::None),
                        (String::new(), FileAction::None),
                        ("Yes".into(), FileAction::ConfirmDelete { all }),
                        ("No".into(), FileAction::None),
                    ],
                    app,
                    self,
                );
                false
            }
            // [re:0b8b32]: every selected row's `.gsa`.
            FileAction::ConfirmDelete { all } => {
                let files: Vec<PathBuf> = if all { self.entries.iter().filter(|e| !e.dir).map(|e| e.path.clone()).collect() } else { self.menu_targets().into_iter().map(|e| e.path).collect() };
                let places = dreist_engine::gsa::places();
                for f in files {
                    for g in places.existing(&f) {
                        let _ = std::fs::remove_file(g);
                    }
                }
                true
            }
            FileAction::NoSlice(disallow) => {
                if let Some(d) = &self.dir {
                    change_noslice(app, anchor, d, disallow);
                }
                true
            }
            FileAction::Reveal | FileAction::RevealFolder => {
                let ts: Vec<PathBuf> = if a == FileAction::Reveal { self.menu_targets().into_iter().map(|e| e.path).collect() } else { self.dir.clone().into_iter().collect() };
                if !ts.is_empty() {
                    dreist_host::shell::reveal(&ts);
                }
                false
            }
            FileAction::ShortlistMenu => {
                // Enabled only when the selection is files only.
                let ok = self.shortlist_ok;
                let mut items: Vec<(String, FileAction)> = self.shortlists.iter().enumerate().map(|(k, (n, _))| (dreist_gui::menu::item(n.clone(), ok), FileAction::AddToShortlist(k))).collect();
                if !items.is_empty() {
                    items.push((String::new(), FileAction::None));
                }
                items.push((dreist_gui::menu::item("Add to new shortlist", ok), FileAction::AddToNewShortlist));
                open(items, app, self);
                false
            }
            FileAction::AddToShortlist(k) => {
                let paths: Vec<PathBuf> = self.menu_targets().into_iter().map(|e| e.path).collect();
                if let Some((_, files)) = self.shortlists.get_mut(k) {
                    for p in paths {
                        if !files.contains(&p) {
                            files.push(p);
                        }
                    }
                }
                save_shortlists(&self.shortlists);
                true
            }
            FileAction::AddToNewShortlist => {
                let paths: Vec<PathBuf> = self.menu_targets().into_iter().map(|e| e.path).collect();
                if paths.is_empty() {
                    return false;
                }
                self.new_shortlist(paths);
                true
            }
            FileAction::RemoveFromShortlist => {
                let Some(name) = self.shortlist.clone() else { return false };
                let gone: Vec<PathBuf> = self.menu_targets().into_iter().map(|e| e.path).collect();
                if let Some((_, files)) = self.shortlists.iter_mut().find(|(n, _)| *n == name) {
                    files.retain(|f| !gone.contains(f));
                }
                save_shortlists(&self.shortlists);
                self.show_shortlist(name);
                true
            }
            // Folders only; already
            // present favourites stay.
            FileAction::Favourite | FileAction::FavouriteFolder => {
                let ts: Vec<PathBuf> = if a == FileAction::Favourite { self.menu_targets().into_iter().filter(|e| e.dir).map(|e| e.path).collect() } else { self.dir.clone().into_iter().collect() };
                for t in ts {
                    if !self.favourites.contains(&t) {
                        self.favourites.push(t);
                    }
                }
                save_favourites(&self.favourites);
                self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
                true
            }
            FileAction::LoadRandom => {
                let Some(d) = self.dir.clone() else { return false };
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_nanos() as u64).unwrap_or(1);
                let files = random_sounds(&d, seed);
                if files.is_empty() {
                    return false;
                }
                let e = model.engine;
                for (p, f) in files.iter().enumerate() {
                    load_sample_into_layer(model, e, p, 0, f);
                }
                out.push(model.rebuild_command());
                true
            }
            FileAction::None => false,
        }
    }

    /// Quick search ([re:111944]): one
    /// "File name Contains <text>" option over the current folder (sub
    /// folders and favourites as the search box menu sets them).
    fn run_search(&mut self, terms: &str) {
        let v = self.scan(&[crate::search::SearchOption::name_contains(terms)], false);
        self.set_entries(v);
        self.search = Some(terms.to_string());
        self.saved = false;
        if !self.searches.iter().any(|s| s == terms) {
            self.searches.push(terms.to_string());
            self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
        }
        self.selected = None;
        self.scroll = 0;
        self.multi.clear();
    }

    /// Search locations ([re:b4f753]): the last folder
    /// shown, plus the favourites when "Search within favourites" is on.
    fn scan(&self, opts: &[crate::search::SearchOption], match_all: bool) -> Vec<Entry> {
        let deep = self.pane.sub_folders;
        let mut locs = vec![(self.dir.clone().unwrap_or_else(content_dir), deep)];
        if self.pane.favourites {
            locs.extend(self.favourites.iter().filter(|f| f.is_dir()).map(|f| (f.clone(), deep)));
        }
        search_results(&locs, opts, match_all)
    }

    /// Advanced search pane "Search".
    fn run_advanced(&mut self, opts: &[crate::search::SearchOption], match_all: bool) {
        let v = self.scan(opts, match_all);
        self.set_entries(v);
        self.search = Some("Advanced search".into());
        self.saved = false;
        self.selected = None;
        self.scroll = 0;
        self.multi.clear();
    }

    /// Preview an audio file ([re:8e7ba7]): at once when it is cached or
    /// decodes quickly, else from [`Browser::poll_preview`] once decoded.
    fn preview(&mut self, path: &Path, out: &mut Vec<Command>) {
        match self.previews.request(path, PREVIEW_WAIT) {
            Some(d) => {
                self.previewed = Some((std::sync::Arc::as_ptr(&d) as usize, path.to_path_buf()));
                out.push(Command::Preview(Some(d)));
            }
            None => self.preview_pending = Some(path.to_path_buf()),
        }
    }

    /// A preview whose file finished decoding (called every frame).
    pub fn poll_preview(&mut self, out: &mut Vec<Command>) {
        if let Some(d) = self.previews.take_ready() {
            self.previewed = self.preview_pending.take().map(|p| (std::sync::Arc::as_ptr(&d) as usize, p));
            out.push(Command::Preview(Some(d)));
        }
    }

    /// Whether the slicer takes this entry (Slice on, an audio file in a
    /// folder that allows slicing).
    fn slices(&self, en: &Entry) -> bool {
        let ext = en.path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        !en.dir && self.slice_mode && dreist_engine::audio::is_supported(&ext) && en.path.parent().is_none_or(slicing_allowed)
    }

    /// Whether a press on this file acts on it ([re:29be50]): it loads
    /// (Auto load, or Slice where the slicer takes it) or previews (Preview,
    /// an audio file).
    fn acts_on_press(&self, en: &Entry) -> bool {
        let ext = en.path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        !en.dir && (self.auto_load || self.slices(en) || self.preview_mode && dreist_engine::audio::is_supported(&ext))
    }

    #[cfg(test)]
    pub fn set_preview_mode(&mut self, on: bool) {
        self.preview_mode = on;
    }

    #[cfg(test)]
    pub fn pane_sub_folders(&self) -> bool {
        self.pane.sub_folders
    }

    #[cfg(test)]
    pub fn test_shortlist(&mut self, files: Vec<PathBuf>) -> String {
        let k = self.new_shortlist(files);
        self.shortlists[k].0.clone()
    }

    #[cfg(test)]
    pub fn source_row(&self, label: &str) -> Option<(usize, usize)> {
        self.sources.iter().position(|s| s.label == label).map(|i| (i, self.sources[i].colour))
    }

    #[cfg(test)]
    pub fn entry_paths(&self) -> Vec<PathBuf> {
        self.entries.iter().map(|e| e.path.clone()).collect()
    }

    /// The names the list shows, in order.
    #[cfg(test)]
    pub fn shown_names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.shown().to_string()).collect()
    }

    /// Selected rows ([re:bfc142]).
    pub fn selection(&self) -> Vec<usize> {
        if self.multi.is_empty() { self.selected.into_iter().collect() } else { self.multi.clone() }
    }

    /// [re:fb6b2b]: the selected entries'
    /// paths. A drag ends any pending collapse of the selection.
    pub fn drag_items(&self) -> Vec<PathBuf> {
        self.selection().into_iter().filter_map(|i| self.entries.get(i)).map(|e| e.path.clone()).collect()
    }

    /// The press became a drag: keep the multiple selection.
    /// The Auto load toggle (the slicer extracts live with it on).
    pub fn auto_load(&self) -> bool {
        self.auto_load
    }

    pub fn drag_started(&mut self) {
        self.collapse = None;
        self.pending_open = None;
    }

    /// Open or close the advanced search pane.
    pub fn toggle_search_pane(&mut self, app: &mut App) {
        let open = !self.pane.is_open();
        self.pane.set_open(app, &self.page, open);
    }

    pub fn page(&self) -> &[usize] {
        &self.page
    }

    pub fn sync(&mut self, app: &mut App, model: &Model) {
        self.pane.sync(app, &self.page);
        let (lp, lt) = (all_locked(model, "Pad", 64), all_locked(model, "StepPattern", 24));
        if let Some(page) = app.ctrl_mut(&self.page) {
            if let Some(b) = page.find_mut("LockPadsButton") {
                b.on = lp;
            }
            if let Some(b) = page.find_mut("LockPatternsButton") {
                b.on = lt;
            }
        }
        let auto = self.auto_load;
        let Some(page) = app.ctrl_mut(&self.page) else { return };
        if let Some(b) = page.find_mut("AutoAllocateButton") {
            b.on = auto;
        }
        if let Some(b) = page.find_mut("SliceModeButton") {
            b.on = self.slice_mode;
        }
        if let Some(b) = page.find_mut("PreviewButton") {
            b.on = self.preview_mode;
        }
        if let Some(b) = page.find_mut("PreviewVolume") {
            b.value = self.preview_volume;
        }
    }

    fn open(&mut self, i: usize, model: &mut Model, out: &mut Vec<Command>) -> bool {
        let Some(en) = self.entries.get(i).cloned() else { return false };
        if en.dir {
            self.go(en.path, true);
            return true;
        }
        let ext = en.path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        self.loading = Some((en.path.clone(), 0.0));
        // Guru files: preset → a new document, kit → the
        // current engine, pattern → the current slot, bank → all slots.
        if let Some(k) = crate::guru::kind(&en.path) {
            let e = model.engine;
            let r = match k {
                crate::guru::Kind::Preset => {
                    out.push(Command::LoadProject(en.path));
                    return true;
                }
                crate::guru::Kind::Kit => crate::guru::import_kit(&mut model.doc, e, &en.path),
                crate::guru::Kind::Bank => crate::guru::import_bank(&mut model.doc, e, &en.path),
                crate::guru::Kind::Pattern => {
                    let slot = model.current_pattern(e);
                    crate::guru::import_pattern(&mut model.doc, e, slot, &en.path)
                }
            };
            if r.is_ok() {
                out.push(model.rebuild_command());
            }
            return r.is_ok();
        }
        let kind = dreist_formats::profile::doc_kind(&ext);
        match ext.as_str() {
            _ if kind == Some(dreist_formats::profile::DocKind::Project) => out.push(Command::LoadProject(en.path)),
            _ if kind == Some(dreist_formats::profile::DocKind::Kit) => {
                if load_kit_into_doc(model, &en.path) {
                    out.push(model.rebuild_command());
                }
            }
            // [re:271b80]: Slice opens the slicer on the file, Preview
            // also plays it; Auto load loads it, then Preview plays it.
            e if dreist_engine::audio::is_supported(e) && self.slices(&en) => {
                if self.preview_mode {
                    self.preview(&en.path, out);
                }
                self.slice_request = Some(en.path);
            }
            e if dreist_engine::audio::is_supported(e) && self.preview_mode && !self.auto_load => self.preview(&en.path, out),
            e if dreist_engine::audio::is_supported(e) => {
                load_sample_into_doc(model, &en.path);
                out.push(model.rebuild_command());
                if self.preview_mode {
                    self.preview(&en.path, out);
                }
            }
            _ => return false,
        }
        true
    }

    pub fn handle(&mut self, app: &mut App, model: &mut Model, ev: &UiEvent, out: &mut Vec<Command>) -> bool {
        if let Some(a) = self.pane.handle(app, &self.page, ev) {
            match a {
                crate::search::PaneAction::Handled => {}
                crate::search::PaneAction::Quick(t) => self.run_search(&t),
                crate::search::PaneAction::Run(o, m) => self.run_advanced(&o, m),
            }
            return true;
        }
        match ev {
            UiEvent::TextCommitted { path, name, text } if name == "SearchBox" && path.starts_with(&self.page) => {
                let t = text.trim().to_string();
                if t.is_empty() {
                    if let Some(d) = self.dir.clone() {
                        self.go(d, false);
                    }
                } else {
                    self.pane.add_recent(&t);
                    self.run_search(&t);
                }
                true
            }
            UiEvent::ValueChanged { path, name, value, .. } if name == "PreviewVolume" && path.starts_with(&self.page) => {
                self.preview_volume = *value;
                out.push(crate::command::msg(dreist_engine::binding::id::SET_PREVIEW_VOLUME, &[], &[*value]));
                true
            }
            // Path navigator buttons: a click navigates
            // ([re:0bd1bd] → [re:77c628]),
            // a right press opens the folder menu.
            UiEvent::Mouse { overload, kind: MouseKind::Down, x, .. } if overload == "BrowserPathNavigator" => {
                self.nav_pressed = self.nav_hit(*x);
                false
            }
            UiEvent::Mouse { overload, kind: MouseKind::Up, x, .. } if overload == "BrowserPathNavigator" => {
                let Some(i) = self.nav_pressed.take().filter(|&i| self.nav_hit(*x) == Some(i)) else { return false };
                let index = self.nav.borrow()[i].index;
                match self.nav_target(index) {
                    Some(p) => {
                        self.go(p, true);
                        true
                    }
                    None => false,
                }
            }
            UiEvent::Mouse { path, overload, kind: MouseKind::RightDown, x, .. } if overload == "BrowserPathNavigator" => {
                let Some(i) = self.nav_hit(*x) else { return false };
                let index = self.nav.borrow()[i].index;
                let Some(dir) = self.nav_target(index) else { return false };
                let (labels, actions): (Vec<String>, Vec<NavAction>) = self.nav_items(&dir).into_iter().unzip();
                self.nav_menu = Some((dir, actions));
                app.open_menu(path, labels, None);
                true
            }
            UiEvent::MenuSelected { anchor, index, .. } if self.nav_menu.is_some() && anchor.starts_with(&self.page) => {
                let Some((dir, actions)) = self.nav_menu.take() else { return false };
                let a = actions.get(*index).copied().unwrap_or(NavAction::None);
                let anchor = anchor.clone();
                self.nav_action(app, &anchor, dir, a)
            }
            // Source list item menu ([re:4b8b2d]).
            UiEvent::Mouse { path, overload, kind: MouseKind::RightDown, y, .. } if overload == "BrowserSourceList" => {
                let i = self.source_row_at(*y);
                let items = self.source_items(i);
                if items.is_empty() {
                    return false;
                }
                let (labels, actions): (Vec<String>, Vec<SourceAction>) = items.into_iter().unzip();
                self.source_menu = Some((i, actions));
                app.open_menu(path, labels, None);
                true
            }
            UiEvent::MenuSelected { anchor, index, .. } if self.source_menu.is_some() && anchor.starts_with(&self.page) => {
                let Some((i, actions)) = self.source_menu.take() else { return false };
                let a = actions.get(*index).copied().unwrap_or(SourceAction::None);
                let anchor = anchor.clone();
                self.source_action(app, &anchor, i, a)
            }
            UiEvent::TextCommitted { path, name, text } if name == SOURCE_RENAME_EDIT => {
                let (path, text) = (path.clone(), text.clone());
                self.commit_source_name(app, &path, &text);
                true
            }
            // Column headings: a click sorts by the column (again: the
            // other direction); right click: View, Columns and Sort by.
            UiEvent::Mouse { path, overload, kind, x, .. } if overload == "BrowserFileHeadings" => {
                let w = app.ctrl(path).map(|c| c.rect.w as f32).unwrap_or(0.0);
                match kind {
                    MouseKind::Down => {
                        let x = x + self.hscroll.get();
                        let Some(&(k, ..)) = self.view.columns(self.content_w(w)).iter().find(|(_, cx, cw)| x >= *cx && x < cx + cw) else { return false };
                        self.view.click(k);
                        self.view.save();
                        self.arrange();
                        true
                    }
                    MouseKind::RightDown => {
                        self.headings_menu = Some(path.clone());
                        app.open_menu(path, self.view.menu(), None);
                        true
                    }
                    _ => false,
                }
            }
            UiEvent::MenuSelected { anchor, index, .. } if self.headings_menu.as_ref() == Some(anchor) => {
                self.headings_menu = None;
                if !self.view.pick(*index) {
                    return false;
                }
                self.view.save();
                self.arrange();
                true
            }
            // File list context menu.
            UiEvent::Mouse { path, overload, kind: MouseKind::RightDown, y, .. } if overload == "BrowserFileList" => {
                if self.dir.is_none() && self.entries.is_empty() {
                    return false;
                }
                let i = self.scroll + (*y / FILE_ROW) as usize;
                // A row outside the selection becomes the only selection.
                if i < self.entries.len() && !self.selection().contains(&i) {
                    self.selected = Some(i);
                    self.multi.clear();
                }
                self.menu_entry = Some(i);
                let (labels, actions): (Vec<String>, Vec<FileAction>) = self.file_menu(i).into_iter().unzip();
                self.menu = actions;
                app.open_menu(path, labels, None);
                true
            }
            UiEvent::MenuSelected { anchor, index, .. } if anchor.starts_with(&self.page) && !self.menu.is_empty() => {
                let a = std::mem::take(&mut self.menu).get(*index).copied().unwrap_or(FileAction::None);
                let anchor = anchor.clone();
                let r = self.file_action(app, &anchor, a, model, out);
                if self.menu.is_empty() {
                    self.menu_entry = None;
                }
                r
            }
            // The source list scrolls a row per wheel line.
            UiEvent::Wheel { overload, dy, .. } if overload == "BrowserSourceList" => {
                self.source_scroll.set(self.source_scroll.get() - dy * SOURCE_ROW);
                self.clamp_source_scroll();
                true
            }
            // A sideways swipe or shift + wheel scrolls long names into view.
            UiEvent::Wheel { overload, dx, .. } if overload == "BrowserFileList" && *dx != 0.0 => {
                self.hscroll.set(self.hscroll.get() - dx * FILE_HSTEP);
                self.clamp_hscroll(self.list_w.get());
                true
            }
            UiEvent::Wheel { overload, dy, .. } if overload == "BrowserFileList" => {
                self.scroll_by(-(dy.round() as i32) * 3);
                true
            }
            UiEvent::Mouse { path, overload, kind: MouseKind::Up, x, y } if overload == "BrowserFileList" => {
                let inside = app.ctrl(path).is_some_and(|c| *x >= 0.0 && *y >= 0.0 && *x < c.rect.w as f32 && *y < c.rect.h as f32);
                if let Some(i) = self.pending_open.take().filter(|_| inside) {
                    return self.open(i, model, out);
                }
                if let Some(i) = self.collapse.take() {
                    self.multi.clear();
                    self.selected = Some(i);
                    return true;
                }
                false
            }
            UiEvent::Mouse { overload, kind: MouseKind::Down, y, .. } if overload == "BrowserSourceList" => {
                let i = self.source_row_at(*y);
                match self.sources.get(i).cloned() {
                    Some(Source { path: Some(p), .. }) => {
                        self.go(p, true);
                        true
                    }
                    // A header folds or unfolds its category.
                    Some(Source { header: true, cat, .. }) => {
                        if !self.folded.remove(cat) {
                            self.folded.insert(cat);
                        }
                        self.sources = sources(&self.favourites, &self.searches, &self.shortlists, &self.folded);
                        true
                    }
                    _ => false,
                }
            }
            UiEvent::Mouse { overload, kind: MouseKind::Down, y, .. } if overload == "BrowserFileList" => {
                let i = self.scroll + (*y / FILE_ROW) as usize;
                if i >= self.entries.len() {
                    return false;
                }
                // cmd toggles the row, shift extends from the anchor.
                if app.mods.cmd || app.mods.shift {
                    let mut set = self.selection();
                    if app.mods.shift {
                        let a = self.selected.unwrap_or(i);
                        set = (a.min(i)..=a.max(i)).collect();
                    } else if let Some(k) = set.iter().position(|&s| s == i) {
                        set.remove(k);
                    } else {
                        set.push(i);
                        set.sort_unstable();
                    }
                    if !app.mods.shift {
                        self.selected = if set.contains(&i) { Some(i) } else { set.first().copied() };
                    }
                    self.multi = if set.len() > 1 { set } else { Vec::new() };
                    return true;
                }
                if self.multi.len() > 1 && self.multi.contains(&i) {
                    self.collapse = Some(i);
                    return true;
                }
                self.multi.clear();
                let again = self.selected == Some(i);
                self.selected = Some(i);
                // A second click / a folder opens on release, unless the
                // press turned into a drag.
                if again || self.entries[i].dir {
                    self.pending_open = Some(i);
                } else if self.acts_on_press(&self.entries[i]) {
                    // Selecting a file loads (Auto load) or previews it
                    // (Preview) on the press.
                    self.open(i, model, out);
                }
                true
            }
            // Header Options ([re:5eecea] [re:ea2f28]).
            UiEvent::MenuSelected { index, .. } if self.header_menu == 2 => {
                self.header_menu = 0;
                self.preview_output = (*index + 1).min(32);
                out.push(crate::command::msg(dreist_engine::binding::id::SET_PREVIEW_OUTPUT, &[], &[self.preview_output as f32]));
                true
            }
            UiEvent::MenuSelected { index, .. } if self.header_menu == 1 => {
                self.header_menu = 0;
                match *index {
                    0 => {
                        self.new_shortlist(Vec::new());
                    }
                    1 => {
                        let files = self.drag_items();
                        self.new_shortlist(files);
                    }
                    3 => {
                        // Output pairs ([re:d686a0]).
                        if let Some(p) = app.root.path_of("ToolButton").filter(|p| p.starts_with(&self.page)) {
                            let items = (1..=32).map(|k| if k == 1 { "Main".to_string() } else { format!("Sub output {} / {}", 2 * k - 3, 2 * k - 2) }).collect();
                            self.header_menu = 2;
                            app.open_menu(&p, items, Some(self.preview_output - 1));
                        }
                        return false;
                    }
                    5 => toggle_lock_all(model, "Pad", 64),
                    6 => toggle_lock_all(model, "StepPattern", 24),
                    8 => {
                        self.pads_track = !self.pads_track;
                        let mut o = crate::options::Options::load();
                        o.set("PadsTrackBrowser", self.pads_track);
                        o.save();
                    }
                    _ => {}
                }
                true
            }
            UiEvent::Clicked { path, name, .. } if path.starts_with(&self.page) => match name.as_str() {
                "ToolButton" => {
                    let mut items: Vec<String> = HEADER_MENU.iter().map(|s| s.to_string()).collect();
                    if self.pads_track {
                        items[8] = format!("✓ {}", items[8]);
                    }
                    self.header_menu = 1;
                    app.open_menu(path, items, None);
                    false
                }
                "LockPadsButton" => {
                    toggle_lock_all(model, "Pad", 64);
                    true
                }
                "LockPatternsButton" => {
                    toggle_lock_all(model, "StepPattern", 24);
                    true
                }
                "ParentButton" => {
                    if let Some(p) = self.dir.as_ref().and_then(|d| d.parent()).map(Path::to_path_buf) {
                        self.go(p, true);
                    }
                    true
                }
                "EnterButton" => self.selected.is_some_and(|i| self.open(i, model, out)),
                "RefreshButton" => {
                    if let Some(d) = self.dir.clone() {
                        self.go(d, false);
                    }
                    true
                }
                "PrevLocnButton" => {
                    if let Some(p) = self.history.pop() {
                        if let Some(d) = self.dir.take() {
                            self.future.push(d);
                        }
                        self.go(p, false);
                    }
                    true
                }
                "NextLocnButton" => {
                    if let Some(p) = self.future.pop() {
                        if let Some(d) = self.dir.take() {
                            self.history.push(d);
                        }
                        self.go(p, false);
                    }
                    true
                }
                "NextFileButton" | "PrevFileButton" => {
                    let n = self.entries.len();
                    if n > 0 {
                        let cur = self.selected.unwrap_or(0);
                        let i = if name == "NextFileButton" { (cur + 1).min(n - 1) } else { cur.saturating_sub(1) };
                        self.selected = Some(i);
                        let en = &self.entries[i];
                        if (self.auto_load || self.preview_mode || self.slices(en)) && !en.dir {
                            self.open(i, model, out);
                        }
                    }
                    true
                }
                "PreviewButton" => {
                    self.preview_mode = !self.preview_mode;
                    self.save_toggles();
                    true
                }
                "StopButton" => {
                    self.previews.cancel();
                    out.push(Command::Preview(None));
                    true
                }
                "AutoAllocateButton" => {
                    self.auto_load = !self.auto_load;
                    self.save_toggles();
                    true
                }
                "SliceModeButton" => {
                    self.slice_mode = !self.slice_mode;
                    self.save_toggles();
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }

    pub fn draw(&self, r: &Renderer, p: &mut Painter, c: &Ctrl) -> bool {
        let s = r.styles;
        let (w, h) = (c.rect.w as f32, c.rect.h as f32);
        match c.overload.as_str() {
            "BrowserSourceList" => {
                p.fill_rect(RectF::new(0.0, 0.0, w, h), s.colour("BrowserSourceListStyle", "colFill", Colour::WHITE));
                let font = s.font(SOURCE_STYLE);
                let text = s.colour(SOURCE_STYLE, "colText", Colour::BLACK);
                // [re:305087]: the selected row in the table's
                // colRowSelection; the text keeps colText.
                let sel = s.colour("BrowserSourceListStyle", "colRowSelection", Colour::BLACK);
                let paper = s.colour("BrowserSourceListStyle", "colFill", Colour::WHITE);
                let paper = if paper.a == 0 { Colour::WHITE } else { paper };
                self.source_view_h.set(h);
                self.clamp_source_scroll();
                let off = self.source_scroll.get();
                for (i, src) in self.sources.iter().enumerate() {
                    let y = i as f32 * SOURCE_ROW - off;
                    if y > h {
                        break;
                    }
                    if y + SOURCE_ROW < 0.0 {
                        continue;
                    }
                    let current = src.path.is_some() && src.path == self.dir;
                    // [re:305087]: a colour label
                    // fills the row.
                    if let Some(c) = src.colour.checked_sub(1).and_then(|k| crate::padmenu::COLOURS.get(k)).and_then(|c| u32::from_str_radix(&c[1..], 16).ok()) {
                        p.fill_rect(RectF::new(0.0, y, w, SOURCE_ROW), Colour::rgba((c >> 16) as u8, (c >> 8) as u8, c as u8, 255));
                    }
                    if current {
                        p.fill_rect(RectF::new(0.0, y, w, SOURCE_ROW), sel);
                    }
                    if src.header {
                        // Disclosure triangle: down when open, right when folded.
                        let (cx, cy) = (8.0, y + SOURCE_ROW / 2.0);
                        let tri =
                            if self.folded.contains(src.cat) { [(cx - 2.5, cy - 4.0), (cx - 2.5, cy + 4.0), (cx + 3.5, cy)] } else { [(cx - 4.0, cy - 2.5), (cx + 4.0, cy - 2.5), (cx, cy + 3.5)] };
                        p.fill_polygon(&tri, text);
                        p.text(RectF::new(16.0, y, w - 20.0, SOURCE_ROW), &src.label, text, &font, HAlign::Left, VAlign::Center);
                    } else {
                        let icon = RectF::new(16.0, y + (SOURCE_ROW - 16.0) / 2.0, 16.0, 16.0);
                        self.source_icon(p, src, icon, text, paper);
                        p.text(RectF::new(SOURCE_TEXT_X, y, w - SOURCE_TEXT_X - 4.0, SOURCE_ROW), &src.label, text, &font, HAlign::Left, VAlign::Center);
                    }
                }
                // A thumb while the rows overflow (ScrollbarStyle).
                let total = self.sources.len() as f32 * SOURCE_ROW;
                if total > h && h > 0.0 {
                    let th = (h * h / total).max(8.0);
                    let ty = off / (total - h) * (h - th);
                    let col = s.colour("ScrollbarStyle", "colAltFill", text);
                    p.fill_rounded(RectF::new(w - 9.0, ty + 1.0, 7.0, th - 2.0), 3.0, [true; 4], col);
                }
                true
            }
            "BrowserFileList" => {
                let font = s.font(ITEM_STYLE);
                let text = s.colour(ITEM_STYLE, "colText", Colour::BLACK);
                let busy = s.colour(ITEM_STYLE, "colAltFill", Colour::BLACK);
                let sel = s.colour(LIST_STYLE, "colRowSelection", Colour::BLACK);
                let paper = s.colour(LIST_STYLE, "colFill", Colour::WHITE);
                let paper = if paper.a == 0 { Colour::WHITE } else { paper };
                // `optColourAlternate`: every other row in colAltFill.
                let alt = s.bool(LIST_STYLE, "optColourAlternate", false).then(|| s.colour(LIST_STYLE, "colAltFill", Colour::WHITE));
                let rows = (h / FILE_ROW) as usize + 1;
                self.measure_names(p, &font);
                self.list_w.set(w);
                let off = self.clamp_hscroll(w);
                let full = self.content_w(w);
                let cols = self.view.columns(full);
                for (k, en) in self.entries.iter().enumerate().skip(self.scroll).take(rows) {
                    let y = (k - self.scroll) as f32 * FILE_ROW;
                    let selected = if self.multi.is_empty() { self.selected == Some(k) } else { self.multi.contains(&k) };
                    if selected {
                        p.fill_rect(RectF::new(0.0, y, w, FILE_ROW), sel);
                    } else if let Some(a) = alt.filter(|_| k % 2 == 1) {
                        p.fill_rect(RectF::new(0.0, y, w, FILE_ROW), a);
                    }
                    // The loading bar ([re:68977d]): colAltFill,
                    // (2, 2, (w − 4)·p, h − 2) while 0 < p ≤ 1.
                    if let Some((_, pr)) = self.loading.as_ref().filter(|(lp, pr)| *lp == en.path && *pr > 0.0 && *pr <= 1.0) {
                        p.fill_rect(RectF::new(2.0, y + 2.0, (w - 4.0) * pr, FILE_ROW - 2.0), busy.with_alpha(0.6));
                    }
                    // Every row has its kind's icon, as in the original.
                    let icon = RectF::new(4.0 - off, y + 2.0, 14.0, 14.0);
                    if en.dir {
                        folder_icon(p, icon, text, paper);
                    } else {
                        file_icon(p, icon, view_kind(en) == Some(0), text, paper);
                    }
                    let name_w = cols[0].2;
                    p.text(RectF::new(NAME_X - off, y, name_w - NAME_X - 4.0, FILE_ROW), en.shown(), text, &font, HAlign::Left, VAlign::Center);
                    for &(k, cx, cw) in &cols[1..] {
                        let cx = cx - off;
                        let t = if k == 1 {
                            type_text(en)
                        } else if en.dir {
                            String::new()
                        } else {
                            size_text(file_size(en))
                        };
                        let align = if k == 2 { HAlign::Right } else { HAlign::Left };
                        p.text(RectF::new(cx + 4.0, y, cw - 8.0, FILE_ROW), &t, text, &font, align, VAlign::Center);
                    }
                }
                // A sideways thumb while the names overflow (ScrollbarStyle).
                if full > w && w > 0.0 {
                    let tw = (w * w / full).max(8.0);
                    let tx = off / (full - w) * (w - tw);
                    let col = s.colour("ScrollbarStyle", "colAltFill", text);
                    p.fill_rounded(RectF::new(tx + 1.0, h - 9.0, tw - 2.0, 7.0), 3.0, [true; 4], col);
                }
                true
            }
            "BrowserFileHeadings" => {
                // The table header: a colFill bar, colAltBorder dividers.
                let st = "BrowserListViewHeaderStyle";
                p.fill_rect(RectF::new(0.0, 0.0, w, h), s.colour(st, "colFill", Colour::rgba(186, 188, 189, 255)));
                let border = s.colour(st, "colAltBorder", Colour::BLACK);
                let text = s.colour(st, "colText", Colour::BLACK);
                let font = s.font(ITEM_STYLE);
                p.line(0.0, h - 0.5, w, h - 0.5, border, 1.0);
                self.measure_names(p, &font);
                let off = self.hscroll.get();
                for (k, cx, cw) in self.view.columns(self.content_w(w)) {
                    let cx = cx - off;
                    if cx > 0.0 {
                        p.line(cx + 0.5, 0.0, cx + 0.5, h, border, 1.0);
                    }
                    let left = if k == 0 { NAME_X } else { 4.0 };
                    p.text(RectF::new(cx + left, 0.0, (cw - left - 14.0).max(0.0), h), SORT_COLUMNS[k], text, &font, HAlign::Left, VAlign::Center);
                    if self.view.sort == k {
                        // Sort direction at the right: down for A to Z.
                        let (ax, ay) = (cx + cw - 10.0, h / 2.0);
                        let tri = if self.view.descending { [(ax - 3.5, ay + 2.0), (ax + 3.5, ay + 2.0), (ax, ay - 2.5)] } else { [(ax - 3.5, ay - 2.0), (ax + 3.5, ay - 2.0), (ax, ay + 2.5)] };
                        p.fill_polygon(&tri, text);
                    }
                }
                true
            }
            "BrowserPathNavigator" => {
                // [re:312200]: text at (2, 0,
                // w − 4, h); a chevron (w − 10, 0) → (w, h/2) → (w − 10, h)
                // after every button but the last, which gets a right edge
                // line and, for "(No slice)", a 10 point star at
                // (w − 10, h/2) (radii 0.4h / 0.15h) in the text colour.
                let st = "BrowserPathNavStyle";
                let font = s.font(st);
                let text = s.colour(st, "colText", Colour::BLACK);
                let border = s.colour(st, "colBorder", Colour::BLACK);
                let (parts, is_path) = self.nav_parts();
                let no_slice = is_path && self.dir.as_deref().is_some_and(|d| !slicing_allowed(d));
                let fonts = &mut *p.fonts;
                let buttons = nav_layout(&mut |t: &str| fonts.measure(&font, t).0, &parts, is_path, no_slice, w);
                for b in &buttons {
                    let x0 = b.x;
                    if b.last {
                        p.line(x0 + b.w + 0.5, 0.5, x0 + b.w + 0.5, h + 0.5, border, 1.0);
                        if b.display.contains("(No slice)") {
                            let (cx, cy) = (x0 + b.w - 10.0, h * 0.5);
                            let pts: Vec<(f32, f32)> = (0..10)
                                .map(|k| {
                                    let r = if k % 2 == 0 { 0.4 * h } else { 0.15 * h };
                                    let a = std::f32::consts::PI * (k as f32 / 5.0) - std::f32::consts::FRAC_PI_2;
                                    (cx + r * a.cos(), cy + r * a.sin())
                                })
                                .collect();
                            p.fill_polygon(&pts, text);
                        }
                    } else {
                        p.line(x0 + b.w - 10.0, 0.0, x0 + b.w, h * 0.5, border, 1.0);
                        p.line(x0 + b.w - 10.0, h, x0 + b.w, h * 0.5, border, 1.0);
                    }
                    p.text(RectF::new(x0 + 2.0, 0.0, (b.w - 4.0).max(0.0), h), &b.label, text, &font, HAlign::Left, VAlign::Center);
                }
                *self.nav.borrow_mut() = buttons;
                true
            }
            _ => false,
        }
    }

    /// `e_notifyFileLoadProgress` 0x143: the loading row's fraction; 1.5
    /// ends it. True when it changed.
    pub fn load_progress(&mut self, f: f32) -> bool {
        let Some((_, p)) = self.loading.as_mut() else { return false };
        if (f - 1.5).abs() <= 1e-6 {
            self.loading = None;
            return true;
        }
        let changed = (*p - f).abs() > 1e-6;
        *p = f;
        changed
    }

    /// The source row at `y` in the list (scrolled).
    fn source_row_at(&self, y: f32) -> usize {
        ((y + self.source_scroll.get()).max(0.0) / SOURCE_ROW) as usize
    }

    /// Keep the source list's offset within its rows.
    fn clamp_source_scroll(&self) {
        let max = (self.sources.len() as f32 * SOURCE_ROW - self.source_view_h.get()).max(0.0);
        self.source_scroll.set(self.source_scroll.get().clamp(0.0, max));
    }

    /// Number of source list rows.
    pub fn sources_len(&self) -> usize {
        self.sources.len()
    }

    /// Source list scroll offset (px).
    pub fn source_scroll(&self) -> f32 {
        self.source_scroll.get()
    }

    /// Measure the listing's widest name once (the sideways extent).
    fn measure_names(&self, p: &mut Painter, font: &dreist_gui::style::FontSpec) {
        if self.name_w.get().is_none() {
            let w = self.entries.iter().map(|e| p.fonts.measure(font, e.shown()).0).fold(0.0, f32::max);
            self.name_w.set(Some(w));
        }
    }

    /// The file list's full width for a view `w` wide: the widest name
    /// and the shown columns, at least `w`.
    fn content_w(&self, w: f32) -> f32 {
        let mut full = NAME_X + self.name_w.get().unwrap_or(0.0) + 8.0;
        if self.view.type_column {
            full += TYPE_W;
        }
        if self.view.size_column {
            full += SIZE_W;
        }
        full.max(w)
    }

    /// Keep the sideways offset within the names for a view `w` wide.
    fn clamp_hscroll(&self, w: f32) -> f32 {
        let v = self.hscroll.get().clamp(0.0, (self.content_w(w) - w).max(0.0));
        self.hscroll.set(v);
        v
    }

    /// File list sideways offset (px).
    pub fn hscroll(&self) -> f32 {
        self.hscroll.get()
    }

    /// Mouse wheel / scroll support for the file list.
    pub fn scroll_by(&mut self, rows: i32) {
        let max = self.entries.len().saturating_sub(1);
        self.scroll = (self.scroll as i32 + rows).clamp(0, max as i32) as usize;
    }
}

impl Browser {
    /// A source row's 16 px icon: the content pack's artwork (`icon.png`
    /// in its folder) or an outline glyph for the kind of place.
    fn source_icon(&self, p: &mut Painter, src: &Source, r: RectF, ink: Colour, paper: Colour) {
        let Some(path) = &src.path else { return };
        if src.cat == "Content" {
            let mut cache = self.pack_icons.borrow_mut();
            let img = cache.entry(path.clone()).or_insert_with(|| dreist_gui::tiny_skia::Pixmap::load_png(path.join("icon.png")).ok());
            if let Some(img) = img {
                draw_image(p, img, r);
                return;
            }
        }
        match src.cat {
            "Places" if *path == crate::options::documents_dir() => house_icon(p, r, ink, paper),
            "Places" if path.file_name().is_some_and(|n| n == "Desktop") => monitor_icon(p, r, ink, paper),
            "Drives" => disk_icon(p, r, ink, paper),
            _ => folder_icon(p, r, ink, paper),
        }
    }
}

/// `img` scaled into `r` (control coordinates).
fn draw_image(p: &mut Painter, img: &dreist_gui::tiny_skia::Pixmap, r: RectF) {
    p.image(img, r);
}

/// Outline folder: a tabbed body in `paper` with a 1 px `ink` edge.
fn folder_icon(p: &mut Painter, r: RectF, ink: Colour, paper: Colour) {
    let (x, y, w, h) = (r.x.round() + 0.5, r.y.round() + 0.5, r.w.round() - 1.0, r.h.round() - 1.0);
    let top = y + h * 0.25;
    let pts = [(x, top), (x, y + h * 0.9), (x + w, y + h * 0.9), (x + w, top + 2.0), (x + w * 0.45, top + 2.0), (x + w * 0.35, top), (x, top)];
    p.fill_polygon(&pts, paper);
    p.polyline(&pts, ink, 1.0);
    p.line(x, top + 2.0, x + w * 0.45, top + 2.0, ink, 1.0);
}

/// Outline page with a folded corner (a file); audio files carry a
/// small waveform.
fn file_icon(p: &mut Painter, r: RectF, audio: bool, ink: Colour, paper: Colour) {
    let (x, y, w, h) = (r.x.round() + 0.5, r.y.round() + 0.5, r.w.round() - 1.0, r.h.round() - 1.0);
    let (l, rr, fold) = (x + w * 0.15, x + w * 0.85, w * 0.3);
    let pts = [(l, y), (rr - fold, y), (rr, y + fold), (rr, y + h), (l, y + h), (l, y)];
    p.fill_polygon(&pts, paper);
    p.polyline(&pts, ink, 1.0);
    p.polyline(&[(rr - fold, y), (rr - fold, y + fold), (rr, y + fold)], ink, 1.0);
    if audio {
        let mid = y + h * 0.62;
        let k = (rr - l) / 6.0;
        let wave: Vec<(f32, f32)> = [0.0, 0.25, -0.3, 0.2, -0.15, 0.1, 0.0].iter().enumerate().map(|(i, a)| (l + k * i as f32 * 0.82 + 1.0, mid - a * h)).collect();
        p.polyline(&wave, ink, 1.0);
    } else {
        for f in [0.5, 0.65, 0.8] {
            p.line(l + 2.0, y + h * f, rr - 2.0, y + h * f, ink, 1.0);
        }
    }
}

/// Outline house (the home folder).
fn house_icon(p: &mut Painter, r: RectF, ink: Colour, paper: Colour) {
    let (x, y, w, h) = (r.x.round() + 0.5, r.y.round() + 0.5, r.w.round() - 1.0, r.h.round() - 1.0);
    let eave = y + h * 0.45;
    let pts = [(x + w * 0.5, y + h * 0.1), (x + w, eave), (x + w * 0.85, eave), (x + w * 0.85, y + h * 0.9), (x + w * 0.15, y + h * 0.9), (x + w * 0.15, eave), (x, eave), (x + w * 0.5, y + h * 0.1)];
    p.fill_polygon(&pts, paper);
    p.polyline(&pts, ink, 1.0);
    p.stroke_rect(RectF::new((x + w * 0.4).round() + 0.5, (y + h * 0.62).round() + 0.5, (w * 0.2).round().max(2.0), (h * 0.28).round()), ink, 1.0);
}

/// Outline monitor (the desktop).
fn monitor_icon(p: &mut Painter, r: RectF, ink: Colour, paper: Colour) {
    let (x, y, w, h) = (r.x.round() + 0.5, r.y.round() + 0.5, r.w.round() - 1.0, r.h.round() - 1.0);
    let screen = RectF::new(x, y + h * 0.12, w, (h * 0.6).round());
    p.fill_rect(screen, paper);
    p.stroke_rect(screen, ink, 1.0);
    let base = (y + h * 0.9).round() + 0.5;
    p.line(x + w * 0.5, screen.y + screen.h, x + w * 0.5, base, ink, 1.0);
    p.line(x + w * 0.25, base, x + w * 0.75, base, ink, 1.0);
}

/// Outline disk (a drive).
fn disk_icon(p: &mut Painter, r: RectF, ink: Colour, paper: Colour) {
    let (x, y, w, h) = (r.x.round() + 0.5, r.y.round() + 0.5, r.w.round() - 1.0, r.h.round() - 1.0);
    let body = RectF::new(x, (y + h * 0.3).round() + 0.5, w, (h * 0.45).round());
    p.fill_rounded(body, 2.0, [true; 4], paper);
    p.stroke_rounded(body, 2.0, [true; 4], ink, 1.0);
    p.fill_ellipse(RectF::new(x + w - 5.0, body.y + body.h / 2.0 - 1.5, 3.0, 3.0), ink);
}

#[cfg(test)]
mod search_tests {
    use super::*;

    #[test]
    fn search_lists_only_what_the_file_list_opens() {
        let d = std::env::temp_dir().join(format!("dreist-search-types-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Omid folder")).unwrap();
        for f in ["02 Omid.wav", "02 Omid.gsa", "Omid notes.txt", "Omid.geist"] {
            std::fs::write(d.join(f), b"").unwrap();
        }
        let v = search_results(&[(d.clone(), false)], &[crate::search::SearchOption::name_contains("omid")], false);
        let names: Vec<String> = v.iter().map(|e| e.path.file_name().unwrap().to_string_lossy().into_owned()).collect();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(names, ["Omid folder", "02 Omid.wav", "Omid.geist"]);
    }

    #[test]
    fn compressed_audio_is_listed_as_audio() {
        for e in ["flac", "OGG", "mp3", "wav", "aif"] {
            assert!(listed(std::ffi::OsStr::new(e)) && crate::search::is_audio(e), "{e}");
        }
        assert!(!listed(std::ffi::OsStr::new("m4a")));
    }

    /// Repro: Drives listed macOS's `/Volumes` only, so it stayed empty on
    /// Linux, where removable drives mount under `/media/<user>`,
    /// `/run/media/<user>`, `/media` or `/mnt`.
    #[cfg(not(windows))]
    #[test]
    fn drives_list_the_linux_mounts() {
        let root = std::env::temp_dir().join(format!("dreist-drives-{}", std::process::id()));
        for d in ["media/sam/USB", "run/media/sam/Disk", "media/cdrom", "mnt/data"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let names: Vec<String> = mounts(&root, "sam").into_iter().map(|(n, _)| n).collect();
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(names, ["USB", "Disk", "cdrom", "data"]);
    }

    #[cfg(windows)]
    #[test]
    fn drives_list_the_windows_drive_roots() {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        assert!(drives().iter().any(|(n, p)| *n == system && p == Path::new(&format!("{system}\\"))), "{:?}", drives());
    }

    /// A mapped network drive whose share is unreachable (a laptop away from
    /// its NAS, say) makes a plain `is_dir` on its root wait for the SMB
    /// timeout: three of them held the editor's browser — and with it every
    /// launch, the first frame included — for 21 s.
    #[cfg(windows)]
    #[test]
    fn drives_do_not_wait_for_unreachable_network_drives() {
        let t = std::time::Instant::now();
        let found = drives();
        let spent = t.elapsed();
        assert!(spent < std::time::Duration::from_secs(2), "drives() took {spent:?}: {found:?}");
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        assert!(found.iter().any(|(n, _)| *n == system), "{found:?}");
    }

    #[test]
    fn path_navigator_layout() {
        // 6 px per character.
        let mut m = |t: &str| t.len() as f32 * 6.0;
        let parts: Vec<String> = ["Users", "me", "Kits"].iter().map(|s| s.to_string()).collect();
        let b = nav_layout(&mut m, &parts, true, false, 300.0);
        assert_eq!(b.iter().map(|b| (b.x, b.w, b.index, b.last)).collect::<Vec<_>>(), vec![(0.0, 40.0, 0, false), (40.0, 22.0, 1, false), (62.0, 34.0, 2, true)]);
        // Too narrow: ".." then the tail that fits in w − 10 − 12.
        let b = nav_layout(&mut m, &parts, true, true, 90.0);
        assert_eq!(b[0].label, "..");
        assert_eq!(b[0].index, 1);
        assert_eq!(b.last().map(|b| (b.label.as_str(), b.display.as_str())), Some(("Kits", "Kits (No slice)")));
        let b = nav_layout(&mut m, &["Search Results".into()], false, false, 300.0);
        assert_eq!((b.len(), b[0].w, b[0].index), (1, 89.0, -1));
    }

    #[test]
    fn shortlists_parse() {
        let v = parse_shortlists("[Kicks]\n/a/k1.wav\n/a/k2.wav\n\n[Empty]\n");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].0, "Kicks");
        assert_eq!(v[0].1, vec![PathBuf::from("/a/k1.wav"), PathBuf::from("/a/k2.wav")]);
        assert!(v[1].1.is_empty());
    }

    #[test]
    fn random_sounds_are_distinct_audio_files() {
        let dir = content_dir();
        if !dir.is_dir() {
            return;
        }
        let v = random_sounds(&dir, 42);
        assert!(!v.is_empty() && v.len() <= 64);
        let set: std::collections::HashSet<_> = v.iter().collect();
        assert_eq!(set.len(), v.len());
        assert!(v.iter().all(|p| p.extension().is_some_and(|e| dreist_engine::audio::is_supported(&e.to_string_lossy()))));
    }

    #[test]
    fn noslice_file_blocks_slicing() {
        let d = std::env::temp_dir().join(format!("dreist-noslice-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(slicing_allowed(&d));
        std::fs::write(d.join(dreist_formats::legacy::NOSLICE_FILE), "No slice").unwrap();
        assert!(!slicing_allowed(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lock_all_toggles_like_globally_lock() {
        let mut m = Model::new(crate::project::new_document());
        assert!(!all_locked(&m, "Pad", 64));
        toggle_lock_all(&mut m, "Pad", 64);
        assert!(all_locked(&m, "Pad", 64));
        toggle_lock_all(&mut m, "Pad", 64);
        assert!(!all_locked(&m, "Pad", 64));
        // One unlocked pad: the toggle locks all.
        toggle_lock_all(&mut m, "StepPattern", 24);
        let e = m.engine;
        m.engine_mut(e).child_mut_or_insert("StepPattern", "StepPattern3").attrs.retain(|(k, _)| k != "LockState");
        toggle_lock_all(&mut m, "StepPattern", 24);
        assert!(all_locked(&m, "StepPattern", 24));
    }
}

#[cfg(test)]
mod listing_tests {
    use super::*;

    /// As the original: files without their extension, folders (a
    /// project's `.samples` folder too) in full, and no `.gsa` slice data.
    #[test]
    fn listing_matches_the_original() {
        let dir = std::env::temp_dir().join(format!("dreist-browser-listing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Hollow.samples")).unwrap();
        for f in ["Hollow.geist", "Omid.wav", "Omid.gsa"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let v = list(&dir);
        let shown: Vec<&str> = v.iter().map(|e| e.shown()).collect();
        assert_eq!(shown, ["Hollow.samples", "Hollow", "Omid"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// FORK(Bilduks): browser timing probe — see FORK_CHANGES.md
#[test]
#[ignore = "local timing probe, run alone with --nocapture"]
fn e1_browser_cost() {
    for size in [32, 2048] {
        let dir = std::env::temp_dir().join(format!("dreist-e1-{}-{size}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        for i in 0..size {
            std::fs::write(dir.join(format!("hit-{i}.wav")), []).unwrap();
        }
        let paths = [(dir.clone(), false)];
        let opts = [crate::search::SearchOption::name_contains("hit")];
        for _ in 0..6 {
            let start = std::time::Instant::now();
            assert_eq!(list(&dir).len(), size);
            let listing = start.elapsed();
            let start = std::time::Instant::now();
            assert_eq!(search_results(&paths, &opts, false).len(), size.min(crate::search::MAX_HITS));
            eprintln!("{size} files list {listing:?} search {:?}", start.elapsed());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
