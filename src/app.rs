//! The main window: menu bar, space map, status bar and dialogs.

use crate::layout::{self, IRect, Placed};
use crate::settings::{self, Settings, COLOR_LABELS, DENSITY_LABELS};
use kspacemonger::remote::{self, StatusChips, SshfsTarget};
use kspacemonger::scan::{self, Progress, Tree};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Pos2, Rect, Sense, Stroke, StrokeKind,
    Vec2,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// Classic Windows 3D colours (button face, highlight, shadow).
const FACE: Color32 = Color32::from_rgb(192, 192, 192);
const FACE_LIGHT: Color32 = Color32::from_rgb(245, 245, 248); // fillers on Spectrum / Pastel
const HILITE: Color32 = Color32::from_rgb(255, 255, 255);
const SHADOW: Color32 = Color32::from_rgb(128, 128, 128);
const DKSHADOW: Color32 = Color32::from_rgb(64, 64, 64);
const BLACK: Color32 = Color32::BLACK;
/// Type-find hit ring (distinct from black/white selection).
const FIND_RING: Color32 = Color32::from_rgb(255, 193, 7);
const FIND_RING_INNER: Color32 = Color32::from_rgb(140, 90, 0);
/// Minimum time a type-find hit stays highlighted; keystrokes during this window are dropped.
const FIND_MIN_HIGHLIGHT: Duration = Duration::from_millis(90);
/// Cap on sidebar rows (path + folders + files under the selection).
const SIDEBAR_MAX_ROWS: usize = 512;
/// Max child folders listed when a folder is expanded.
const SIDEBAR_EXPAND_CAP: usize = 96;
/// Max files listed — only under the selected folder.
const SIDEBAR_MAX_FILES: usize = 128;
/// Approx row height for virtualized sidebar scrolling.
const SIDEBAR_ROW_HEIGHT: f32 = 16.0;

// Rainbow tiers, tables 0x42c0c0 / 0x42c0e0 / 0x42c100.
const RAINBOW_FILL: [(u8, u8, u8); 8] = [
    (255, 127, 127),
    (255, 191, 127),
    (255, 255, 0),
    (127, 255, 127),
    (127, 255, 255),
    (191, 191, 255),
    (191, 191, 191),
    (255, 127, 255),
];
const RAINBOW_LIGHT: [(u8, u8, u8); 8] = [
    (255, 191, 191),
    (255, 223, 191),
    (255, 255, 191),
    (191, 255, 191),
    (223, 255, 255),
    (223, 223, 255),
    (223, 223, 223),
    (255, 191, 255),
];
const RAINBOW_DARK: [(u8, u8, u8); 8] = [
    (191, 127, 127),
    (191, 159, 95),
    (191, 191, 63),
    (127, 191, 127),
    (127, 191, 191),
    (159, 159, 255),
    (159, 159, 159),
    (191, 127, 191),
];
// Spectrum — tuned via color-editor (0.3).
const SPECTRUM_FILL: [(u8, u8, u8); 8] = [
    (255, 102, 102),
    (255, 219, 102),
    (255, 255, 102),
    (102, 255, 102),
    (102, 186, 255),
    (102, 102, 255),
    (179, 179, 179),
    (207, 102, 255),
];
const SPECTRUM_LIGHT: [(u8, u8, u8); 8] = [
    (255, 204, 204),
    (255, 231, 153),
    (255, 255, 153),
    (153, 255, 153),
    (153, 209, 255),
    (223, 223, 255),
    (204, 204, 204),
    (223, 153, 255),
];
const SPECTRUM_DARK: [(u8, u8, u8); 8] = [
    (242, 217, 217),
    (255, 243, 204),
    (255, 255, 204),
    (204, 255, 204),
    (204, 232, 255),
    (159, 159, 255),
    (230, 230, 230),
    (238, 204, 255),
];
// Pastel — Rainbow's depth ladder as soft but saturated Material-ish pastels (0.3).
const PASTEL_FILL: [(u8, u8, u8); 8] = [
    (255, 198, 192), // rose
    (255, 208, 160), // peach
    (255, 232, 128), // soft yellow
    (160, 222, 180), // mint green
    (130, 220, 232), // aqua
    (150, 198, 250), // sky blue
    (214, 204, 230), // lilac-gray
    (214, 190, 255), // lavender
];
const PASTEL_LIGHT: [(u8, u8, u8); 8] = [
    (255, 226, 222),
    (255, 232, 200),
    (255, 244, 180),
    (200, 240, 214),
    (180, 240, 246),
    (190, 222, 255),
    (236, 230, 244),
    (236, 220, 255),
];
const PASTEL_DARK: [(u8, u8, u8); 8] = [
    (220, 155, 148),
    (220, 168, 120),
    (215, 185, 90),
    (115, 175, 140),
    (90, 170, 185),
    (110, 155, 210),
    (165, 155, 185),
    (165, 140, 210),
];
// Solid choices 4..=13 (classic tables 0x42c128 / 0x42c150 / 0x42c178).
const SOLID_FILL: [(u8, u8, u8); 10] = [
    (255, 255, 255),
    (191, 191, 191),
    (127, 127, 127),
    (255, 127, 127),
    (255, 191, 127),
    (255, 255, 0),
    (127, 255, 127),
    (127, 255, 255),
    (191, 191, 255),
    (255, 127, 255),
];
const SOLID_LIGHT: [(u8, u8, u8); 10] = [
    (255, 255, 255),
    (255, 255, 255),
    (191, 191, 191),
    (255, 159, 159),
    (255, 223, 191),
    (255, 255, 191),
    (191, 255, 191),
    (223, 255, 255),
    (223, 223, 255),
    (255, 191, 255),
];
const SOLID_DARK: [(u8, u8, u8); 10] = [
    (191, 191, 191),
    (127, 127, 127),
    (63, 63, 63),
    (191, 127, 127),
    (191, 159, 159),
    (191, 191, 63),
    (127, 191, 127),
    (127, 191, 191),
    (159, 159, 255),
    (191, 127, 191),
];

fn rgb(c: (u8, u8, u8)) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

/// (fill, light, dark) for a colour choice and depth.
fn scheme(choice: i32, depth: i32) -> (Color32, Color32, Color32) {
    match choice {
        0 => {
            let i = depth.rem_euclid(8) as usize;
            (rgb(RAINBOW_FILL[i]), rgb(RAINBOW_LIGHT[i]), rgb(RAINBOW_DARK[i]))
        }
        1 => {
            let i = depth.rem_euclid(8) as usize;
            (rgb(SPECTRUM_FILL[i]), rgb(SPECTRUM_LIGHT[i]), rgb(SPECTRUM_DARK[i]))
        }
        2 => {
            let i = depth.rem_euclid(8) as usize;
            (rgb(PASTEL_FILL[i]), rgb(PASTEL_LIGHT[i]), rgb(PASTEL_DARK[i]))
        }
        3 => (FACE, HILITE, SHADOW),
        c => {
            let i = (c.clamp(4, 13) - 4) as usize;
            (rgb(SOLID_FILL[i]), rgb(SOLID_LIGHT[i]), rgb(SOLID_DARK[i]))
        }
    }
}

fn palette_strip(ui: &mut egui::Ui, label: &str, fills: &[(u8, u8, u8); 8]) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).small());
        ui.add_space(6.0);
        for c in fills {
            let (r, _) = ui.allocate_exact_size(Vec2::new(22.0, 14.0), Sense::hover());
            ui.painter().rect_filled(r, 2.0, rgb(*c));
            ui.painter().rect_stroke(r, 2.0, Stroke::new(1.0, Color32::from_rgb(140, 140, 150)), StrokeKind::Outside);
        }
    });
}

const LABEL_SIZE: f32 = 9.0;
const UI_ZOOM: f32 = 0.60;
/// Zoom animation: 8 outline steps, 25 ms apart (0x406110: loop to 8, Sleep(0x19)).
const ANIM_STEPS: i32 = 8;
const ANIM_STEP_SECS: f32 = 0.025;

#[derive(Clone, Copy, PartialEq)]
enum Cmd {
    Open,
    Reload,
    ZoomFull,
    ZoomIn,
    ZoomOut,
    FreeSpace,
    Run,
    Delete,
    Setup,
    About,
}

struct ScanJob {
    path: PathBuf,
    progress: Arc<Progress>,
    handle: Option<JoinHandle<Result<Tree, String>>>,
    restore_view: Option<PathBuf>,
    remote: bool,
}

/// The original's zoom animation (0x406110): an inverted outline rectangle stepped
/// 8 times, 25 ms apart, over the old picture; then the new view is drawn.
struct Anim {
    from: Rect,
    to: Rect,
    start: Instant,
    old: Vec<Placed>,
}

struct Shot {
    path: PathBuf,
    frames: u32,
    requested: bool,
    done: Arc<AtomicBool>,
    started: Instant,
}

struct Mount {
    path: PathBuf,
    label: String,
    fstype: String,
    total: u64,
    free: u64,
    /// Set for fuse.sshfs mounts — scanned via remote agent, not FUSE.
    sshfs: Option<SshfsTarget>,
}

type LayoutKey = (i32, i32, usize, i32, i32, bool, u64);

pub struct SpaceApp {
    settings: Settings,
    tree: Option<Tree>,
    view_root: usize,
    selected: Option<usize>,
    /// Type-find highlight among children of `selected` (amber ring).
    find_hit: Option<usize>,
    /// Last character used for type-find (for cycling on repeat).
    find_char: Option<char>,
    /// When the current find hit was shown (for minimum highlight dwell).
    find_at: Option<Instant>,
    show_free: bool,
    placed: Vec<Placed>,
    layout_key: Option<LayoutKey>,
    tree_gen: u64,
    scan: Option<ScanJob>,
    anim: Option<Anim>,
    hover: Option<(usize, Instant)>,
    drive_dialog: bool,
    /// Auto-open drive picker after the main window size has settled.
    pending_drive: bool,
    viewport_last: Option<Vec2>,
    viewport_stable_frames: u8,
    drive_text: String,
    drive_pick: Option<usize>,
    mounts: Vec<Mount>,
    settings_dialog: Option<Settings>,
    about: bool,
    confirm_delete: Option<usize>,
    properties: Option<usize>,
    message: Option<String>,
    /// Per-open id salt so egui does not reuse a prior dialog pos/size.
    dlg_seq: u64,
    drive_seq: u64,
    settings_seq: u64,
    about_seq: u64,
    delete_seq: u64,
    props_seq: u64,
    message_seq: u64,
    scan_seq: u64,
    shot: Option<Shot>,
    last_window: Option<[f32; 4]>,
    /// Worded remote status chips (hidden when local).
    remote_status: Arc<std::sync::Mutex<StatusChips>>,
    /// One-shot fallback dialog text when remote open fails.
    remote_fallback: Option<String>,
    remote_fallback_seq: u64,
    /// Expanded folder indices in the left hierarchy sidebar.
    sidebar_expanded: HashSet<usize>,
    /// Lazily filled largest-children lists for folders expanded beyond the treemap.
    sidebar_extra: HashMap<usize, Vec<usize>>,
    /// When set, scroll the sidebar so this node sits at the top (if not already visible).
    sidebar_scroll_to: Option<usize>,
}

