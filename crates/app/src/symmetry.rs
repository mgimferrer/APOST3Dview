//! Point groups of the structures shown: worked out whenever the active
//! structure's geometry changes (`apost3dview_build::analyze`: ~10 ms for
//! 100 atoms; cubic and icosahedral molecules up to a second, once), shown in
//! the Molecule window for everyone, and offered in the Build window to
//! symmetrize: the Symmetrize list previews a group in the view (the atoms
//! drawn where they would go, the structure untouched) until Apply.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use apost3dview_build::{Analysis, Candidate, Element, PROGRAM_TOLERANCE};
use apost3dview_core::{element_data, Molecule};
use glam::Vec3;
use egui::{Color32, Pos2, Stroke};

use crate::app::App;

/// How close a higher group must be to be named next to the group.
pub(crate) const NEARBY_TOLERANCE: f64 = 0.1;

/// The most mirror planes drawn for a group; above it, its axes only.
const MOST_PLANES_DRAWN: usize = 4;

/// The symmetry Standard orientation follows: the highest group this close.
pub(crate) const ORIENTATION_TOLERANCE: f64 = 0.01;

/// A Symmetrize that moves atoms more than this (a rough drawing) is
/// followed by Clean with the group kept, in the same edit: averaging atoms
/// over long distances keeps the symmetry but leaves odd bond lengths.
pub(crate) const CLEAN_AFTER_MOVE: f64 = 0.1;

/// In the preview, atoms moving at least this are outlined where they are
/// now, and those moving at least `MARKED_MOVE` marked with a line to where
/// they go.
const OUTLINED_MOVE: f64 = 0.001;
const MARKED_MOVE: f64 = 0.05;

/// The Symmetrize list, open for one structure as long as its geometry is
/// the one it was opened for (an edit, another structure, closing Build or
/// folding the list away closes it). The previewed group is only drawn:
/// the structure moves at Apply.
pub(crate) struct SymmetrizeList {
    pub(crate) structure: usize,
    pub(crate) key: u64,
    /// Every group found, not just the offered ones.
    pub(crate) all: bool,
    /// Nothing above C1 within `FIND_TOLERANCE`: the wider search
    /// (`analyze_further`), listed instead.
    pub(crate) further: Option<Arc<Analysis>>,
    pub(crate) previewed: Option<Candidate>,
    /// Drawn in the window this frame (not drawn: folded away, so closed).
    pub(crate) shown: bool,
    /// Just opened: the window scrolls to show it whole.
    pub(crate) scroll: bool,
}

/// Whether two candidates are the same row of a list.
pub(crate) fn same_candidate(a: &Candidate, b: &Candidate) -> bool {
    a.label == b.label && a.displacement.to_bits() == b.displacement.to_bits() && a.rms.to_bits() == b.rms.to_bits()
}

/// The rows of the Symmetrize list, closest first: the offered groups, or
/// every group found (C1, which moves nothing, left out).
pub(crate) fn symmetrize_rows(analysis: &Analysis, all: bool) -> Vec<&Candidate> {
    let mut rows: Vec<&Candidate> = if all { analysis.all.iter().collect() } else { analysis.candidates.iter().collect() };
    rows.retain(|c| c.label != "C1");
    rows.sort_by(|a, b| a.displacement.total_cmp(&b.displacement).then(b.order.cmp(&a.order)));
    rows
}

/// A structure's point group: the analysis, and the geometry it was made
/// for.
#[derive(Default)]
pub(crate) struct SymmetryState {
    result: Option<(u64, Arc<Analysis>)>,
}

/// A fingerprint of the atoms and their positions.
pub(crate) fn geometry_key(molecule: &Molecule) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    molecule.atomic_numbers.hash(&mut hasher);
    for p in &molecule.positions {
        p.to_array().map(f32::to_bits).hash(&mut hasher);
    }
    hasher.finish()
}

