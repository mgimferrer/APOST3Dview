//! Sessions (`.a3dview` files): a figure setup saved to reopen later and
//! get the same picture — which files were open, what was hidden, created
//! or measured, which surfaces were shown and how, the camera and the
//! look of the scene.
//!
//! A session refers to its files rather than containing them, with paths
//! relative to the session file (so moving the whole folder keeps it
//! working; the absolute path is kept as a fallback). Generated orbitals
//! are stored as a recipe and computed again on opening. Atom numbers are
//! 1-based, as everywhere in the app, since the file is meant to be
//! readable.
//!
//! On opening, nothing is applied silently to something that changed: a
//! missing file is skipped, and a file whose atoms differ from those
//! recorded keeps its surfaces but not its per-atom settings (hidden
//! atoms, bonds, measurements); both are reported.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use apost3dview_core::{Bond, LengthUnit, MeasurementKind};
use apost3dview_render::{AoSettings, BondVisualStyle, ColorScale, DofSettings, IsosurfaceMaterial, Material, MoleculeStyleSettings};
use egui::Color32;
use glam::{Quat, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::app::App;

mod apost;
mod build;
mod figure;
mod frames;
mod surfaces;

use figure::FigureState;
use frames::FramesState;
use surfaces::SurfaceState;
use crate::isosurfaces::OrbitalColors;
use crate::results_view::ResultsView;
use crate::state::{AtomLabelMode, Measurement};
use crate::util::find_bond_between;

pub(crate) const SESSION_EXTENSION: &str = "a3dview";
const SESSION_FORMAT: &str = "apost3dview-session";
/// The newest session version this APOST-3Dview reads. Raised when a change
/// means an older APOST-3Dview can't read the file: 2 = edited structures
/// written into the session (`[structures.edited]`), and changes from
/// another calculation (`change_from`, surfaces of kind `density-change`),
/// which an older one would show as plain values. A session without them is
/// still written as version 1, readable by every release.
const SESSION_VERSION: u32 = 2;

#[derive(Serialize, Deserialize)]
struct SessionFile {
    format: String,
    version: u32,
    /// The APOST-3Dview version that wrote the file, for information.
    #[serde(default)]
    written_by: String,
    /// Position in `structures` (0-based) of the structure on screen.
    active_structure: Option<usize>,
    view: ViewState,
    appearance: AppearanceState,
    /// Fixed color ranges, by quantity id (empty: all automatic).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    color_ranges: BTreeMap<String, ColorScale>,
    #[serde(default)]
    structures: Vec<StructureState>,
    /// The Export window's figure: panels, captions, layout (sessions
    /// before panels have none, and get the defaults).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    figure: Option<FigureState>,
}

/// A camera: what it looks at, from how far, turned how.
#[derive(Serialize, Deserialize, Clone, Copy)]
struct CameraState {
    target: [f32; 3],
    distance: f32,
    /// Quaternion, x y z w.
    orientation: [f32; 4],
}

impl CameraState {
    fn of(camera: &apost3dview_render::OrbitCamera) -> Self {
        Self { target: camera.target.to_array(), distance: camera.distance, orientation: camera.orientation.to_array() }
    }

    /// `base` (field of view, clipping) turned and placed as saved.
    fn apply(&self, base: &apost3dview_render::OrbitCamera) -> apost3dview_render::OrbitCamera {
        let mut camera = *base;
        camera.target = Vec3::from_array(self.target);
        camera.distance = self.distance;
        // Kept exactly as saved (re-normalizing would shift it by a
        // rounding error and the picture by a pixel); only a damaged value
        // is fixed.
        let orientation = Quat::from_array(self.orientation);
        camera.orientation = if orientation.is_normalized() { orientation } else { orientation.normalize() };
        camera
    }
}

#[derive(Serialize, Deserialize)]
struct ViewState {
    camera_target: [f32; 3],
    camera_distance: f32,
    /// Quaternion, x y z w.
    camera_orientation: [f32; 4],
    /// Screen direction of auto-spin and of the GIF turn.
    spin_direction: [f32; 2],
    spin_speed: f32,
    /// "Keep the view when switching structures".
    #[serde(default)]
    keep_view: bool,
    /// Sessions saved before the choice existed were seen in perspective,
    /// and reopen that way.
    #[serde(default)]
    projection: Projection,
}

/// Appearance > Projection.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
enum Projection {
    Orthographic,
    #[default]
    Perspective,
}

#[derive(Serialize, Deserialize)]
struct AppearanceState {
    ambient_occlusion: bool,
    depth_of_field: bool,
    atom_labels: AtomLabelMode,
    atom_label_size: f32,
    atom_label_color: [u8; 4],
    distance_unit: LengthUnit,
    measurement_font_size: f32,
    measurement_decimals: usize,
    measurement_bold: bool,
    measurement_text_color: [u8; 4],
    measurement_line_color: [f32; 3],
    /// Measure window > Arcs. Absent in sessions saved before 2026-12-18,
    /// which were made without arcs and reopen so.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    measurement_arcs: bool,
    /// Atom and bond size, light, background (see `Material`).
    material: Material,
    ao_settings: AoSettings,
    dof_settings: DofSettings,
    surface_material: IsosurfaceMaterial,
    /// Appearance > Orbital colors, for surfaces drawn after reopening
    /// (each saved surface keeps its own colors). Absent in sessions saved
    /// before 2026-10-27: the default pair.
    #[serde(default)]
    orbital_colors: OrbitalColors,
    /// Molecule window > Style and its sizes. Absent in sessions saved
    /// before 2026-10-28: ball and stick.
    #[serde(default)]
    molecule_style: MoleculeStyleSettings,
}

#[derive(Serialize, Deserialize)]
struct StructureState {
    /// Relative to the session file's folder.
    file: String,
    /// Where the file was when the session was saved; tried when the
    /// relative path doesn't lead to it. Optional: a session shared with
    /// its files (a data deposit) needs only the relative paths.
    #[serde(default)]
    file_absolute: String,
    /// The atoms the settings below refer to, to notice a changed file.
    atomic_numbers: Vec<u32>,
    /// Size and SHA-256 of `file` when the session was saved (sessions
    /// saved before 2026-10-26 have none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file_fingerprint: Option<Fingerprint>,
    /// The APOST-3D results file opened for this structure (relative, then
    /// absolute), when it is not `file` itself: a `.fchk` is opened
    /// without its results, which are loaded on request (2026-10-19).
    /// Sessions saved before have none, and attach the results found next
    /// to the `.fchk` when they recorded a results view, as they did then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    results: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    results_absolute: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    results_fingerprint: Option<Fingerprint>,
    /// What the APOST-3D results show on the molecule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    results_view: Option<ResultsView>,
    /// The values are shown as their change from this structure (its
    /// position in the session, 1-based).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    change_from: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    selected_surface: Option<usize>,
    #[serde(default)]
    hidden_atoms: Vec<usize>,
    #[serde(default)]
    added_bonds: Vec<[usize; 2]>,
    #[serde(default)]
    hidden_bonds: Vec<[usize; 2]>,
    #[serde(default)]
    dashed_bonds: Vec<[usize; 2]>,
    #[serde(default)]
    measurements: Vec<MeasurementState>,
    #[serde(default)]
    surfaces: Vec<SurfaceState>,
    /// The view this structure was left with, when it isn't the active one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    view: Option<CameraState>,
    /// Aligned onto another structure on selected atoms.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    alignment: Option<AlignmentState>,
    /// Which geometry of a multi-frame .xyz file this structure is
    /// (1-based), when its frames were opened as separate structures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frame_of_file: Option<usize>,
    /// The frames of a multi-frame .xyz file: where they were and how they
    /// play (2026-11-24; absent before).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frames: Option<FramesState>,
    /// A structure made in the Build window: its name, the file it was
    /// made from (then `file` too), and, until it is saved as a file, its
    /// atoms written here (the session is then version 2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    edited: Option<build::EditedState>,
    /// Bonds whose order is known, for a structure opened from a file
    /// (1-based atoms and the order: "1", "2", "3", "aromatic"); a copy
    /// written into the session keeps them with its bonds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bond_orders: Vec<BondOrderState>,
}

#[derive(Serialize, Deserialize)]
struct BondOrderState {
    atoms: [usize; 2],
    order: String,
}

/// Where an aligned structure's coordinates sit in the shared frame
/// (`shared = rotation * own + translation`), and what it was aligned onto.
#[derive(Serialize, Deserialize)]
struct AlignmentState {
    /// Quaternion, x y z w.
    rotation: [f32; 4],
    translation: [f32; 3],
    onto: String,
    atoms: usize,
    rmsd: f64,
}

#[derive(Serialize, Deserialize)]
struct MeasurementState {
    atoms: Vec<usize>,
    label_offset: [f32; 2],
}

/// Developer check for changes that must not alter sessions: with this
/// variable set to a folder, every session saved, and the state just after
/// a session is opened, is written there as text, one file per distinct
/// text (named by its SHA-256). Run the tests before and after a change and
/// compare the two folders' file names (BUILDING.md, "Checking that
/// sessions don't change").
pub const SESSION_DUMP_VAR: &str = "APOST3DVIEW_SESSION_DUMP";

/// Writes `text` to the dump folder (see `SESSION_DUMP_VAR`), without what
/// differs from run to run: absolute paths, and the test runner's process
/// id and temporary folder in the paths.
/// One line of a session, as a picture carries it (`depth`: folders
/// between the picture and the disk's root): every `..._absolute` path
/// emptied, a full path or a relative one through the root cut to the
/// file's name. TOML writes strings in double quotes, or in single quotes
/// when they hold backslashes (Windows paths).
fn picture_line(line: &str, depth: usize) -> String {
    let Some((key, value)) = line.split_once(" = ") else { return line.to_string() };
    if !(value.starts_with('"') || value.starts_with('\'')) {
        return line.to_string();
    }
    if key.trim_end().ends_with("absolute") {
        return format!("{key} = \"\"");
    }
    if let Some(name) = full_path(value) {
        return format!("{key} = {}", toml::Value::String(name));
    }
    let Ok(table) = toml::from_str::<toml::Table>(&format!("v = {value}")) else { return line.to_string() };
    let Some(relative) = table.get("v").and_then(|v| v.as_str()) else { return line.to_string() };
    let up = Path::new(relative).components().take_while(|c| matches!(c, std::path::Component::ParentDir)).count();
    if relative.starts_with("../") && up >= depth {
        let name = relative.rsplit(['/', '\\']).next().unwrap_or_default().to_string();
        return format!("{key} = {}", toml::Value::String(name));
    }
    line.to_string()
}

/// If a TOML string value (`"..."`, as written) is a full path, on any
/// system (`/Users/...`, `C:\\...`, `\\\\?\\D:\\...`), the file's name.
fn full_path(value: &str) -> Option<String> {
    let text: String = toml::from_str::<toml::Table>(&format!("v = {value}")).ok()?.get("v")?.as_str()?.to_string();
    let bytes = text.as_bytes();
    let drive = bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/');
    let absolute = text.starts_with('/') || text.starts_with('\\') || drive;
    absolute.then(|| text.rsplit(['/', '\\']).next().unwrap_or_default().to_string())
}

/// The iTXt keyword under which an exported PNG carries its session.
pub(crate) const PICTURE_SESSION_KEY: &str = "apost3dview-session";

/// The session a PNG carries, if any.
fn picture_session(path: &Path) -> Result<Option<String>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let decoder = png::Decoder::new(std::io::BufReader::new(file));
    let reader = decoder.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    for chunk in &info.utf8_text {
        if chunk.keyword == PICTURE_SESSION_KEY {
            let mut chunk = chunk.clone();
            chunk.decompress_text().map_err(|e| e.to_string())?;
            return chunk.get_text().map(Some).map_err(|e| e.to_string());
        }
    }
    Ok(None)
}

