//! History window: every action since the program started (or the session
//! opened), newest first; a click goes back, or forward, to it.
//!
//! Area: Core (see `areas.rs`).

use egui::RichText;

use crate::app::App;
use crate::history::Step;
use crate::windows::ToolWindow;

impl App {
    pub(crate) fn show_history_window(&mut self, ctx: &egui::Context) {
        let mut open = self.window_open(ToolWindow::History);
        let mut go_to = None;
        let response = self.column_window(ctx, ToolWindow::History, &mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(self.history.can_undo(), egui::Button::new("Undo")).on_hover_text("Cmd/Ctrl+Z").clicked() {
                    go_to = Some(Step::Undo);
                }
                if ui.add_enabled(self.history.can_redo(), egui::Button::new("Redo")).on_hover_text("Shift+Cmd/Ctrl+Z (Ctrl+Y)").clicked() {
                    go_to = Some(Step::Redo);
                }
            });
            ui.label(RichText::new("Click an action to go back (or forward) to just after it. Turning the view and selecting are not actions. The list lasts while the program is open, up to the last 100.").small().weak());
            ui.separator();
            let (entries, current) = self.history.entries();
            egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                for (k, entry) in entries.iter().enumerate().rev() {
                    let text = if k > current { RichText::new(&entry.text).weak() } else { RichText::new(&entry.text) };
                    let hover = if k == current { "Where you are" } else if k > current { "Undone: click to redo up to here" } else { "Click to undo back to here" };
                    if ui.selectable_label(k == current, text).on_hover_text(hover).clicked() && k != current {
                        go_to = Some(Step::To(k));
                    }
                }
            });
        });
        self.record_column_window(ctx, ToolWindow::History, response.map(|r| r.response));
        self.set_window_open(ToolWindow::History, open);
        if let Some(step) = go_to {
            self.request_history(ctx, step);
        }
    }
}
