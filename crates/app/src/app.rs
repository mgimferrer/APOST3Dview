//! The application state and frame loop.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use apost3dview_core::{CoordinateFormat, LengthUnit};
use apost3dview_render::{AoSettings, DofSettings, DrawnSizes, GlyphAtlas, IsosurfaceMaterial, Material, MoleculeStyleSettings, OrbitCamera, ViewportResources};
use egui::{Color32, RichText};
use glam::Vec2;

use crate::export::RenderExportState;
use crate::files::FileKind;
use crate::isosurfaces::OrbitalColors;
use crate::presets::list_style_presets;
use crate::state::{AtomLabelMode, AtomLabelStyle, LoadedStructure, MeasurementStyle};
use crate::windows::ToolWindow;
use crate::viewport::DEFAULT_AUTO_SPIN_SPEED;

/// How long the splash screen stays up at most. A click dismisses it
/// earlier.
pub(crate) const SPLASH_DURATION: Duration = Duration::from_millis(1500);

/// Warnings stay up longer than plain status messages: they usually say
/// something the user has to act on.
const WARNING_TOAST_DURATION: Duration = Duration::from_secs(7);
const STATUS_TOAST_DURATION: Duration = Duration::from_secs(3);
const MAX_TOASTS: usize = 4;

/// A short message over the top of the viewport. Several can be up at
/// once, newest at the bottom.
pub(crate) struct Toast {
    text: String,
    color: Color32,
    shown_at: Instant,
    duration: Duration,
}

/// Choices made before the window opens (`main.rs`, tests).
pub struct StartupOptions {
    /// Opened as soon as the splash screen is gone, as if dropped onto the
    /// window — the command-line arguments.
    pub files: Vec<PathBuf>,
    pub splash: bool,
    /// Where Open > Recent is kept (the settings folder for the real
    /// application, `default_recent_file`); `None`: in memory only, so that
    /// tests never touch a user's list.
    pub recent_file: Option<PathBuf>,
    /// Where the Features choice is kept (`default_features_file` for the
    /// real application); `None`: every area on, nothing asked (tests,
    /// the headless renderer).
    pub features_file: Option<PathBuf>,
}

impl Default for StartupOptions {
    fn default() -> Self {
        Self { files: Vec::new(), splash: true, recent_file: None, features_file: None }
    }
}

pub(crate) fn load_texture(ctx: &egui::Context, name: &str, png_bytes: &[u8]) -> egui::TextureHandle {
    let image = image::load_from_memory(png_bytes).expect("bundled image should be valid").to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR)
}

pub struct App {
    pub(crate) camera: OrbitCamera,
    /// Continuous rotation, toggled with the Space bar or the
    /// status bar. Pauses while the user is rotating by hand.
    pub(crate) auto_spin: bool,
    /// Radians per second.
    pub(crate) auto_spin_speed: f32,
    /// Screen-space direction of auto-spin (x = horizontal, y = vertical),
    /// unit length — follows whichever arrow key(s) were pressed last, so
    /// tapping e.g. right+up then Space spins diagonally.
    pub(crate) spin_direction: Vec2,
    pub(crate) material: Material,
    pub(crate) structures: Vec<LoadedStructure>,
    pub(crate) active_structure: Option<usize>,
    pub(crate) logo_texture: egui::TextureHandle,
    /// Also handed to `ViewportResources` at construction (for the GPU
    /// texture) — kept here too since label layout is a CPU-side
    /// computation done every frame in this crate, not inside the
    /// renderer.
    pub(crate) glyph_atlas: Arc<GlyphAtlas>,
    pub(crate) start_time: Instant,
    pub(crate) splash: bool,
    /// Files to open once the splash screen is gone (see `StartupOptions`).
    pub(crate) pending_files: Vec<PathBuf>,
    pub(crate) render_state: egui_wgpu::RenderState,

    // Each tool is a floating window toggled from the toolbar (Coordinates
    // from the Molecule window), grouped by task: what the molecule looks
    // like, its surfaces, measuring, APOST-3D results, the look of the
    // scene, exporting.
    /// The tool windows open (`windows/mod.rs`).
    pub(crate) open_windows: std::collections::BTreeSet<crate::windows::ToolWindow>,
    pub(crate) show_about: bool,
    /// The Cite window (toolbar, next to About).
    pub(crate) show_cite: bool,
    /// Undo, redo and the History window (`history.rs`).
    pub(crate) history: crate::history::History,