fn dump_session_text(kind: &str, text: &str) {
    use sha2::{Digest, Sha256};
    let Some(dir) = std::env::var_os(SESSION_DUMP_VAR) else { return };
    let temp = std::env::temp_dir();
    let temp = temp.to_string_lossy();
    let temp = temp.trim_end_matches(['/', '\\']);
    let pid = std::process::id();
    let mut normalized = format!("# {kind}\n");
    for line in text.lines() {
        if line.split('=').next().is_some_and(|key| key.trim_end().ends_with("_absolute")) {
            continue;
        }
        let line = line.replace(temp, "TMP").replace(&format!("-{pid}/"), "-PID/").replace(&format!("-{pid}\\"), "-PID\\").replace(&format!("-{pid}\""), "-PID\"");
        normalized.push_str(&line);
        normalized.push('\n');
    }
    let name: String = Sha256::digest(normalized.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect();
    let dir = PathBuf::from(dir);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(format!("{kind}-{name}.toml")), normalized);
}

fn color_to_array(color: Color32) -> [u8; 4] {
    color.to_array()
}

fn color_from_array(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_premultiplied(c[0], c[1], c[2], c[3])
}

/// `path` relative to `base` when both are on the same root, else `path`
/// itself — written with `/`, so a session saved on one system reads on
/// another.
fn relative_path(base: &Path, path: &Path) -> String {
    let base = base.canonicalize().unwrap_or_else(|_| base.to_path_buf());
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let base_parts: Vec<Component> = base.components().collect();
    let path_parts: Vec<Component> = path.components().collect();
    if base_parts.first() != path_parts.first() {
        return path.to_string_lossy().into_owned();
    }
    let common = base_parts.iter().zip(&path_parts).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".to_string(); base_parts.len() - common];
    parts.extend(path_parts[common..].iter().map(|c| c.as_os_str().to_string_lossy().into_owned()));
    parts.join("/")
}

