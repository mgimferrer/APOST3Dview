//! Measure window: distances, angles and dihedrals, drawn as labeled
//! dashed lines in the view.

use apost3dview_core::{measure, LengthUnit, MeasurementKind};
use egui::{RichText, Slider};

use crate::app::App;
use crate::windows::ToolWindow;
use crate::state::Measurement;
use crate::util::{format_measurement, format_measurement_atoms};

impl App {
    /// Adds the measurement the current selection defines: 2 atoms a
    /// distance, 3 an angle, 4 a dihedral, in click order. The selection
    /// is kept, as after any other action on it.
    /// A measurement already made, the same atoms in either order, is not
    /// added again: a message says so.
    pub(crate) fn add_measurement_from_selection(&mut self) {
        let Some(active) = self.active_structure else { return };
        let picks = self.structures[active].selected_atoms.clone();
        let Some(kind) = MeasurementKind::from_picks(&picks) else { return };
        if self.measured_already(active).is_some() {
            let atoms = format_measurement_atoms(&self.structures[active].molecule, kind);
            self.show_status(format!("This {} is already measured ({atoms})", kind.noun()));
            return;
        }
        self.structures[active].measurements.push(Measurement { kind, label_offset: egui::Vec2::ZERO });
        self.rebuild_measurements();
    }

    /// The measurement the selection defines, if it is already made: its
    /// place in the structure's list.
    pub(crate) fn measured_already(&self, active: usize) -> Option<usize> {
        let structure = self.structures.get(active)?;
        let kind = MeasurementKind::from_picks(&structure.selected_atoms)?;
        structure.measurements.iter().position(|m| m.kind.same_as(&kind))
    }

    /// The button that adds the selection's measurement: "Add distance",
    /// "Add angle", "Add dihedral", or "Already measured".
    pub(crate) fn measurement_button_text(&self, active: usize) -> String {
        match MeasurementKind::from_picks(&self.structures[active].selected_atoms) {
            Some(_) if self.measured_already(active).is_some() => "Already measured".to_string(),
            Some(MeasurementKind::Distance(..)) => "Add distance".to_string(),
            Some(MeasurementKind::Angle(..)) => "Add angle".to_string(),
            Some(MeasurementKind::Dihedral(..)) => "Add dihedral".to_string(),
            None => "Add".to_string(),
        }
    }

    pub(crate) fn show_measure_window(&mut self, ctx: &egui::Context) {
        let mut open = self.window_open(ToolWindow::Measure);
        let response = self
            .column_window(ctx, ToolWindow::Measure, &mut open)
            .show(ctx, |ui| {
                let Some(active) = self.active_structure else {
                    ui.label(RichText::new("Open a structure first.").weak());
                    return;
                };

                let picks = self.structures[active].selected_atoms.clone();
                let picks_summary = picks
                    .iter()
                    .map(|&i| crate::names::atom_name(&self.structures[active].molecule.atomic_numbers, i))
                    .collect::<Vec<_>>()
                    .join(", ");
                let what = self.measurement_button_text(active);
                let already = self.measured_already(active);
                ui.horizontal(|ui| {
                    if ui.add_enabled((2..=4).contains(&picks.len()) && already.is_none(), egui::Button::new(what)).clicked() {
                        self.add_measurement_from_selection();
                    }
                    if picks.is_empty() {
                        ui.label(RichText::new("Click 2 atoms for a distance, 3 for an angle, 4 for a dihedral.").small().weak());
                    } else {
                        ui.label(RichText::new(picks_summary).small());
                    }
                });

                ui.add_space(6.0);
                ui.separator();
                if self.structures[active].measurements.is_empty() {
                    ui.label(RichText::new("No measurements yet.").weak());
                } else {
                    let mut remove_index = None;
                    for (index, measurement) in self.structures[active].measurements.iter().enumerate() {
                        let value = measure(&self.structures[active].molecule, measurement.kind);
                        let atoms = format_measurement_atoms(&self.structures[active].molecule, measurement.kind);
                        let text = format_measurement(measurement.kind, value, self.coordinate_unit, self.measurement_style.decimal_places);
                        ui.horizontal(|ui| {
                            let row = format!("{atoms}: {text}");
                            // The selection's measurement, when already made.
                            if already == Some(index) {
                                ui.label(RichText::new(row).strong().background_color(ui.visuals().selection.bg_fill));
                            } else {
                                ui.label(row);
                            }
                            if ui.small_button("\u{d7}").clicked() {
                                remove_index = Some(index);
                            }
                        });
                    }
                    if let Some(index) = remove_index {
                        self.structures[active].measurements.remove(index);
                        self.rebuild_measurements();
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Remove all").clicked() {
                            self.structures[active].measurements.clear();
                            self.rebuild_measurements();
                        }
                        let moved = self.structures[active].measurements.iter().any(|m| m.label_offset != egui::Vec2::ZERO);
                        if moved && ui.button("Put the labels back").on_hover_text("Every measurement's value back in its own place, beside what it measures").clicked() {
                            self.structures[active].measurements.iter_mut().for_each(|m| m.label_offset = egui::Vec2::ZERO);
                        }
                        if ui.checkbox(&mut self.measurement_style.arcs, "Arcs").on_hover_text("Mark each angle and dihedral with an arc: an angle's between its two bonds, a dihedral's around its central bond").changed() {
                            self.rebuild_measurements();
                        }
                    });
                    ui.label(RichText::new("Drag a value in the view to move it: a thin line keeps it joined to what it measures.").small().weak());
                }

                ui.add_space(4.0);
                egui::CollapsingHeader::new("Label style").id_salt("measurement_label_style").show(ui, |ui| {
                    ui.add(Slider::new(&mut self.measurement_style.font_size, 8.0..=128.0).text("font size"));
                    ui.checkbox(&mut self.measurement_style.bold, "Bold");
                    ui.horizontal(|ui| {
                        ui.label("Distances in:");
                        ui.selectable_value(&mut self.coordinate_unit, LengthUnit::Angstrom, "\u{c5}ngstrom");
                        ui.selectable_value(&mut self.coordinate_unit, LengthUnit::Bohr, "Bohr");
                    });
                    let mut decimals = self.measurement_style.decimal_places as u32;
                    if ui.add(Slider::new(&mut decimals, 0..=4).text("decimal places")).changed() {
                        self.measurement_style.decimal_places = decimals as usize;
                    }
                    ui.horizontal(|ui| {
                        ui.label("Text color:");
                        ui.color_edit_button_srgba(&mut self.measurement_style.text_color);
                        let mut line_color = crate::util::rgb_to_color32(self.measurement_style.line_color);
                        ui.label("Line color:");
                        if ui.color_edit_button_srgba(&mut line_color).changed() {
                            self.measurement_style.line_color = crate::util::color32_to_rgb(line_color);
                            self.rebuild_measurements();
                        }
                    });
                });
            });
        self.record_column_window(ctx, ToolWindow::Measure, response.map(|r| r.response));
        self.set_window_open(ToolWindow::Measure, open);
    }
}
