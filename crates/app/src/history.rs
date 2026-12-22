//! History (Martí, 2026-12-18; design on the review page, Round 7): every
//! action that changes the picture or what a session records can be undone
//! (Cmd/Ctrl+Z) and redone (Shift+Cmd/Ctrl+Z, Ctrl+Y), and the History
//! window lists them, newest first, each one a point to go back to.
//!
//! After every frame in which nothing is being pressed, dragged or typed,
//! the program compares a snapshot of what can change (each structure's
//! molecule, hidden atoms and bonds, measurements, alignment, surfaces and
//! their settings, the APOST-3D view, and the look) with the one of the
//! entry shown; a difference is a new entry, named from the difference.
//! The view (camera), the selection, which structure is active, window
//! places and export settings are not actions. Undo puts a snapshot back
//! in place: nothing is read again from files. Surfaces share their grid
//! with their copies in the history, so a surface removed comes back at
//! once; a closed structure is kept aside while an entry still has it.
//! Entries are kept for the program's run, the last 100; opening a session
//! starts afresh.
//!
//! Area: Core (see `areas.rs`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};

use apost3dview_core::{LengthUnit, Molecule};
use apost3dview_render::{AoSettings, BondVisualStyle, ColorScale, DofSettings, IsosurfaceMaterial, Material, MoleculeStyleSettings};

use crate::alignment::Placement;
use crate::app::App;
use crate::isosurfaces::{OrbitalColors, Surface, SurfaceSettings};
use crate::names::atom_name;
use crate::results_view::{ResultsView, Shown};
use crate::state::{AtomLabelMode, AtomLabelStyle, LoadedStructure, Measurement, MeasurementStyle};
use crate::util::format_measurement_atoms;

/// How many actions are kept.
pub(crate) const MAX_ENTRIES: usize = 100;

/// Changes of one thing (a name typed letter by letter, an isovalue typed
/// twice) closer than this make one entry.
const MERGE_WITHIN: Duration = Duration::from_millis(2000);

#[derive(Default)]
pub(crate) struct History {
    entries: Vec<Entry>,
    /// The entry shown; those after it can be redone.
    current: usize,
    /// Structures closed while an entry still has them.
    parked: HashMap<u64, LoadedStructure>,
    /// Set by undo and redo: the next snapshot is the one put back (any
    /// small difference from it is taken as it is, not as an action).
    restored: bool,
    /// For entries that are never merged.
    counter: u64,
    /// Asked for by a button (Build's, the History window's): done at the
    /// start of the next frame, before any window is drawn.
    pub(crate) requested: Option<Step>,
}

/// A move through the history, asked for by a button.
#[derive(Clone, Copy)]
pub(crate) enum Step {
    Undo,
    Redo,
    To(usize),
}

pub(crate) struct Entry {
    pub(crate) text: String,
    key: String,
    at: Instant,
    snapshot: Snapshot,
}

#[derive(Clone)]
struct Snapshot {
    look: Look,
    structures: Vec<StructureSnap>,
}

#[derive(Clone, PartialEq)]
struct Look {
    material: Material,
    ao_enabled: bool,
    ao_settings: AoSettings,
    dof_enabled: bool,
    dof_settings: DofSettings,
    isosurface_material: IsosurfaceMaterial,
    molecule_style: MoleculeStyleSettings,
    orbital_colors: OrbitalColors,
    measurement_style: MeasurementStyle,
    atom_label_mode: AtomLabelMode,
    atom_label_style: AtomLabelStyle,
    coordinate_unit: LengthUnit,
    color_ranges: BTreeMap<String, ColorScale>,
    orthographic: bool,
}

#[derive(Clone)]
struct StructureSnap {
    uid: u64,
    label: String,
    /// None for a structure with frames (its shown geometry changes as
    /// they play).
    molecule: Option<Molecule>,
    hidden_atoms: BTreeSet<usize>,
    hidden_bonds: BTreeSet<usize>,
    bond_styles: Vec<BondVisualStyle>,
    perceived_bonds: usize,
    measurements: Vec<Measurement>,
    placement: Option<Placement>,
    surfaces: Vec<SurfaceSnap>,
    selected_surface: Option<usize>,
    results_view: Option<ResultsView>,
    /// How many edits Build counts for a copy.
    build_edits: Option<usize>,
}