impl App {
    /// Works out the active structure's point group when its geometry
    /// changed (not while atoms are dragged: at the end of the drag).
    pub(crate) fn update_symmetry(&mut self) {
        if self.build.drag.is_some() {
            return;
        }
        let Some(structure) = self.active_structure.and_then(|i| self.structures.get_mut(i)) else { return };
        let key = geometry_key(&structure.molecule);
        if structure.symmetry.result.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let analysis = apost3dview_build::analyze(&structure.molecule.atomic_numbers, &structure.molecule.positions);
        structure.symmetry.result = Some((key, Arc::new(analysis)));
    }

    /// The analysis of structure `index` as it is now, once it is done.
    pub(crate) fn symmetry(&self, index: usize) -> Option<Arc<Analysis>> {
        let structure = self.structures.get(index)?;
        let key = geometry_key(&structure.molecule);
        structure.symmetry.result.as_ref().filter(|(k, _)| *k == key).map(|(_, a)| Arc::clone(a))
    }

    /// "C2v", or "C1 (C2v within 0.012 Å)", or "…" while it is worked out.
    pub(crate) fn point_group_text(&self, index: usize) -> String {
        let Some(analysis) = self.symmetry(index) else { return "\u{2026}".to_string() };
        let group = analysis.group_within(PROGRAM_TOLERANCE);
        match analysis.highest_above(group, NEARBY_TOLERANCE) {
            Some(near) => format!("{} ({} within {})", group.label, near.label, self.length_text(near.displacement)),
            None => group.label.clone(),
        }
    }

    /// A length in the distance unit, "0.012 Å", with enough decimals that
    /// a small move doesn't read as zero ("0.0004 Å").
    pub(crate) fn length_text(&self, angstrom: f64) -> String {
        let value = self.coordinate_unit.from_angstrom(angstrom);
        let decimals = if value <= 0.0 { 3 } else { ((-value.log10()).floor() as i32 + 1).clamp(3, 6) as usize };
        let unit = if self.coordinate_unit == apost3dview_core::LengthUnit::Angstrom { "\u{c5}" } else { "bohr" };
        format!("{value:.decimals$} {unit}")
    }

    /// Symmetrizes the active structure to `candidate` (an edit: copy,
    /// undo). Atoms moved more than `CLEAN_AFTER_MOVE` are then cleaned with
    /// the group kept, in the same edit.
    pub(crate) fn symmetrize_to(&mut self, candidate: &Candidate) {
        let positions = candidate.symmetrized().to_vec();
        let label = candidate.label.clone();
        let mut moved = candidate.displacement;
        let clean = moved > CLEAN_AFTER_MOVE && !candidate.operations.is_empty() && candidate.order > 1;
        let operations = candidate.operations.clone();
        let permutations = candidate.permutations.clone();
        let settings = self.build.clean.clone();
        if self.edit(|s| {
            if s.molecule.positions.len() != positions.len() {
                return Err("The structure changed: find its symmetry again.".into());
            }
            if !clean {
                return Ok(crate::build::Edited::Positions(positions));
            }
            // The operations are about the atoms' centroid, which
            // symmetrizing keeps.
            let center = s.molecule.positions.iter().map(|p| p.as_dvec3()).sum::<glam::DVec3>() / s.molecule.positions.len() as f64;
            let symmetry = apost3dview_build::KeptSymmetry { center, operations, permutations };
            let options = apost3dview_build::CleanOptions { held: Vec::new(), ideal_metals: settings.ideal_metals, twist: settings.staggered, symmetry: Some(symmetry), orders: Vec::new() };
            let cleaned = crate::build::clean_positions(s, &positions, options);
            moved = s.molecule.positions.iter().zip(&cleaned).map(|(a, b)| f64::from(a.distance(*b))).fold(0.0, f64::max);
            Ok(crate::build::Edited::Positions(cleaned))
        }) {
            let moved = self.length_text(moved);
            let cleaned = if clean { format!(" and cleaned ({label} kept)") } else { String::new() };
            self.show_status(format!("Symmetrized to {label}{cleaned}: atoms moved up to {moved}"));
        }
    }