impl SpaceApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        settings: Settings,
        folder: Option<PathBuf>,
        screenshot: Option<PathBuf>,
    ) -> Self {
        install_fonts(&cc.egui_ctx);
        cc.egui_ctx.set_zoom_factor(UI_ZOOM);
        cc.egui_ctx.set_visuals(modern_visuals());
        cc.egui_ctx.all_styles_mut(|style| {
            style.text_styles.insert(egui::TextStyle::Body, FontId::proportional(10.0));
            style.text_styles.insert(egui::TextStyle::Button, FontId::proportional(10.0));
            style.text_styles.insert(egui::TextStyle::Small, FontId::proportional(9.0));
            style.spacing.item_spacing = Vec2::new(4.0, 2.0);
            style.spacing.button_padding = Vec2::new(5.0, 1.0);
            style.spacing.icon_width = 12.0;
            style.spacing.icon_width_inner = 10.0;
            style.visuals.window_corner_radius = CornerRadius::same(4);
            style.visuals.menu_corner_radius = CornerRadius::same(4);
        });

        let mut app = SpaceApp {
            settings,
            tree: None,
            view_root: 0,
            selected: None,
            find_hit: None,
            find_char: None,
            find_at: None,
            show_free: screenshot.is_none(), // hide free-space slab in check shots so colour schemes show
            placed: Vec::new(),
            layout_key: None,
            tree_gen: 0,
            scan: None,
            anim: None,
            hover: None,
            drive_dialog: false,
            pending_drive: false,
            viewport_last: None,
            viewport_stable_frames: 0,
            drive_text: String::new(),
            drive_pick: None,
            mounts: Vec::new(),
            settings_dialog: None,
            about: false,
            confirm_delete: None,
            properties: None,
            message: None,
            dlg_seq: 0,
            drive_seq: 0,
            settings_seq: 0,
            about_seq: 0,
            delete_seq: 0,
            props_seq: 0,
            message_seq: 0,
            scan_seq: 0,
            shot: screenshot.map(|path| Shot {
                path,
                frames: 0,
                requested: false,
                done: Arc::new(AtomicBool::new(false)),
                started: Instant::now(),
            }),
            last_window: None,
            remote_status: Arc::new(std::sync::Mutex::new(StatusChips::local())),
            remote_fallback: None,
            remote_fallback_seq: 0,
            sidebar_expanded: HashSet::new(),
            sidebar_extra: HashMap::new(),
            sidebar_scroll_to: None,
        };
        // For the automatic check picture: a stable, non-personal folder.
        let folder = folder.or_else(|| app.shot.as_ref().map(|_| PathBuf::from("/usr")));
        match folder {
            Some(f) => app.start_scan(f, None),
            None => app.pending_drive = true,
        }
        app
    }

    fn next_dlg_seq(&mut self) -> u64 {
        self.dlg_seq = self.dlg_seq.wrapping_add(1);
        self.dlg_seq
    }

    fn set_message(&mut self, msg: impl Into<String>) {
        self.message_seq = self.next_dlg_seq();
        self.message = Some(msg.into());
    }

    fn clear_find(&mut self) {
        self.find_hit = None;
        self.find_char = None;
        self.find_at = None;
    }

    /// Select a node in both the treemap and the sidebar (or clear with `None`).
    /// Sidebar keeps only the path to the selection expanded.
    fn select_node(&mut self, sel: Option<usize>) {
        if self.selected != sel {
            self.clear_find();
        }
        self.selected = sel;
        if let Some(i) = sel {
            self.sidebar_expanded.clear();
            self.expand_sidebar_path(i);
            self.seed_sidebar_extras();
            self.sidebar_scroll_to = Some(i);
        } else {
            self.sidebar_scroll_to = None;
        }
    }

    /// Double-click / Enter activate: folders zoom, files open.
    fn activate_node(&mut self, idx: usize, ctx: &egui::Context) {
        let Some(tree) = &self.tree else {
            return;
        };
        if idx >= tree.nodes.len() || tree.nodes[idx].is_free {
            return;
        }
        if tree.nodes[idx].is_dir {
            self.zoom_to(idx, ctx);
        } else {
            self.select_node(Some(idx));
            self.run(Cmd::Run, ctx);
        }
    }

    /// Zoom the treemap to `folder` and sync the sidebar (selection + path).
    fn zoom_to(&mut self, folder: usize, ctx: &egui::Context) {
        let valid = self.tree.as_ref().is_some_and(|t| {
            folder < t.nodes.len() && t.nodes[folder].is_dir && !t.nodes[folder].is_free
        });
        if !valid {
            return;
        }
        if folder != self.view_root {
            let old = self.view_root;
            let map = self.map_size();
            let full = Rect::from_min_size(Pos2::ZERO, map);
            let mut fromto = None;
            if self.settings.animated_zoom && map.x > 4.0 && map.y > 4.0 {
                let tree = self.tree.as_ref().unwrap();
                if tree.is_ancestor(old, folder) {
                    if let Some(p) = self.placed.iter().find(|p| p.node == Some(folder)) {
                        fromto = Some((irect(p.rect), full));
                    }
                } else if tree.is_ancestor(folder, old) {
                    let new_layout =
                        layout::layout(tree, folder, map.x as i32, map.y as i32, &self.params());
                    if let Some(p) = new_layout.iter().find(|p| p.node == Some(old)) {
                        fromto = Some((full, irect(p.rect)));
                    }
                }
            }
            let old_placed = self.placed.clone();
            self.view_root = folder;
            self.layout_key = None;
            self.anim = fromto.map(|(from, to)| Anim {
                from,
                to,
                start: Instant::now(),
                old: old_placed,
            });
        }
        self.sidebar_extra.clear();
        self.select_node(Some(folder));
        ctx.request_repaint();
    }

    /// Expand ancestors of `focus` and `focus` itself so the path is visible.
    fn expand_sidebar_path(&mut self, focus: usize) {
        let Some(tree) = &self.tree else {
            return;
        };
        if focus >= tree.nodes.len() {
            return;
        }
        let mut cur = Some(focus);
        while let Some(i) = cur {
            self.sidebar_expanded.insert(i);
            cur = tree.nodes[i].parent;
        }
    }

    fn seed_sidebar_extras(&mut self) {
        let nodes: Vec<usize> = self.sidebar_expanded.iter().copied().collect();
        for i in nodes {
            self.ensure_sidebar_extra(i);
        }
    }

    /// Folder children for expanded sidebar nodes (capped). Files are handled separately.
    fn sidebar_kids_map(&self, tree: &Tree) -> HashMap<usize, Vec<usize>> {
        let mut kids: HashMap<usize, Vec<usize>> = HashMap::new();
        let mut seen_edge: HashSet<(usize, usize)> = HashSet::new();
        let mut push = |parent: usize, child: usize, kids: &mut HashMap<usize, Vec<usize>>| {
            if child >= tree.nodes.len()
                || !tree.nodes[child].is_dir
                || tree.nodes[child].is_free
            {
                return;
            }
            if seen_edge.insert((parent, child)) {
                kids.entry(parent).or_default().push(child);
            }
        };

        for (&parent, extra) in &self.sidebar_extra {
            for &c in extra {
                push(parent, c, &mut kids);
            }
        }

        // Path spine to the view (and selection) so zoomed-in trees stay connected.
        for &tip in &[self.view_root, self.selected.unwrap_or(self.view_root)] {
            let mut cur = Some(tip);
            while let Some(i) = cur {
                if let Some(parent) = tree.nodes.get(i).and_then(|n| n.parent) {
                    push(parent, i, &mut kids);
                    cur = Some(parent);
                } else {
                    break;
                }
            }
        }
        kids
    }

    fn ensure_sidebar_extra(&mut self, idx: usize) {
        if self.sidebar_extra.contains_key(&idx) {
            return;
        }
        let Some(tree) = &self.tree else { return };
        if idx >= tree.nodes.len() || !tree.nodes[idx].is_dir {
            return;
        }
        self.sidebar_extra
            .insert(idx, top_folders_by_size(tree, idx, SIDEBAR_EXPAND_CAP));
    }

    /// Folder that may list files in the sidebar: the selected folder, or the parent of a selected file.
    fn sidebar_file_folder(&self, tree: &Tree) -> Option<usize> {
        let sel = self.selected?;
        if sel >= tree.nodes.len() || tree.nodes[sel].is_free {
            return None;
        }
        if tree.nodes[sel].is_dir {
            Some(sel)
        } else {
            tree.nodes[sel].parent
        }
    }

    fn collect_sidebar_rows(&self, kids: &HashMap<usize, Vec<usize>>) -> Vec<(usize, u32)> {
        let Some(tree) = &self.tree else {
            return Vec::new();
        };
        if tree.nodes.is_empty() {
            return Vec::new();
        }
        let file_folder = self.sidebar_file_folder(tree);
        let mut out = Vec::with_capacity(64.min(SIDEBAR_MAX_ROWS));
        self.collect_sidebar_rows_rec(tree, kids, file_folder, 0, 0, &mut out);
        out
    }

    fn collect_sidebar_rows_rec(
        &self,
        tree: &Tree,
        kids: &HashMap<usize, Vec<usize>>,
        file_folder: Option<usize>,
        idx: usize,
        depth: u32,
        out: &mut Vec<(usize, u32)>,
    ) {
        if out.len() >= SIDEBAR_MAX_ROWS || idx >= tree.nodes.len() || tree.nodes[idx].is_free {
            return;
        }
        out.push((idx, depth));
        let n = &tree.nodes[idx];
        if !n.is_dir || !self.sidebar_expanded.contains(&idx) {
            return;
        }
        if let Some(children) = kids.get(&idx) {
            for &c in children {
                if out.len() >= SIDEBAR_MAX_ROWS {
                    return;
                }
                if c < tree.nodes.len() && tree.nodes[c].is_dir && !tree.nodes[c].is_free {
                    self.collect_sidebar_rows_rec(tree, kids, file_folder, c, depth + 1, out);
                }
            }
        }
        // Files only under the selected folder (never under ancestors).
        if file_folder == Some(idx) {
            for &f in &list_sidebar_files(tree, idx, SIDEBAR_MAX_FILES) {
                if out.len() >= SIDEBAR_MAX_ROWS {
                    return;
                }
                out.push((f, depth + 1));
            }
        }
    }

    fn toggle_sidebar(&mut self) {
        self.settings.show_sidebar = !self.settings.show_sidebar;
        self.settings.save();
    }

    /// Estimate map size from the remaining central area and lay out if needed.
    fn prefetch_layout_for_sidebar(&mut self, ui: &egui::Ui) {
        if self.tree.is_none() {
            return;
        }
        let avail = ui.available_rect_before_wrap();
        let side = 260.0_f32;
        let w = ((avail.width() - side).max(64.0)).floor() as i32;
        let h = (avail.height().max(64.0)).floor() as i32;
        let (w, h) = match self.layout_key {
            Some((lw, lh, ..)) if lw > 4 && lh > 4 => (lw, lh),
            _ => (w, h),
        };
        let key = (
            w,
            h,
            self.view_root,
            self.settings.density,
            self.settings.bias,
            self.show_free,
            self.tree_gen,
        );
        if self.layout_key == Some(key) {
            return;
        }
        let params = self.params();
        let view_root = self.view_root;
        let placed = self
            .tree
            .as_ref()
            .map(|tree| layout::layout(tree, view_root, w, h, &params));
        if let Some(placed) = placed {
            self.placed = placed;
            self.layout_key = Some(key);
        }
    }

    /// Type-find: cycle visible children of the selected folder by name prefix.
    fn type_find(&mut self, ch: char) {
        if ch.is_control() || ch.is_whitespace() {
            return;
        }
        if self.find_hit.is_some() {
            if let Some(at) = self.find_at {
                if at.elapsed() < FIND_MIN_HIGHLIGHT {
                    return;
                }
            }
        }
        let Some(sel) = self.selected else { return };
        let Some(tree) = &self.tree else { return };
        if sel >= tree.nodes.len() {
            return;
        }
        let n = &tree.nodes[sel];
        if !n.is_dir || n.is_free {
            return;
        }
        let mut matches: Vec<usize> = n
            .children
            .iter()
            .copied()
            .filter(|&c| {
                let child = &tree.nodes[c];
                if child.is_free || child.name.is_empty() {
                    return false;
                }
                child
                    .name
                    .chars()
                    .next()
                    .is_some_and(|c0| c0.eq_ignore_ascii_case(&ch))
            })
            .collect();
        if matches.is_empty() {
            self.find_char = Some(ch);
            self.find_hit = None;
            self.find_at = None;
            return;
        }
        matches.sort_by(|&a, &b| {
            tree.nodes[a]
                .name
                .to_ascii_lowercase()
                .cmp(&tree.nodes[b].name.to_ascii_lowercase())
        });
        let placed: std::collections::HashSet<usize> =
            self.placed.iter().filter_map(|p| p.node).collect();
        let visible: Vec<usize> = matches
            .iter()
            .copied()
            .filter(|m| placed.contains(m))
            .collect();
        // Fall back to all matches only if none are drawn (still advances state).
        let cycle = if visible.is_empty() { &matches } else { &visible };
        let same = self
            .find_char
            .is_some_and(|prev| prev.eq_ignore_ascii_case(&ch));
        let next = if same {
            if let Some(cur) = self.find_hit {
                if let Some(i) = cycle.iter().position(|&m| m == cur) {
                    cycle[(i + 1) % cycle.len()]
                } else {
                    // Current hit hidden (e.g. density); jump to next visible name after it.
                    let cur_name = tree.nodes[cur].name.to_ascii_lowercase();
                    cycle
                        .iter()
                        .copied()
                        .find(|&m| tree.nodes[m].name.to_ascii_lowercase() > cur_name)
                        .unwrap_or(cycle[0])
                }
            } else {
                cycle[0]
            }
        } else {
            cycle[0]
        };
        self.find_char = Some(ch);
        self.find_hit = Some(next);
        self.find_at = Some(Instant::now());
    }

    fn try_open_pending_drive(&mut self, ctx: &egui::Context) {
        if !self.pending_drive {
            return;
        }
        let size = ctx.content_rect().size();
        if self.viewport_last.is_some_and(|prev| (prev - size).length() < 0.5) {
            self.viewport_stable_frames = self.viewport_stable_frames.saturating_add(1);
        } else {
            self.viewport_stable_frames = 1;
        }
        self.viewport_last = Some(size);
        if self.viewport_stable_frames >= 4 && size.x >= 480.0 && size.y >= 320.0 {
            self.pending_drive = false;
            self.open_drive_dialog();
        } else {
            ctx.request_repaint();
        }
    }

    // ---------- scanning ----------

    fn start_scan(&mut self, path: PathBuf, restore_view: Option<PathBuf>) {
        if let Some(job) = &self.scan {
            job.progress.cancel.store(true, Ordering::Relaxed);
        }
        let ssh_index: Vec<(PathBuf, SshfsTarget)> = self
            .mounts
            .iter()
            .filter_map(|m| m.sshfs.clone().map(|t| (m.path.clone(), t)))
            .collect();
        if let Some((target, remote_path)) = remote::resolve_remote(&path, &ssh_index) {
            self.start_remote_scan(target, remote_path, path, restore_view);
            return;
        }
        if let Ok(mut s) = self.remote_status.lock() {
            *s = StatusChips::local();
        }
        let progress = Arc::new(Progress::default());
        let p2 = progress.clone();
        let path2 = path.clone();
        let handle = std::thread::Builder::new()
            .name("scan".into())
            .stack_size(256 * 1024 * 1024)
            .spawn(move || scan::scan(path2, p2).ok_or_else(|| "scan failed".to_string()))
            .ok();
        self.scan_seq = self.next_dlg_seq();
        self.scan = Some(ScanJob {
            path,
            progress,
            handle,
            restore_view,
            remote: false,
        });
    }

    fn start_remote_scan(
        &mut self,
        target: SshfsTarget,
        remote_path: String,
        local_path: PathBuf,
        restore_view: Option<PathBuf>,
    ) {
        let progress = Arc::new(Progress::default());
        let status = self.remote_status.clone();
        let p2 = progress.clone();
        let handle = std::thread::Builder::new()
            .name("remote-scan".into())
            .stack_size(16 * 1024 * 1024)
            .spawn(move || {
                remote::scan_remote(&target, &remote_path, p2, status).map_err(|e| e.user_message())
            })
            .ok();
        self.scan_seq = self.next_dlg_seq();
        self.scan = Some(ScanJob {
            path: local_path,
            progress,
            handle,
            restore_view,
            remote: true,
        });
    }

    fn poll_scan(&mut self, ctx: &egui::Context) {
        let finished = self.scan.as_ref().and_then(|j| j.handle.as_ref()).map(|h| h.is_finished());
        match finished {
            None => {
                if self.scan.as_ref().is_some_and(|j| j.handle.is_none()) {
                    self.scan = None;
                    self.set_message("Could not start scanning.");
                }
                return;
            }
            Some(false) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            Some(true) => {}
        }
        let mut job = self.scan.take().unwrap();
        let result = job.handle.take().and_then(|h| h.join().ok());
        match result {
            Some(Ok(tree)) => {
                let mut view = tree.root();
                if let Some(rp) = &job.restore_view {
                    view = find_path(&tree, rp).unwrap_or(view);
                }
                self.tree = Some(tree);
                self.view_root = view;
                self.sidebar_extra.clear();
                self.sidebar_expanded.clear();
                self.expand_sidebar_path(view);
                self.seed_sidebar_extras();
                self.select_node(None);
                self.hover = None;
                self.placed.clear();
                self.anim = None;
                self.confirm_delete = None;
                self.properties = None;
                self.tree_gen += 1;
                self.layout_key = None;
            }
            Some(Err(msg)) => {
                if !job.progress.cancel.load(Ordering::Relaxed) {
                    if job.remote {
                        self.remote_fallback_seq = self.next_dlg_seq();
                        self.remote_fallback = Some(msg);
                    } else {
                        self.set_message(msg);
                    }
                }
            }
            None => {
                if !job.progress.cancel.load(Ordering::Relaxed) {
                    self.set_message(format!("Could not read the folder {}", job.path.display()));
                }
            }
        }
        if let Some(s) = &mut self.shot {
            s.frames = 0;
        }
    }

    // ---------- commands ----------

    fn can(&self, cmd: Cmd) -> bool {
        let Some(t) = &self.tree else {
            return matches!(cmd, Cmd::Open | Cmd::Setup | Cmd::About);
        };
        let selected = self.selected.filter(|&s| s < t.nodes.len());
        let view = self.view_root.min(t.nodes.len().saturating_sub(1));
        match cmd {
            Cmd::Open | Cmd::Setup | Cmd::About | Cmd::Reload | Cmd::FreeSpace => true,
            Cmd::ZoomFull => view != t.root(),
            Cmd::ZoomIn => self.zoom_in_target().is_some(),
            Cmd::ZoomOut => t.nodes[view].parent.is_some(),
            Cmd::Run => selected.is_some_and(|s| !t.nodes[s].is_free),
            Cmd::Delete => {
                !self.settings.disable_delete
                    && selected.is_some_and(|s| !t.nodes[s].is_free && t.nodes[s].parent.is_some())
            }
        }
    }

    fn zoom_in_target(&self) -> Option<usize> {
        let t = self.tree.as_ref()?;
        let s = self.selected.filter(|&s| s < t.nodes.len())?;
        let n = &t.nodes[s];
        if n.is_free {
            return None;
        }
        let target = if n.is_dir { s } else { n.parent? };
        (target != self.view_root && t.is_ancestor(self.view_root, target)).then_some(target)
    }

    fn run(&mut self, cmd: Cmd, ctx: &egui::Context) {
        if !self.can(cmd) {
            return;
        }
        match cmd {
            Cmd::Open => self.open_drive_dialog(),
            Cmd::Reload => self.rescan(),
            Cmd::ZoomFull => self.zoom_to(0, ctx),
            Cmd::ZoomIn => {
                if let Some(t) = self.zoom_in_target() {
                    self.zoom_to(t, ctx);
                }
            }
            Cmd::ZoomOut => {
                let p = self.tree.as_ref().and_then(|t| t.nodes[self.view_root].parent);
                if let Some(p) = p {
                    self.zoom_to(p, ctx);
                }
            }
            Cmd::FreeSpace => {
                self.show_free = !self.show_free;
                self.layout_key = None;
            }
            Cmd::Run => {
                if let (Some(t), Some(s)) = (&self.tree, self.selected) {
                    let p = t.path_of(s);
                    if let Err(e) = std::process::Command::new("xdg-open").arg(&p).spawn() {
                        self.set_message(format!("Could not open {}:\n{}", p.display(), e));
                    }
                }
            }
            Cmd::Delete => {
                self.delete_seq = self.next_dlg_seq();
                self.confirm_delete = self.selected;
            }
            Cmd::Setup => {
                self.settings_seq = self.next_dlg_seq();
                self.settings_dialog = Some(self.settings.clone());
            }
            Cmd::About => {
                self.about_seq = self.next_dlg_seq();
                self.about = true;
            }
        }
    }

    fn rescan(&mut self) {
        if let Some(t) = &self.tree {
            let root = t.root_path.clone();
            let view = t.path_of(self.view_root);
            self.start_scan(root, Some(view));
        }
    }

    fn map_size(&self) -> Vec2 {
        match self.layout_key {
            Some((w, h, ..)) => Vec2::new(w as f32, h as f32),
            None => Vec2::ZERO,
        }
    }

    fn params(&self) -> layout::Params {
        layout::Params { density: self.settings.density, bias: self.settings.bias, show_free: self.show_free }
    }

    fn do_delete(&mut self, idx: usize) {
        let Some(t) = &mut self.tree else { return };
        let path = t.path_of(idx);
        let r = if t.nodes[idx].is_dir { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        match r {
            Ok(()) => {
                if t.is_ancestor(idx, self.view_root) {
                    self.view_root = t.nodes[idx].parent.unwrap_or(0);
                }
                t.remove(idx);
                self.select_node(None);
                self.tree_gen += 1;
                self.layout_key = None;
            }
            Err(e) => self.set_message(format!("Could not delete {}:\n{}", path.display(), e)),
        }
        if self.settings.auto_rescan {
            self.rescan();
        }
    }

    fn open_drive_dialog(&mut self) {
        self.mounts = list_mounts();
        self.drive_pick = None;
        if self.drive_text.is_empty() {
            self.drive_text = self
                .tree
                .as_ref()
                .map(|t| t.root_path.display().to_string())
                .or_else(|| std::env::var("HOME").ok())
                .unwrap_or_else(|| "/".into());
        }
        self.drive_seq = self.next_dlg_seq();
        self.drive_dialog = true;
    }

    // ---------- drawing ----------

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let tip = if self.settings.show_sidebar {
                "Hide folder tree"
            } else {
                "Show folder tree"
            };
            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
            draw_sidebar_icon(ui.painter(), rect, self.settings.show_sidebar);
            let resp = resp.on_hover_text(tip);
            if resp.clicked() {
                self.toggle_sidebar();
            }
        });
    }

    fn fill_item_context_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.set_min_width(170.0);
        let items: [(Cmd, &str); 5] = [
            (Cmd::ZoomIn, "Zoom In"),
            (Cmd::ZoomOut, "Zoom Out"),
            (Cmd::ZoomFull, "Zoom Full"),
            (Cmd::Run, "Run / Open"),
            (Cmd::Delete, "Delete"),
        ];
        for (cmd, label) in items {
            if ui.add_enabled(self.can(cmd), egui::Button::new(label)).clicked() {
                self.run(cmd, ctx);
                ui.close();
            }
        }
        ui.separator();
        if ui.button("Open Drive...").clicked() {
            self.run(Cmd::Open, ctx);
            ui.close();
        }
        if ui.button("Rescan Drive").clicked() {
            self.run(Cmd::Reload, ctx);
            ui.close();
        }
        let mut sf = self.show_free;
        if ui.checkbox(&mut sf, "Show Free Space").clicked() {
            self.run(Cmd::FreeSpace, ctx);
            ui.close();
        }
        ui.separator();
        if ui
            .add_enabled(self.selected.is_some(), egui::Button::new("Properties..."))
            .clicked()
        {
            self.props_seq = self.next_dlg_seq();
            self.properties = self.selected;
            ui.close();
        }
    }

    fn folder_tree_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Folders").strong().small());
        });
        ui.separator();
        if self.tree.is_none() {
            ui.label(egui::RichText::new("No folder open").small().weak());
            return;
        }
        if let Some((w, h, ..)) = self.layout_key {
            let key = (
                w,
                h,
                self.view_root,
                self.settings.density,
                self.settings.bias,
                self.show_free,
                self.tree_gen,
            );
            if self.layout_key != Some(key) {
                let params = self.params();
                let view_root = self.view_root;
                let placed = self
                    .tree
                    .as_ref()
                    .map(|tree| layout::layout(tree, view_root, w, h, &params));
                if let Some(placed) = placed {
                    self.placed = placed;
                    self.layout_key = Some(key);
                }
            }
        }
        let kids = {
            let tree = self.tree.as_ref().unwrap();
            self.sidebar_kids_map(tree)
        };
        let rows = self.collect_sidebar_rows(&kids);
        let n_rows = rows.len();
        let truncated = n_rows >= SIDEBAR_MAX_ROWS;
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.spacing_mut().button_padding.y = 0.0;

        // Keep the list inside the panel — left panel paints after the menubar, so any
        // unclipped scroll content would draw on top of File/View.
        let footer_reserve = if truncated { 18.0 } else { 0.0 };
        let scroll_h = (ui.available_height() - footer_reserve).max(SIDEBAR_ROW_HEIGHT);
        let mut scroll = egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(scroll_h)
            .id_salt("folder_tree_scroll");
        let mut jump_offset: Option<f32> = None;
        if let Some(node) = self.sidebar_scroll_to.take() {
            let row_i = rows.iter().position(|&(idx, _)| idx == node).or_else(|| {
                // File may be capped out of the list — scroll to its parent folder instead.
                self.tree.as_ref().and_then(|t| {
                    t.nodes
                        .get(node)
                        .and_then(|n| n.parent)
                        .and_then(|p| rows.iter().position(|&(idx, _)| idx == p))
                })
            });
            if let Some(ri) = row_i {
                let scroll_id = ui.make_persistent_id("folder_tree_scroll");
                let offset_y = egui::scroll_area::State::load(ui.ctx(), scroll_id)
                    .map(|s| s.clamped_offset().y)
                    .unwrap_or(0.0);
                let row_top = ri as f32 * SIDEBAR_ROW_HEIGHT;
                let row_bot = row_top + SIDEBAR_ROW_HEIGHT;
                let visible = row_top >= offset_y - 0.5 && row_bot <= offset_y + scroll_h + 0.5;
                if !visible {
                    let max_off = (n_rows as f32 * SIDEBAR_ROW_HEIGHT - scroll_h).max(0.0);
                    jump_offset = Some(row_top.clamp(0.0, max_off));
                }
            }
        }
        if let Some(off) = jump_offset {
            // Instant jump — animated scroll was painting rows outside the clip for a frame.
            scroll = scroll.vertical_scroll_offset(off).animated(false);
        }
        scroll.show_rows(ui, SIDEBAR_ROW_HEIGHT, n_rows, |ui, range| {
            let clip = ui.clip_rect();
            for i in range {
                let (idx, depth) = rows[i];
                self.folder_tree_row(ui, &ctx, idx, depth, &kids, clip);
            }
        });
        if truncated {
            ui.label(
                egui::RichText::new("Sidebar list capped — collapse folders or zoom in")
                    .small()
                    .weak(),
            );
        }
    }

    fn folder_tree_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        idx: usize,
        depth: u32,
        kids: &HashMap<usize, Vec<usize>>,
        clip: Rect,
    ) {
        let (name, is_dir, size, has_kids, expanded) = {
            let Some(tree) = &self.tree else {
                return;
            };
            if idx >= tree.nodes.len() || tree.nodes[idx].is_free {
                return;
            }
            let n = &tree.nodes[idx];
            let name = if depth == 0 {
                tree.root_path.display().to_string()
            } else {
                n.name.clone()
            };
            let file_host = self.sidebar_file_folder(tree) == Some(idx);
            let has_kids = n.is_dir
                && (kids.get(&idx).is_some_and(|c| !c.is_empty())
                    || self.sidebar_extra.contains_key(&idx)
                    || n.dirs > 0
                    || (file_host && n.files > 0));
            (
                name,
                n.is_dir,
                n.size,
                has_kids,
                self.sidebar_expanded.contains(&idx),
            )
        };
        let selected = self.selected == Some(idx);
        let is_view = self.view_root == idx;

        // Unique id per node — virtualized rows reuse auto-ids otherwise and clicks desync.
        ui.push_id(idx, |ui| {
            let row_w = ui.available_width();
            let resp = ui.allocate_response(Vec2::new(row_w, SIDEBAR_ROW_HEIGHT), Sense::click());
            let row_rect = resp.rect;
            // Intersect with the scroll viewport so a jump-scroll cannot paint over the menubar.
            let paint_clip = clip.intersect(ui.clip_rect()).intersect(row_rect);
            let painter = ui.painter().with_clip_rect(paint_clip);
            if selected {
                painter.rect_filled(row_rect, 2.0, Color32::from_rgb(180, 205, 240));
            } else if is_view && is_dir {
                painter.rect_filled(row_rect, 2.0, Color32::from_rgb(228, 232, 240));
            }

            let indent = depth as f32 * 12.0;
            let expand_rect = Rect::from_min_size(
                Pos2::new(row_rect.min.x + indent, row_rect.min.y),
                Vec2::new(14.0, SIDEBAR_ROW_HEIGHT),
            );

            ui.scope_builder(egui::UiBuilder::new().max_rect(row_rect), |ui| {
                ui.set_clip_rect(paint_clip);
                ui.horizontal(|ui| {
                    ui.set_min_height(SIDEBAR_ROW_HEIGHT);
                    ui.add_space(indent);
                    if is_dir {
                        let marker = if !has_kids {
                            " "
                        } else if expanded {
                            "▼"
                        } else {
                            "▶"
                        };
                        ui.add(egui::Label::new(marker).selectable(false));
                    } else {
                        ui.add_space(14.0);
                    }

                    let mut text = egui::RichText::new(&name).small();
                    if is_dir {
                        text = text.strong();
                    }
                    if selected {
                        text = text.color(Color32::from_rgb(10, 40, 100));
                    } else if is_view && is_dir {
                        text = text.color(Color32::from_rgb(20, 90, 180));
                    }
                    ui.add(egui::Label::new(text).selectable(false));
                    ui.label(
                        egui::RichText::new(scan::fmt_size(size))
                            .small()
                            .weak()
                            .monospace(),
                    );
                });
            });

            let click_on_expand = resp
                .interact_pointer_pos()
                .is_some_and(|p| is_dir && has_kids && expand_rect.contains(p));

            // Same gestures as the treemap: click selects, double-click activates.
            if resp.clicked() {
                if click_on_expand {
                    if expanded {
                        self.sidebar_expanded.remove(&idx);
                    } else {
                        self.ensure_sidebar_extra(idx);
                        self.sidebar_expanded.insert(idx);
                    }
                } else {
                    self.select_node(Some(idx));
                }
            }
            if resp.double_clicked() && !click_on_expand {
                self.activate_node(idx, ctx);
            }
            if resp.secondary_clicked() {
                self.select_node(Some(idx));
            }
            resp.context_menu(|ui| {
                if self.selected != Some(idx) {
                    self.select_node(Some(idx));
                }
                self.fill_item_context_menu(ui, ctx);
            });
        });
    }

    fn menu_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // Plain black labels on the light-gray bar (menu_style leaves fills transparent).
        {
            let v = ui.visuals_mut();
            v.override_text_color.replace(Color32::BLACK);
            let black = Stroke::new(1.0, Color32::BLACK);
            v.widgets.inactive.fg_stroke = black;
            v.widgets.hovered.fg_stroke = black;
            v.widgets.active.fg_stroke = black;
            v.widgets.open.fg_stroke = black;
        }
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(egui::RichText::new("File").color(Color32::BLACK), |ui| {
                if ui.add_enabled(self.can(Cmd::Open), egui::Button::new("Open folder…")).clicked() {
                    self.run(Cmd::Open, &ctx);
                    ui.close();
                }
                if ui.add_enabled(self.can(Cmd::Reload), egui::Button::new("Reload")).clicked() {
                    self.run(Cmd::Reload, &ctx);
                    ui.close();
                }
                ui.separator();
                if ui.button("Quit").clicked() {
                    ui.close();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button(egui::RichText::new("View").color(Color32::BLACK), |ui| {
                let mut show_side = self.settings.show_sidebar;
                if ui.checkbox(&mut show_side, "Folder tree").changed() {
                    self.settings.show_sidebar = show_side;
                    self.settings.save();
                }
                ui.separator();
                if ui.add_enabled(self.can(Cmd::ZoomIn), egui::Button::new("Zoom In")).clicked() {
                    self.run(Cmd::ZoomIn, &ctx);
                    ui.close();
                }
                if ui.add_enabled(self.can(Cmd::ZoomOut), egui::Button::new("Zoom Out")).clicked() {
                    self.run(Cmd::ZoomOut, &ctx);
                    ui.close();
                }
                if ui.add_enabled(self.can(Cmd::ZoomFull), egui::Button::new("Zoom Full")).clicked() {
                    self.run(Cmd::ZoomFull, &ctx);
                    ui.close();
                }
                ui.separator();
                let mut show_free = self.show_free;
                if ui
                    .add_enabled(self.can(Cmd::FreeSpace), egui::Checkbox::new(&mut show_free, "Show free space"))
                    .changed()
                {
                    self.show_free = show_free;
                    self.layout_key = None;
                    ui.close();
                }
            });
            ui.menu_button(egui::RichText::new("Item").color(Color32::BLACK), |ui| {
                if ui.add_enabled(self.can(Cmd::Run), egui::Button::new("Run / Open")).clicked() {
                    self.run(Cmd::Run, &ctx);
                    ui.close();
                }
                if ui.add_enabled(self.can(Cmd::Delete), egui::Button::new("Delete…")).clicked() {
                    self.run(Cmd::Delete, &ctx);
                    ui.close();
                }
            });
            if ui
                .add_enabled(
                    self.can(Cmd::Setup),
                    egui::Button::new(egui::RichText::new("Settings").color(Color32::BLACK)),
                )
                .clicked()
            {
                self.run(Cmd::Setup, &ctx);
            }
            if ui
                .add_enabled(
                    self.can(Cmd::About),
                    egui::Button::new(egui::RichText::new("About kSpaceMonger").color(Color32::BLACK)),
                )
                .clicked()
            {
                self.run(Cmd::About, &ctx);
            }
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let chips = self.remote_status.lock().ok().map(|s| s.clone());
        if let Some(c) = chips.as_ref().filter(|c| c.visible) {
            ui.horizontal(|ui| {
                status_chip(ui, "SSH", &c.ssh);
                status_chip(ui, "Agent", &c.agent);
                status_chip(ui, "Scan", &c.scan);
                status_chip(ui, "Store", &c.store);
                if !c.tip.is_empty() {
                    ui.label(egui::RichText::new(&c.tip).small().color(DKSHADOW))
                        .on_hover_text(&c.tip);
                }
            });
        }
        let (left, right) = match &self.tree {
            None => {
                let s = if self.scan.is_some() { "Scanning…" } else { "Ready" };
                (s.to_string(), String::new())
            }
            Some(t) => {
                let focus = self
                    .hover
                    .and_then(|(pi, _)| self.placed.get(pi))
                    .and_then(|p| p.node)
                    .or(self.selected)
                    .filter(|&i| i < t.nodes.len());
                let root = self.view_root.min(t.nodes.len().saturating_sub(1));
                let left = match focus {
                    Some(i) if t.nodes[i].is_free => format!("Free space: {}", scan::fmt_size(t.fs_free)),
                    Some(i) => format!("{}  ·  {}", t.path_of(i).display(), scan::fmt_size(t.nodes[i].size)),
                    None => format!("{}  ·  {}", t.path_of(root).display(), scan::fmt_size(t.nodes[root].size)),
                };
                let v = &t.nodes[root];
                let right = format!(
                    "Files: {}   Folders: {}   Free: {} ({})",
                    scan::fmt_count(v.files),
                    scan::fmt_count(v.dirs),
                    scan::fmt_size(t.fs_free),
                    scan::fmt_percent(t.fs_free, t.fs_total)
                );
                (left, right)
            }
        };
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(egui::RichText::new(left).small()).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !right.is_empty() {
                    ui.label(egui::RichText::new(right).small().weak());
                }
            });
        });
    }

    fn map(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let rect = ui.max_rect();
        let resp = ui.allocate_rect(rect, Sense::click());
        let painter = ui.painter_at(rect);
        let origin = rect.min;
        let (w, h) = (rect.width().floor() as i32, rect.height().floor() as i32);

        if self.tree.is_none() {
            painter.rect_filled(rect, 4.0, Color32::from_rgb(236, 236, 240));
            if self.scan.is_none() {
                painter.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "File → Open folder… to choose a drive or folder",
                    FontId::proportional(14.0),
                    Color32::from_rgb(90, 90, 100),
                );
            }
            return;
        }

        let key = (w, h, self.view_root, self.settings.density, self.settings.bias, self.show_free, self.tree_gen);
        if self.layout_key != Some(key) {
            self.hover = None;
            let params = self.params();
            let view_root = self.view_root;
            self.placed = layout::layout(self.tree.as_ref().unwrap(), view_root, w, h, &params);
            self.layout_key = Some(key);
        }

        let tree = self.tree.as_ref().unwrap();
        painter.rect_filled(rect, 0.0, Color32::from_rgb(245, 245, 247));

        let mut anim_t = None;
        if let Some(a) = &self.anim {
            // 8 steps of 25 ms
            let step = (a.start.elapsed().as_secs_f32() / ANIM_STEP_SECS).floor() as i32 + 1;
            if step > ANIM_STEPS {
                self.anim = None;
            } else {
                anim_t = Some(step as f32 / ANIM_STEPS as f32);
                ctx.request_repaint_after(Duration::from_millis(5));
            }
        }
        let xf = |r: Rect| -> Rect { r.translate(origin.to_vec2()) };

        let pointer = resp.hover_pos();
        let hovered_pi = if anim_t.is_none() {
            pointer.and_then(|pos| {
                let lp = pos - origin.to_vec2();
                self.placed.iter().rposition(|p| p.rect.contains(lp.x, lp.y))
            })
        } else {
            None
        };
        match (self.hover, hovered_pi) {
            (Some((a, _)), Some(b)) if a == b => {}
            (_, Some(b)) => self.hover = Some((b, Instant::now())),
            (_, None) => self.hover = None,
        }

        let rollover_pi = if self.settings.show_rollover_box { hovered_pi } else { None };
        let shown: &Vec<Placed> = match (&self.anim, anim_t) {
            (Some(a), Some(_)) => &a.old,
            _ => &self.placed,
        };
        for (pi, pl) in shown.iter().enumerate() {
            let r = xf(irect(pl.rect));
            if !r.intersects(rect) {
                continue;
            }
            let node = pl.node.and_then(|i| tree.nodes.get(i));
            let selected = pl.node.is_some() && pl.node == self.selected;
            let find_hit = pl.node.is_some() && pl.node == self.find_hit;
            draw_box(
                &painter,
                r,
                pl,
                node,
                tree,
                &self.settings,
                selected,
                find_hit,
                rollover_pi == Some(pi),
                true,
            );
        }
        if let (Some(a), Some(t)) = (&self.anim, anim_t) {
            // inverted outline (R2_NOT in the original): black and white lines read on any colour
            let o = lerp_rect(a.from, a.to, t).translate(origin.to_vec2());
            painter.rect_stroke(o, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
            painter.rect_stroke(o.shrink(1.0), 0.0, Stroke::new(1.0, BLACK), StrokeKind::Inside);
            painter.rect_stroke(o.expand(1.0), 0.0, Stroke::new(1.0, BLACK), StrokeKind::Inside);
        }

        let hovered_node = hovered_pi
            .and_then(|pi| self.placed.get(pi))
            .and_then(|p| p.node)
            .filter(|&n| n < tree.nodes.len());
        let is_free = hovered_node.is_some_and(|n| tree.nodes[n].is_free);
        if resp.clicked() {
            // Click empty clears; click the current selection toggles off (same as before).
            let next = match hovered_node {
                Some(n) if self.selected == Some(n) => None,
                other => other,
            };
            self.select_node(next);
        } else if resp.secondary_clicked() {
            self.select_node(hovered_node);
        }
        if resp.double_clicked() {
            if let Some(n) = hovered_node {
                if is_free {
                    self.select_node(Some(n));
                } else {
                    self.activate_node(n, &ctx);
                }
            }
        }
        if ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Extra1)) {
            self.run(Cmd::ZoomOut, &ctx);
        }

        resp.context_menu(|ui| self.fill_item_context_menu(ui, &ctx));

        // name and info tips
        if anim_t.is_some() || egui::Popup::is_any_open(&ctx) {
            return;
        }
        let (Some((pi, since)), Some(pos)) = (self.hover, pointer) else { return };
        let Some(tree) = &self.tree else { return };
        let pl = &self.placed[pi];
        let Some(ni) = pl.node else { return };
        let el = since.elapsed().as_millis() as u32;
        let name_on = self.settings.show_name_tips && el >= self.settings.nametip_delay;
        let info_on = self.settings.show_info_tips && el >= self.settings.infotip_delay;
        let need = [
            (self.settings.show_name_tips, self.settings.nametip_delay),
            (self.settings.show_info_tips, self.settings.infotip_delay),
        ]
        .iter()
        .filter(|(on, d)| *on && *d > el)
        .map(|(_, d)| *d)
        .min();
        if let Some(d) = need {
            ctx.request_repaint_after(Duration::from_millis((d - el) as u64 + 5));
        }
        if !(name_on || info_on) {
            return;
        }
        let lines = tip_lines(tree, ni, &self.settings, info_on);
        let n = &tree.nodes[ni];
        let (fill, light, _) = colors_for(pl, n, &self.settings);
        // the tip takes the box's colour; the selected box's tip is black with white text (0x404102)
        let (bg, fg) = if self.selected == Some(ni) {
            (BLACK, Color32::WHITE)
        } else if n.is_free {
            (FACE, BLACK)
        } else if pl.is_folder {
            (fill, BLACK)
        } else {
            (light, BLACK)
        };
        let screen = ctx.content_rect();
        let est_w = lines.iter().map(|l| l.chars().count() as f32 * 6.5).fold(60.0, f32::max) + 10.0;
        let est_h = lines.len() as f32 * 15.0 + 6.0;
        // Prefer above the cursor; fall back below if there isn't room.
        let mut tip_pos = pos + Vec2::new(12.0, -est_h - 4.0);
        if tip_pos.x + est_w > screen.right() {
            tip_pos.x = (screen.right() - est_w).max(screen.left());
        }
        if tip_pos.y < screen.top() {
            tip_pos.y = pos.y + 18.0;
        }
        egui::Area::new(egui::Id::unique("box_tip"))
            .order(egui::Order::Tooltip)
            .fixed_pos(tip_pos)
            .interactable(false)
            .show(&ctx, |ui| {
                Frame::NONE.fill(bg).stroke(Stroke::new(1.0, BLACK)).inner_margin(Margin::symmetric(4, 2)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for (k, l) in lines.iter().enumerate() {
                        let f = if k == 0 {
                            FontId::new(11.0, FontFamily::Name("bold".into()))
                        } else {
                            FontId::proportional(11.0)
                        };
                        ui.add(egui::Label::new(egui::RichText::new(l).font(f).color(fg)).extend());
                    }
                });
            });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some(job) = &self.scan {
            let folders = job.progress.folders.load(Ordering::Relaxed);
            let files = job.progress.files.load(Ordering::Relaxed);
            let current = job.progress.current.lock().map(|s| s.clone()).unwrap_or_default();
            let path = job.path.display().to_string();
            let mut cancel = false;
            dialog(ctx, "Scanning Disk...", self.scan_seq, |ui| {
                ui.set_min_width(380.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(48.0, 40.0), Sense::hover());
                    scan_anim(ui.painter(), r, ui.input(|i| i.time));
                    ui.vertical(|ui| {
                        ui.label(format!("Scanning {}", path));
                        egui::Grid::new("scan_counts").num_columns(2).show(ui, |ui| {
                            ui.label("Folders Found:");
                            ui.label(scan::fmt_count(folders));
                            ui.end_row();
                            ui.label("Files Found:");
                            ui.label(scan::fmt_count(files));
                            ui.end_row();
                        });
                    });
                });
                ui.add(egui::Label::new(egui::RichText::new(shorten(&current, 60)).small().color(DKSHADOW)).truncate());
                ui.vertical_centered(|ui| {
                    if ui.add(egui::Button::new("Cancel").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        cancel = true;
                    }
                });
            });
            if cancel {
                job.progress.cancel.store(true, Ordering::Relaxed);
            }
            ctx.request_repaint_after(Duration::from_millis(60));
        }

        if self.drive_dialog && self.scan.is_none() {
            let mut ok = false;
            let mut cancel = false;
            dialog(ctx, "Select Drive to View", self.drive_seq, |ui| {
                ui.set_min_width(470.0);
                ui.label("Choose a drive, or type the folder to map:");
                // List height tracks the dialog; reserve FOOTER for path row + buttons.
                const FOOTER: f32 = 56.0;
                let list_key = egui::Id::unique(("drive_list_h", self.drive_seq));
                let list_h = if ui.is_sizing_pass() {
                    ui.ctx().data(|d| d.get_temp::<f32>(list_key)).unwrap_or(190.0)
                } else {
                    let h = (ui.available_height() - FOOTER).max(80.0);
                    ui.ctx().data_mut(|d| d.insert_temp(list_key, h));
                    h
                };
                Frame::NONE
                    .fill(Color32::WHITE)
                    .stroke(Stroke::new(1.0, SHADOW))
                    .inner_margin(Margin::same(2))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("drive_list")
                            .max_height(list_h)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.spacing_mut().item_spacing.y = 0.0;
                                for (i, m) in self.mounts.iter().enumerate() {
                                    let sel = self.drive_pick == Some(i);
                                    let tag = if m.sshfs.is_some() { "ssh" } else { m.fstype.as_str() };
                                    let text = if m.total > 0 {
                                        format!(
                                            "{}   [{}]   {} free of {}",
                                            m.label,
                                            tag,
                                            scan::fmt_size(m.free),
                                            scan::fmt_size(m.total)
                                        )
                                    } else {
                                        format!("{}   [{}]", m.label, tag)
                                    };
                                    let r = ui.add(
                                        egui::Button::selectable(sel, text)
                                            .min_size(Vec2::new(ui.available_width(), 20.0)),
                                    );
                                    if r.clicked() {
                                        self.drive_pick = Some(i);
                                        self.drive_text = m.path.display().to_string();
                                    }
                                    if r.double_clicked() {
                                        self.drive_text = m.path.display().to_string();
                                        ok = true;
                                    }
                                }
                            });
                    });
                ui.horizontal(|ui| {
                    ui.label("Folder:");
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut self.drive_text).desired_width(ui.available_width() - 60.0),
                    );
                    if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        ok = true;
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 172.0).max(0.0));
                    if ui.add(egui::Button::new("OK").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        ok = true;
                    }
                    if ui.add(egui::Button::new("Cancel").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        cancel = true;
                    }
                });
            });
            if ok {
                self.mounts = list_mounts();
                let p = PathBuf::from(expand_home(self.drive_text.trim()));
                let ssh_index: Vec<(PathBuf, SshfsTarget)> = self
                    .mounts
                    .iter()
                    .filter_map(|m| m.sshfs.clone().map(|t| (m.path.clone(), t)))
                    .collect();
                let is_remote = remote::resolve_remote(&p, &ssh_index).is_some();
                if is_remote || p.is_dir() {
                    self.drive_dialog = false;
                    self.start_scan(p, None);
                } else {
                    self.set_message(format!("{} is not a folder.", p.display()));
                }
            } else if cancel || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.drive_dialog = false;
            }
        }

        if let Some(msg) = self.remote_fallback.clone() {
            let mut close = false;
            dialog(ctx, "Remote scan unavailable", self.remote_fallback_seq, |ui| {
                ui.set_min_width(420.0);
                ui.label(&msg);
                ui.add_space(8.0);
                ui.label("Local disks still work from Open folder. Remotes need working SSH and a writable place for the agent.");
                ui.add_space(6.0);
                ui.vertical_centered(|ui| {
                    if ui.add(egui::Button::new("OK").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        close = true;
                    }
                });
            });
            if close || ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
                self.remote_fallback = None;
            }
        }

        if let Some(mut s) = self.settings_dialog.take() {
            let mut keep = true;
            let mut apply = false;
            dialog(ctx, "Settings", self.settings_seq, |ui| {
                ui.set_min_width(440.0);
                group(ui, "File Layout", |ui| {
                    egui::Grid::new("layout_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        ui.label("Density:");
                        let mut idx = (s.density + 3) as usize;
                        egui::ComboBox::from_id_salt("density").width(180.0).selected_text(DENSITY_LABELS[idx]).show_ui(
                            ui,
                            |ui| {
                                for (i, l) in DENSITY_LABELS.iter().enumerate() {
                                    ui.selectable_value(&mut idx, i, *l);
                                }
                            },
                        );
                        s.density = idx as i32 - 3;
                        ui.end_row();
                        ui.label("Bias:");
                        ui.vertical(|ui| {
                            ui.spacing_mut().slider_width = 240.0;
                            ui.add(egui::Slider::new(&mut s.bias, -20..=20).show_value(false));
                            let (r, _) = ui.allocate_exact_size(Vec2::new(240.0, 14.0), Sense::hover());
                            let f = FontId::proportional(11.0);
                            ui.painter().text(r.left_center(), Align2::LEFT_CENTER, "Horz", f.clone(), BLACK);
                            ui.painter().text(r.center(), Align2::CENTER_CENTER, "Equal", f.clone(), BLACK);
                            ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, "Vert", f, BLACK);
                        });
                        ui.end_row();
                    });
                });
                group(ui, "Display Colors", |ui| {
                    egui::Grid::new("color_grid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        for (label, val, id) in [("Folders", &mut s.folder_color, "fc"), ("Files", &mut s.file_color, "flc")] {
                            ui.label(label);
                            let mut idx = (*val as usize).min(COLOR_LABELS.len() - 1);
                            egui::ComboBox::from_id_salt(id).width(180.0).selected_text(COLOR_LABELS[idx]).show_ui(ui, |ui| {
                                for (i, l) in COLOR_LABELS.iter().enumerate() {
                                    ui.selectable_value(&mut idx, i, *l);
                                }
                            });
                            *val = idx as i32;
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new("Depth palettes").small().strong());
                    palette_strip(ui, "Rainbow", &RAINBOW_FILL);
                    palette_strip(ui, "Spectrum", &SPECTRUM_FILL);
                    palette_strip(ui, "Pastel", &PASTEL_FILL);
                });
                group(ui, "ToolTips", |ui| {
                    for (on, delay, label) in [
                        (&mut s.show_name_tips, &mut s.nametip_delay, "Show file-name-tips"),
                        (&mut s.show_info_tips, &mut s.infotip_delay, "Show file-info-tips"),
                    ] {
                        ui.horizontal(|ui| {
                            ui.checkbox(on, label);
                            ui.add_space((ui.available_width() - 130.0).max(0.0));
                            ui.label("Delay:");
                            ui.add(egui::DragValue::new(delay).range(0..=5000).speed(5));
                            ui.label("msec");
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(20.0);
                        for (bit, label) in [
                            (settings::TIP_FULL_PATH, "Full Path"),
                            (settings::TIP_FILENAME, "Filename"),
                            (settings::TIP_DATE, "Date / Time"),
                            (settings::TIP_SIZE, "File Size"),
                            (settings::TIP_ATTRS, "Attributes"),
                        ] {
                            let mut on = s.infotip_flags & bit != 0;
                            if ui.checkbox(&mut on, label).changed() {
                                if on {
                                    s.infotip_flags |= bit;
                                } else {
                                    s.infotip_flags &= !bit;
                                }
                            }
                        }
                    });
                });
                group(ui, "Miscellaneous Options", |ui| {
                    egui::Grid::new("misc").num_columns(2).show(ui, |ui| {
                        ui.checkbox(&mut s.show_rollover_box, "Show Rollover Boxes");
                        ui.checkbox(&mut s.save_pos, "Remember Window Position");
                        ui.end_row();
                        ui.checkbox(&mut s.animated_zoom, "Animated Zoom In / Zoom Out");
                        ui.checkbox(&mut s.disable_delete, "Disable \"Delete\" Command");
                        ui.end_row();
                        ui.checkbox(&mut s.auto_rescan, "Auto Rescan on Delete");
                        ui.end_row();
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new("Defaults").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        let w = s.window;
                        s = Settings::default();
                        s.window = w;
                    }
                    ui.add_space((ui.available_width() - 172.0).max(0.0));
                    if ui.add(egui::Button::new("OK").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        apply = true;
                        keep = false;
                    }
                    if ui.add(egui::Button::new("Cancel").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        keep = false;
                    }
                });
            });
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                keep = false;
            }
            if apply {
                s.window = self.settings.window;
                self.settings = s.clone();
                self.settings.save();
                self.layout_key = None;
            }
            if keep {
                self.settings_dialog = Some(s);
            }
        }

        if self.about {
            let mut close = false;
            dialog(ctx, "About kSpaceMonger", self.about_seq, |ui| {
                ui.set_min_width(480.0);
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                    draw_icon(ui.painter(), Cmd::About, r, true);
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!("kSpaceMonger {}", env!("CARGO_PKG_VERSION")))
                                .font(FontId::new(16.0, FontFamily::Name("bold".into()))),
                        );
                        ui.label("A fast disk space map for Linux,");
                        ui.label("based on the classic Windows SpaceMonger 1.x.");
                    });
                });
                ui.add_space(6.0);
                ui.label("Bigger boxes use more space. Click to select (map or folder tree),");
                ui.label("double-click a folder to zoom in, right-click for more.");
                ui.label("View → Folder tree (or the toolbar pane button) shows the hierarchy.");
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("What you can scan").font(FontId::new(13.0, FontFamily::Name("bold".into()))),
                );
                ui.label("• Local Linux disks and folders");
                ui.label("• sshfs volumes on remote Linux hosts (x86_64)");
                ui.label("• sshfs volumes on remote Windows hosts (x86_64)");
                ui.label("Remotes need working SSH (BatchMode) and a writable");
                ui.label("home or temp directory so the scan agent can install.");
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new("Original developers").font(FontId::new(13.0, FontFamily::Name("bold".into()))),
                );
                ui.label("SpaceMonger 1.x was created by Sean Werkema.");
                ui.label("Copyright © 1998, 1999, and 2000 by Sean Werkema.");
                ui.label("Freeware for Windows 95, 98, and NT.");
                ui.horizontal_wrapped(|ui| {
                    ui.label("Historical site:");
                    ui.hyperlink("http://www.werkema.com/software/spacemonger.html");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Preserved 1.4 source:");
                    ui.hyperlink("https://github.com/seanofw/spacemonger1");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("History:");
                    ui.hyperlink_to(
                        "SpaceMonger 1.x Post-Mortem",
                        "https://www.werkema.com/programming/the-spacemonger-1-x-post-mortem/",
                    );
                });
                ui.add_space(4.0);
                ui.label("Treemap concept (prior art): Dr. Ben Shneiderman (1990).");
                ui.label("Sean independently rediscovered the idea for SpaceMonger.");
                ui.add_space(4.0);
                ui.label("Later commercial line (not the basis of this rebuild):");
                ui.label("SpaceMonger 2.x — Sixty-Five / Sean Werkema;");
                ui.label("SpaceMonger 3.x — Edgerunner / Stardock with Sean Werkema.");
                ui.add_space(4.0);
                ui.label("kSpaceMonger is an independent Linux reimplementation.");
                ui.label("Not affiliated with Sean Werkema, Sixty-Five,");
                ui.label("Edgerunner, or Stardock.");
                ui.add_space(6.0);
                ui.vertical_centered(|ui| {
                    if ui.add(egui::Button::new("OK").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        close = true;
                    }
                });
            });
            if close || ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
                self.about = false;
            }
        }

        if let Some(idx) = self.confirm_delete {
            let (path, size, is_dir) = match &self.tree {
                Some(t) => (t.path_of(idx), t.nodes[idx].size, t.nodes[idx].is_dir),
                None => (PathBuf::new(), 0, false),
            };
            let mut answer = None;
            dialog(ctx, "Delete", self.delete_seq, |ui| {
                ui.set_min_width(400.0);
                ui.label(if is_dir {
                    "Delete this folder and everything in it?"
                } else {
                    "Delete this file?"
                });
                ui.label(egui::RichText::new(path.display().to_string()).strong());
                ui.label(format!("Size: {}", scan::fmt_size(size)));
                ui.label("This can't be undone.");
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.add_space((ui.available_width() - 172.0).max(0.0));
                    if ui.add(egui::Button::new("Delete").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        answer = Some(true);
                    }
                    if ui.add(egui::Button::new("Cancel").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        answer = Some(false);
                    }
                });
            });
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                answer = Some(false);
            }
            if let Some(a) = answer {
                self.confirm_delete = None;
                if a {
                    self.do_delete(idx);
                }
            }
        }

        if let (Some(idx), Some(t)) = (self.properties, &self.tree) {
            let n = &t.nodes[idx];
            let mut close = false;
            let rows: Vec<(&str, String)> = if n.is_free {
                vec![
                    ("Free", format!("{}  ({})", scan::fmt_size(t.fs_free), scan::fmt_percent(t.fs_free, t.fs_total))),
                    ("Total", scan::fmt_size(t.fs_total)),
                ]
            } else {
                let mut v = vec![
                    ("Name", n.name.clone()),
                    ("Location", t.path_of(idx).parent().map(|p| p.display().to_string()).unwrap_or_default()),
                    ("Size", format!("{}  ({} bytes)", scan::fmt_size(n.size), scan::fmt_count(n.size))),
                    ("Share of view", scan::fmt_percent(n.size, t.nodes[self.view_root].size)),
                    ("Date / Time", scan::fmt_time(n.mtime)),
                    ("Attributes", scan::fmt_attrs(n)),
                ];
                if n.is_dir {
                    v.push(("Files Total:", scan::fmt_count(n.files)));
                    v.push(("Folders Total:", scan::fmt_count(n.dirs)));
                }
                v
            };
            dialog(ctx, "Properties", self.props_seq, |ui| {
                ui.set_min_width(420.0);
                egui::Grid::new("props").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                    for (k, val) in rows {
                        ui.label(k);
                        ui.label(val);
                        ui.end_row();
                    }
                });
                ui.vertical_centered(|ui| {
                    if ui.add(egui::Button::new("OK").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        close = true;
                    }
                });
            });
            if close || ctx.input(|i| i.key_pressed(egui::Key::Escape) || i.key_pressed(egui::Key::Enter)) {
                self.properties = None;
            }
        }

        if let Some(m) = self.message.clone() {
            let mut close = false;
            dialog(ctx, "kSpaceMonger", self.message_seq, |ui| {
                ui.set_min_width(360.0);
                ui.label(m);
                ui.vertical_centered(|ui| {
                    if ui.add(egui::Button::new("OK").min_size(Vec2::new(80.0, 22.0))).clicked() {
                        close = true;
                    }
                });
            });
            if close || ctx.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)) {
                self.message = None;
            }
        }
    }

    fn any_dialog(&self) -> bool {
        self.scan.is_some()
            || self.drive_dialog
            || self.settings_dialog.is_some()
            || self.about
            || self.confirm_delete.is_some()
            || self.properties.is_some()
            || self.message.is_some()
            || self.remote_fallback.is_some()
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if self.any_dialog() || ctx.egui_wants_keyboard_input() {
            return;
        }
        // Type-find: with a folder selected, typed characters cycle matching children.
        let folder_selected = self.selected.is_some_and(|s| {
            self.tree.as_ref().is_some_and(|t| {
                s < t.nodes.len() && t.nodes[s].is_dir && !t.nodes[s].is_free
            })
        });
        let mut typed = false;
        if folder_selected {
            let texts: Vec<String> = ctx.input(|i| {
                if i.modifiers.ctrl || i.modifiers.command || i.modifiers.alt {
                    return Vec::new();
                }
                i.events
                    .iter()
                    .filter_map(|e| match e {
                        egui::Event::Text(t) => Some(t.clone()),
                        _ => None,
                    })
                    .collect()
            });
            for t in texts {
                for ch in t.chars() {
                    if !ch.is_control() && !ch.is_whitespace() {
                        self.type_find(ch);
                        typed = true;
                    }
                }
            }
        }
        let keys: [(egui::Key, Cmd); 7] = [
            (egui::Key::Enter, Cmd::ZoomIn),
            (egui::Key::Backspace, Cmd::ZoomOut),
            (egui::Key::Home, Cmd::ZoomFull),
            (egui::Key::F5, Cmd::Reload),
            (egui::Key::Delete, Cmd::Delete),
            (egui::Key::O, Cmd::Open),
            (egui::Key::F, Cmd::FreeSpace),
        ];
        for (k, c) in keys {
            // When type-find is active, letter shortcuts yield to typed characters.
            if typed && matches!(k, egui::Key::O | egui::Key::F) {
                continue;
            }
            if ctx.input(|i| i.key_pressed(k)) {
                self.run(c, ctx);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.find_hit.is_some() {
                self.clear_find();
            } else {
                self.select_node(None);
            }
        }
    }

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let busy = self.scan.is_some();
        let Some(s) = &mut self.shot else { return };
        if s.done.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        ctx.request_repaint();
        if busy && s.started.elapsed() < Duration::from_secs(60) {
            return;
        }
        s.frames += 1;
        if s.frames >= 120 && !s.requested {
            s.requested = true;
            let path = s.path.clone();
            let done = s.done.clone();
            let c2 = ctx.clone();
            ctx.request_screenshot(move |img| {
                if let Err(e) = save_png(&path, &img) {
                    eprintln!("screenshot failed: {e}");
                }
                done.store(true, Ordering::Relaxed);
                c2.request_repaint();
            });
        }
    }
}