#[derive(Clone)]
struct SurfaceSnap {
    uid: u64,
    label: String,
    visible: bool,
    settings: SurfaceSettings,
    /// The surface itself, kept by recorded entries (not by the snapshots
    /// made only to compare).
    copy: Option<Rc<Surface>>,
}

impl PartialEq for SurfaceSnap {
    fn eq(&self, other: &Self) -> bool {
        self.uid == other.uid && self.visible == other.visible && self.settings == other.settings
    }
}

impl PartialEq for StructureSnap {
    /// What makes an action: the surface selected in the list is not one.
    fn eq(&self, o: &Self) -> bool {
        self.uid == o.uid
            && self.label == o.label
            && self.molecule == o.molecule
            && self.hidden_atoms == o.hidden_atoms
            && self.hidden_bonds == o.hidden_bonds
            && self.bond_styles == o.bond_styles
            && self.perceived_bonds == o.perceived_bonds
            && self.measurements == o.measurements
            && self.placement == o.placement
            && self.surfaces == o.surfaces
            && self.results_view == o.results_view
    }
}

impl PartialEq for Snapshot {
    fn eq(&self, o: &Self) -> bool {
        self.look == o.look && self.structures == o.structures
    }
}

impl History {
    /// Forgets every entry (a session opened: a fresh start).
    pub(crate) fn clear(&mut self) {
        *self = History::default();
    }

    /// Keeps a closed structure while an entry may bring it back.
    pub(crate) fn park(&mut self, structure: LoadedStructure) {
        self.parked.insert(structure.uid, structure);
    }

    pub(crate) fn can_undo(&self) -> bool {
        self.current > 0
    }

    pub(crate) fn can_redo(&self) -> bool {
        self.current + 1 < self.entries.len()
    }

    /// The entries, oldest first, and the one shown.
    pub(crate) fn entries(&self) -> (&[Entry], usize) {
        (&self.entries, self.current)
    }

    /// Drops the structures kept aside that no entry has any more.
    fn prune(&mut self) {
        let wanted: BTreeSet<u64> = self.entries.iter().flat_map(|e| e.snapshot.structures.iter().map(|s| s.uid)).collect();
        self.parked.retain(|uid, _| wanted.contains(uid));
    }
}

impl App {
    fn snapshot(&self, keep_surfaces: bool) -> Snapshot {
        let look = Look {
            material: self.material,
            ao_enabled: self.ao_enabled,
            ao_settings: self.ao_settings,
            dof_enabled: self.dof_enabled,
            dof_settings: self.dof_settings,
            isosurface_material: self.isosurface_material,
            molecule_style: self.molecule_style,
            orbital_colors: self.orbital_colors,
            measurement_style: self.measurement_style.clone(),
            atom_label_mode: self.atom_label_mode,
            atom_label_style: self.atom_label_style.clone(),
            coordinate_unit: self.coordinate_unit,
            color_ranges: self.apost.color_ranges.clone(),
            orthographic: self.camera.orthographic,
        };
        let structures = self
            .structures
            .iter()
            .map(|s| StructureSnap {
                uid: s.uid,
                label: s.label.clone(),
                molecule: s.frames.is_none().then(|| s.molecule.clone()),
                hidden_atoms: s.hidden_atoms.iter().copied().collect(),
                hidden_bonds: s.hidden_bonds.iter().copied().collect(),
                bond_styles: s.bond_styles.clone(),
                perceived_bonds: s.perceived_bonds,
                measurements: s.measurements.clone(),
                placement: s.placement.clone(),
                surfaces: s
                    .surfaces
                    .list
                    .iter()
                    .map(|x| SurfaceSnap { uid: x.uid, label: x.label.clone(), visible: x.visible, settings: x.settings, copy: keep_surfaces.then(|| Rc::new(x.history_copy())) })
                    .collect(),
                selected_surface: s.surfaces.selected,
                results_view: s.apost.results.as_ref().and_then(|a| a.view.clone()),
                build_edits: s.build.as_ref().map(|b| b.edits),
            })
            .collect();
        Snapshot { look, structures }
    }