    /// Opens the Symmetrize list for structure `active`, previewing the
    /// higher group the structure is close to (the one its title names), if
    /// any.
    ///
    /// With nothing above C1 within `FIND_TOLERANCE` (a rough drawing), the
    /// search goes further (`apost3dview_build::analyze_further`, with the
    /// bonds drawn) and the list shows what it finds, closest first: the
    /// closest group is previewed.
    pub(crate) fn open_symmetrize(&mut self, active: usize, analysis: &Analysis) {
        let current = analysis.group_within(PROGRAM_TOLERANCE);
        let mut previewed = analysis.highest_above(current, NEARBY_TOLERANCE).or_else(|| analysis.above(current).into_iter().min_by(|a, b| a.displacement.total_cmp(&b.displacement))).cloned();
        let further = (current.label == "C1" && analysis.above(current).is_empty()).then(|| {
            let structure = &self.structures[active];
            let hidden = structure.drawn_hidden_bonds();
            let bonds: Vec<(usize, usize)> = structure.molecule.bonds.iter().enumerate().filter(|(k, _)| !hidden.contains(k)).map(|(_, b)| (b.atom_a, b.atom_b)).collect();
            Arc::new(apost3dview_build::analyze_further(&structure.molecule.atomic_numbers, &structure.molecule.positions, &bonds))
        });
        if let Some(further) = &further {
            previewed = symmetrize_rows(further, false).first().map(|c| (*c).clone());
        }
        let key = geometry_key(&self.structures[active].molecule);
        self.build.symmetrize = Some(SymmetrizeList { structure: active, key, all: false, further, previewed, shown: true, scroll: true });
        self.geometry_moved();
    }

    /// The metals' shapes as one line each: "Fe1: octahedral, 12° off
    /// (square pyramidal 15°)", the second shape named when it is almost as
    /// close.
    pub(crate) fn metal_shape_lines(&self, index: usize) -> Vec<String> {
        let Some(structure) = self.structures.get(index) else { return Vec::new() };
        let hidden = structure.drawn_hidden_bonds();
        let bonds: Vec<(usize, usize)> = structure.molecule.bonds.iter().enumerate().filter(|(k, _)| !hidden.contains(k)).map(|(_, b)| (b.atom_a, b.atom_b)).collect();
        apost3dview_build::metal_shapes(&structure.molecule, &bonds)
            .into_iter()
            .take(4)
            .map(|fit| {
                let name = crate::names::atom_name(&structure.molecule.atomic_numbers, fit.metal);
                let degrees = |d: f64| if d < 0.5 { String::new() } else { format!(", {d:.0}\u{b0} off") };
                let (shape, error) = fit.shapes[0];
                let mut line = format!("{name}: {}{}", shape.name().to_lowercase(), degrees(error));
                if let Some((other, e)) = fit.shapes.get(1).filter(|(_, e)| *e < error + 10.0) {
                    line.push_str(&format!(" ({} {e:.0}\u{b0})", other.name().to_lowercase()));
                }
                line
            })
            .collect()
    }

    /// Shows `candidate` in the view (or the structure as it is).
    pub(crate) fn preview_symmetry(&mut self, candidate: Option<Candidate>) {
        if let Some(list) = &mut self.build.symmetrize {
            list.previewed = candidate;
            self.geometry_moved();
        }
    }

    /// Closes the Symmetrize list: the structure is drawn as it is.
    pub(crate) fn close_symmetrize(&mut self) {
        if self.build.symmetrize.take().is_some() {
            self.build.symmetry_hover = None;
            self.geometry_moved();
        }
    }

    /// Symmetrizes to the previewed group (an edit) and closes the list.
    pub(crate) fn apply_symmetrize(&mut self) {
        let Some(candidate) = self.build.symmetrize.as_ref().and_then(|l| l.previewed.clone()) else { return };
        self.close_symmetrize();
        self.symmetrize_to(&candidate);
    }

    /// Each frame: closes the list when it no longer belongs to what is
    /// shown.
    pub(crate) fn check_symmetrize(&mut self) {
        let building = self.building();
        let Some(list) = &mut self.build.symmetrize else { return };
        let shown = std::mem::replace(&mut list.shown, false);
        let current = self.active_structure == Some(list.structure)
            && self.structures.get(list.structure).is_some_and(|s| geometry_key(&s.molecule) == list.key);
        if !(shown && building && current) {
            self.close_symmetrize();
        }
    }