impl eframe::App for SpaceApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_scan(&ctx);
        self.keys(&ctx);

        let title = match &self.tree {
            Some(t) => format!("kSpaceMonger - {}", t.path_of(self.view_root).display()),
            None => "kSpaceMonger".to_string(),
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        let vp = ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect));
        if let (Some(o), Some(i)) = vp {
            self.last_window = Some([o.min.x, o.min.y, i.width(), i.height()]);
        }

        egui::Panel::top("menubar")
            .exact_size(20.0)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(220, 220, 220))
                    .inner_margin(Margin::symmetric(4, 0))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(190, 190, 190))),
            )
            .show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("toolbar")
            .exact_size(26.0)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(232, 232, 236))
                    .inner_margin(Margin::symmetric(4, 2))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(200, 200, 208))),
            )
            .show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("status")
            .exact_size(18.0)
            .frame(
                Frame::NONE
                    .fill(Color32::from_rgb(245, 245, 247))
                    .inner_margin(Margin::symmetric(6, 1))
                    .stroke(Stroke::new(1.0, Color32::from_rgb(210, 210, 216))),
            )
            .show(ui, |ui| self.status_bar(ui));

        if self.settings.show_sidebar {
            // Lay out before the sidebar so it can mirror treemap tiles on the same frame
            // (left panel runs before CentralPanel::map).
            self.prefetch_layout_for_sidebar(ui);
            egui::Panel::left("folder_tree")
                .resizable(true)
                .default_size(260.0)
                .size_range(160.0..=520.0)
                .frame(
                    Frame::NONE
                        .fill(Color32::from_rgb(248, 248, 250))
                        .inner_margin(Margin::same(4))
                        .stroke(Stroke::new(1.0, Color32::from_rgb(200, 200, 208))),
                )
                .show(ui, |ui| self.folder_tree_panel(ui));
        }

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(Color32::from_rgb(250, 250, 252)).inner_margin(Margin::same(4)))
            .show(ui, |ui| {
                let inner = ui.max_rect();
                ui.painter().rect_stroke(
                    inner,
                    3.0,
                    Stroke::new(1.0, Color32::from_rgb(200, 200, 208)),
                    StrokeKind::Inside,
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(inner.shrink(1.0)), |ui| self.map(ui));
            });

        self.try_open_pending_drive(&ctx);
        self.dialogs(&ctx);
        self.screenshot_step(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.settings.save_pos && self.shot.is_none() {
            if let Some(w) = self.last_window {
                self.settings.window = Some(w);
                self.settings.save();
            }
        }
    }
}