/// The file a session refers to: relative to the session first, then
/// where it was when saved.
fn resolve(base: &Path, relative: &str, absolute: &str) -> Option<PathBuf> {
    let from_session = base.join(relative);
    if from_session.is_file() {
        return Some(from_session);
    }
    let original = PathBuf::from(absolute);
    original.is_file().then_some(original)
}

/// What a file held when a session was saved: its size and SHA-256, so
/// that reopening the session notices a file that changed (rerun, edited,
/// replaced) even when its atoms are the same.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Fingerprint {
    size: u64,
    sha256: String,
}

/// The fingerprint of `path`, cached by size and modification time: a large
/// `.fchk` is read once, not at every export that saves its session.
fn fingerprint(path: &Path) -> Option<Fingerprint> {
    use sha2::Digest;
    use std::collections::HashMap;
    use std::io::Read;
    use std::sync::{Mutex, OnceLock};
    use std::time::SystemTime;
    /// Path -> (size, modification time, SHA-256).
    type Cache = Mutex<HashMap<PathBuf, (u64, SystemTime, String)>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let meta = std::fs::metadata(path).ok()?;
    let (size, modified) = (meta.len(), meta.modified().ok()?);
    let cache = CACHE.get_or_init(Default::default);
    if let Some((s, m, hash)) = cache.lock().ok()?.get(path)
        && *s == size
        && *m == modified
    {
        return Some(Fingerprint { size, sha256: hash.clone() });
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = sha2::Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer).ok()?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let sha256: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    cache.lock().ok()?.insert(path.to_path_buf(), (size, modified, sha256.clone()));
    Some(Fingerprint { size, sha256 })
}