    /// Records an action, if one was made since the last frame (see the
    /// module's notes). Called once per frame, after everything else.
    pub(crate) fn record_history(&mut self, ctx: &egui::Context) {
        let busy = ctx.input(|i| i.pointer.any_down()) || ctx.dragged_id().is_some() || ctx.egui_wants_keyboard_input();
        if busy {
            return;
        }
        if self.history.entries.is_empty() {
            let snapshot = self.snapshot(true);
            self.history.entries.push(Entry { text: "Start".to_string(), key: String::new(), at: Instant::now(), snapshot });
            self.history.current = 0;
            return;
        }
        let now = self.snapshot(false);
        let current = self.history.current;
        if now == self.history.entries[current].snapshot {
            self.history.restored = false;
            return;
        }
        let snapshot = self.snapshot(true);
        if self.history.restored {
            // What undo put back, as it came out: not an action.
            self.history.entries[current].snapshot = snapshot;
            self.history.restored = false;
            return;
        }
        let (key, text) = self.describe_change(&self.history.entries[current].snapshot, &snapshot);
        let history = &mut self.history;
        history.entries.truncate(current + 1);
        let last = history.entries.last_mut().unwrap();
        if current > 0 && !key.is_empty() && last.key == key && last.at.elapsed() < MERGE_WITHIN {
            last.snapshot = snapshot;
            last.text = text;
            last.at = Instant::now();
        } else {
            let key = if key.is_empty() {
                history.counter += 1;
                format!("#{}", history.counter)
            } else {
                key
            };
            history.entries.push(Entry { text, key, at: Instant::now(), snapshot });
        }
        while history.entries.len() > MAX_ENTRIES + 1 {
            history.entries.remove(0);
            history.entries[0].text = "Start".to_string();
        }
        history.current = history.entries.len() - 1;
        history.prune();
    }

    /// Cmd/Ctrl+Z, Shift+Cmd/Ctrl+Z and Ctrl+Y, unless a text field is
    /// being typed in (it has its own undo).
    pub(crate) fn handle_history_keys(&mut self, ctx: &egui::Context) {
        match self.history.requested.take() {
            Some(Step::Undo) => self.undo(),
            Some(Step::Redo) => self.redo(),
            Some(Step::To(k)) => self.go_to_history(k),
            None => {}
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let redo = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
        let redo_y = egui::KeyboardShortcut::new(egui::Modifiers::CTRL, egui::Key::Y);
        let undo = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Z);
        if ctx.input_mut(|i| i.consume_shortcut(&redo) || i.consume_shortcut(&redo_y)) {
            self.redo();
        } else if ctx.input_mut(|i| i.consume_shortcut(&undo)) {
            self.undo();
        }
    }

    /// Asks for `step`, done at the start of the next frame (a button in
    /// a window can't change the structures while windows are drawn).
    pub(crate) fn request_history(&mut self, ctx: &egui::Context, step: Step) {
        self.history.requested = Some(step);
        ctx.request_repaint();
    }

    pub(crate) fn undo(&mut self) {
        if self.history.can_undo() {
            self.go_to_history(self.history.current - 1);
        }
    }

    pub(crate) fn redo(&mut self) {
        if self.history.can_redo() {
            self.go_to_history(self.history.current + 1);
        }
    }