    pub(crate) coordinate_unit: LengthUnit,
    pub(crate) coordinate_format: CoordinateFormat,
    pub(crate) measurement_style: MeasurementStyle,
    pub(crate) atom_label_mode: AtomLabelMode,
    pub(crate) atom_label_style: AtomLabelStyle,
    pub(crate) render_export: RenderExportState,
    /// Updated every viewport repaint from the actual on-screen rect —
    /// the Export window reads this (rather than recomputing it itself,
    /// since it doesn't have direct access to the viewport rect) so the
    /// DPI preset can derive its height from the current on-screen view.
    pub(crate) last_aspect_ratio: f32,
    /// The live view's height in points, updated with `last_aspect_ratio`:
    /// what exports scale their labels against (`scene_labels`).
    pub(crate) last_viewport_height: f32,
    /// Where the live view was drawn last, in window points (for tests that
    /// point at atoms).
    pub(crate) last_viewport_rect: egui::Rect,

    /// Isosurface lighting response — deliberately separate from
    /// `material` (the atom/bond one), shared across every structure the
    /// same way `material` is.
    pub(crate) isosurface_material: IsosurfaceMaterial,
    /// Ambient occlusion — a single shared toggle/settings pair driving
    /// both the live view and export (see `ao_render_material` and
    /// `ViewportResources::run_ao_passes`), so tuning the Appearance-window
    /// sliders shows the result live instead of only after a render.
    pub(crate) ao_enabled: bool,
    pub(crate) ao_settings: AoSettings,
    /// "Phase C" progressive settle quality — the camera/settings snapshot
    /// AO was last computed against, and whether that snapshot has
    /// already had its one-time full-quality recompute. Every frame
    /// either differs from this (the camera moved *or* a slider changed —
    /// both have to count, or dragging a slider without also touching the
    /// camera would just silently do nothing), AO reruns cheap
    /// (interactive framerate) and this gets updated to the new snapshot
    /// with `ao_settled = false`; the first frame afterward where neither
    /// has changed reruns AO once at full quality and sets
    /// `ao_settled = true`, after which further unchanged frames skip the
    /// AO recompute entirely (the texture's still valid — nothing moved).
    /// See the viewport panel's `ao_recompute_samples` computation.
    pub(crate) ao_last_camera: Option<OrbitCamera>,
    pub(crate) ao_last_settings: Option<AoSettings>,
    pub(crate) ao_settled: bool,
    /// Counts geometry rebuilds (atoms moved, hidden, restyled): ambient
    /// occlusion is computed again when it changes, as when the camera
    /// moves (`ao_geometry_seen`).
    pub(crate) geometry_version: std::cell::Cell<u64>,
    pub(crate) ao_geometry_seen: u64,
    /// Depth of field — same shared live+export toggle/settings shape as
    /// AO, but with no settle-tiering of its own: unlike AO's SSAO sample
    /// count, DoF's blur is cheap enough to just rerun at full quality
    /// every frame the viewport actually redraws (it reuses AO's own
    /// settle cadence only for the AO sub-pass it runs internally when
    /// both are on — see `ViewportResources::run_live_dof_pass`).
    pub(crate) dof_enabled: bool,
    pub(crate) dof_settings: DofSettings,
    /// Appearance > Orbital colors: the pair new orbitals, cubes and spin
    /// densities are drawn in (see `set_orbital_colors`).
    pub(crate) orbital_colors: OrbitalColors,
    /// Molecule window > Style: ball and stick, sticks, thin sticks or
    /// space-filling, with the sizes of the last three (ball and stick's
    /// are `material.atom_scale`/`bond_radius`). One style for everything
    /// shown; not touched by the Default and Publication looks.
    pub(crate) molecule_style: MoleculeStyleSettings,

    /// Names of every saved Custom style preset on disk (see
    /// `presets_dir`), cached so the Appearance window doesn't re-read the
    /// directory every frame — refreshed after a save or delete.
    pub(crate) style_presets: Vec<String>,
    /// Text field buffer for naming a new Custom preset before saving.
    pub(crate) new_preset_name: String,

    pub(crate) toasts: Vec<Toast>,
    /// The Surfaces area's app-wide state (`areas.rs`).
    pub(crate) surfaces: crate::areas::SurfacesArea,
    /// The APOST-3D area's app-wide state (`areas.rs`).
    pub(crate) apost: crate::areas::ApostArea,
    /// The Build area's app-wide state (`build.rs`).
    pub(crate) build: crate::build::BuildArea,
    /// Which optional areas are shown (`features.rs`).
    pub(crate) features: crate::features::Features,
    /// Open > Recent.
    pub(crate) recent: crate::recent::RecentFiles,
    /// Windows asked for since the last frame, to show expanded
    /// (`open_window`).
    pub(crate) windows_to_expand: Vec<crate::windows::ToolWindow>,
    /// Where the tool windows go (`windows/column.rs`).
    pub(crate) window_column: crate::windows::column::WindowColumn,
    /// Where an Alt/Option-drag box selection started, while one is drawn.
    pub(crate) box_select_start: Option<egui::Pos2>,
    /// The session file last opened or saved: where Save session writes,
    /// and what the window title names.
    pub(crate) session_path: Option<PathBuf>,
    /// The window title last sent, to send it again only when it changes.
    shown_title: String,
    /// "Keep the view when switching structures": the next structure is
    /// seen with the same orientation and zoom, centered on it (see
    /// `view_for`).
    pub(crate) keep_view: bool,
}