// ---------- helpers ----------

fn modern_visuals() -> egui::Visuals {
    let mut v = egui::Visuals::light();
    v.panel_fill = Color32::from_rgb(250, 250, 252);
    v.window_fill = Color32::from_rgb(252, 252, 254);
    v.faint_bg_color = Color32::from_rgb(240, 240, 244);
    v.extreme_bg_color = Color32::WHITE;
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.window_stroke = Stroke::new(1.0, Color32::from_rgb(190, 190, 200));
    v.widgets.inactive.corner_radius = CornerRadius::same(4);
    v.widgets.hovered.corner_radius = CornerRadius::same(4);
    v.widgets.active.corner_radius = CornerRadius::same(4);
    v.widgets.open.corner_radius = CornerRadius::same(4);
    v.selection.bg_fill = Color32::from_rgb(61, 126, 218);
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v
}

fn irect(r: IRect) -> Rect {
    Rect::from_min_size(Pos2::new(r.x as f32, r.y as f32), Vec2::new(r.w as f32, r.h as f32))
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t))
}

fn shorten(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        s.to_string()
    } else {
        let tail: String = s.chars().skip(n - (max - 3)).collect();
        format!("...{}", tail)
    }
}

fn filler_gray(s: &Settings) -> Color32 {
    // Spectrum (1) / Pastel (2): Win95 FACE reads as dark holes; use a light slab instead.
    if matches!(s.folder_color, 1 | 2) || matches!(s.file_color, 1 | 2) {
        FACE_LIGHT
    } else {
        FACE
    }
}