    /// The positions drawn for structure `index`: the previewed group's
    /// while the Symmetrize list shows one.
    pub(crate) fn previewed_positions(&self, index: usize) -> Option<&[Vec3]> {
        let list = self.build.symmetrize.as_ref().filter(|l| l.structure == index)?;
        let structure = self.structures.get(index)?;
        let positions = list.previewed.as_ref()?.symmetrized();
        (positions.len() == structure.molecule.positions.len() && geometry_key(&structure.molecule) == list.key).then_some(positions)
    }

    /// Structure `index`'s molecule as drawn: with the previewed positions,
    /// if any.
    pub(crate) fn drawn_molecule(&self, index: usize) -> Option<std::borrow::Cow<'_, Molecule>> {
        let structure = self.structures.get(index)?;
        Some(match self.previewed_positions(index) {
            Some(positions) => {
                let mut molecule = structure.molecule.clone();
                molecule.positions = positions.to_vec();
                std::borrow::Cow::Owned(molecule)
            }
            None => std::borrow::Cow::Borrowed(&structure.molecule),
        })
    }

    /// The atom that moves most in the preview, and how far.
    fn largest_preview_move(&self) -> Option<(usize, f64)> {
        let index = self.active_structure?;
        let new = self.previewed_positions(index)?;
        let old = &self.structures[index].molecule.positions;
        new.iter().zip(old).map(|(a, b)| f64::from(a.distance(*b))).enumerate().max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The status bar's text while a group is previewed.
    pub(crate) fn symmetrize_status(&self) -> Option<String> {
        let list = self.build.symmetrize.as_ref()?;
        let Some(candidate) = &list.previewed else {
            return Some("Symmetrize: click a group to see the structure with it. Esc: cancel".to_string());
        };
        let (atom, moved) = self.largest_preview_move()?;
        let name = crate::names::atom_name(&self.structures[list.structure].molecule.atomic_numbers, atom);
        let most = if moved <= PROGRAM_TOLERANCE { "the atoms stay where they are".to_string() } else { format!("{name} moves most, {}", self.length_text(moved)) };
        Some(format!("Preview of {}: {most}. Apply keeps it, Esc cancels", candidate.label))
    }

    /// The preview over the view: atoms that move outlined where they are
    /// now, those moving visibly with a line to where they go.
    pub(crate) fn paint_symmetrize_preview(&self, painter: &egui::Painter, rect: egui::Rect) {
        let Some(index) = self.active_structure else { return };
        let Some(new) = self.previewed_positions(index) else { return };
        let structure = &self.structures[index];
        let aspect = if rect.height() > 0.0 { rect.width() / rect.height() } else { 1.0 };
        let screen = |p: Vec3| crate::util::project_to_screen(&self.camera, aspect, rect, p);
        let (right, _) = self.camera.screen_basis();
        let blue = crate::windows::build::BUILD_BLUE;
        for (i, (old, new)) in structure.molecule.positions.iter().zip(new).enumerate() {
            let moved = f64::from(old.distance(*new));
            if moved < OUTLINED_MOVE || structure.hidden_atoms.contains(&i) {
                continue;
            }
            let r = element_data(structure.molecule.atomic_numbers[i]).vdw_radius * self.material.atom_scale;
            let (Some(c), Some(e), Some(to)) = (screen(*old), screen(*old + right * r), screen(*new)) else { continue };
            let radius = (e.x - c.x).abs().max(3.0);
            if moved >= MARKED_MOVE {
                painter.circle_stroke(c, radius, Stroke::new(2.0, blue));
                painter.line_segment([c, to], Stroke::new(2.0, blue));
                painter.circle_filled(to, 2.5, blue);
            } else {
                painter.circle_stroke(c, radius, Stroke::new(1.2, blue.gamma_multiply(0.7)));
            }
        }
    }

    /// Standard orientation (an edit): the center of nuclear charge at the
    /// origin, the main axis along z, as Gaussian does. The camera turns
    /// with the molecule, so the picture doesn't jump.
    pub(crate) fn standard_orientation(&mut self) {
        let Some(active) = self.active_structure else { return };
        let Some(analysis) = self.symmetry(active) else { return };
        // The symmetry it really has: the highest group within 0.01 Å (a
        // geometry from a calculation is rarely exact to 1e-4).
        let exact = analysis.group_within(PROGRAM_TOLERANCE);
        let group = analysis.highest_above(exact, ORIENTATION_TOLERANCE).unwrap_or(exact).clone();
        let before = self.structures[active].molecule.positions.clone();
        let z = self.structures[active].molecule.atomic_numbers.clone();
        let (rotation, center) = apost3dview_build::standard_frame(&z, &before, &group);
        let positions = apost3dview_build::standard_orientation(&z, &before, &group);
        if self.edit(move |_| Ok(crate::build::Edited::Positions(positions))) {
            // new = R (old - c): the camera (and the fill light's "up", fixed
            // in the coordinates) go the same way.
            let r = glam::DQuat::from_mat3(&rotation);
            let camera = &mut self.camera;
            camera.target = (rotation * (camera.target.as_dvec3() - center)).as_vec3();
            camera.orientation = (r * camera.orientation.as_dquat()).normalize().as_quat();
            camera.world_up = (rotation * camera.world_up.as_dvec3()).normalize().as_vec3();
            self.show_status(format!("Standard orientation for {}: main axis along z", group.label));
        }
    }

    /// Draws the elements of `candidate` over the view (`rect`): axes as
    /// labeled lines through the center, planes as translucent discs, the
    /// inversion center as a dot.
    pub(crate) fn paint_symmetry_elements(&self, painter: &egui::Painter, rect: egui::Rect, center: glam::DVec3, candidate: &Candidate) {
        let Some(structure) = self.active_structure.and_then(|i| self.structures.get(i)) else { return };
        let (_, radius) = structure.molecule.bounding_sphere();
        let reach = f64::from(radius) * 1.05 + 0.3;
        let aspect = if rect.height() > 0.0 { rect.width() / rect.height() } else { 1.0 };
        let screen = |p: glam::DVec3| crate::util::project_to_screen(&self.camera, aspect, rect, p.as_vec3());
        let axis_color = Color32::from_rgb(40, 130, 200);
        let plane_color = Color32::from_rgba_unmultiplied(40, 130, 200, 22);
        let plane_edge = Color32::from_rgba_unmultiplied(40, 130, 200, 170);
        let font = egui::FontId::proportional(15.0);
        // Many mirror planes (Oh has nine) would hide everything: then only
        // the axes, the planes being where the axes say.
        let planes = candidate.elements.iter().filter(|e| matches!(e, Element::Plane { .. })).count();
        for element in &candidate.elements {
            match element {
                Element::Plane { .. } if planes > MOST_PLANES_DRAWN => {}
                Element::Plane { normal } => {
                    let u = normal.any_orthonormal_vector();
                    let v = normal.cross(u);
                    let points: Vec<Pos2> = (0..48)
                        .filter_map(|k| {
                            let a = std::f64::consts::TAU * f64::from(k) / 48.0;
                            screen(center + (u * a.cos() + v * a.sin()) * reach)
                        })
                        .collect();
                    if points.len() == 48 {
                        painter.add(egui::Shape::convex_polygon(points, plane_color, Stroke::new(1.5, plane_edge)));
                    }
                }
                Element::Axis { direction, order } => {
                    if let (Some(a), Some(b)) = (screen(center - *direction * reach), screen(center + *direction * reach)) {
                        painter.line_segment([a, b], Stroke::new(2.0, axis_color));
                        let name = if *order == 0 { "C\u{221e}".to_string() } else { format!("C{order}") };
                        // At the end away from the window column (on the right).
                        let end = if a.x < b.x { a } else { b };
                        painter.text(end + egui::vec2(-4.0, -4.0), egui::Align2::RIGHT_BOTTOM, name, font.clone(), axis_color);
                    }
                }
                Element::Inversion => {
                    if let Some(c) = screen(center) {
                        painter.circle_filled(c, 4.0, axis_color);
                        painter.text(c + egui::vec2(6.0, -6.0), egui::Align2::LEFT_BOTTOM, "i", font.clone(), axis_color);
                    }
                }
            }
        }
    }
}
