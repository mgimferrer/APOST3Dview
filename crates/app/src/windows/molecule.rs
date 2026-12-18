//! Molecule window: the open structures, how the active one is drawn
//! (atom and bond size, labels, hidden atoms), and what to do with the
//! current selection.

use apost3dview_core::Bond;
use apost3dview_render::{BondVisualStyle, MoleculeStyle};
use egui::{RichText, Slider};

use crate::app::App;
use crate::state::AtomLabelMode;
use crate::util::find_bond_between;
use crate::windows::ToolWindow;

impl App {
    pub(crate) fn show_molecule_window(&mut self, ctx: &egui::Context) {
        let mut open = self.window_open(ToolWindow::Molecule);
        let mut play_frames = false;
        let response = self
            .column_window(ctx, ToolWindow::Molecule, &mut open)
            .show(ctx, |ui| {
                self.show_structure_list(ui);
                let Some(active) = self.active_structure else { return };

                ui.add_space(6.0);
                self.show_links_to_other_windows(ui, active);
                ui.horizontal(|ui| {
                    ui.label("Point group:");
                    ui.label(egui::RichText::new(self.point_group_text(active)).strong()).on_hover_text(
                        "As Gaussian, ORCA or Q-Chem would see it: atoms where the symmetry puts them within 0.0001 \u{c5}. In brackets, a higher group the structure is close to and how far atoms are from it. Build > Symmetry makes a group exact.",
                    );
                });

                if let Some(n) = self.structures[active].unplayed_frames {
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(format!("The file has {n} geometries; the first is shown.")).weak());
                        if ui
                            .button("Play them")
                            .on_hover_text("Turns on Reaction paths and trajectories (About > Settings...) and opens the file again with its frames")
                            .clicked()
                        {
                            play_frames = true;
                        }
                    });
                }

                ui.add_space(6.0);
                ui.separator();
                self.show_display_settings(ui, active);

