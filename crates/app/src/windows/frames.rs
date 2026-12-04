//! The Frames window: the frames of the active structure (a multi-frame
//! .xyz file): how they are lined up, how they play, the views kept along
//! the way. The player itself is the bar at the bottom (`frames.rs`).
//!
//! Area: Frames (see `areas.rs`).

use egui::RichText;

use crate::app::App;
use crate::windows::ToolWindow;

impl App {
    pub(crate) fn show_frames_window(&mut self, ctx: &egui::Context) {
        if !self.features.frames {
            self.set_window_open(ToolWindow::Frames, false);
            return;
        }
        let mut open = self.window_open(ToolWindow::Frames);
        let response = self.column_window(ctx, ToolWindow::Frames, &mut open).show(ctx, |ui| {
            let Some(index) = self.active_structure.filter(|&i| self.structures.get(i).is_some_and(|s| s.frames.is_some())) else {
                ui.label(RichText::new("Open a file with several geometries of one molecule (a reaction path from an IRC or NEB, an optimization, as one .xyz) to play them here.").weak());
                return;
            };
            self.show_frames_section(ui, index);
            ui.separator();
            ui.label(RichText::new("Playing").strong());
            self.show_playing_settings(ui, index);
            ui.separator();
            self.show_kept_views_row(ui, index);
            ui.separator();
            ui.label(RichText::new("To record what plays as a GIF: Export, Animate: Play the frames.").small().weak());
        });
        self.record_column_window(ctx, ToolWindow::Frames, response.map(|r| r.response));
        self.set_window_open(ToolWindow::Frames, open);
    }
}
