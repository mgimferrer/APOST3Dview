//! One module per floating tool window, toggled from the toolbar, and
//! what they share (`ToolWindow`).

mod about;
mod history;
pub mod cite;
mod apost;
mod apost_change;
mod apost_enpart;
mod apost_input;
mod apost_tables;
mod apost_values;
mod appearance;
pub(crate) mod build;
pub(crate) mod build_add;
pub(crate) mod column;
mod coordinates;
mod export;
mod frames;
mod library_panel;
mod measure;
mod molecule;
mod surfaces;

use crate::app::App;

/// The tool windows, in toolbar order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum ToolWindow {
    Molecule,
    Surfaces,
    Measure,
    Frames,
    Build,
    Apost,
    Appearance,
    Export,
    History,
    Coordinates,
}

impl ToolWindow {
    pub(crate) const ALL: [ToolWindow; 10] = [
        ToolWindow::Molecule,
        ToolWindow::Surfaces,
        ToolWindow::Measure,
        ToolWindow::Frames,
        ToolWindow::Build,
        ToolWindow::Apost,
        ToolWindow::Appearance,
        ToolWindow::Export,
        ToolWindow::History,
        ToolWindow::Coordinates,
    ];

    /// The windows with a toolbar button (Coordinates opens from Molecule).
    /// Frames and Build only when switched on in Features.
    pub(crate) const TOOLBAR: [ToolWindow; 9] = [
        ToolWindow::Molecule,
        ToolWindow::Surfaces,
        ToolWindow::Measure,
        ToolWindow::Frames,
        ToolWindow::Build,
        ToolWindow::Apost,
        ToolWindow::Appearance,
        ToolWindow::Export,
        ToolWindow::History,
    ];

    /// The window's title.
    pub(crate) fn title(self) -> &'static str {
        match self {
            ToolWindow::Molecule => "Molecule",
            ToolWindow::Surfaces => "Surfaces",
            ToolWindow::Measure => "Measure",
            ToolWindow::Frames => "Frames",
            ToolWindow::Build => "Build",
            ToolWindow::Apost => "APOST-3D",
            ToolWindow::Appearance => "Appearance",
            ToolWindow::Export => "Export",
            ToolWindow::History => "History",
            ToolWindow::Coordinates => "Coordinates",
        }
    }

    /// The window's egui id: its title, and the layout generation, which
    /// "Arrange windows" changes to start every window afresh (egui keeps
    /// a window's size where the app cannot reset it).
    pub(crate) fn id(self, generation: u32) -> egui::Id {
        egui::Id::new(self.title()).with(generation)
    }

    /// The id under which egui keeps whether the window is collapsed.
    pub(crate) fn collapsing_id(self, generation: u32) -> egui::Id {
        self.id(generation).with("collapsing")
    }
}

impl App {
    pub(crate) fn window_open(&self, window: ToolWindow) -> bool {
        self.open_windows.contains(&window)
    }

    pub(crate) fn set_window_open(&mut self, window: ToolWindow, open: bool) {
        if open {
            self.open_windows.insert(window);
        } else {
            self.open_windows.remove(&window);
        }
    }

    /// Opens `window`, expanded: asking for a window again (toolbar button,
    /// link, results loaded) brings it back whole even if it was collapsed
    /// (Martí, 2026-10-19). Takes effect at the start of the next frame
    /// (`expand_requested_windows`), so callers need no `egui::Context`.
    pub(crate) fn open_window(&mut self, window: ToolWindow) {
        self.set_window_open(window, true);
        if !self.windows_to_expand.contains(&window) {
            self.windows_to_expand.push(window);
        }
    }

    pub(crate) fn expand_requested_windows(&mut self, ctx: &egui::Context) {
        for window in std::mem::take(&mut self.windows_to_expand) {
            let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ctx, window.collapsing_id(self.window_column.generation), true);
            state.set_open(true);
            state.store(ctx);
        }
    }

    /// Whether `title`'s window is open and not collapsed — for tests.
    pub fn window_expanded(&self, ctx: &egui::Context, title: &str) -> bool {
        let Some(window) = ToolWindow::ALL.into_iter().find(|w| w.title() == title) else { return false };
        self.window_open(window) && egui::collapsing_header::CollapsingState::load(ctx, window.collapsing_id(self.window_column.generation)).is_none_or(|s| s.is_open())
    }

    /// Collapses or expands `title`'s window — for tests.
    pub fn set_window_collapsed(&self, ctx: &egui::Context, title: &str, collapsed: bool) {
        let Some(window) = ToolWindow::ALL.into_iter().find(|w| w.title() == title) else { return };
        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ctx, window.collapsing_id(self.window_column.generation), true);
        state.set_open(!collapsed);
        state.store(ctx);
    }
}