    /// Puts back the state after entry `index` (0: the start).
    pub(crate) fn go_to_history(&mut self, index: usize) {
        if index >= self.history.entries.len() || index == self.history.current {
            return;
        }
        let snapshot = self.history.entries[index].snapshot.clone();
        let text = self.history.entries[self.history.current.max(index)].text.clone();
        let undoing = index < self.history.current;
        self.history.current = index;
        self.restore_snapshot(&snapshot);
        self.history.restored = true;
        self.show_status(if undoing { format!("Undone: {text}") } else { format!("Redone: {text}") });
    }

    fn restore_snapshot(&mut self, target: &Snapshot) {
        let before = self.snapshot(false);
        let old_order: Vec<u64> = self.structures.iter().map(|s| s.uid).collect();
        let active_uid = self.active_structure.and_then(|i| self.structures.get(i)).map(|s| s.uid);
        // The structure the change is about: shown after undo or redo.
        let changed = target.structures.iter().find(|t| before.structures.iter().find(|b| b.uid == t.uid) != Some(*t)).map(|t| t.uid);

        let mut pool: HashMap<u64, LoadedStructure> = self.structures.drain(..).map(|s| (s.uid, s)).collect();
        pool.extend(self.history.parked.drain());
        for t in &target.structures {
            if let Some(mut structure) = pool.remove(&t.uid) {
                apply_structure(&mut structure, t);
                self.structures.push(structure);
            }
        }
        self.history.parked = pool;

        // Panels follow their structures; those of a structure gone go.
        let order: Vec<u64> = self.structures.iter().map(|s| s.uid).collect();
        let new_index = |uid: u64| order.iter().position(|&u| u == uid);
        let moved: Vec<Option<usize>> = old_order.iter().map(|&uid| new_index(uid)).collect();
        let panels = &mut self.render_export.figure.panels;
        panels.retain(|p| moved.get(p.structure).copied().flatten().is_some());
        for panel in panels.iter_mut() {
            panel.structure = moved[panel.structure].unwrap();
        }

        let look = &target.look;
        self.material = look.material;
        self.ao_enabled = look.ao_enabled;
        self.ao_settings = look.ao_settings;
        self.dof_enabled = look.dof_enabled;
        self.dof_settings = look.dof_settings;
        self.isosurface_material = look.isosurface_material;
        self.molecule_style = look.molecule_style;
        if self.orbital_colors != look.orbital_colors {
            self.set_orbital_colors(look.orbital_colors);
        }
        self.measurement_style = look.measurement_style.clone();
        self.atom_label_mode = look.atom_label_mode;
        self.atom_label_style = look.atom_label_style.clone();
        self.coordinate_unit = look.coordinate_unit;
        self.apost.color_ranges = look.color_ranges.clone();
        self.camera.orthographic = look.orthographic;

        let show = changed.or(active_uid).and_then(new_index).or((!self.structures.is_empty()).then_some(0));
        if show != self.active_structure.filter(|&i| i < self.structures.len()) || active_uid.and_then(new_index) != show {
            self.active_structure = None;
            if let Some(index) = show {
                self.set_active(index);
            }
        } else {
            self.active_structure = show;
        }
        self.rebuild_geometry();
        self.rebuild_highlights();
        self.rebuild_measurements();
        self.rebuild_isosurface();
        self.apost.results_signature.clear();
    }