fn colors_for(pl: &Placed, n: &scan::Node, s: &Settings) -> (Color32, Color32, Color32) {
    if n.is_free {
        let g = filler_gray(s);
        return (g, g, g);
    }
    let choice = if pl.is_folder { s.folder_color } else { s.file_color };
    scheme(choice, pl.depth)
}

#[allow(clippy::too_many_arguments)]
fn draw_box(
    p: &egui::Painter,
    r: Rect,
    pl: &Placed,
    node: Option<&scan::Node>,
    tree: &Tree,
    s: &Settings,
    selected: bool,
    find_hit: bool,
    rollover: bool,
    labels: bool,
) {
    if r.width() <= 2.0 || r.height() <= 2.0 {
        return;
    }
    let (mut fill, mut light, mut dark) = match node {
        Some(n) => colors_for(pl, n, s),
        None => {
            let g = filler_gray(s);
            (g, g, g)
        }
    };
    if rollover && node.is_some_and(|n| !n.is_free) {
        dark = fill;
        fill = light;
        light = Color32::WHITE;
    }
    // black outline, light top-left / dark bottom-right bevel, then the fill
    p.rect_filled(r, 0.0, BLACK);
    let i1 = r.shrink(1.0);
    p.rect_filled(i1, 0.0, dark);
    p.rect_filled(Rect::from_min_max(i1.min, Pos2::new(i1.max.x - 1.0, i1.max.y - 1.0)), 0.0, light);
    let body = r.shrink(2.0);
    // Selected folder: paint the whole rectangle so the full frame is obvious.
    // Opened folders keep their fill (children draw inside); closed folders fill black.
    let folder_selected = selected && pl.is_folder;
    if folder_selected && !pl.opened {
        p.rect_filled(body, 0.0, BLACK);
    } else {
        p.rect_filled(body, 0.0, fill);
    }
    if folder_selected {
        // High-contrast ring around the entire folder rect (reads over any palette).
        p.rect_stroke(r, 0.0, Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
        p.rect_stroke(r.shrink(2.0), 0.0, Stroke::new(2.0, BLACK), StrokeKind::Inside);
    }
    if find_hit {
        // Amber type-find ring — distinct from selection, full rectangle.
        p.rect_stroke(r, 0.0, Stroke::new(3.0, FIND_RING), StrokeKind::Inside);
        p.rect_stroke(r.shrink(3.0), 0.0, Stroke::new(1.0, FIND_RING_INNER), StrokeKind::Inside);
    }

    let Some(n) = node else { return };
    if !labels {
        return;
    }
    let font = FontId::proportional(LABEL_SIZE);
    let (x, y, w, h) = (r.min.x, r.min.y, r.width(), r.height());
    let inner = body;
    let tc = if selected { Color32::WHITE } else { BLACK };

    if pl.is_folder && pl.opened {
        // header strip (x+3, y+3)..(x+w-3, y+12) holds the name, left at x+2, top at y+1
        let header = Rect::from_min_max(Pos2::new(x + 2.0, y + 2.0), Pos2::new(x + w - 2.0, y + layout::INSET_TOP as f32));
        if header.width() < 2.0 || header.height() < 2.0 {
            return;
        }
        let full = p.layout_no_wrap(format!("{}  {}", n.name, scan::fmt_size(n.size)), font.clone(), tc);
        let g = if full.size().x > header.width() - 2.0 { p.layout_no_wrap(n.name.clone(), font, tc) } else { full };
        let clip = p.with_clip_rect(header.expand2(Vec2::new(0.0, 1.0)).intersect(inner));
        if selected {
            // Full header bar (not just the text width) so the top of the frame reads as selected.
            clip.rect_filled(header, 0.0, BLACK);
        }
        let ty = y + 1.0 + (layout::INSET_TOP as f32 - 1.0 - g.size().y) / 2.0;
        clip.galley(Pos2::new(x + 3.0, ty), g, tc);
        return;
    }

    if n.is_free {
        // the free-space box carries a summary (0x405194): percent, free size, totals
        let root = &tree.nodes[tree.root()];
        let lines = [
            format!("<Free Space: {}>", scan::fmt_percent(tree.fs_free, tree.fs_total)),
            format!("{} Free", scan::fmt_size(tree.fs_free)),
            format!("Files Total:  {}", root.files),
            format!("Folders Total:  {}", root.dirs),
        ];
        let gs: Vec<_> = lines.iter().map(|l| p.layout_no_wrap(l.clone(), font.clone(), tc)).collect();
        let lh = gs[0].size().y;
        let fit = ((inner.height() / lh).floor() as usize).clamp(1, gs.len());
        let mut ty = if lh * fit as f32 <= inner.height() { y + (h - lh * fit as f32) / 2.0 } else { y + 1.0 };
        let clip = p.with_clip_rect(inner);
        for g in gs.into_iter().take(fit) {
            let tx = if g.size().x <= w - 4.0 { x + (w - g.size().x) / 2.0 } else { x + 2.0 };
            clip.galley(Pos2::new(tx, ty), g, tc);
            ty += lh;
        }
        return;
    }
    // files and closed folders: centred name, size under it when it fits
    let name = n.name.clone();
    let g = p.layout_no_wrap(name, font.clone(), tc);
    let size_line = w >= 48.0 && h >= 36.0;
    let gs = size_line.then(|| p.layout_no_wrap(scan::fmt_size(n.size), font, tc));
    let total_h = g.size().y + gs.as_ref().map(|g| g.size().y).unwrap_or(0.0);
    let ty = if total_h <= inner.height() { y + (h - total_h) / 2.0 } else { y + 1.0 };
    let tx = if g.size().x <= w - 4.0 { x + (w - g.size().x) / 2.0 } else { x + 2.0 };
    let clip = p.with_clip_rect(inner);
    // Closed folders already filled black above; files still get a text-sized selection bar.
    if selected && !pl.is_folder {
        let bw = g.size().x.max(gs.as_ref().map(|g| g.size().x).unwrap_or(0.0)) + 6.0;
        let bx = x + ((w - bw) / 2.0).max(2.0);
        clip.rect_filled(Rect::from_min_size(Pos2::new(bx, ty), Vec2::new(bw, total_h)), 0.0, BLACK);
    }
    let gh = g.size().y;
    clip.galley(Pos2::new(tx, ty), g, tc);
    if let Some(gs) = gs {
        let sx = if gs.size().x <= w - 4.0 { x + (w - gs.size().x) / 2.0 } else { x + 2.0 };
        clip.galley(Pos2::new(sx, ty + gh), gs, tc);
    }
}

fn tip_lines(t: &Tree, i: usize, s: &Settings, info: bool) -> Vec<String> {
    let n = &t.nodes[i];
    if n.is_free {
        return vec![
            format!("Free Space: {}", scan::fmt_percent(t.fs_free, t.fs_total)),
            format!("{} free of {}", scan::fmt_size(t.fs_free), scan::fmt_size(t.fs_total)),
        ];
    }
    let f = s.infotip_flags;
    let mut v = vec![n.name.clone()];
    if !info {
        return v;
    }
    if f & settings::TIP_FULL_PATH != 0 {
        v.push(t.path_of(i).display().to_string());
    }
    if f & settings::TIP_FILENAME != 0 && f & settings::TIP_FULL_PATH == 0 {
        // the name is already the first line
    }
    if f & settings::TIP_SIZE != 0 {
        let mut l = format!("{}  ({} bytes)", scan::fmt_size(n.size), scan::fmt_count(n.size));
        if n.is_dir {
            l.push_str(&format!("   {} files, {} folders", scan::fmt_count(n.files), scan::fmt_count(n.dirs)));
        }
        v.push(l);
    }
    if f & settings::TIP_DATE != 0 {
        let d = scan::fmt_time(n.mtime);
        if !d.is_empty() {
            v.push(d);
        }
    }
    if f & settings::TIP_ATTRS != 0 {
        let a = scan::fmt_attrs(n);
        if !a.is_empty() {
            v.push(a);
        }
    }
    v
}

#[derive(Clone, Copy)]
enum DlgPlace {
    Center,
    Free,
}

fn dialog(
    ctx: &egui::Context,
    title: &str,
    seq: u64,
    add: impl FnOnce(&mut egui::Ui),
) -> Option<Rect> {
    // Center on first open, then free. Title-strip drag only — with title_bar(false),
    // egui's default WindowDrag::Anywhere steals OK / list clicks.
    const SIZE: [f32; 2] = [360.0, 220.0];
    const TITLE_H: f32 = 20.0;
    let id = egui::Id::unique(("dlg", title, seq));
    let place_key = id.with("place");
    let pos_key = id.with("pos");
    let place = ctx.data(|d| d.get_temp::<DlgPlace>(place_key).unwrap_or(DlgPlace::Center));
    let pos = ctx.data(|d| d.get_temp::<Pos2>(pos_key));
    let size = Vec2::from(SIZE);
    let title = title.to_string();

    let mut win = egui::Window::new(title.clone())
        .id(id)
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .movable(true)
        .drag_area(egui::WindowDrag::Off)
        .default_size(size)
        .min_size(size)
        .frame(
            Frame::NONE
                .fill(Color32::from_rgb(252, 252, 254))
                .corner_radius(CornerRadius::same(8))
                .stroke(Stroke::new(1.0, Color32::from_rgb(190, 190, 200)))
                .inner_margin(Margin::ZERO)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: Color32::from_black_alpha(40),
                }),
        );
    if matches!(place, DlgPlace::Center) {
        win = win.anchor(Align2::CENTER_CENTER, Vec2::ZERO);
    } else if let Some(p) = pos {
        win = win.current_pos(p);
    }

    let mut title_drag = Vec2::ZERO;
    let inner = win.show(ctx, |ui| {
        let w = ui.available_width();
        let (bar, bar_r) = ui.allocate_exact_size(Vec2::new(w, TITLE_H), Sense::drag());
        if bar_r.dragged() {
            title_drag = bar_r.drag_delta();
        }
        ui.painter().rect_filled(
            bar,
            CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 },
            Color32::from_rgb(220, 220, 220),
        );
        ui.painter().line_segment(
            [bar.left_bottom(), bar.right_bottom()],
            Stroke::new(1.0, Color32::from_rgb(190, 190, 190)),
        );
        ui.painter().text(
            bar.center(),
            Align2::CENTER_CENTER,
            &title,
            FontId::proportional(10.0),
            Color32::BLACK,
        );
        Frame::NONE
            .inner_margin(Margin::same(14))
            .show(ui, |ui| add(ui));
    })?;
    let r = inner.response.rect;
    if matches!(place, DlgPlace::Center) && r.width() > 32.0 && r.height() > 32.0 {
        ctx.data_mut(|d| {
            d.insert_temp(place_key, DlgPlace::Free);
            d.insert_temp(pos_key, r.min);
        });
        ctx.request_repaint();
    } else if title_drag != Vec2::ZERO {
        let p = pos.unwrap_or(r.min) + title_drag;
        ctx.data_mut(|d| d.insert_temp(pos_key, p));
        ctx.request_repaint();
    } else if matches!(place, DlgPlace::Free) && pos.is_none() {
        ctx.data_mut(|d| d.insert_temp(pos_key, r.min));
    }
    Some(r)
}

