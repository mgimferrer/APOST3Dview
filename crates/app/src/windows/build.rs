//! The Build window: edit the active structure's geometry. Edits go to a
//! copy (`build.rs`), and act on the selection.
//!
//! Area: Build (see `areas.rs`).

use apost3dview_build::{moving_atoms, Moves, Which};
use apost3dview_core::{atomic_number_from_symbol, element_data, LengthUnit};
use egui::RichText;

use crate::app::App;
use crate::build::drawn_graph;
use crate::windows::ToolWindow;

/// The elements offered as buttons; the others by symbol.
const COMMON_ELEMENTS: [u32; 10] = [1, 6, 7, 8, 9, 15, 16, 17, 35, 53];

/// The blue that marks Build mode: the view's frame and the status bar.
pub(crate) const BUILD_BLUE: egui::Color32 = egui::Color32::from_rgb(40, 130, 200);

/// Parses a number typed in a field (a decimal comma is accepted).
fn number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok().filter(|v: &f64| v.is_finite())
}

impl App {
    pub(crate) fn show_build_window(&mut self, ctx: &egui::Context) {
        let mut open = self.window_open(ToolWindow::Build);
        let response = self.column_window(ctx, ToolWindow::Build, &mut open).show(ctx, |ui| {
            let Some(active) = self.active_structure else {
                ui.label(RichText::new("Open a structure, or start a new molecule:").weak());
                self.show_add(ui, None);
                return;
            };
            if let Some(reason) = self.not_editable() {
                ui.label(RichText::new(reason).color(ui.visuals().warn_fg_color));
                return;
            }
            self.show_build_header(ui, active);
            ui.separator();
            self.show_add(ui, Some(active));
            ui.separator();
            self.show_drag_switch(ui);
            ui.separator();
            self.show_build_edits(ui, active);
            ui.separator();
            self.show_clean(ui, active);
            ui.separator();
            self.show_symmetry(ui, active);
        });
        self.build.add.window_rect = response.as_ref().map(|r| r.response.rect);
        self.record_column_window(ctx, ToolWindow::Build, response.map(|r| r.response));
        self.set_window_open(ToolWindow::Build, open);
        let active = self.active_structure;
        self.show_library_panel(ctx, active);
    }

    /// Undo and redo (the program's: Build's edits or any other action),
    /// then the copy's name and saving; or, before the first edit, where
    /// edits will go.
    fn show_build_header(&mut self, ui: &mut egui::Ui, active: usize) {
        ui.horizontal(|ui| {
            if ui.add_enabled(self.history.can_undo(), egui::Button::new("Undo")).on_hover_text("Cmd/Ctrl+Z: the last action, an edit or any other (History lists them)").clicked() {
                self.request_history(ui.ctx(), crate::history::Step::Undo);
            }
            if ui.add_enabled(self.history.can_redo(), egui::Button::new("Redo")).on_hover_text("Shift+Cmd/Ctrl+Z").clicked() {
                self.request_history(ui.ctx(), crate::history::Step::Redo);
            }
            if let Some(build) = &self.structures[active].build {
                let (edits, state) = (build.edits, if build.saved { "saved" } else { "not saved" });
                ui.label(RichText::new(format!("{edits} edit{}, {state}", if edits == 1 { "" } else { "s" })).small().weak());
            }
        });
        let structure = &self.structures[active];
        if structure.build.is_none() {
            let what = if structure.surfaces.wavefunction.is_some() || !structure.surfaces.list.is_empty() || structure.apost.results.is_some() {
                " The copy has the geometry only: its orbitals, surfaces and APOST-3D results stay with the original."
            } else {
                ""
            };
            ui.label(RichText::new(format!("Edits go to a copy of {}.{what}", structure.label)).small().weak());
            return;
        }
        ui.horizontal(|ui| {
            ui.label("Name:");
            let field = ui.add(egui::TextEdit::singleline(&mut self.structures[active].label).desired_width(f32::INFINITY));
            if std::mem::take(&mut self.build.focus_name) {
                field.request_focus();
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Save as .xyz...").on_hover_text("Writes the coordinates; the name above is offered as the file name").clicked() {
                self.save_copy_dialog();
            }
            if ui.button("Continue in a new copy").on_hover_text("Keeps this structure as it is now and goes on editing a new copy of it").clicked() {
                self.continue_in_new_copy();
            }
        });
    }

