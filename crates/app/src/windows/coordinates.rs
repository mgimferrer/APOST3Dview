//! Coordinates window: the active structure's Cartesian coordinates, to
//! copy or save as .xyz.

use apost3dview_core::{format_coordinates, CoordinateFormat, LengthUnit};

use crate::app::App;
use crate::windows::ToolWindow;

impl App {
    /// Writes the active structure's coordinates (the frame shown, for a
    /// path) to a standard `.xyz` file, always in Angstrom whatever the
    /// window's unit, since that's what makes it a valid, portable `.xyz`.
    pub fn export_active_xyz(&mut self, target: std::path::PathBuf) {
        let Some(active) = self.active_structure else { return };
        let structure = &self.structures[active];
        let text = format_coordinates(&structure.molecule, LengthUnit::Angstrom, CoordinateFormat::XyzFile, &structure.label);
        match std::fs::write(&target, text) {
            Ok(()) => self.show_status(format!("Saved {}", target.display())),
            Err(err) => self.show_warning(format!("Could not save {}: {err}", target.display())),
        }
    }

    pub(crate) fn show_coordinates_window(&mut self, ctx: &egui::Context) {
        let mut open = self.window_open(ToolWindow::Coordinates);
        let response = self
            .column_window(ctx, ToolWindow::Coordinates, &mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Unit:");
                    ui.selectable_value(&mut self.coordinate_unit, LengthUnit::Angstrom, "Ang (Å)");
                    ui.selectable_value(&mut self.coordinate_unit, LengthUnit::Bohr, "Bohr (a.u.)");
                });
                ui.horizontal(|ui| {
                    ui.label("Format:");
                    ui.selectable_value(&mut self.coordinate_format, CoordinateFormat::AtomicNumberTable, "Standard");
                    ui.selectable_value(&mut self.coordinate_format, CoordinateFormat::XyzFile, "Symbol XYZ");
                });
                // Any structure, whatever its file (.fchk, .molden, cube,
                // results, a built copy, a frame of a path): a save dialog
                // in the file's folder, named after it, never overwriting
                // without asking.
                let suggestion = self.active_structure.and_then(|i| self.structures.get(i)).map(|s| {
                    let stem = s.source_path.as_ref().and_then(|p| p.file_stem()).map(|n| n.to_string_lossy().trim_end_matches(".apost").to_string()).unwrap_or_else(|| s.label.clone());
                    let stem = match &s.frames {
                        Some(frames) if frames.count() > 1 => format!("{stem}-frame{}", frames.position.round() as usize + 1),
                        _ => stem,
                    };
                    (s.source_path.as_ref().and_then(|p| p.parent()).map(|p| p.to_path_buf()), format!("{stem}.xyz"))
                });
                if let Some((folder, name)) = suggestion {
                    ui.add_space(4.0);
                    if ui
                        .add_sized([ui.available_width(), 28.0], egui::Button::new("Save as .xyz..."))
                        .on_hover_text("The coordinates of the structure shown (for a path, the frame shown), in Ångstrom, as an .xyz file")
                        .clicked()
                    {
                        let mut dialog = rfd::FileDialog::new().add_filter("XYZ coordinates", &["xyz"]).set_file_name(&name);
                        if let Some(folder) = folder {
                            dialog = dialog.set_directory(folder);
                        }
                        if let Some(path) = dialog.save_file() {
                            self.export_active_xyz(path);
                        }
                    }
                }

                ui.separator();

                match self.active_structure.and_then(|i| self.structures.get(i)) {
                    Some(structure) => {
                        let text = format_coordinates(&structure.molecule, self.coordinate_unit, self.coordinate_format, &structure.label);
                        if ui.button("Copy").clicked() {
                            ui.ctx().copy_text(text.clone());
                        }
                        ui.add_space(4.0);
                        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(text).monospace())
                                    .selectable(true)
                                    .wrap_mode(egui::TextWrapMode::Extend),
                            );
                        });
                    }
                    None => {
                        ui.label("No structure loaded.");
                    }
                }
            });
        self.record_column_window(ctx, ToolWindow::Coordinates, response.map(|r| r.response));
        self.set_window_open(ToolWindow::Coordinates, open);
    }
}