/// An angle's or dihedral's arc, as a share of the bond radius (the dashed
/// measurement lines are 0.3 of it).
const ARC_THICKNESS: f32 = 0.22;

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_options(cc, StartupOptions::default())
    }

    pub fn with_options(cc: &eframe::CreationContext<'_>, options: StartupOptions) -> Self {
        let render_state = cc
            .wgpu_render_state
            .clone()
            .expect("eframe must be running with the wgpu backend");

        let info = render_state.adapter.get_info();
        log::info!("graphics: {} ({:?}, {:?}), format {:?}", info.name, info.backend, info.device_type, render_state.target_format);
        let glyph_atlas = Arc::new(GlyphAtlas::new(&render_state.device, &render_state.queue));
        let resources = ViewportResources::new(&render_state.device, render_state.target_format, &glyph_atlas);
        render_state.renderer.write().callback_resources.insert(resources);
        log::info!("render pipelines ready");

        let logo_texture = load_texture(&cc.egui_ctx, "apost3d_logo", include_bytes!("../assets/logo.png"));
        // Every launch starts with the default window layout (the column,
        // all windows the same size): what an earlier version saved of the
        // windows' sizes and states is dropped, and nothing is saved anymore
        // (`persist_egui_memory`).
        cc.egui_ctx.memory_mut(|memory| memory.data.clear());
        // Arimo, last: only for characters egui's own fonts lack (the
        // primes of κ²N,N′, a superscript minus). Text it can already draw
        // is drawn as before.
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("arimo".into(), Arc::new(egui::FontData::from_static(apost3dview_render::ARIMO_REGULAR)));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().push("arimo".into());
        }
        cc.egui_ctx.set_fonts(fonts);

        Self {
            // No perspective by default, as in most figures of papers.
            camera: OrbitCamera { orthographic: true, ..OrbitCamera::default() },
            auto_spin: false,
            auto_spin_speed: DEFAULT_AUTO_SPIN_SPEED,
            spin_direction: Vec2::X,
            material: Material::default(),
            molecule_style: MoleculeStyleSettings::default(),
            structures: Vec::new(),
            active_structure: None,
            logo_texture,
            glyph_atlas,
            start_time: Instant::now(),
            splash: options.splash,
            pending_files: options.files,
            render_state,
            open_windows: [ToolWindow::Molecule].into(),
            show_about: false,
            show_cite: false,
            history: Default::default(),
            coordinate_unit: LengthUnit::Angstrom,
            coordinate_format: CoordinateFormat::AtomicNumberTable,
            measurement_style: MeasurementStyle::default(),
            atom_label_mode: AtomLabelMode::None,
            atom_label_style: AtomLabelStyle::default(),
            render_export: RenderExportState::default(),
            last_aspect_ratio: 16.0 / 9.0,
            last_viewport_height: 860.0,
            last_viewport_rect: egui::Rect::NOTHING,
            isosurface_material: IsosurfaceMaterial::default(),
            ao_enabled: true,
            ao_settings: AoSettings::default(),
            ao_last_camera: None,
            ao_last_settings: None,
            ao_settled: false,
            geometry_version: std::cell::Cell::new(0),
            ao_geometry_seen: 0,
            dof_enabled: true,
            dof_settings: DofSettings::default(),
            orbital_colors: OrbitalColors::default(),
            style_presets: list_style_presets(),
            new_preset_name: String::new(),
            toasts: Vec::new(),
            surfaces: Default::default(),
            apost: Default::default(),
            build: {
                // Recent picks beside the recent files (in memory in tests).
                let mut build = crate::build::BuildArea::default();
                build.add.load_recent(options.recent_file.as_ref().map(|p| p.with_file_name("library-recent.txt")));
                build
            },
            features: crate::features::Features::load(options.features_file.clone()),
            recent: crate::recent::RecentFiles::load(options.recent_file.clone()),
            windows_to_expand: Vec::new(),
            window_column: Default::default(),
            box_select_start: None,
            session_path: None,
            shown_title: String::new(),
            keep_view: false,
        }
    }

    /// Atom and bond sizes of `structure` as drawn in the chosen style
    /// (bond thickness from bond orders included).
    pub(crate) fn drawn_sizes(&self, structure: &LoadedStructure) -> DrawnSizes {
        let bond_scales = self.bond_scales(structure);
        self.drawn_sizes_with(structure, bond_scales.as_deref())
    }

    fn drawn_sizes_with(&self, structure: &LoadedStructure, bond_scales: Option<&[f32]>) -> DrawnSizes {
        DrawnSizes::new(
            &structure.molecule,
            &self.molecule_style,
            self.material.atom_scale,
            self.material.bond_radius,
            &structure.hidden_atoms,
            &structure.drawn_hidden_bonds(),
            bond_scales,
        )
    }

    /// The material the renderer gets: the Appearance window's, with the
    /// atom and bond sizes of the chosen style and the ambient-occlusion
    /// dampening (`ao_render_material`).
    pub(crate) fn render_material(&self) -> Material {
        let (atom_scale, bond_radius) = self.molecule_style.gpu_sizes(self.material.atom_scale, self.material.bond_radius);
        Material { atom_scale, bond_radius, ..self.ao_render_material() }
    }

    /// Redraws atoms, bonds and the selection after the style or its sizes
    /// changed.
    pub(crate) fn molecule_style_changed(&self) {
        self.rebuild_geometry();
        self.rebuild_highlights();
    }

    pub(crate) fn rebuild_geometry(&self) {
        let Some(active) = self.active_structure else { return };
        let Some(structure) = self.structures.get(active) else { return };
        let Some(molecule) = self.drawn_molecule(active) else { return };
        let bond_scales = self.bond_scales(structure);
        let sizes = self.drawn_sizes_with(structure, bond_scales.as_deref());
        let hidden_bonds = structure.drawn_hidden_bonds();
        self.geometry_version.set(self.geometry_version.get() + 1);
        self.with_resources(|resources| {
            resources.update_geometry(
                &self.render_state.device,
                &molecule,
                &structure.hidden_atoms,
                &hidden_bonds,
                &structure.bond_styles,
                None,
                bond_scales.as_deref(),
                &sizes,
            );
        });
    }

    /// Runs `f` on the viewport's GPU resources, if the renderer has them.
    pub(crate) fn with_resources<R>(&self, f: impl FnOnce(&mut ViewportResources) -> R) -> Option<R> {
        let mut renderer = self.render_state.renderer.write();
        renderer.callback_resources.get_mut::<ViewportResources>().map(f)
    }

    pub(crate) fn rebuild_highlights(&self) {
        let Some(active) = self.active_structure else { return };
        let Some(structure) = self.structures.get(active) else { return };
        let Some(molecule) = self.drawn_molecule(active) else { return };
        let sizes = self.drawn_sizes(structure);
        self.with_resources(|resources| resources.update_highlights(&self.render_state.device, &molecule, &structure.selected_atoms, &structure.selected_bonds, &sizes));
    }

    pub(crate) fn rebuild_measurements(&self) {
        let Some(active) = self.active_structure else { return };
        let Some(structure) = self.structures.get(active) else { return };
        let Some(molecule) = self.drawn_molecule(active) else { return };
        let segments: Vec<(usize, usize)> = structure.measurements.iter().flat_map(|m| m.kind.segments()).collect();
        let color = self.measurement_style.line_color;
        let mut arcs = Vec::new();
        for m in &structure.measurements {
            if let Some(arc) = self.measurement_arc(active, &molecule, m.kind) {
                // Thin and solid; a dihedral of 0 has no arc, only a spoke
                // from the central bond's middle, dashed like the lines.
                arcs.extend(apost3dview_render::build_path_instances(&arc.points, color, false, ARC_THICKNESS));
                if arc.points.is_empty() {
                    arcs.extend(apost3dview_render::build_path_instances(&[arc.center, arc.ends[0]], color, true, 1.0));
                }
            }
        }
        self.with_resources(|resources| resources.update_measurements(&self.render_state.device, &molecule, &segments, &arcs, color));
    }

    /// Turns the arcs of angles and dihedrals on or off — for tests.
    pub fn set_measurement_arcs(&mut self, arcs: bool) {
        self.measurement_style.arcs = arcs;
        self.rebuild_measurements();
    }

    /// The arc marking a measurement's angle or dihedral, when arcs are on:
    /// an angle's just outside its middle atom (and within its shorter
    /// bond), a dihedral's around the middle of its central bond.
    pub(crate) fn measurement_arc(&self, index: usize, molecule: &apost3dview_core::Molecule, kind: apost3dview_core::MeasurementKind) -> Option<apost3dview_core::MeasurementArc> {
        use apost3dview_core::MeasurementKind;
        if !self.measurement_style.arcs {
            return None;
        }
        let structure = self.structures.get(index)?;
        let sizes = self.drawn_sizes(structure);
        let p = |i: usize| molecule.positions[i];
        let radius = match kind {
            MeasurementKind::Distance(..) => return None,
            MeasurementKind::Angle(a, v, b) => {
                let shorter = p(a).distance(p(v)).min(p(b).distance(p(v)));
                // Angles at the same atom nest: each one after the first a
                // little farther out, so their arcs don't run together.
                let nested = structure.measurements.iter().filter(|m| matches!(m.kind, MeasurementKind::Angle(_, w, _) if w == v)).position(|m| m.kind == kind).unwrap_or(0);
                (sizes.radius(v) + 0.25).max(0.35 * shorter).min(0.7 * shorter) * (1.0 + 0.35 * nested as f32)
            }
            MeasurementKind::Dihedral(_, b, c, _) => (0.4 * p(b).distance(p(c))).max(0.45),
        };
        apost3dview_core::measurement_arc(molecule, kind, radius)
    }

    pub(crate) fn show_warning(&mut self, message: impl Into<String>) {
        self.push_toast(message.into(), Color32::from_rgb(196, 60, 40), WARNING_TOAST_DURATION);
    }

    pub(crate) fn show_status(&mut self, message: impl Into<String>) {
        self.push_toast(message.into(), Color32::from_rgb(45, 130, 80), STATUS_TOAST_DURATION);
    }

    fn push_toast(&mut self, text: String, color: Color32, duration: Duration) {
        self.toasts.retain(|t| t.text != text);
        self.toasts.push(Toast { text, color, shown_at: Instant::now(), duration });
        if self.toasts.len() > MAX_TOASTS {
            self.toasts.remove(0);
        }
    }

    /// Texts of the messages currently up — for tests.
    pub fn toast_texts(&self) -> Vec<String> {
        self.toasts.iter().map(|t| t.text.clone()).collect()
    }

    /// Takes down every message at once, as if their time were up — for
    /// tests (the guide's pictures are taken without them).
    pub fn clear_toasts(&mut self) {
        self.toasts.clear();
    }

    /// Turns the view about the screen's axes (radians), as dragging would
    /// — for tests and the guide's pictures.
    pub fn turn_view(&mut self, yaw: f32, pitch: f32) {
        self.camera.orbit(yaw, pitch);
    }

    /// Turns the view to `orientation` (a quaternion, x y z w: screen
    /// right, up and toward the viewer are its X, Y and Z), keeping what
    /// it looks at and from how far — for the guide's pictures, which set
    /// an orientation computed from the atoms.
    pub fn set_view_orientation(&mut self, orientation: [f32; 4]) {
        self.camera.orientation = glam::Quat::from_array(orientation).normalize();
    }

    /// Moves the camera closer (`factor` below 1) or farther, as zooming
    /// would — for tests and the guide's pictures.
    pub fn zoom_view(&mut self, factor: f32) {
        self.camera.distance *= factor;
    }

    /// Moves what the view looks at by `right` and `up` angstrom along the
    /// screen, as panning would, so the molecule moves the other way — for
    /// pictures with a window beside the molecule.
    pub fn pan_view(&mut self, right: f32, up: f32) {
        self.camera.pan(right, up);
    }

    /// Names of the open structures, in list order — for tests.
    pub fn structure_labels(&self) -> Vec<String> {
        self.structures.iter().map(|s| s.label.clone()).collect()
    }

    /// The active structure's selected atoms (0-based, in click order) —
    /// for tests.
    pub fn selected_atoms(&self) -> Vec<usize> {
        self.active_structure.and_then(|i| self.structures.get(i)).map(|s| s.selected_atoms.clone()).unwrap_or_default()
    }

    /// Selects these atoms (0-based, in this order), as clicks would —
    /// for tests.
    pub fn select_atoms(&mut self, atoms: &[usize]) {
        if let Some(structure) = self.active_structure.and_then(|i| self.structures.get_mut(i)) {
            structure.selected_atoms = atoms.to_vec();
            structure.selected_bonds.clear();
        }
        self.rebuild_highlights();
    }

    pub(crate) fn clear_selection(&mut self) {
        if let Some(active) = self.active_structure {
            self.structures[active].selected_atoms.clear();
            self.structures[active].selected_bonds.clear();
        }
        self.rebuild_highlights();
    }

    /// Switches the active structure, with the view `view_for` gives it:
    /// unchanged for the same geometry (the same molecule opened from two
    /// files), the same orientation and zoom with "Keep the view", the
    /// view it was left with, or else framed on it (opened files can be
    /// wildly different sizes and positions). The structure left keeps
    /// its view for when it comes back. Surfaces not extracted yet are
    /// extracted on the next frame (see `update_surfaces`).
    pub(crate) fn set_active(&mut self, index: usize) {
        let camera = self.view_for(index);
        if let Some(previous) = self.active_structure.and_then(|p| self.structures.get_mut(p)) {
            previous.view = Some(self.camera);
        }
        self.active_structure = Some(index);
        self.camera = camera;
        self.rebuild_geometry();
        self.rebuild_highlights();
        self.rebuild_measurements();
        self.rebuild_isosurface();
    }

    /// The material to actually render with — identical to the Appearance
    /// panel's own `material` unless ambient occlusion is on, in which
    /// case it's dampened (reduced reflectance and light intensity, raised
    /// ambient floor). AO reads as a much stronger, more "sculpted" effect
    /// against flatter shading — a strong specular highlight competes with
    /// and dilutes the occlusion darkening, the same reason Speck's own
    /// atoms run zero lighting at all and let AO + outline do the whole
    /// job. Eased twice now from the old Blinn-Phong version of this (was
    /// diffuse ×0.4, specular ×0.05): GGX's own low-reflectance dielectric
    /// default is already far more grounded than Blinn-Phong's hot
    /// specular=0.45 default was, so it doesn't need nearly as much
    /// suppression — and the first (×0.6/×0.65) pass turned out to still
    /// be a bit heavy-handed, leaving atoms/bonds reading flatter than the
    /// isosurface sitting right next to them once *that* got a properly
    /// defined GGX highlight (2026-08-29 hands-on pass). Shared by the
    /// live view and export so what you see while tuning the AO sliders
    /// is what you actually get — `self.material` itself (the Appearance
    /// panel's own live value) is never touched.
    pub(crate) fn ao_render_material(&self) -> Material {
        if !self.ao_enabled {
            return self.material;
        }
        Material {
            ambient: (self.material.ambient + 0.15).min(0.75),
            reflectance: self.material.reflectance * 0.8,
            light_intensity: self.material.light_intensity * 0.8,
            ..self.material
        }
    }

    /// Same idea as `ao_render_material`, for the isosurface's own
    /// (entirely separate) material — a real gap found by hands-on
    /// testing (2026-08-29): unlike the atom/bond material, the
    /// isosurface's was never dampened when AO turns on at all, so it
    /// could read as noticeably shinier than the (deliberately dampened)
    /// atoms/bonds sitting right next to it. Same dampening factors as
    /// `ao_render_material` for consistency between the two materials.
    pub(crate) fn ao_render_isosurface_material(&self) -> IsosurfaceMaterial {
        if !self.ao_enabled {
            return self.isosurface_material;
        }
        let m = self.isosurface_material.material;
        IsosurfaceMaterial { material: [(m[0] + 0.15).min(0.75), m[1], m[2] * 0.8, m[3] * 0.8], fresnel: self.isosurface_material.fresnel }
    }

    pub(crate) fn show_splash(&self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, Color32::WHITE);

        let logo_size = self.logo_texture.size_vec2();
        let max_width = (rect.width() * 0.4).min(logo_size.x);
        let scale = max_width / logo_size.x;
        let display_size = logo_size * scale;

        let logo_rect = egui::Rect::from_center_size(rect.center(), display_size);
        ui.painter().image(
            self.logo_texture.id(),
            logo_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );

        ui.ctx().request_repaint_after(Duration::from_millis(50));
    }

    /// Closes structure `index`. The next one (or the previous, when it was
    /// the last) becomes active if the closed one was.
    pub(crate) fn close_structure(&mut self, index: usize) {
        if index >= self.structures.len() {
            return;
        }
        // Kept aside: undoing the close brings it back.
        let closed = self.structures.remove(index);
        self.forget_change_reference(closed.uid);
        self.history.park(closed);
        self.forget_structure_panels(index);
        match self.active_structure {
            Some(active) if active == index => {
                self.active_structure = None;
                if !self.structures.is_empty() {
                    self.set_active(index.min(self.structures.len() - 1));
                }
            }
            Some(active) if active > index => self.active_structure = Some(active - 1),
            _ => {}
        }
    }

    /// The bar along the bottom: what is open and selected, how to move
    /// around, and auto-spin — always in view, so none of it has to be
    /// looked up in a window.
    fn show_status_bar(&mut self, ui: &mut egui::Ui) {
        // In Build mode the bar is blue and starts with "Building:", with
        // the view's blue frame (`paint_build_frame`).
        let building = self.building();
        let mut panel = egui::Panel::bottom("status_bar");
        if building {
            panel = panel.frame(egui::Frame::side_top_panel(ui.style()).fill(crate::windows::build::BUILD_BLUE));
        }
        let response = panel.show(ui, |ui| {
            if building {
                ui.visuals_mut().override_text_color = Some(Color32::from_rgb(240, 246, 252));
            }
            ui.horizontal(|ui| {
                if let Some(structure) = self.active_structure.and_then(|i| self.structures.get(i)) {
                    let n = structure.molecule.atomic_numbers.len();
                    let name = if building { format!("Building: {}", structure.label) } else { structure.label.clone() };
                    ui.label(RichText::new(name).strong());
                    if let Some(drag) = self.build.drag.as_ref().filter(|d| !d.text.is_empty()) {
                        ui.separator();
                        ui.label(RichText::new(&drag.text).strong());
                    } else if let Some(text) = self.symmetrize_status().filter(|_| building) {
                        ui.separator();
                        ui.label(RichText::new(text).strong());
                    } else if let Some(plan) = self.build.add.plan.as_ref().filter(|p| building && !p.text.is_empty()) {
                        ui.separator();
                        ui.label(RichText::new(&plan.text).strong());
                        ui.label(RichText::new("Esc: Select").weak());
                    }
                    ui.label(RichText::new(format!("{n} atom{}", if n == 1 { "" } else { "s" })).weak());
                    let selected = structure.selected_atoms.len() + structure.selected_bonds.len();
                    if selected > 0 {
                        ui.separator();
                        let names: Vec<String> =
                            structure.selected_atoms.iter().map(|&i| crate::names::atom_name(&structure.molecule.atomic_numbers, i)).collect();
                        let mut text = format!("Selected: {}", if names.len() > 6 { format!("{} atoms", names.len()) } else { names.join(", ") });
                        if !structure.selected_bonds.is_empty() {
                            text.push_str(&format!(" + {} bond(s)", structure.selected_bonds.len()));
                        }
                        ui.label(text);
                        ui.label(RichText::new("(Esc clears)").weak());
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::DragValue::new(&mut self.auto_spin_speed).range(0.05..=3.0).speed(0.01).max_decimals(2).suffix(" rad/s"))
                        .on_hover_text("Auto-spin speed");
                    ui.toggle_value(&mut self.auto_spin, "Spin (Space)")
                        .on_hover_text("Turn continuously, in the direction of the last arrow key(s) pressed");
                    ui.separator();
                    ui.label(RichText::new("Drag: rotate  \u{b7}  Shift+drag: pan  \u{b7}  Scroll/pinch: zoom  \u{b7}  Click: select").small().weak());
                });
            });
        });
        self.window_column.bottom = response.response.rect.top();
    }

    pub(crate) fn show_toolbar(&mut self, ui: &mut egui::Ui) {
        let mut open_request: Option<Option<FileKind>> = None;
        let mut recent_request: Option<PathBuf> = None;
        let mut clear_recent = false;
        let mut save_request: Option<bool> = None;
        let response = egui::Panel::top("toolbar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                ui.label(egui::RichText::new("APOST-3Dview").strong());
                ui.separator();
                ui.menu_button("Open", |ui| {
                    if ui.button("All supported files...").on_hover_text("Shortcut: Cmd/Ctrl+O. Files can also be dragged onto the window.").clicked() {
                        open_request = Some(None);
                    }
                    ui.separator();
                    for kind in FileKind::ALL {
                        if ui.button(format!("{}...", kind.label())).clicked() {
                            open_request = Some(Some(kind));
                        }
                    }
                    ui.separator();
                    ui.menu_button("Recent", |ui| {
                        if self.recent.paths.is_empty() {
                            ui.label(egui::RichText::new("No recent files").weak());
                        }
                        for path in &self.recent.paths {
                            let name = crate::util::file_display_name(path);
                            if ui.button(name).on_hover_text(path.display().to_string()).clicked() {
                                recent_request = Some(path.clone());
                            }
                        }
                        if !self.recent.paths.is_empty() {
                            ui.separator();
                            if ui.button("Clear recent files").clicked() {
                                clear_recent = true;
                            }
                        }
                    });
                });
                ui.add_enabled_ui(!self.structures.is_empty(), |ui| {
                    ui.menu_button("Save", |ui| {
                        let save = ui.button("Save session").on_hover_text("Shortcut: Cmd/Ctrl+S. Everything open, how it is shown, and the camera, to reopen later");
                        if save.clicked() {
                            save_request = Some(false);
                        }
                        if ui.button("Save session as...").clicked() {
                            save_request = Some(true);
                        }
                    });
                });
                ui.separator();
                // A click closes an open window, and opens a closed one
                // expanded.
                for window in ToolWindow::TOOLBAR {
                    if (window == ToolWindow::Build && !self.features.building) || (window == ToolWindow::Frames && !self.features.frames) {
                        continue;
                    }
                    let open = self.window_open(window);
                    if ui.selectable_label(open, window.title()).clicked() {
                        if open {
                            self.set_window_open(window, false);
                        } else {
                            self.open_window(window);
                        }
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.selectable_label(self.show_about, "About").clicked() {
                        self.show_about = !self.show_about;
                    }
                    if ui.selectable_label(self.show_cite, "Cite").on_hover_text("How to cite APOST-3Dview, with BibTeX").clicked() {
                        self.show_cite = !self.show_cite;
                    }
                    if self.windows_out_of_column() && ui.button("Arrange windows").on_hover_text("Put the windows you moved back in the column on the right").clicked() {
                        self.arrange_windows();
                    }
                });
            });
        });
        self.window_column.top = response.response.rect.bottom();
        if let Some(kind) = open_request {
            self.open_dialog(kind);
        }
        if let Some(path) = recent_request {
            self.open_recent(&path);
        }
        if clear_recent {
            self.recent.clear();
        }
        if let Some(ask_for_name) = save_request {
            self.save_session(ask_for_name);
        }
    }

    /// Draws the messages currently up, stacked over the top of the window,
    /// and drops the expired ones.
    fn show_toasts(&mut self, ctx: &egui::Context) {
        self.toasts.retain(|t| t.shown_at.elapsed() < t.duration);
        if self.toasts.is_empty() {
            return;
        }
        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(egui::Align2::CENTER_TOP, [0.0, 40.0])
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width((screen.width() - 40.0).min(560.0));
                for toast in &self.toasts {
                    egui::Frame::popup(ui.style()).fill(toast.color).show(ui, |ui| {
                        ui.label(egui::RichText::new(&toast.text).color(Color32::WHITE).strong());
                    });
                    ui.add_space(4.0);
                }
            });
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    /// "APOST-3Dview - name.a3dview" while a session is open.
    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match self.session_path.as_ref().and_then(|p| p.file_name()) {
            Some(name) => format!("APOST-3Dview - {}", name.to_string_lossy()),
            None => "APOST-3Dview".to_string(),
        };
        if title != self.shown_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.shown_title = title;
        }
    }

    /// Files dragged over the window: a hint while they hover, opened when
    /// dropped.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.open_paths(dropped);
        }
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop_hint")));
            let rect = ctx.content_rect();
            painter.rect_filled(rect, 0.0, Color32::from_black_alpha(140));
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Drop to open", egui::FontId::proportional(28.0), Color32::WHITE);
        }
    }

    pub(crate) fn show_empty_state(&self, ui: &egui::Ui, rect: egui::Rect) {
        let logo_size = self.logo_texture.size_vec2();
        let max_width = (rect.width() * 0.22).min(logo_size.x);
        let scale = max_width / logo_size.x;
        let display_size = logo_size * scale;

        let logo_rect = egui::Rect::from_center_size(rect.center() - egui::vec2(0.0, 16.0), display_size);
        ui.painter().image(
            self.logo_texture.id(),
            logo_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::from_white_alpha(220),
        );

        ui.painter().text(
            egui::pos2(rect.center().x, logo_rect.bottom() + 28.0),
            egui::Align2::CENTER_CENTER,
            "Drag files here, or use Open in the toolbar (.fchk, .molden, .xyz, .cube, .apost.json)",
            egui::FontId::proportional(15.0),
            Color32::from_gray(130),
        );
    }
}
impl eframe::App for App {
    /// Window sizes and states are not kept between launches: see
    /// `with_options`.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        static FIRST_FRAME: std::sync::Once = std::sync::Once::new();
        FIRST_FRAME.call_once(|| log::info!("first frame"));
        // Always the dark theme, whatever the system's setting (egui would
        // follow it): the look every window and color was designed in.
        // Checked every frame, so nothing set later can switch it back.
        if ui.ctx().options(|o| o.theme_preference) != egui::ThemePreference::Dark {
            ui.ctx().set_theme(egui::Theme::Dark);
        }
        if self.splash {
            let dismissed = ui.input(|i| i.pointer.any_click());
            if self.start_time.elapsed() < SPLASH_DURATION && !dismissed {
                self.show_splash(ui);
                return;
            }
            self.splash = false;
        }
        if !self.pending_files.is_empty() {
            let files = std::mem::take(&mut self.pending_files);
            self.open_paths(files);
        }

        let ctx = ui.ctx().clone();
        if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O))) {
            self.open_dialog(None);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S))) {
            self.save_session(false);
        }
        self.update_title(&ctx);
        self.handle_dropped_files(&ctx);
        self.handle_history_keys(&ctx);
        self.update_areas(&ctx);

        self.expand_requested_windows(&ctx);
        self.show_toolbar(ui);
        self.show_status_bar(ui);
        self.show_frames_bar(ui);
        self.plan_window_column(&ctx);
        self.show_windows(&ctx);

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| self.show_viewport(ui));
        self.show_toasts(&ctx);
        self.record_history(&ctx);
    }
}