    /// The Drag atoms switch and what a drag moves.
    fn show_drag_switch(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let button = egui::Button::new("Drag atoms (D)").selected(self.build.drag_atoms);
            if ui
                .add(button)
                .on_hover_text("While on, a drag that starts on an atom moves atoms instead of turning the view. A drag from empty space still turns it.")
                .clicked()
            {
                self.build.drag_atoms = !self.build.drag_atoms;
            }
            if self.build.drag_atoms {
                ui.label(RichText::new("Drag an atom to move it, Cmd/Ctrl+drag to turn, Shift+drag up and down for depth.").small().weak());
            }
        });
        if self.build.drag_atoms {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Drag moves:").weak());
                ui.radio_value(&mut self.build.drag_moves, crate::build::DragMoves::Selection, "The atom (or the selection)")
                    .on_hover_text("The atom grabbed, or every selected atom when the one grabbed is selected");
                ui.radio_value(&mut self.build.drag_moves, crate::build::DragMoves::Piece, "Its piece")
                    .on_hover_text("Everything bonded to the atom grabbed, such as a whole ligand. Hide a bond to cut a piece off.");
            });
        }
    }

    /// Clean and how it works.
    fn show_clean(&mut self, ui: &mut egui::Ui, active: usize) {
        ui.horizontal(|ui| {
            if ui
                .button("Clean (C)")
                .on_hover_text("Tidies the geometry from where it is: typical bond lengths, angles from the electron domains (VSEPR), flat rings, no overlapping atoms. A starting geometry, not an optimization.")
                .clicked()
            {
                self.clean_structure();
            }
            if ui
                .button("Clean from bonds (Shift+C)")
                .on_hover_text("For a badly drawn structure: built again from its bonds alone (which atoms are bonded, and the handedness the drawing shows), then cleaned. The bonds must be right: check them first.")
                .clicked()
            {
                self.rebuild_structure();
            }
        });
        let group = self.symmetry(active).map(|a| {
            let exact = a.group_within(apost3dview_build::PROGRAM_TOLERANCE);
            a.highest_above(exact, crate::symmetry::ORIENTATION_TOLERANCE).unwrap_or(exact).label.clone()
        });
        let keep = match &group {
            Some(label) if label != "C1" => format!("Keep the symmetry ({label})"),
            _ => "Keep the symmetry".to_string(),
        };
        ui.checkbox(&mut self.build.clean.keep_symmetry, keep).on_hover_text("The point group the structure has (within 0.01 \u{c5}) stays exact");
        let any_selected = !self.structures[active].selected_atoms.is_empty();
        ui.add_enabled(any_selected, egui::Checkbox::new(&mut self.build.clean.hold_selected, "Hold the selected atoms"))
            .on_hover_text("They don't move; the rest adapts around them")
            .on_disabled_hover_text("Select atoms to hold them in place");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Metals:").weak());
            ui.radio_value(&mut self.build.clean.ideal_metals, false, "Keep as they are")
                .on_hover_text("Bond lengths and angles at metals kept (simple rules don't describe them well)");
            ui.radio_value(&mut self.build.clean.ideal_metals, true, "Ideal")
                .on_hover_text("Bond lengths from covalent radii, angles snapped to the nearest ideal polyhedron (for badly drawn complexes)");
        });
        egui::CollapsingHeader::new("Advanced").id_salt("clean_advanced").show(ui, |ui| {
            ui.checkbox(&mut self.build.clean.staggered, "Prefer staggered single bonds")
                .on_hover_text("A weak pull toward staggered conformations (methyl groups, chains); off to keep a conformation set on purpose");
        });
    }

    /// The point group, the higher groups the structure is close to (each
    /// with its largest atom move), Symmetrize and Standard orientation.
    /// The group under the pointer, or the one chosen, has its elements
    /// drawn in the view.
    fn show_symmetry(&mut self, ui: &mut egui::Ui, active: usize) {
        self.build.symmetry_hover = None;
        let analysis = self.symmetry(active);
        // The title says the result, so the section can stay folded.
        let title = match &analysis {
            None => "Symmetry: \u{2026}".to_string(),
            Some(a) => {
                let current = a.group_within(apost3dview_build::PROGRAM_TOLERANCE);
                match a.highest_above(current, crate::symmetry::NEARBY_TOLERANCE) {
                    Some(near) => format!("Symmetry: {}, close to {} ({})", current.label, near.label, self.length_text(near.displacement)),
                    None => format!("Symmetry: {}", current.label),
                }
            }
        };
        let header = egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt("build_symmetry").default_open(false).show(ui, |ui| {
            if let Some(analysis) = &analysis {
                self.show_symmetry_choices(ui, active, analysis);
            }
        });
        header.header_response.on_hover_text(
            "The point group as a quantum chemistry program finds it (atoms within 0.0001 \u{c5} of where it puts them), and the higher group the structure is close to, if any. Open it to symmetrize: the groups within 0.3 \u{c5} (further for a rough drawing), closest first, each previewed in the view before it is applied.",
        );
    }

    /// Symmetrize... (the list of groups, closest first, one previewed in
    /// the view, Apply) and Standard orientation.
    fn show_symmetry_choices(&mut self, ui: &mut egui::Ui, active: usize, analysis: &apost3dview_build::Analysis) {
        let key = crate::symmetry::geometry_key(&self.structures[active].molecule);
        let open = self.build.symmetrize.as_ref().is_some_and(|l| l.structure == active && l.key == key);
        ui.horizontal(|ui| {
            if ui
                .add(egui::Button::new("Symmetrize...").selected(open))
                .on_hover_text("Lists the point groups the structure is close to, closest first, with how far its atoms would move. Click one to see the structure with it in the view, then Apply.")
                .clicked()
            {
                if open {
                    self.close_symmetrize();
                } else {
                    self.open_symmetrize(active, analysis);
                }
            }
            if ui
                .button("Standard orientation")
                .on_hover_text("Moves the coordinates: the center of nuclear charge at the origin, the main axis of the structure's symmetry (within 0.01 \u{c5}) along z, as Gaussian does. The view turns with the molecule, so the picture stays.")
                .clicked()
            {
                self.standard_orientation();
            }
        });
        if open {
            let further = self.build.symmetrize.as_ref().and_then(|l| l.further.clone());
            match further {
                Some(further) => {
                    let note = if further.candidates.iter().any(|c| c.label != "C1") {
                        format!(
                            "Nothing within 0.3 \u{c5}: searched up to {} \u{c5}. The structure is far from symmetric: look at the preview before applying. Atoms moving more than {} \u{c5} are cleaned afterwards, keeping the group.",
                            further.reach,
                            crate::symmetry::CLEAN_AFTER_MOVE
                        )
                    } else {
                        format!("No group besides C1 within {} \u{c5}, the furthest searched. Clean or Clean from bonds may bring it closer to one.", further.reach)
                    };
                    ui.label(RichText::new(note).small().color(ui.visuals().warn_fg_color));
                    self.show_symmetrize_list(ui, &further);
                }
                None => self.show_symmetrize_list(ui, analysis),
            }
        } else {
            let current = analysis.group_within(apost3dview_build::PROGRAM_TOLERANCE);
            if analysis.above(current).is_empty() {
                ui.label(RichText::new("No higher symmetry within 0.3 \u{c5}: Symmetrize... searches further.").small().weak());
            }
        }
        let shapes = self.metal_shape_lines(active);
        if !shapes.is_empty() {
            ui.add_space(2.0);
            ui.label(RichText::new("Metal shape:").weak()).on_hover_text(
                "How far each metal's donors are from the ideal shape for their number (the root mean square angle between their directions and its corners). A ring counts as one donor. Clean with Metals: Ideal makes the shape ideal.",
            );
            for line in shapes {
                ui.label(RichText::new(line).small());
            }
        }
    }

    /// The Symmetrize list: every group with the largest and the RMS move
    /// of the atoms, closest first; the one clicked is previewed (the
    /// structure drawn with it, its elements shown), Apply makes it an edit.
    fn show_symmetrize_list(&mut self, ui: &mut egui::Ui, analysis: &apost3dview_build::Analysis) {
        let Some(list) = self.build.symmetrize.as_mut() else { return };
        list.shown = true;
        let mut all = list.all;
        let previewed = list.previewed.clone();
        if ui
            .checkbox(&mut all, "Show all groups")
            .on_hover_text("Every group found: also the lower groups and other orientations of a group, which the short list leaves out when a higher group needs about the same move")
            .changed()
            && let Some(list) = self.build.symmetrize.as_mut()
        {
            list.all = all;
        }
        let rows = crate::symmetry::symmetrize_rows(analysis, all);
        if rows.is_empty() && analysis.reach <= apost3dview_build::FIND_TOLERANCE {
            ui.label(RichText::new("No group within 0.3 \u{c5} besides C1.").small().weak());
        }
        let mut chosen = None;
        let mut hovered = None;
        egui::ScrollArea::vertical().id_salt("symmetrize_list").max_height(220.0).show(ui, |ui| {
            egui::Grid::new("symmetrize_rows").num_columns(3).spacing([14.0, 2.0]).striped(true).show(ui, |ui| {
                ui.label(RichText::new("Group").small().weak());
                ui.label(RichText::new("Largest move").small().weak());
                ui.label(RichText::new("RMS move").small().weak());
                ui.end_row();
                for candidate in &rows {
                    let selected = previewed.as_ref().is_some_and(|p| crate::symmetry::same_candidate(p, candidate));
                    let response = ui.selectable_label(selected, &candidate.label).on_hover_text(candidate.describe());
                    if response.hovered() {
                        hovered = Some((*candidate).clone());
                    }
                    if response.clicked() {
                        chosen = Some((*candidate).clone());
                    }
                    ui.label(self.length_text(candidate.displacement));
                    ui.label(self.length_text(candidate.rms));
                    ui.end_row();
                }
            });
        });
        self.build.symmetry_hover = hovered;
        if let Some(candidate) = chosen {
            self.preview_symmetry(Some(candidate));
        }
        ui.horizontal(|ui| {
            let apply = match &previewed {
                Some(c) => format!("Apply {}", c.label),
                None => "Apply".to_string(),
            };
            if ui
                .add_enabled(previewed.is_some(), egui::Button::new(apply))
                .on_hover_text("Moves the atoms as shown so the group is exact, to about 1e-6 \u{c5}, keeping the center and the orientation (an edit: it can be undone). When atoms move more than 0.1 \u{c5}, Clean follows in the same edit, keeping the group.")
                .clicked()
            {
                self.apply_symmetrize();
            }
            if ui.button("Cancel").on_hover_text("Esc").clicked() {
                self.close_symmetrize();
            }
        });
        // Opened at the bottom of the window: brought into sight.
        if let Some(list) = self.build.symmetrize.as_mut()
            && std::mem::take(&mut list.scroll)
        {
            ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
        }
    }

    /// The edits on the selection.
    fn show_build_edits(&mut self, ui: &mut egui::Ui, active: usize) {
        let selected = self.structures[active].selected_atoms.clone();
        let bonds = self.structures[active].selected_bonds.len();
        match selected.len() {
            0 if bonds == 0 => {
                ui.label(RichText::new("Select atoms to edit: 2 for a distance, 3 for an angle, 4 for a dihedral, any to move, delete or change. Click a bond to set its order.").small().weak());
            }
            2..=4 => self.show_value_edit(ui, active, &selected),
            _ => {}
        }
        if selected.len() == 2 {
            self.show_turn_edit(ui, active, &selected);
            ui.horizontal(|ui| {
                if ui.button("Bond (B)").on_hover_text("A bond between the two atoms; nothing moves").clicked() {
                    self.bond_selected_atoms();
                }
                if ui
                    .button("Join (J)")
                    .on_hover_text("Two hydrogens: they go and their atoms bond. Two atoms: each gives up a hydrogen. Of two pieces the smaller moves into place; in one piece a ring closes. With the Bond order of the Add section.")
                    .clicked()
                {
                    self.join_selected_atoms();
                }
            });
        }
        if bonds > 0 {
            ui.horizontal_wrapped(|ui| {
                ui.label(if bonds == 1 { "Bond order:".to_string() } else { format!("{bonds} bonds' order:") });
                for (order, name) in [
                    (apost3dview_core::BondOrder::Single, "Single (1)"),
                    (apost3dview_core::BondOrder::Double, "Double (2)"),
                    (apost3dview_core::BondOrder::Triple, "Triple (3)"),
                    (apost3dview_core::BondOrder::Aromatic, "Aromatic (4)"),
                ] {
                    if ui.button(name).on_hover_text("With Adjust hydrogens ticked, both atoms gain or lose hydrogens and take their new shape").clicked() {
                        self.set_selected_bond_orders(order);
                    }
                }
            });
            let label = if bonds == 1 { "Delete the bond" } else { "Delete the bonds" };
            if ui.button(label).on_hover_text("Delete key (with no atoms selected). The atoms stay where they are, and no hydrogens are added.").clicked() {
                self.delete_selected_bonds();
            }
        }
        if !selected.is_empty() {
            ui.separator();
            self.show_move_edit(ui);
            ui.horizontal(|ui| {
                if ui.button("Delete selected atoms").on_hover_text("Delete key").clicked() {
                    self.delete_selected_atoms();
                }
            });
            self.show_element_edit(ui);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Bonds from distances").on_hover_text("Perceive the bonds again from the distances, as when a file is opened. After an edit, bonds stay as they were.").clicked() {
                self.bonds_from_distances();
            }
        });
        ui.label(RichText::new("What moves follows the bonds drawn: hide a bond to cut there, create one to join.").small().weak());
    }

    /// The selection's distance, angle or dihedral, to type a new one.
    fn show_value_edit(&mut self, ui: &mut egui::Ui, active: usize, atoms: &[usize]) {
        let structure = &self.structures[active];
        let p = &structure.molecule.positions;
        let unit = self.coordinate_unit;
        // A digit more than measurement labels for distances: a value to set.
        let decimals = self.measurement_style.decimal_places.max(2) + usize::from(atoms.len() == 2);
        let (current, unit_text) = match *atoms {
            [a, b] => (unit.from_angstrom(apost3dview_build::distance(p, a, b)), if unit == LengthUnit::Angstrom { "\u{c5}" } else { "bohr" }),
            [a, b, c] => (apost3dview_build::angle_degrees(p, a, b, c), "\u{b0}"),
            [a, b, c, d] => (apost3dview_build::dihedral_degrees(p, a, b, c, d), "\u{b0}"),
            _ => return,
        };
        let key = (active, atoms.to_vec(), self.geometry_version.get());
        if self.build.value_for.as_ref() != Some(&key) {
            self.build.value_text = format!("{current:.decimals$}");
            self.build.value_for = Some(key);
        }
        let names: Vec<String> = atoms.iter().map(|&i| crate::names::atom_name(&structure.molecule.atomic_numbers, i)).collect();
        let graph = drawn_graph(structure);
        let side = moving_atoms(&graph, atoms, Which::Last).is_some();
        let halves = side && moving_atoms(&graph, atoms, Which::First).is_some_and(|first| {
            moving_atoms(&graph, atoms, Which::Last).is_some_and(|last| first.iter().all(|a| last.binary_search(a).is_err()))
        });
        let last = names.last().cloned().unwrap_or_default();
        let mut set = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(names.join(" - ")).strong());
            let field = ui.add(egui::TextEdit::singleline(&mut self.build.value_text).desired_width(70.0));
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                set = true;
            }
            ui.label(unit_text);
            if ui.button("Set").clicked() {
                set = true;
            }
        });
        // The ruler: the molecule follows while it is dragged.
        let (low, high) = match atoms.len() {
            2 => (unit.from_angstrom(0.5), unit.from_angstrom(4.0).max(current * 1.5)),
            3 => (1.0, 179.0),
            _ => (-180.0, 180.0),
        };
        let mut slid = current;
        let slider = ui.add(egui::Slider::new(&mut slid, low..=high).show_value(false)).on_hover_text("Drag: the molecule follows (one undo step per drag)");
        let mut slide = None;
        if slider.changed() {
            slide = Some((slid, !self.build.slider_live));
            self.build.slider_live = true;
        }
        if slider.drag_stopped() || !slider.dragged() {
            self.build.slider_live = false;
        }
        self.show_moves(ui, &last, side, halves, true);
        if let Some((value, first)) = slide {
            let saved = self.build.moves;
            if !self.moves_available(side, halves) {
                self.build.moves = Moves::Alone;
            }
            self.set_selected_value_from_slider(value, first);
            self.build.moves = saved;
        }
        if set {
            match number(&self.build.value_text) {
                Some(value) => {
                    let saved = self.build.moves;
                    if !self.moves_available(side, halves) {
                        self.build.moves = Moves::Alone;
                    }
                    self.set_selected_value(value);
                    self.build.moves = saved;
                }
                None => self.show_warning("Type a number to set."),
            }
        }
    }

    fn moves_available(&self, side: bool, halves: bool) -> bool {
        match self.build.moves {
            Moves::Side => side,
            Moves::Halves => halves,
            Moves::Alone => true,
        }
    }

    /// "Moves:" with the three choices, the unavailable ones greyed with
    /// the reason.
    fn show_moves(&mut self, ui: &mut egui::Ui, last: &str, side: bool, halves: bool, alone: bool) {
        let ring = "These atoms are in one ring (or joined another way), so the sides can't move apart. Hide a bond to cut there.";
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Moves:").weak());
            ui.add_enabled_ui(side, |ui| ui.radio_value(&mut self.build.moves, Moves::Side, format!("{last} and its side")))
                .response
                .on_disabled_hover_text(ring);
            if alone {
                ui.radio_value(&mut self.build.moves, Moves::Alone, format!("{last} alone"));
            }
            ui.add_enabled_ui(halves, |ui| ui.radio_value(&mut self.build.moves, Moves::Halves, "Both sides, half each"))
                .response
                .on_disabled_hover_text(ring);
        });
        if !self.moves_available(side, halves) && alone {
            ui.label(RichText::new(format!("{last} alone will move: {}", ring.split(". ").next().unwrap_or(ring).to_lowercase())).small().color(ui.visuals().warn_fg_color));
        }
    }

    /// Turn the second atom's side about the bond from the first.
    fn show_turn_edit(&mut self, ui: &mut egui::Ui, active: usize, atoms: &[usize]) {
        let structure = &self.structures[active];
        let names: Vec<String> = atoms.iter().map(|&i| crate::names::atom_name(&structure.molecule.atomic_numbers, i)).collect();
        let graph = drawn_graph(structure);
        let side = moving_atoms(&graph, atoms, Which::Last).is_some();
        let mut turn = false;
        ui.horizontal(|ui| {
            ui.label(format!("Turn about {} - {} by", names[0], names[1]));
            let field = ui.add(egui::TextEdit::singleline(&mut self.build.turn_text).desired_width(50.0).hint_text("120"));
            if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                turn = true;
            }
            ui.label("\u{b0}");
            if ui.add_enabled(side, egui::Button::new("Turn")).on_disabled_hover_text("The two atoms are in one ring: nothing can turn about this bond. Hide a bond to cut the ring.").clicked() {
                turn = true;
            }
        });
        if turn && side {
            match number(&self.build.turn_text) {
                Some(degrees) => {
                    let saved = self.build.moves;
                    if self.build.moves == Moves::Alone {
                        self.build.moves = Moves::Side;
                    }
                    self.turn_about_selected_bond(degrees);
                    self.build.moves = saved;
                }
                None => self.show_warning("Type an angle in degrees to turn by."),
            }
        }
    }

    /// Move the selected atoms by a vector.
    fn show_move_edit(&mut self, ui: &mut egui::Ui) {
        let unit = if self.coordinate_unit == LengthUnit::Angstrom { "\u{c5}" } else { "bohr" };
        let mut go = false;
        ui.horizontal(|ui| {
            ui.label("Move by");
            for (axis, text) in ["x", "y", "z"].into_iter().zip(self.build.shift_text.iter_mut()) {
                ui.add(egui::TextEdit::singleline(text).desired_width(42.0).hint_text(axis));
            }
            ui.label(unit);
            if ui.button("Move").on_hover_text("Moves the selected atoms along the molecule's x, y and z axes (those of its file)").clicked() {
                go = true;
            }
        });
        if go {
            let values: Vec<f64> = self.build.shift_text.iter().map(|t| if t.trim().is_empty() { Some(0.0) } else { number(t) }).collect::<Option<_>>().unwrap_or_default();
            if values.len() == 3 {
                self.move_selected_atoms([values[0], values[1], values[2]]);
            } else {
                self.show_warning("Type numbers to move by (empty means 0).");
            }
        }
    }

    /// Change the selected atoms' element.
    fn show_element_edit(&mut self, ui: &mut egui::Ui) {
        let mut chosen = None;
        ui.horizontal_wrapped(|ui| {
            ui.label("Element:");
            for z in COMMON_ELEMENTS {
                if ui.small_button(element_data(z).symbol).clicked() {
                    chosen = Some(z);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Other element:");
            let field = ui.add(egui::TextEdit::singleline(&mut self.build.element_text).desired_width(32.0).hint_text("Fe"));
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.small_button("Change").on_hover_text("To the element typed").clicked() || entered) && !self.build.element_text.trim().is_empty() {
                match atomic_number_from_symbol(self.build.element_text.trim()) {
                    Some(z) if z > 0 => chosen = Some(z),
                    _ => self.show_warning(format!("{} is not an element symbol.", self.build.element_text.trim())),
                }
            }
        });
        if let Some(z) = chosen {
            self.change_selected_elements(z);
        }
    }

    /// The thin blue frame around the view while Build is open.
    pub(crate) fn paint_build_frame(&self, ui: &egui::Ui, rect: egui::Rect) {
        if self.building() {
            ui.painter().rect_stroke(rect, 0.0, egui::Stroke::new(3.0, BUILD_BLUE), egui::StrokeKind::Inside);
        }
    }
}