fn group(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(6.0);
    ui.label(egui::RichText::new(title).strong().small());
    Frame::NONE
        .fill(Color32::from_rgb(245, 245, 248))
        .corner_radius(CornerRadius::same(6))
        .stroke(Stroke::new(1.0, Color32::from_rgb(210, 210, 218)))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn scan_anim(p: &egui::Painter, r: Rect, time: f64) {
    // a magnifier sweeping over a disk drive
    let disk = Rect::from_min_size(Pos2::new(r.left() + 4.0, r.bottom() - 16.0), Vec2::new(34.0, 14.0));
    p.rect_filled(disk, 0.0, Color32::from_rgb(224, 224, 224));
    p.rect_stroke(disk, 0.0, Stroke::new(1.0, DKSHADOW), StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(Pos2::new(disk.right() - 8.0, disk.top() + 4.0), Vec2::new(4.0, 2.0)), 0.0, Color32::from_rgb(0, 160, 0));
    let t = (time * 2.5).sin() as f32;
    let c = Pos2::new(r.center().x + t * 10.0, r.top() + 12.0);
    p.circle_filled(c, 9.0, Color32::from_rgba_unmultiplied(255, 255, 160, 160));
    p.circle_stroke(c, 9.0, Stroke::new(2.0, BLACK));
    p.line_segment([c + Vec2::new(6.5, 6.5), c + Vec2::new(14.0, 14.0)], Stroke::new(3.0, Color32::from_rgb(160, 0, 0)));
}

/// Largest `cap` files under a folder (children are already size-sorted). Bounded scan.
fn list_sidebar_files(tree: &Tree, idx: usize, cap: usize) -> Vec<usize> {
    if cap == 0 || idx >= tree.nodes.len() {
        return Vec::new();
    }
    let children = &tree.nodes[idx].children;
    let mut v = Vec::with_capacity(cap.min(children.len()));
    for &c in children.iter().take(cap.saturating_mul(8).max(256)) {
        if v.len() >= cap {
            break;
        }
        if c < tree.nodes.len() && !tree.nodes[c].is_dir && !tree.nodes[c].is_free {
            v.push(c);
        }
    }
    v
}

/// Largest `cap` child folders by size — used only when expanding a folder the treemap has not opened.
fn top_folders_by_size(tree: &Tree, idx: usize, cap: usize) -> Vec<usize> {
    if cap == 0 || idx >= tree.nodes.len() {
        return Vec::new();
    }
    let children = &tree.nodes[idx].children;
    // Children are already largest-first; take the first `cap` directories.
    // Bound the scan so a folder of millions of files cannot hitch the UI.
    let mut v = Vec::with_capacity(cap.min(children.len()));
    for &c in children.iter().take(cap.saturating_mul(8).max(256)) {
        if v.len() >= cap {
            break;
        }
        if c < tree.nodes.len() && tree.nodes[c].is_dir && !tree.nodes[c].is_free {
            v.push(c);
        }
    }
    v
}

/// Left-sidebar layout toggle (rounded frame with a left strip), matching the toolbar glyph.
fn draw_sidebar_icon(p: &egui::Painter, r: Rect, active: bool) {
    let pad = 3.0;
    let inner = r.shrink(pad);
    let stroke = Stroke::new(1.25, if active { Color32::from_rgb(30, 60, 120) } else { DKSHADOW });
    let fill = if active {
        Color32::from_rgb(210, 225, 245)
    } else {
        Color32::from_rgb(250, 250, 252)
    };
    p.rect_filled(inner, 3.0, fill);
    p.rect_stroke(inner, 3.0, stroke, StrokeKind::Outside);
    let split_x = inner.left() + inner.width() * 0.32;
    p.line_segment(
        [Pos2::new(split_x, inner.top() + 1.0), Pos2::new(split_x, inner.bottom() - 1.0)],
        stroke,
    );
    if active {
        p.rect_filled(
            Rect::from_min_max(inner.min, Pos2::new(split_x, inner.bottom())),
            2.0,
            Color32::from_rgb(180, 200, 230),
        );
    }
}

/// Small hand-drawn toolbar icons (our own artwork, same ideas as the original's buttons).
fn draw_icon(p: &egui::Painter, cmd: Cmd, r: Rect, enabled: bool) {
    let k = r.width() / 18.0;
    let at = |x: f32, y: f32| Pos2::new(r.left() + x * k, r.top() + y * k);
    let col = |c: Color32| if enabled { c } else { SHADOW };
    let ink = col(BLACK);
    let line = Stroke::new(k.max(1.0), ink);
    let mag = |c: Pos2| {
        p.circle_filled(c, 5.0 * k, col(Color32::WHITE));
        p.circle_stroke(c, 5.0 * k, Stroke::new(1.5 * k, ink));
        p.line_segment([c + Vec2::splat(3.6 * k), c + Vec2::splat(8.5 * k)], Stroke::new(2.5 * k, col(Color32::from_rgb(170, 0, 0))));
    };
    match cmd {
        Cmd::Open => {
            let back = Rect::from_min_max(at(1.0, 5.0), at(15.0, 15.0));
            p.rect_filled(Rect::from_min_max(at(1.0, 3.0), at(7.0, 5.0)), 0.0, col(Color32::from_rgb(255, 255, 160)));
            p.rect_stroke(Rect::from_min_max(at(1.0, 3.0), at(7.0, 5.0)), 0.0, line, StrokeKind::Middle);
            p.rect_filled(back, 0.0, col(Color32::from_rgb(255, 255, 160)));
            p.rect_stroke(back, 0.0, line, StrokeKind::Middle);
            p.add(egui::Shape::convex_polygon(
                vec![at(4.0, 8.0), at(17.0, 8.0), at(15.0, 15.0), at(1.0, 15.0)],
                col(Color32::from_rgb(230, 200, 60)),
                line,
            ));
        }
        Cmd::Reload => {
            let c = at(9.0, 9.0);
            let pts: Vec<Pos2> = (0..=20)
                .map(|i| {
                    let a = std::f32::consts::PI * (0.35 + 1.5 * i as f32 / 20.0);
                    c + Vec2::new(a.cos(), -a.sin()) * 6.0 * k
                })
                .collect();
            let end = *pts.last().unwrap();
            let blue = col(Color32::from_rgb(0, 0, 160));
            p.add(egui::Shape::line(pts, Stroke::new(2.2 * k, blue)));
            p.add(egui::Shape::convex_polygon(
                vec![end + Vec2::new(-3.5, -1.0) * k, end + Vec2::new(3.5, -1.0) * k, end + Vec2::new(0.0, 4.0) * k],
                blue,
                Stroke::NONE,
            ));
        }
        Cmd::ZoomFull | Cmd::ZoomIn | Cmd::ZoomOut => {
            let c = at(7.0, 7.0);
            mag(c);
            if cmd != Cmd::ZoomFull {
                p.line_segment([c - Vec2::new(3.0 * k, 0.0), c + Vec2::new(3.0 * k, 0.0)], Stroke::new(1.5 * k, ink));
            }
            if cmd == Cmd::ZoomIn {
                p.line_segment([c - Vec2::new(0.0, 3.0 * k), c + Vec2::new(0.0, 3.0 * k)], Stroke::new(1.5 * k, ink));
            }
        }
        Cmd::FreeSpace => {
            let b = Rect::from_min_max(at(2.0, 2.0), at(16.0, 16.0));
            p.rect_filled(b, 0.0, col(Color32::from_rgb(0, 128, 0)));
            p.rect_filled(Rect::from_min_max(at(4.0, 4.0), at(14.0, 11.0)), 0.0, col(Color32::WHITE));
            p.rect_filled(Rect::from_min_max(at(2.0, 12.0), at(16.0, 16.0)), 0.0, col(Color32::from_rgb(200, 0, 0)));
            p.rect_stroke(b, 0.0, line, StrokeKind::Middle);
        }
        Cmd::Run => {
            p.add(egui::Shape::convex_polygon(
                vec![at(4.0, 2.0), at(16.0, 9.0), at(4.0, 16.0)],
                col(Color32::from_rgb(255, 230, 0)),
                line,
            ));
        }
        Cmd::Delete => {
            let s = Stroke::new(3.0 * k, col(Color32::from_rgb(200, 0, 0)));
            p.line_segment([at(3.0, 3.0), at(15.0, 15.0)], s);
            p.line_segment([at(15.0, 3.0), at(3.0, 15.0)], s);
        }
        Cmd::Setup => {
            let b = Rect::from_min_max(at(2.0, 4.0), at(14.0, 16.0));
            p.rect_filled(b, 0.0, col(Color32::WHITE));
            p.rect_stroke(b, 0.0, line, StrokeKind::Middle);
            p.add(egui::Shape::line(vec![at(4.0, 9.0), at(8.0, 14.0), at(17.0, 1.0)], Stroke::new(2.0 * k, col(Color32::from_rgb(180, 0, 0)))));
        }
        Cmd::About => {
            let a = Rect::from_min_max(at(1.0, 1.0), at(11.0, 11.0));
            let b = Rect::from_min_max(at(7.0, 7.0), at(17.0, 17.0));
            p.rect_filled(a, 0.0, col(Color32::from_rgb(230, 0, 0)));
            p.rect_stroke(a, 0.0, line, StrokeKind::Middle);
            p.rect_filled(b, 0.0, col(Color32::from_rgb(0, 200, 0)));
            p.rect_stroke(b, 0.0, line, StrokeKind::Middle);
        }
    }
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let regular = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];
    let bold = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    ];
    let load = |list: &[&str]| list.iter().find_map(|p| std::fs::read(p).ok());
    if let Some(b) = load(&regular) {
        fonts.font_data.insert("sys".into(), Arc::new(egui::FontData::from_owned(b)));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "sys".into());
    }
    let mut bold_family = Vec::new();
    if let Some(b) = load(&bold) {
        fonts.font_data.insert("sys-bold".into(), Arc::new(egui::FontData::from_owned(b)));
        bold_family.push("sys-bold".to_string());
    }
    bold_family.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    fonts.families.insert(FontFamily::Name("bold".into()), bold_family);
    ctx.set_fonts(fonts);
}