    /// What changed from `a` to `b`, as the History window says it, and a
    /// key: changes with the same key made close together are one entry
    /// (empty: never merged).
    fn describe_change(&self, a: &Snapshot, b: &Snapshot) -> (String, String) {
        // Structures opened, made or closed.
        for t in &b.structures {
            if !a.structures.iter().any(|s| s.uid == t.uid) {
                return if t.build_edits.is_some() { (String::new(), format!("Build: edits go to the copy {}", t.label)) } else { (String::new(), format!("Opened {}", t.label)) };
            }
        }
        for s in &a.structures {
            if !b.structures.iter().any(|t| t.uid == s.uid) {
                return (String::new(), format!("Closed {}", s.label));
            }
        }
        // The look.
        let (la, lb) = (&a.look, &b.look);
        let on_off = |on: bool| if on { "on" } else { "off" };
        if la.molecule_style.style != lb.molecule_style.style {
            return (String::new(), format!("Style: {}", style_name(lb.molecule_style.style)));
        }
        if la.molecule_style != lb.molecule_style {
            return ("look:sizes".to_string(), "Atom and bond sizes".to_string());
        }
        if la.measurement_style.arcs != lb.measurement_style.arcs {
            return (String::new(), format!("Arcs {}", on_off(lb.measurement_style.arcs)));
        }
        if la.measurement_style != lb.measurement_style || la.coordinate_unit != lb.coordinate_unit {
            return ("look:measure".to_string(), "Measurement label style".to_string());
        }
        if la.atom_label_mode != lb.atom_label_mode {
            return (String::new(), format!("Atom labels: {}", label_mode_name(lb.atom_label_mode)));
        }
        if la.atom_label_style != lb.atom_label_style {
            return ("look:atom-labels".to_string(), "Atom label style".to_string());
        }
        if la.ao_enabled != lb.ao_enabled {
            return (String::new(), format!("Ambient occlusion {}", on_off(lb.ao_enabled)));
        }
        if la.dof_enabled != lb.dof_enabled {
            return (String::new(), format!("Depth of field {}", on_off(lb.dof_enabled)));
        }
        if la.orthographic != lb.orthographic {
            return (String::new(), format!("Projection: {}", if lb.orthographic { "orthographic" } else { "perspective" }));
        }
        if la.orbital_colors != lb.orbital_colors {
            return (String::new(), format!("Orbital colors: {}", lb.orbital_colors.name()));
        }
        if la.color_ranges != lb.color_ranges {
            return ("look:ranges".to_string(), "Color range".to_string());
        }
        if la != lb {
            return ("look:appearance".to_string(), "Appearance".to_string());
        }
        // Each structure.
        for t in &b.structures {
            let Some(s) = a.structures.iter().find(|s| s.uid == t.uid) else { continue };
            if s == t {
                continue;
            }
            let label = &t.label;
            let z: &[u32] = t.molecule.as_ref().or(s.molecule.as_ref()).map(|m| m.atomic_numbers.as_slice()).unwrap_or(&[]);
            let names = |atoms: &[usize]| {
                let mut list: Vec<String> = atoms.iter().take(3).map(|&i| atom_name(z, i)).collect();
                if atoms.len() > 3 {
                    list.push("...".to_string());
                }
                list.join(", ")
            };
            if s.label != t.label {
                return (format!("rename:{}", t.uid), format!("Renamed to {label}"));
            }
            if s.molecule != t.molecule {
                let (ma, mb) = (s.molecule.as_ref().unwrap(), t.molecule.as_ref().unwrap());
                if t.build_edits.is_some() {
                    return (String::new(), format!("Build: edited {label}"));
                }
                if ma.atomic_numbers == mb.atomic_numbers && ma.positions == mb.positions {
                    if mb.bonds.len() > ma.bonds.len() {
                        let bond = &mb.bonds[mb.bonds.len() - 1];
                        return (String::new(), format!("Made a bond {} - {}", atom_name(z, bond.atom_a), atom_name(z, bond.atom_b)));
                    }
                    return (String::new(), format!("Bond orders of {label}"));
                }
                return (String::new(), format!("Changed the geometry of {label}"));
            }
            if s.hidden_atoms != t.hidden_atoms {
                let hidden: Vec<usize> = t.hidden_atoms.difference(&s.hidden_atoms).copied().collect();
                let shown: Vec<usize> = s.hidden_atoms.difference(&t.hidden_atoms).copied().collect();
                return if !hidden.is_empty() {
                    (String::new(), format!("Hid {} ({})", count(hidden.len(), "atom"), names(&hidden)))
                } else {
                    (String::new(), format!("Showed {} ({})", count(shown.len(), "atom"), names(&shown)))
                };
            }
            if s.hidden_bonds != t.hidden_bonds {
                let more = t.hidden_bonds.len() > s.hidden_bonds.len();
                let n = t.hidden_bonds.len().abs_diff(s.hidden_bonds.len()).max(1);
                return (String::new(), format!("{} {}", if more { "Hid" } else { "Showed" }, count(n, "bond")));
            }
            if s.bond_styles != t.bond_styles || s.perceived_bonds != t.perceived_bonds {
                return (String::new(), "Bond style".to_string());
            }
            if s.measurements != t.measurements {
                let kind_of = |m: &Measurement| m.kind;
                let added: Vec<&Measurement> = t.measurements.iter().filter(|m| !s.measurements.iter().any(|o| o.kind == kind_of(m))).collect();
                let removed: Vec<&Measurement> = s.measurements.iter().filter(|m| !t.measurements.iter().any(|o| o.kind == kind_of(m))).collect();
                let molecule = t.molecule.as_ref().or(s.molecule.as_ref());
                let what = |m: &Measurement| molecule.map(|mol| format!("{} {}", m.kind.noun(), format_measurement_atoms(mol, m.kind))).unwrap_or_else(|| m.kind.noun().to_string());
                if let [m] = added.as_slice() {
                    return (String::new(), format!("Added {}", what(m)));
                }
                if let [m] = removed.as_slice() {
                    return (String::new(), format!("Removed {}", what(m)));
                }
                if !removed.is_empty() {
                    return (String::new(), format!("Removed {}", count(removed.len(), "measurement")));
                }
                if t.measurements.iter().all(|m| m.label_offset == egui::Vec2::ZERO) {
                    return (String::new(), "Put the labels back".to_string());
                }
                return (format!("measure:{}", t.uid), "Moved a measurement's value".to_string());
            }
            if s.placement != t.placement {
                return (String::new(), if t.placement.is_some() { format!("Aligned {label}") } else { format!("Undid the alignment of {label}") });
            }
            if s.surfaces != t.surfaces {
                let added: Vec<&SurfaceSnap> = t.surfaces.iter().filter(|x| !s.surfaces.iter().any(|o| o.uid == x.uid)).collect();
                let removed: Vec<&SurfaceSnap> = s.surfaces.iter().filter(|x| !t.surfaces.iter().any(|o| o.uid == x.uid)).collect();
                match (added.as_slice(), removed.as_slice()) {
                    ([one], _) => return (String::new(), format!("Generated {}", one.label)),
                    ([_, ..], _) => return (String::new(), format!("Generated {}", count(added.len(), "surface"))),
                    ([], [one]) => return (String::new(), format!("Removed {}", one.label)),
                    ([], [_, ..]) => return (String::new(), format!("Removed {}", count(removed.len(), "surface"))),
                    _ => {}
                }
                let changed: Vec<(&SurfaceSnap, &SurfaceSnap)> = t.surfaces.iter().filter_map(|x| s.surfaces.iter().find(|o| o.uid == x.uid).filter(|o| *o != x).map(|o| (o, x))).collect();
                if changed.iter().all(|(o, x)| o.settings == x.settings) {
                    return match changed.as_slice() {
                        [(_, x)] => (String::new(), format!("{} {}", if x.visible { "Showed" } else { "Hid" }, x.label)),
                        _ => (String::new(), "Showed and hid surfaces".to_string()),
                    };
                }
                if let Some((o, x)) = changed.iter().find(|(o, x)| o.settings != x.settings) {
                    if o.settings.isovalue != x.settings.isovalue {
                        return (format!("iso:{}", x.uid), format!("Isovalue of {}: {} \u{2192} {}", x.label, o.settings.isovalue, x.settings.isovalue));
                    }
                    return (format!("surface:{}", x.uid), format!("Changed {}", x.label));
                }
            }
            if s.results_view != t.results_view {
                let (va, vb) = (s.results_view.as_ref(), t.results_view.as_ref());
                if va.and_then(|v| v.change_from) != vb.and_then(|v| v.change_from) {
                    let from = vb.and_then(|v| v.change_from).and_then(|uid| self.structures.iter().find(|x| x.uid == uid));
                    return (String::new(), from.map_or_else(|| format!("Values of {label}, not their change"), |x| format!("Change from {}", x.label)));
                }
                if va.map(|v| &v.shown) != vb.map(|v| &v.shown) {
                    let shown = vb.map(|v| self.shown_name(t.uid, &v.shown)).unwrap_or_default();
                    return (String::new(), format!("Showed: {shown}"));
                }
                return (format!("view:{}", t.uid), format!("APOST-3D view of {label}"));
            }
        }
        (String::new(), "Changed".to_string())
    }