/// Notes a file that differs from the one the session was saved with.
fn check_fingerprint(path: &Path, saved: Option<&Fingerprint>, problems: &mut Vec<String>) {
    if let Some(saved) = saved
        && fingerprint(path).as_ref() != Some(saved)
    {
        problems.push(format!("{} is not the file this session was saved with (its contents changed)", crate::util::file_display_name(path)));
    }
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
}

fn atom_pair(molecule: &apost3dview_core::Molecule, bond: usize) -> [usize; 2] {
    let b = &molecule.bonds[bond];
    [b.atom_a + 1, b.atom_b + 1]
}

impl App {
    /// The current setup as a session whose paths are relative to `base`.
    fn session_state(&self, base: &Path) -> SessionFile {
        let mut structures: Vec<StructureState> = self
            .structures
            .iter()
            .filter_map(|structure| {
                let inline = build::written_inline(structure);
                // A molecule built from nothing has no file: its atoms are in
                // the session.
                let empty = PathBuf::new();
                let path = match build::session_file(structure) {
                    Some(path) => path,
                    None if inline => &empty,
                    None => return None,
                };
                let molecule = &structure.molecule;
                let bonds_with = |style: BondVisualStyle| {
                    structure.bond_styles.iter().enumerate().filter(|(_, s)| **s == style).map(|(i, _)| atom_pair(molecule, i)).collect::<Vec<_>>()
                };
                let surfaces = surfaces::saved_surfaces(structure, base);
                let mut hidden_atoms: Vec<usize> = structure.hidden_atoms.iter().map(|&i| i + 1).collect();
                hidden_atoms.sort_unstable();
                let mut hidden_bonds: Vec<[usize; 2]> = structure.hidden_bonds.iter().map(|&i| atom_pair(molecule, i)).collect();
                hidden_bonds.sort_unstable();
                let results = apost::saved_results(structure, path, base);
                Some(StructureState {
                    file: if path.as_os_str().is_empty() { String::new() } else { relative_path(base, path) },
                    file_absolute: path.to_string_lossy().into_owned(),
                    atomic_numbers: molecule.atomic_numbers.clone(),
                    file_fingerprint: if inline { None } else { fingerprint(path) },
                    results: results.results,
                    results_absolute: results.results_absolute,
                    results_fingerprint: results.results_fingerprint,
                    results_view: results.results_view,
                    change_from: None,
                    selected_surface: structure.surfaces.selected,
                    hidden_atoms,
                    added_bonds: (structure.perceived_bonds..molecule.bonds.len()).map(|i| atom_pair(molecule, i)).collect(),
                    hidden_bonds,
                    dashed_bonds: bonds_with(BondVisualStyle::TransitionState),
                    measurements: structure
                        .measurements
                        .iter()
                        .map(|m| MeasurementState { atoms: m.kind.atoms().iter().map(|a| a + 1).collect(), label_offset: [m.label_offset.x, m.label_offset.y] })
                        .collect(),
                    surfaces,
                    view: structure.view.as_ref().map(CameraState::of),
                    alignment: structure.placement.as_ref().map(|p| AlignmentState {
                        rotation: p.rotation.to_array(),
                        translation: p.translation.to_array(),
                        onto: p.onto.clone(),
                        atoms: p.atoms,
                        rmsd: p.rmsd,
                    }),
                    frame_of_file: structure.file_frame.map(|k| k + 1),
                    frames: structure.frames.as_ref().map(frames::saved_frames),
                    edited: build::saved_edited(structure, base),
                    bond_orders: if inline {
                        Vec::new()
                    } else {
                        molecule.bonds.iter().filter_map(|b| Some(BondOrderState { atoms: [b.atom_a + 1, b.atom_b + 1], order: b.order?.name().to_string() })).collect()
                    },
                })
            })
            .collect();
        // Structures are saved only when they come from a file: their
        // positions in the session, for the panels.
        let positions: Vec<Option<usize>> = self
            .structures
            .iter()
            .scan(0, |next, s| {
                Some((build::session_file(s).is_some() || build::written_inline(s)).then(|| {
                    *next += 1;
                    *next
                }))
            })
            .collect();
        let figure = self.saved_figure(&positions);
        // Which structure a change is from, by position too.
        for (structure, position) in self.structures.iter().zip(&positions) {
            let from = structure.apost.results.as_ref().and_then(|a| a.view.as_ref()).and_then(|v| v.change_from);
            if let (Some(uid), Some(position)) = (from, position) {
                structures[position - 1].change_from = self.structures.iter().position(|s| s.uid == uid).and_then(|i| positions[i]);
            }
        }
        let has_changes = structures.iter().any(|s| s.change_from.is_some() || s.surfaces.iter().any(|x| matches!(x.origin, surfaces::SurfaceOrigin::DensityChange { .. })));

        let camera = &self.camera;
        SessionFile {
            format: SESSION_FORMAT.to_string(),
            version: if has_changes || self.structures.iter().any(build::written_inline) { 2 } else { 1 },
            written_by: format!("APOST-3Dview {}", env!("CARGO_PKG_VERSION")),
            active_structure: self.active_structure,
            view: ViewState {
                camera_target: camera.target.to_array(),
                camera_distance: camera.distance,
                camera_orientation: camera.orientation.to_array(),
                spin_direction: self.spin_direction.to_array(),
                spin_speed: self.auto_spin_speed,
                keep_view: self.keep_view,
                projection: if self.camera.orthographic { Projection::Orthographic } else { Projection::Perspective },
            },
            appearance: AppearanceState {
                ambient_occlusion: self.ao_enabled,
                depth_of_field: self.dof_enabled,
                atom_labels: self.atom_label_mode,
                atom_label_size: self.atom_label_style.relative_size,
                atom_label_color: color_to_array(self.atom_label_style.text_color),
                distance_unit: self.coordinate_unit,
                measurement_font_size: self.measurement_style.font_size,
                measurement_decimals: self.measurement_style.decimal_places,
                measurement_bold: self.measurement_style.bold,
                measurement_text_color: color_to_array(self.measurement_style.text_color),
                measurement_line_color: self.measurement_style.line_color,
                measurement_arcs: self.measurement_style.arcs,
                material: self.material,
                ao_settings: self.ao_settings,
                dof_settings: self.dof_settings,
                surface_material: self.isosurface_material,
                orbital_colors: self.orbital_colors,
                molecule_style: self.molecule_style,
            },
            color_ranges: self.apost.color_ranges.clone(),
            structures,
            figure: Some(figure),
        }
    }