fn save_png(path: &Path, img: &egui::ColorImage) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(dir);
        }
    }
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), img.size[0] as u32, img.size[1] as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    let mut data = Vec::with_capacity(img.pixels.len() * 4);
    for p in &img.pixels {
        let [r, g, b, _] = p.to_array();
        data.extend_from_slice(&[r, g, b, 255]);
    }
    wr.write_image_data(&data).map_err(|e| e.to_string())?;
    Ok(())
}

fn find_path(t: &Tree, path: &Path) -> Option<usize> {
    let rel = path.strip_prefix(&t.root_path).ok()?;
    let mut cur = t.root();
    for comp in rel.components() {
        let name = comp.as_os_str().to_string_lossy();
        cur = *t.nodes[cur].children.iter().find(|&&c| t.nodes[c].name == name)?;
    }
    Some(cur)
}

fn expand_home(s: &str) -> String {
    if let Some(rest) = s.strip_prefix('~') {
        if let Ok(h) = std::env::var("HOME") {
            return format!("{}{}", h, rest);
        }
    }
    s.to_string()
}

fn status_chip(ui: &mut egui::Ui, channel: &str, word: &str) {
    let label = format!("{channel} {word}");
    ui.label(egui::RichText::new(label).small().strong());
    ui.add_space(6.0);
}