    /// "Atomic charges (TFVC)", "Fragments", "Nothing": what a results
    /// view shows, for an entry's text.
    fn shown_name(&self, uid: u64, shown: &Shown) -> String {
        match shown {
            Shown::Nothing => "nothing".to_string(),
            Shown::Fragments => "fragments".to_string(),
            Shown::Quantity(id) => self
                .structures
                .iter()
                .find(|s| s.uid == uid)
                .and_then(|s| s.apost.results.as_ref())
                .and_then(|a| a.shown_results())
                .and_then(|r| r.entry(id).map(|e| e.title.clone()))
                .unwrap_or_else(|| id.clone()),
        }
    }

    /// The History window's list: newest first, the one shown marked;
    /// clicking one goes back (or forward) to it — for the window and tests.
    pub fn history_texts(&self) -> (Vec<String>, usize) {
        (self.history.entries.iter().map(|e| e.text.clone()).collect(), self.history.current)
    }
}

fn style_name(style: apost3dview_render::MoleculeStyle) -> &'static str {
    use apost3dview_render::MoleculeStyle::*;
    match style {
        BallAndStick => "ball and stick",
        Sticks => "sticks",
        ThinSticks => "thin sticks",
        SpaceFilling => "space-filling",
    }
}

fn label_mode_name(mode: AtomLabelMode) -> &'static str {
    match mode {
        AtomLabelMode::None => "none",
        AtomLabelMode::Number => "number",
        AtomLabelMode::Type => "element",
        AtomLabelMode::NumberType => "both",
    }
}

