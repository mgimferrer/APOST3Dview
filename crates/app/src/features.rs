//! Features: which optional areas a person shows: Building (off unless
//! chosen) and Frames (on unless switched off), and the mouse settings
//! (turning the view inverted, Martí, 2026-12-17).
//! Kept in the settings folder (`features.toml`); the features are asked
//! once per computer at the first start, all changed later from About >
//! Settings...
//!
//! Tests and the headless renderer keep it in memory with every area on
//! and never ask (`StartupOptions::features_file` is `None`).

use std::path::PathBuf;

use crate::app::App;

/// Where the choice is kept: the settings folder.
pub fn default_features_file() -> Option<PathBuf> {
    eframe::storage_dir(crate::APP_ID).map(|dir| dir.join("features.toml"))
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
struct Stored {
    /// The first-start question was answered on this computer.
    #[serde(default)]
    asked: bool,
    /// Building and editing molecules (the Build window).
    #[serde(default)]
    building: bool,
    /// Reaction paths and trajectories (the Frames window and the player).
    /// Absent (a choice made before it existed): on.
    #[serde(default)]
    frames: Option<bool>,
    /// Dragging turns the view the other way, left and right / up and down.
    #[serde(default)]
    invert_horizontal: bool,
    #[serde(default)]
    invert_vertical: bool,
}

pub(crate) struct Features {
    /// The Build window and its toolbar button.
    pub(crate) building: bool,
    /// Multi-frame files played as frames: the Frames window, its toolbar
    /// button and the player bar. Off: such a file opens at its first
    /// geometry.
    pub(crate) frames: bool,
    /// Dragging turns the view the other way (some people expect it).
    pub(crate) invert_horizontal: bool,
    pub(crate) invert_vertical: bool,
    /// The Settings window is up (first start, or About > Settings...).
    pub(crate) window: bool,
    /// It is the first-start question (a welcome), not About's.
    first_start: bool,
    store: Option<PathBuf>,
}

impl Features {
    /// The choice kept at `store` (asking for it when it was never made),
    /// or, without a store, every area on and nothing asked.
    pub(crate) fn load(store: Option<PathBuf>) -> Self {
        let Some(path) = store else { return Self { building: true, frames: true, invert_horizontal: false, invert_vertical: false, window: false, first_start: false, store: None } };
        let stored = std::fs::read_to_string(&path).ok().and_then(|text| toml::from_str::<Stored>(&text).ok());
        match stored {
            Some(s) if s.asked => Self {
                building: s.building,
                frames: s.frames.unwrap_or(true),
                invert_horizontal: s.invert_horizontal,
                invert_vertical: s.invert_vertical,
                window: false,
                first_start: false,
                store: Some(path),
            },
            // The mouse settings kept even if the features were never asked.
            other => Self {
                building: false,
                frames: true,
                invert_horizontal: other.is_some_and(|s| s.invert_horizontal),
                invert_vertical: other.is_some_and(|s| s.invert_vertical),
                window: true,
                first_start: true,
                store: Some(path),
            },
        }
    }

    fn save(&self) {
        if let Some(path) = &self.store {
            let text = toml::to_string(&Stored {
                asked: true,
                building: self.building,
                frames: Some(self.frames),
                invert_horizontal: self.invert_horizontal,
                invert_vertical: self.invert_vertical,
            })
            .unwrap_or_default();
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(path, text);
        }
    }
}

impl App {
    /// Turns Building on (a session with edited copies needs it), saying so.
    pub(crate) fn require_building(&mut self) {
        if !self.features.building {
            self.features.building = true;
            self.features.save();
            self.show_status("Building tools shown: this session has edited structures (About > Settings... to change).");
        }
    }

    /// Turns Frames on (a session or a file asks for it), saying so.
    pub(crate) fn require_frames(&mut self) {
        if !self.features.frames {
            self.features.frames = true;
            self.features.save();
            self.show_status("Reaction paths and trajectories shown: this session plays frames (About > Settings... to change).");
        }
    }

    /// Turns Frames on from the Molecule window's note, and opens
    /// structure `index`'s file again with its frames.
    pub(crate) fn turn_frames_on_for(&mut self, index: usize) {
        self.features.frames = true;
        self.features.save();
        let Some(path) = self.structures.get(index).and_then(|s| s.source_path.clone()) else { return };
        self.close_structure(index);
        if let Some(new) = self.open_xyz(&path, None) {
            self.set_active(new);
        }
    }

    /// The Settings window (the first-start welcome asks only for the
    /// features): which tools are shown, and how dragging turns the view.
    pub(crate) fn show_features_window(&mut self, ctx: &egui::Context) {
        if !self.features.window {
            return;
        }
        let mut done = false;
        let mut building = self.features.building;
        let mut frames = self.features.frames;
        let (mut invert_horizontal, mut invert_vertical) = (self.features.invert_horizontal, self.features.invert_vertical);
        let title = if self.features.first_start { "Welcome to APOST-3Dview" } else { "Settings" };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.set_max_width(420.0);
                if !self.features.first_start {
                    ui.label(egui::RichText::new("Features").strong());
                }
                let question = if self.features.first_start { "What will you use it for? You can change this later in About > Settings..." } else { "Which tools to show:" };
                ui.label(question);
                ui.separator();
                ui.label(egui::RichText::new("Always included: molecules, orbitals and densities, APOST-3D results, figures and videos.").weak());
                ui.add_space(4.0);
                ui.checkbox(&mut building, "Building and editing molecules");
                ui.label(egui::RichText::new("Build window: edit geometries, delete atoms, change elements, save as .xyz.").small().weak());
                ui.add_space(4.0);
                ui.checkbox(&mut frames, "Reaction paths and trajectories");
                ui.label(egui::RichText::new("Frames window and player: play the geometries of a multi-frame .xyz (IRC, NEB, optimization), with its energy profile, and record them as a GIF.").small().weak());
                if !self.features.first_start {
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Mouse").strong());
                    ui.label("Dragging turns the view:");
                    ui.checkbox(&mut invert_horizontal, "Inverted left and right")
                        .on_hover_text("The molecule turns the other way when dragging left or right (mouse or trackpad)");
                    ui.checkbox(&mut invert_vertical, "Inverted up and down")
                        .on_hover_text("The molecule turns the other way when dragging up or down (mouse or trackpad)");
                }
                ui.add_space(6.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(if self.features.first_start { "Start" } else { "Done" }).clicked() {
                        done = true;
                    }
                });
            });
        self.features.building = building;
        self.features.frames = frames;
        self.features.invert_horizontal = invert_horizontal;
        self.features.invert_vertical = invert_vertical;
        if done {
            self.features.window = false;
            self.features.first_start = false;
            self.features.save();
            if !self.features.building {
                self.set_window_open(crate::windows::ToolWindow::Build, false);
            }
            if !self.features.frames {
                self.set_window_open(crate::windows::ToolWindow::Frames, false);
            }
        }
    }

    /// Sets how dragging turns the view (Settings > Mouse) — for tests.
    pub fn set_mouse_inverted(&mut self, horizontal: bool, vertical: bool) {
        self.features.invert_horizontal = horizontal;
        self.features.invert_vertical = vertical;
    }

    /// Opens the Settings window (About > Settings...).
    pub(crate) fn open_features(&mut self) {
        self.features.window = true;
    }
}