                if !self.structures[active].selected_atoms.is_empty() || !self.structures[active].selected_bonds.is_empty() {
                    ui.add_space(6.0);
                    ui.separator();
                    self.show_selection_actions(ui, active);
                }
            });
        self.record_column_window(ctx, ToolWindow::Molecule, response.map(|r| r.response));
        self.set_window_open(ToolWindow::Molecule, open);
        if play_frames && let Some(active) = self.active_structure {
            self.turn_frames_on_for(active);
        }
    }

    /// Aligning the active structure onto another on selected atoms, or
    /// undoing it.
    fn show_alignment(&mut self, ui: &mut egui::Ui) {
        let Some(active) = self.active_structure else { return };
        if let Some(placement) = &self.structures[active].placement {
            let text = format!("Aligned onto {} on {} atoms (RMSD {:.3} \u{c5})", placement.onto, placement.atoms, placement.rmsd);
            ui.horizontal(|ui| {
                ui.label(RichText::new(text).small());
                if ui.small_button("Undo alignment").on_hover_text("Back to this structure's own coordinates").clicked() {
                    self.undo_alignment();
                }
            });
            return;
        }
        let candidates = self.alignment_candidates();
        if candidates.is_empty() {
            ui.label(
                RichText::new("To show related molecules the same way: select three or more atoms in one, the matching atoms (same order) in another, then align.")
                    .small()
                    .weak(),
            );
            return;
        }
        let n = self.structures[active].selected_atoms.len();
        for reference in candidates {
            let label = self.structures[reference].label.clone();
            let hover = format!("Turns and moves the view of this structure so that its {n} selected atoms lie on the {n} selected in {label}, in the order they were clicked. The files are not changed.");
            if ui.button(format!("Align onto {label}")).on_hover_text(hover).clicked() {
                self.align_active_onto(reference);
            }
        }
    }

    fn show_structure_list(&mut self, ui: &mut egui::Ui) {
        if self.structures.is_empty() {
            ui.label(RichText::new("Nothing open yet. Use Open in the toolbar, or drag files onto the window.").weak());
            return;
        }
        let mut switch_to = None;
        let mut close = None;
        egui::ScrollArea::vertical().id_salt("structure_list").max_height(140.0).show(ui, |ui| {
            for (index, structure) in self.structures.iter().enumerate() {
                ui.horizontal(|ui| {
                    let selected = self.active_structure == Some(index);
                    let path = structure.source_path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
                    if ui.selectable_label(selected, &structure.label).on_hover_text(path).clicked() {
                        switch_to = Some(index);
                    }
                    let mut notes = Vec::new();
                    if !structure.surfaces.list.is_empty() {
                        let n = structure.surfaces.list.len();
                        notes.push(format!("{n} surface{}", if n == 1 { "" } else { "s" }));
                    }
                    if structure.apost.results.as_ref().is_some_and(|a| a.results.is_ok()) {
                        notes.push("APOST-3D".to_string());
                    }
                    if let Some(build) = &structure.build {
                        notes.push(if build.saved { "edited, saved".to_string() } else { "edited, not saved".to_string() });
                    }
                    if !notes.is_empty() {
                        ui.label(RichText::new(notes.join(", ")).small().weak());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let unsaved = structure.build.as_ref().is_some_and(|b| !b.saved);
                        let hover = if unsaved { "Close. Its edits are not saved: Undo brings it back while the program is open." } else { "Close (Undo brings it back)" };
                        if ui.small_button("\u{d7}").on_hover_text(hover).clicked() {
                            close = Some(index);
                        }
                    });
                });
            }
        });
        if self.structures.len() > 1 {
            ui.checkbox(&mut self.keep_view, "Keep the view when switching structures")
                .on_hover_text("The next structure is seen with the same orientation and zoom, centered on it. Otherwise each structure keeps its own view.");
            self.show_alignment(ui);
        }
        if let Some(index) = switch_to {
            self.set_active(index);
        }
        if let Some(index) = close {
            self.close_structure(index);
        }
    }

    /// Style (ball and stick, sticks, thin sticks, space-filling) and the
    /// sizes of the chosen one. Ball and stick's are the material's, so
    /// they work as before; the others are kept per style.
    fn show_molecule_style(&mut self, ui: &mut egui::Ui) {
        let before = self.molecule_style;
        ui.horizontal_wrapped(|ui| {
            ui.label("Style:");
            for style in MoleculeStyle::ALL {
                let (name, description) = style_text(style);
                ui.selectable_value(&mut self.molecule_style.style, style, name).on_hover_text(description);
            }
        });
        match self.molecule_style.style {
            MoleculeStyle::BallAndStick => {
                ui.add(Slider::new(&mut self.material.atom_scale, 0.1..=1.5).text("atom size"));
                ui.add(Slider::new(&mut self.material.bond_radius, 0.02..=0.5).text("bond radius"));
            }
            MoleculeStyle::Sticks => {
                ui.add(Slider::new(&mut self.molecule_style.stick_radius, 0.05..=0.5).text("stick radius"));
            }
            MoleculeStyle::ThinSticks => {
                ui.add(Slider::new(&mut self.molecule_style.thin_stick_radius, 0.01..=0.15).text("stick radius"));
            }
            MoleculeStyle::SpaceFilling => {
                ui.add(Slider::new(&mut self.molecule_style.space_filling_scale, 0.5..=1.2).text("atom size")).on_hover_text("1 = the van der Waals radius");
            }
        }
        if self.molecule_style != before {
            self.molecule_style_changed();
        }
    }

    /// Bond orders: drawn or not, read from the distances or from APOST-3D,
    /// cleared.
    fn show_bond_orders(&mut self, ui: &mut egui::Ui, active: usize) {
        let known = self.structures[active].molecule.bonds.iter().any(|b| b.order.is_some());
        ui.horizontal_wrapped(|ui| {
            ui.label("Bond orders:");
            let mut shown = self.molecule_style.multiple_bonds.shown;
            if ui.checkbox(&mut shown, "Shown").on_hover_text("Double, triple and aromatic bonds drawn as two or three sticks, where their order is known").changed() {
                self.molecule_style.multiple_bonds.shown = shown;
                self.molecule_style_changed();
            }
            if ui.button("From distances").on_hover_text("Reads every bond's order from its length (aromatic rings found as such); bonds to metals are left out").clicked() {
                self.bond_orders_from_distances(active);
            }
            if self.has_apost_bond_orders(active)
                && ui.button("From APOST-3D").on_hover_text("APOST-3D's bond orders, rounded: from 2.5 triple, from 1.7 double, in a ring from 1.15 aromatic, outside rings from 1.5 double, otherwise single; bonds to metals are left out").clicked()
            {
                self.bond_orders_from_apost(active);
            }
            if known && ui.button("Forget").on_hover_text("Every bond drawn as one stick again").clicked() {
                self.clear_bond_orders(active);
            }
        });
    }

    /// One-line pointers to what else this structure has, so a new user
    /// finds orbital generation and the APOST-3D results without knowing
    /// which window holds them.
    fn show_links_to_other_windows(&mut self, ui: &mut egui::Ui, active: usize) {
        let structure = &self.structures[active];
        let has_orbitals = structure.surfaces.wavefunction.is_some();
        let has_results = structure.apost.results.is_some() || structure.apost.nearby.is_some();
        let is_fchk = structure.source_path.as_ref().is_some_and(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("fchk")));
        ui.horizontal_wrapped(|ui| {
            if has_orbitals && ui.button("Orbitals...").on_hover_text("Generate and show orbitals (Surfaces window)").clicked() {
                self.open_window(ToolWindow::Surfaces);
            }
            if has_results && ui.button("APOST-3D results...").clicked() {
                self.apost.tab = Some(crate::input_generator::ApostTab::Results);
                self.open_window(ToolWindow::Apost);
            }
            if is_fchk && !has_results && ui.button("APOST-3D input...").on_hover_text("Prepare an APOST-3D input for this calculation").clicked() {
                self.apost.tab = Some(crate::input_generator::ApostTab::Input);
                self.open_window(ToolWindow::Apost);
            }
            if ui.button("Coordinates...").on_hover_text("Cartesian coordinates, to copy or save as .xyz").clicked() {
                self.open_window(ToolWindow::Coordinates);
            }
        });
    }

    fn show_display_settings(&mut self, ui: &mut egui::Ui, active: usize) {
        self.show_molecule_style(ui);
        self.show_bond_orders(ui, active);
        ui.horizontal(|ui| {
            ui.label("Labels:");
            ui.selectable_value(&mut self.atom_label_mode, AtomLabelMode::None, "None");
            ui.selectable_value(&mut self.atom_label_mode, AtomLabelMode::Number, "Number");
            ui.selectable_value(&mut self.atom_label_mode, AtomLabelMode::Type, "Element");
            ui.selectable_value(&mut self.atom_label_mode, AtomLabelMode::NumberType, "Both");
        });
        if self.atom_label_mode != AtomLabelMode::None {
            ui.horizontal(|ui| {
                ui.add(Slider::new(&mut self.atom_label_style.relative_size, 0.2..=6.0).text("label size"));
                ui.color_edit_button_srgba(&mut self.atom_label_style.text_color);
            });
        }
        ui.horizontal(|ui| {
            if ui.button("Hide hydrogens").clicked() {
                let structure = &mut self.structures[active];
                let hydrogens: Vec<usize> = structure.molecule.atomic_numbers.iter().enumerate().filter(|&(_, &z)| z == 1).map(|(i, _)| i).collect();
                structure.hidden_atoms.extend(hydrogens);
                self.rebuild_geometry();
                self.rebuild_highlights();
            }
            if ui.button("Show all").on_hover_text("Show hidden atoms and bonds again, and make all bonds solid").clicked() {
                let structure = &mut self.structures[active];
                structure.hidden_atoms.clear();
                structure.hidden_bonds.clear();
                structure.bond_styles.iter_mut().for_each(|s| *s = BondVisualStyle::Single);
                self.rebuild_geometry();
            }
        });
    }

    /// Shown only while something is selected (click atoms or bonds in the
    /// view): what can be done with it.
    fn show_selection_actions(&mut self, ui: &mut egui::Ui, active: usize) {
        let structure = &self.structures[active];
        let atoms = structure.selected_atoms.clone();
        let bonds = structure.selected_bonds.len();
        // What is selected is named in the status bar; this lists what can
        // be done with it.
        ui.label(RichText::new("With the selection").strong());
        if atoms.len() == 1 && bonds == 0 {
            ui.label(RichText::new("To measure: click 1 more atom for a distance, 2 for an angle, 3 for a dihedral.").small().weak());
        }

        ui.horizontal_wrapped(|ui| {
            if ui.button("Hide selected").clicked() {
                let structure = &mut self.structures[active];
                let atoms = std::mem::take(&mut structure.selected_atoms);
                let bonds = std::mem::take(&mut structure.selected_bonds);
                structure.hidden_atoms.extend(atoms);
                structure.hidden_bonds.extend(bonds);
                self.rebuild_geometry();
                self.rebuild_highlights();
            }
            // Two atoms: create a bond between them (a forming/breaking
            // contact too long for automatic perception to catch), or hide
            // or show the one that exists.
            if let [a, b] = atoms[..] {
                match find_bond_between(&self.structures[active].molecule, a, b) {
                    None => {
                        if ui.button("Create bond").clicked() {
                            let structure = &mut self.structures[active];
                            structure.molecule.bonds.push(Bond::new(a, b));
                            structure.bond_styles.push(BondVisualStyle::Single);
                            self.rebuild_geometry();
                        }
                    }
                    Some(bond_index) => {
                        let hidden = self.structures[active].hidden_bonds.contains(&bond_index);
                        if ui.button(if hidden { "Show bond" } else { "Hide bond" }).clicked() {
                            let hidden_bonds = &mut self.structures[active].hidden_bonds;
                            if hidden {
                                hidden_bonds.remove(&bond_index);
                            } else {
                                hidden_bonds.insert(bond_index);
                            }
                            self.rebuild_geometry();
                        }
                    }
                }
            }
            if (2..=4).contains(&atoms.len()) {
                let text = self.measurement_button_text(active);
                let already = self.measured_already(active).is_some();
                let hover = if already { "This one is already in the Measure window" } else { "Measure it: 2 atoms a distance, 3 an angle, 4 a dihedral, in the order clicked" };
                if ui.add_enabled(!already, egui::Button::new(text)).on_hover_text(hover).on_disabled_hover_text(hover).clicked() {
                    self.add_measurement_from_selection();
                    self.open_window(ToolWindow::Measure);
                }
            }
            if ui.button("Clear (Esc)").clicked() {
                self.clear_selection();
            }
        });
        if bonds > 0 {
            ui.horizontal(|ui| {
                ui.label("Selected bonds:");
                if ui.button("Solid").clicked() {
                    self.apply_bond_style(BondVisualStyle::Single);
                }
                if ui.button("Dashed (TS)").on_hover_text("Thin dashed line, for a bond forming or breaking in a transition state").clicked() {
                    self.apply_bond_style(BondVisualStyle::TransitionState);
                }
            });
        }
    }

    pub(crate) fn apply_bond_style(&mut self, style: BondVisualStyle) {
        let Some(active) = self.active_structure else { return };
        let selected = self.structures[active].selected_bonds.clone();
        for index in selected {
            if let Some(entry) = self.structures[active].bond_styles.get_mut(index) {
                *entry = style;
            }
        }
        self.rebuild_geometry();
    }
}

/// A style's name in the Molecule window and what it is for.
fn style_text(style: MoleculeStyle) -> (&'static str, &'static str) {
    match style {
        MoleculeStyle::BallAndStick => ("Ball and stick", "Atoms as balls joined by bonds"),
        MoleculeStyle::Sticks => ("Sticks", "Atoms as round joints as thick as the bonds, so orbitals and densities aren't covered by balls"),
        MoleculeStyle::ThinSticks => ("Thin sticks", "Thin sticks: the molecule as a skeleton under large surfaces"),
        MoleculeStyle::SpaceFilling => ("Space-filling", "Van der Waals spheres, without bonds: how the atoms fill space"),
    }
}