fn count(n: usize, noun: &str) -> String {
    if n == 1 { format!("1 {noun}") } else { format!("{n} {noun}s") }
}

/// Puts a structure back as `t` recorded it.
fn apply_structure(structure: &mut LoadedStructure, t: &StructureSnap) {
    structure.label = t.label.clone();
    if let Some(molecule) = &t.molecule
        && structure.molecule != *molecule
    {
        structure.molecule = molecule.clone();
    }
    structure.hidden_atoms = t.hidden_atoms.iter().copied().collect();
    structure.hidden_bonds = t.hidden_bonds.iter().copied().collect();
    structure.bond_styles = t.bond_styles.clone();
    structure.perceived_bonds = t.perceived_bonds;
    structure.measurements = t.measurements.clone();
    structure.placement = t.placement.clone();
    let mut old = std::mem::take(&mut structure.surfaces.list);
    for snap in &t.surfaces {
        let surface = match old.iter().position(|x| x.uid == snap.uid) {
            Some(k) => Some(old.remove(k)),
            None => snap.copy.as_ref().map(|c| c.history_copy()),
        };
        if let Some(mut surface) = surface {
            surface.visible = snap.visible;
            surface.settings = snap.settings;
            structure.surfaces.list.push(surface);
        }
    }
    structure.surfaces.selected = t.selected_surface.filter(|&i| i < structure.surfaces.list.len());
    if let (Some(view), Some(attachment)) = (&t.results_view, structure.apost.results.as_mut()) {
        attachment.view = Some(view.clone());
    }
    if let (Some(edits), Some(build)) = (t.build_edits, structure.build.as_mut()) {
        build.edits = edits;
    }
    let (atoms, bonds) = (structure.molecule.atomic_numbers.len(), structure.molecule.bonds.len());
    structure.selected_atoms.retain(|&a| a < atoms);
    structure.selected_bonds.retain(|&b| b < bonds);
}
