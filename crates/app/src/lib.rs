//! APOST-3Dview application: egui windows on top of the wgpu renderer.
//! A library as well as a binary, so integration tests can drive the real
//! `App` headlessly.



mod alignment;
mod app;
mod areas;
mod bond_orders;
mod build;
mod build_add;
mod change;
mod export;
mod features;
mod files;
mod frames;
mod history;
pub mod graphics;
mod headless;
mod input_generator;
mod isosurfaces;
mod label_layout;
mod labels;
mod library_drawing;
mod names;
mod occupation_diagram;
mod natural;
mod orbital_sets;
mod orbitals;
mod panels;
mod presets;
mod recent;
mod results;
mod results_display;
mod results_view;
mod session;
mod state;
mod symmetry;
mod util;
mod viewport;
mod windows;

pub use app::{App, StartupOptions};
pub use headless::{render_session, DEFAULT_SIZE};
pub use features::default_features_file;
pub use recent::default_recent_file;

/// The app's name for the system: eframe's folder for saved state (and our
/// `presets/` inside it), and the window's app id, which on Linux must
/// match the menu entry `APOST3Dview.desktop`.
pub const APP_ID: &str = "APOST3Dview";