    /// Writes the current setup to `path`. Doesn't change which session is
    /// "the" open one (see `save_session`), so it also serves to save a
    /// copy next to an exported image.
    pub fn save_session_to(&self, path: &Path) -> Result<(), String> {
        let base = path.parent().unwrap_or(Path::new("."));
        let text = toml::to_string_pretty(&self.session_state(base)).map_err(|err| err.to_string())?;
        dump_session_text("saved", &text);
        let header = "# APOST-3Dview session: open it with APOST-3Dview (Open, drag and drop, or the command line).\n\n";
        std::fs::write(path, format!("{header}{text}")).map_err(|err| err.to_string())
    }

    /// Save session (to the open one) or Save session as (always asks).
    pub(crate) fn save_session(&mut self, ask_for_name: bool) {
        if self.structures.is_empty() {
            self.show_warning("Nothing to save: open a structure first.");
            return;
        }
        let path = match (&self.session_path, ask_for_name) {
            (Some(path), false) => path.clone(),
            _ => {
                let stem = self
                    .active_structure
                    .and_then(|i| self.structures[i].source_path.as_ref())
                    .and_then(|p| p.file_stem())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "session".to_string());
                let mut dialog = rfd::FileDialog::new().add_filter("APOST-3Dview session", &[SESSION_EXTENSION]).set_file_name(format!("{stem}.{SESSION_EXTENSION}"));
                if let Some(dir) = self.session_path.as_ref().and_then(|p| p.parent()) {
                    dialog = dialog.set_directory(dir);
                }
                let Some(path) = dialog.save_file() else { return };
                path
            }
        };
        match self.save_session_to(&path) {
            Ok(()) => {
                self.recent.add(&path);
                self.show_status(format!("Session saved as {}", crate::util::file_display_name(&path)));
                self.session_path = Some(path);
            }
            Err(err) => self.show_warning(format!("Could not save the session: {err}")),
        }
    }

    /// Replaces everything open with the session in `path`.
    pub(crate) fn open_session(&mut self, path: &Path) {
        let name = crate::util::file_display_name(path);
        match std::fs::read_to_string(path) {
            Ok(text) => self.open_session_text(&text, path.parent().unwrap_or(Path::new(".")), &name, Some(path)),
            Err(err) => self.show_warning(format!("Could not open the session {name}: {err}")),
        }
    }

    /// A picture exported by APOST-3Dview: reopens the session it carries
    /// (its files found relative to the picture).
    pub(crate) fn open_picture(&mut self, path: &Path) {
        let name = crate::util::file_display_name(path);
        match picture_session(path) {
            Ok(Some(text)) => self.open_session_text(&text, path.parent().unwrap_or(Path::new(".")), &name, None),
            Ok(None) => self.show_warning(format!("{name} has no APOST-3Dview session in it: only pictures exported by APOST-3Dview (with Also save the session) carry one.")),
            Err(err) => self.show_warning(format!("Could not read the picture {name}: {err}")),
        }
    }

    /// The session for a picture saved at `picture`: files named relative
    /// to the picture's folder only (the full paths left out, since
    /// pictures are sent to others), checksums kept.
    pub(crate) fn session_text_for_picture(&self, picture: &Path) -> Option<String> {
        let folder = picture.parent().unwrap_or(Path::new("."));
        let state = self.session_state(folder);
        let text = toml::to_string_pretty(&state).ok()?;
        // How many folders lie between the picture and the disk's root: a
        // relative path climbing that far goes through the root, so it
        // spells out the full path (with the user's name in it).
        let depth = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf()).components().filter(|c| matches!(c, std::path::Component::Normal(_))).count();
        Some(
            text.lines()
                .map(|line| picture_line(line, depth))
                .collect::<Vec<_>>()
                .join("\n")
                + "\n",
        )
    }

    /// Opens a session from its text: `base` is the folder its files are
    /// named relative to, `file` the session file (None for a picture's,
    /// which Save doesn't write back to).
    fn open_session_text(&mut self, text: &str, base: &Path, name: &str, file: Option<&Path>) {
        let session: SessionFile = match toml::from_str(text).map_err(|e| e.to_string()) {
            Ok(session) => session,
            Err(err) => {
                self.show_warning(format!("Could not open the session {name}: {err}"));
                return;
            }
        };
        if session.format != SESSION_FORMAT {
            self.show_warning(format!("{name} is not an APOST-3Dview session."));
            return;
        }
        if session.version > SESSION_VERSION {
            self.show_warning(format!("{name} was saved by a newer APOST-3Dview ({}). Please update APOST-3Dview to open it.", session.written_by));
            return;
        }

        self.structures.clear();
        self.active_structure = None;
        // A session is a fresh start: its own history.
        self.history.clear();
        self.apply_appearance(&session.appearance);
        self.apost.color_ranges = session.color_ranges.clone();

        let base = base.to_path_buf();
        let mut problems: Vec<String> = Vec::new();
        // Frames are made when a file opens: switched on first.
        if session.structures.iter().any(|s| s.frames.is_some()) {
            self.require_frames();
        }
        // Position in the session -> index of the structure opened for it.
        let mut opened: BTreeMap<usize, usize> = BTreeMap::new();
        for (position, state) in session.structures.iter().enumerate() {
            if let Some(edited) = state.edited.as_ref().filter(|e| e.is_inline()) {
                if let Some(index) = self.restore_edited_copy(state, edited, &base, &mut problems) {
                    opened.insert(position, index);
                    self.restore_structure(index, state, &base, &mut problems);
                }
                continue;
            }
            let Some(file) = resolve(&base, &state.file, &state.file_absolute) else {
                problems.push(format!("{} was not found", file_name(&state.file)));
                continue;
            };
            check_fingerprint(&file, state.file_fingerprint.as_ref(), &mut problems);
            let Some(index) = self.open_structure_file(&file, state.frame_of_file.and_then(|k| k.checked_sub(1))) else {
                problems.push(format!("{} could not be opened", file_name(&state.file)));
                continue;
            };
            opened.insert(position, index);
            self.reopen_results(index, state, &base, &mut problems);
            self.restore_structure(index, state, &base, &mut problems);
            if let Some(edited) = &state.edited {
                self.mark_saved_copy(index, edited, &base);
            }
        }
        if session.structures.iter().any(|s| s.edited.is_some()) {
            self.require_building();
        }

        let active = session.active_structure.and_then(|p| opened.get(&p).copied()).or_else(|| opened.values().next().copied());
        if let Some(active) = active {
            self.set_active(active);
        }
        let view = &session.view;
        let saved = CameraState { target: view.camera_target, distance: view.camera_distance, orientation: view.camera_orientation };
        self.camera = saved.apply(&self.camera);
        self.camera.orthographic = view.projection == Projection::Orthographic;
        self.keep_view = view.keep_view;
        for (position, state) in session.structures.iter().enumerate() {
            let Some(&index) = opened.get(&position) else { continue };
            if let Some(camera) = &state.view {
                self.structures[index].view = Some(camera.apply(&self.camera));
            }
            self.structures[index].placement = state.alignment.as_ref().map(|a| crate::alignment::Placement {
                // Kept exactly as saved, like the camera's orientation.
                rotation: Some(Quat::from_array(a.rotation)).filter(|q| q.is_normalized()).unwrap_or_else(|| Quat::from_array(a.rotation).normalize()),
                translation: Vec3::from_array(a.translation),
                onto: a.onto.clone(),
                atoms: a.atoms,
                rmsd: a.rmsd,
            });
        }
        if let Some(active) = self.active_structure {
            self.camera.world_up = crate::alignment::up_in(crate::alignment::motion(self.structures[active].placement.as_ref()));
        }
        for (position, state) in session.structures.iter().enumerate() {
            let (Some(&index), Some(from)) = (opened.get(&position), state.change_from) else { continue };
            let reference = from.checked_sub(1).and_then(|p| opened.get(&p)).map(|&i| self.structures[i].uid);
            match (reference, self.structures[index].apost.results.as_mut().and_then(|a| a.view.as_mut())) {
                (Some(uid), Some(view)) => view.change_from = Some(uid),
                (None, Some(view)) => {
                    // Its own values would pass for the change: show nothing.
                    view.visible = false;
                    problems.push(format!("the calculation {} was compared with is not open, so the change is not shown", self.structures[index].label));
                }
                _ => {}
            }
        }
        self.update_changes();
        self.restore_figure(session.figure.as_ref(), &opened);
        self.spin_direction = Vec2::from_array(view.spin_direction).normalize_or(Vec2::X);
        self.auto_spin_speed = view.spin_speed;
        self.rebuild_measurements();
        self.rebuild_isosurface();

        self.session_path = file.map(Path::to_path_buf);
        if std::env::var_os(SESSION_DUMP_VAR).is_some()
            && let Ok(text) = toml::to_string_pretty(&self.session_state(&base))
        {
            dump_session_text("reopened", &text);
        }
        if problems.is_empty() {
            self.show_status(if file.is_some() { format!("Session {name} opened") } else { format!("The session of {name} opened") });
        } else {
            self.show_warning(format!("Session {name} opened, but: {}.", problems.join("; ")));
        }
    }

    fn apply_appearance(&mut self, a: &AppearanceState) {
        self.ao_enabled = a.ambient_occlusion;
        self.dof_enabled = a.depth_of_field;
        self.atom_label_mode = a.atom_labels;
        self.atom_label_style.relative_size = a.atom_label_size;
        self.atom_label_style.text_color = color_from_array(a.atom_label_color);
        self.coordinate_unit = a.distance_unit;
        self.measurement_style.font_size = a.measurement_font_size;
        self.measurement_style.decimal_places = a.measurement_decimals;
        self.measurement_style.bold = a.measurement_bold;
        self.measurement_style.text_color = color_from_array(a.measurement_text_color);
        self.measurement_style.line_color = a.measurement_line_color;
        self.measurement_style.arcs = a.measurement_arcs;
        self.material = a.material;
        self.ao_settings = a.ao_settings;
        self.dof_settings = a.dof_settings;
        self.isosurface_material = a.surface_material;
        self.set_orbital_colors(a.orbital_colors);
        self.molecule_style = a.molecule_style;
    }

    /// Puts a reopened structure back as the session recorded it.
    fn restore_structure(&mut self, index: usize, state: &StructureState, base: &Path, problems: &mut Vec<String>) {
        let name = file_name(&state.file);
        let same_atoms = self.structures[index].molecule.atomic_numbers == state.atomic_numbers;
        if !same_atoms {
            problems.push(format!("{name} has changed since the session was saved, so its hidden atoms, bonds and measurements were not restored"));
        }

        let surfaces = self.restore_surfaces(index, &state.surfaces, base, &name, problems);
        let structure = &mut self.structures[index];
        structure.surfaces.list = surfaces;
        structure.surfaces.selected = state.selected_surface.filter(|&i| i < structure.surfaces.list.len());
        apost::restore_results_view(structure, state);
        if !same_atoms {
            return;
        }

        let n_atoms = structure.molecule.atomic_numbers.len();
        let valid = |atoms: &[usize]| atoms.iter().all(|&a| a >= 1 && a <= n_atoms);
        for &[a, b] in state.added_bonds.iter().filter(|p| valid(&p[..])) {
            if find_bond_between(&structure.molecule, a - 1, b - 1).is_none() {
                structure.molecule.bonds.push(Bond::new(a - 1, b - 1));
                structure.bond_styles.push(BondVisualStyle::Single);
            }
        }
        for saved in state.bond_orders.iter().filter(|o| valid(&o.atoms[..])) {
            if let Some(bond) = find_bond_between(&structure.molecule, saved.atoms[0] - 1, saved.atoms[1] - 1) {
                structure.molecule.bonds[bond].order = apost3dview_core::BondOrder::from_name(&saved.order);
            }
        }
        for &[a, b] in state.dashed_bonds.iter().filter(|p| valid(&p[..])) {
            if let Some(bond) = find_bond_between(&structure.molecule, a - 1, b - 1) {
                structure.bond_styles[bond] = BondVisualStyle::TransitionState;
            }
        }
        for &[a, b] in state.hidden_bonds.iter().filter(|p| valid(&p[..])) {
            if let Some(bond) = find_bond_between(&structure.molecule, a - 1, b - 1) {
                structure.hidden_bonds.insert(bond);
            }
        }
        structure.hidden_atoms.extend(state.hidden_atoms.iter().filter(|&&a| a >= 1 && a <= n_atoms).map(|a| a - 1));
        if let Some(saved) = &state.frames {
            self.restore_frames(index, saved);
        }
        let structure = &mut self.structures[index];
        for m in state.measurements.iter().filter(|m| valid(&m.atoms)) {
            let atoms: Vec<usize> = m.atoms.iter().map(|a| a - 1).collect();
            if let Some(kind) = MeasurementKind::from_picks(&atoms) {
                structure.measurements.push(Measurement { kind, label_offset: egui::vec2(m.label_offset[0], m.label_offset[1]) });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{full_path, relative_path};

    #[test]
    fn full_paths_of_any_system_are_recognized() {
        assert_eq!(full_path("\"/Users/someone/job.fchk\"").as_deref(), Some("job.fchk"));
        assert_eq!(full_path("'C:\\Users\\someone\\job.fchk'").as_deref(), Some("job.fchk"));
        assert_eq!(full_path("\"D:\\\\a\\\\job.fchk\"").as_deref(), Some("job.fchk"));
        assert_eq!(full_path("'\\\\?\\D:\\a\\job.fchk'").as_deref(), Some("job.fchk"));
        assert_eq!(full_path("\"../data/job.fchk\"").as_deref(), None);
        assert_eq!(full_path("\"job.fchk\"").as_deref(), None);
    }

    #[test]
    fn a_picture_keeps_no_full_path_on_any_system() {
        use super::picture_line;
        // As TOML writes them on Windows (single quotes around backslashes)
        // and on macOS and Linux.
        assert_eq!(picture_line("file = '\\\\?\\D:\\a\\APOST3Dview\\H2O.fchk'", 5), "file = \"H2O.fchk\"");
        assert_eq!(picture_line("file_absolute = '\\\\?\\D:\\a\\H2O.fchk'", 5), "file_absolute = \"\"");
        assert_eq!(picture_line("file = \"/Users/someone/H2O.fchk\"", 5), "file = \"H2O.fchk\"");
        assert_eq!(picture_line("results_absolute = \"/Users/someone/H2O.apost.json\"", 5), "results_absolute = \"\"");
        assert_eq!(picture_line("file = \"../../../../../Users/someone/H2O.fchk\"", 5), "file = \"H2O.fchk\"");
        assert_eq!(picture_line("file = \"../../validation/H2O.fchk\"", 5), "file = \"../../validation/H2O.fchk\"");
        assert_eq!(picture_line("isovalue = 0.04", 5), "isovalue = 0.04");
        assert_eq!(picture_line("label = \"HOMO\"", 5), "label = \"HOMO\"");
    }
    use std::path::Path;

    #[test]
    fn relative_paths() {
        assert_eq!(relative_path(Path::new("/a/b"), Path::new("/a/b/c.fchk")), "c.fchk");
        assert_eq!(relative_path(Path::new("/a/b"), Path::new("/a/d/c.fchk")), "../d/c.fchk");
        assert_eq!(relative_path(Path::new("/a/b/e"), Path::new("/a/c.fchk")), "../../c.fchk");
    }
}