fn list_mounts() -> Vec<Mount> {
    let mut v = Vec::new();
    if let Ok(h) = std::env::var("HOME") {
        let p = PathBuf::from(&h);
        let (total, free) = scan::fs_space(&p);
        v.push(Mount {
            label: format!("Home folder ({})", h),
            path: p,
            fstype: "home".into(),
            total,
            free,
            sshfs: None,
        });
    }
    const REAL: [&str; 16] = [
        "ext2", "ext3", "ext4", "btrfs", "xfs", "vfat", "exfat", "ntfs", "ntfs3", "fuseblk", "f2fs", "zfs", "nfs", "nfs4",
        "cifs", "reiserfs",
    ];
    let mut seen = std::collections::HashSet::new();
    if let Ok(text) = std::fs::read_to_string("/proc/mounts") {
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            if f.len() < 3 {
                continue;
            }
            let mp = f[1].replace("\\040", " ");
            if mp.starts_with("/snap") || mp.starts_with("/var/snap") || (mp.starts_with("/boot/") && mp != "/boot/efi") {
                continue;
            }
            if let Some(ssh) = remote::parse_sshfs_line(f[0], &mp, f[2]) {
                if !seen.insert(mp.clone()) {
                    continue;
                }
                // Avoid slow/hanging statfs on sshfs for the list — sizes optional.
                v.push(Mount {
                    label: format!("{}  ({})", mp, ssh.host),
                    path: PathBuf::from(&mp),
                    fstype: f[2].to_string(),
                    total: 0,
                    free: 0,
                    sshfs: Some(ssh),
                });
                continue;
            }
            if !REAL.contains(&f[2]) {
                continue;
            }
            if !seen.insert(mp.clone()) {
                continue;
            }
            let p = PathBuf::from(&mp);
            let (total, free) = scan::fs_space(&p);
            v.push(Mount {
                label: mp,
                path: p,
                fstype: f[2].to_string(),
                total,
                free,
                sshfs: None,
            });
        }
    }
    v
}
