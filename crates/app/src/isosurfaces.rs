//! Isosurfaces as layers of a structure: every `.cube` opened for a
//! molecule and every orbital generated from its wavefunction is one
//! `Surface` in that structure's list, shown or hidden on its own, so
//! several are composed into one picture just by showing them together.
//!
//! Area: Surfaces (see `areas.rs`).

use std::path::PathBuf;

use apost3dview_core::{extract_isosurface, refine_grid, IsosurfaceMesh, ScalarGrid};
use apost3dview_render::{push_isosurface_vertices, IsosurfaceVertex};
use egui::Color32;

use crate::app::App;
use crate::orbitals::OrbitalChoice;
use glam::Vec3;
use serde::{Deserialize, Serialize};
use crate::util::color32_to_rgb;

/// Isovalue is a fixed constant rather than derived from each grid's own
/// data (an earlier approach: 25% of the grid's max |value|) — Martí's
/// explicit preference after tuning it live against the real EFFAO test
/// cubes, simpler and more predictable than a per-file heuristic.
pub(crate) const DEFAULT_ISOSURFACE_ISOVALUE: f32 = 0.075;
/// Fully opaque by default — tried translucent (0.5, then 0.75) first,
/// but a real hands-on check (2026-08-29) came back preferring solid
/// lobes, and Martí confirmed it once translucency was drawn correctly
/// (2026-10-17); the Translucent checkbox and the opacity slider are
/// there for anyone who wants to see through them.
pub(crate) const DEFAULT_ISOSURFACE_OPACITY: f32 = 1.0;
/// What the Translucent checkbox sets for an orbital or a cube: enough to
/// see the atoms inside and the lobes behind, while the lobes keep their
/// shape (chosen from comparison renders, 2026-10-17).
pub(crate) const TRANSLUCENT_ORBITAL_OPACITY: f32 = 0.5;
/// The total density's default, and what its Translucent checkbox sets: it
/// wraps every atom, so it stays lighter than an orbital — at 0.35 its
/// shape reads clearly while the atoms keep their colors; from 0.45 up
/// everything inside takes a blue cast (comparison renders of water and
/// the Bi complex, 2026-10-17).
pub(crate) const TRANSLUCENT_DENSITY_OPACITY: f32 = 0.35;

/// How a surface is drawn: everything about it except its data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SurfaceSettings {
    pub(crate) isovalue: f32,
    /// 1x/2x/3x — see `apost3dview_core::refine_grid`.
    pub(crate) refinement: usize,
    /// Show the negative lobe (at -isovalue) too.
    pub(crate) both_signs: bool,
    pub(crate) positive_color: Color32,
    pub(crate) negative_color: Color32,
    /// 1.0 = opaque (the default), lower = translucent.
    pub(crate) opacity: f32,
    /// For an analysis orbital (EFO, OSLO): colored by its fragment(s)
    /// instead of the positive/negative colors. Off by default: orbitals
    /// keep the usual blue/red signs.
    pub(crate) by_fragment: bool,
    /// A total density of the whole molecule colored by the molecular
    /// electrostatic potential on it (red negative, blue positive), the
    /// range +/- `potential_range` au, or automatic (`None`).
    pub(crate) potential: bool,
    pub(crate) potential_range: Option<f32>,
}

/// Appearance > Orbital colors: the pair new orbitals, cubes and the spin
/// density are drawn in (positive, negative). Each pair was measured as the
/// renderer draws it, after lighting and tone mapping (2026-10-27): the
/// two lobes stay apart, also under simulated protanopia, deuteranopia and
/// tritanopia (Machado et al. 2009), and each lobe stays apart from the
/// CPK colors of H, C, N, O, F, S, Cl, Fe and Br (CIEDE2000, smaller of
/// the ambient-occlusion on and off pictures).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OrbitalColors {
    /// Deep azure and crimson, chosen from comparison renders (2026-10-22):
    /// still blue and red, but deeper and slightly shifted in hue so a lobe
    /// on an N (CPK #3050F8) or O (#FF0D0D) atom doesn't merge with it
    /// (CIEDE2000 12.8 from N and 21.8 from O as typed, was 3.4 and 7.8).
    /// Brighter hue shifts turn cyan and pink after tone mapping. Rendered:
    /// 9.7 from N, 7.2 from Br (the trade-off accepted then); lobes 43
    /// apart, 38 or more under the simulations.
    #[default]
    BlueRed,
    /// Okabe-Ito blue (a palette made for color-vision deficiency) with an
    /// amber: Okabe-Ito's own orange turns gold after tone mapping (11.6
    /// from S) and its vermillion lands on Fe (3.6); any orange sits between
    /// Fe and S, and this amber is near the middle. Rendered: 17.3 from N
    /// and S, 19.3 from Fe; lobes 53 apart, 48 or more under the simulations.
    BlueAmber,
    /// Teal with the same amber: farthest from N and O (35, 37). Rendered:
    /// 17.3 from S, 19.3 from Fe; lobes 42 apart, 34 or more under the
    /// simulations.
    TealAmber,
}

impl OrbitalColors {
    pub(crate) const ALL: [OrbitalColors; 3] = [OrbitalColors::BlueRed, OrbitalColors::BlueAmber, OrbitalColors::TealAmber];

    /// (positive, negative).
    pub(crate) fn colors(self) -> (Color32, Color32) {
        match self {
            OrbitalColors::BlueRed => (Color32::from_rgb(20, 95, 170), Color32::from_rgb(175, 25, 60)),
            OrbitalColors::BlueAmber => (Color32::from_rgb(0, 114, 178), Color32::from_rgb(220, 140, 30)),
            OrbitalColors::TealAmber => (Color32::from_rgb(0, 120, 120), Color32::from_rgb(220, 140, 30)),
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            OrbitalColors::BlueRed => "Blue and red",
            OrbitalColors::BlueAmber => "Blue and amber",
            OrbitalColors::TealAmber => "Teal and amber",
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            OrbitalColors::BlueRed => "Deep azure and crimson, the default",
            OrbitalColors::BlueAmber => "Okabe-Ito blue, from a palette made for color-vision deficiency, with amber",
            OrbitalColors::TealAmber => "Teal and amber, the farthest from the colors of N and O atoms",
        }
    }

    /// The default settings of a new orbital or cube in this pair.
    pub(crate) fn surface_settings(self) -> SurfaceSettings {
        SurfaceSettings::default().in_colors(self)
    }
}

impl Default for SurfaceSettings {
    fn default() -> Self {
        Self {
            isovalue: DEFAULT_ISOSURFACE_ISOVALUE,
            refinement: 1,
            both_signs: true,
            positive_color: OrbitalColors::BlueRed.colors().0,
            negative_color: OrbitalColors::BlueRed.colors().1,
            opacity: DEFAULT_ISOSURFACE_OPACITY,
            by_fragment: false,
            potential: false,
            potential_range: None,
        }
    }
}

impl SurfaceSettings {
    /// These settings with `pair`'s positive and negative colors.
    pub(crate) fn in_colors(self, pair: OrbitalColors) -> Self {
        let (positive_color, negative_color) = pair.colors();
        Self { positive_color, negative_color, ..self }
    }
}

/// The settings that change the extracted mesh itself (the others only
/// change how an existing mesh is colored).
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ExtractionKey {
    isovalue: f32,
    refinement: usize,
    both_signs: bool,
}

/// Where a surface's grid came from — what a session records to recreate
/// it: the file for an opened cube, the recipe for a generated orbital
/// (recomputed on reopening, rather than storing the grid itself).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SurfaceSource {
    Cube(PathBuf),
    Orbital {
        choice: OrbitalChoice,
        spacing_bohr: f64,
        padding_bohr: f64,
        /// The analysis set ("eos", "geos", "oslo") for an EFO or OSLO;
        /// `None` for the SCF orbitals.
        set: Option<String>,
        /// An EFO drawn times its fragment's atomic weight (`apost3dview_core
        /// ::atomic_weights`), not as stored in the orbital file.
        weighted: bool,
    },
    /// The electron density (or, `spin`, the spin density) of the
    /// structure's wavefunction: from its occupied orbitals (`natural`
    /// `None`), or from the natural orbitals of the `.fchk`'s density
    /// matrix of that kind ("MP2", "SCF" for a correlated 1-RDM).
    Density { spin: bool, spacing_bohr: f64, padding_bohr: f64, natural: Option<String>, part: Option<DensityPart> },
    /// The structure's density minus that of another calculation at the
    /// same geometry (`change.rs`), read from its file `reference`; the
    /// density matrices as for `Density`.
    DensityChange { spacing_bohr: f64, padding_bohr: f64, reference: PathBuf, natural: Option<String>, reference_natural: Option<String> },
}

/// A part of the molecule whose share of the density is drawn, w_F(r)
/// rho(r), with the real-space atoms of APOST-3D's results file (TFVC,
/// Becke): a fragment, or atoms chosen by the user.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DensityPart {
    /// The atoms, 0-based.
    pub(crate) atoms: Vec<usize>,
    /// How it is named in the surface's label: "2 CH3", "O1, H2".
    pub(crate) name: String,
}

/// How a density is first drawn, chosen from comparison renders (H2O
/// triplet, BiCl3, a reduced nitroprusside): total at 0.05 e/bohr^3, light
/// blue, translucent (`TRANSLUCENT_DENSITY_OPACITY`, so the molecule shows
/// inside); spin at +/-0.01 with both signs (alpha
/// excess positive, beta excess negative, in the orbital colors `pair`),
/// opaque. Not the last-used orbital settings, whose isovalues mean nothing
/// for a density.
pub(crate) fn density_settings(spin: bool, pair: OrbitalColors) -> SurfaceSettings {
    let defaults = pair.surface_settings();
    if spin {
        SurfaceSettings { isovalue: 0.01, both_signs: true, ..defaults }
    } else {
        // 0.05 e/bohr^3 (was 0.1 until 2026-12-17, Martí): shows more of
        // each atom's cell, for a fragment's or an atom's share too.
        SurfaceSettings {
            isovalue: 0.05,
            both_signs: false,
            positive_color: Color32::from_rgb(120, 160, 210),
            opacity: TRANSLUCENT_DENSITY_OPACITY,
            ..defaults
        }
    }
}

/// How a change in density is first drawn: ±0.004 e/bohr^3, gained in the
/// positive color, lost in the negative one.
pub(crate) fn change_settings(pair: OrbitalColors) -> SurfaceSettings {
    SurfaceSettings { isovalue: 0.004, both_signs: true, ..pair.surface_settings() }
}

pub(crate) struct Surface {
    /// Stays with the surface (and its copies kept by the history).
    pub(crate) uid: u64,
    /// "H2O-HOMO.cube", "HOMO", "MO 12 (beta)", ...
    pub(crate) label: String,
    pub(crate) source: SurfaceSource,
    /// Shared with the history's copies of the surface, never changed.
    pub(crate) grid: std::sync::Arc<ScalarGrid>,
    pub(crate) visible: bool,
    pub(crate) settings: SurfaceSettings,
    /// For an analysis orbital: its fragments' atoms and colors, to color
    /// the surface by fragment (blended across space for a shared one).
    pub(crate) fragment_tint: Option<Vec<(Vec3, [f32; 3])>>,
    /// A caveat shown with the surface's settings (an EFO whose orbital in
    /// the `.fchk` is only an approximate fit).
    pub(crate) note: Option<String>,
    /// What a figure caption says beside its name (`panels.rs`), for
    /// analysis and natural orbitals.
    pub(crate) caption_facts: Option<crate::panels::CaptionFacts>,
    positive: Option<IsosurfaceMesh>,
    negative: Option<IsosurfaceMesh>,
    /// What `positive`/`negative` were extracted with; `None` before the
    /// first extraction.
    extracted_with: Option<ExtractionKey>,
    /// The surface reaches a face of its grid's box at the last
    /// extraction, so it is cut flat there.
    pub(crate) reaches_edge: bool,
    /// The electrostatic potential (au) at each corner of the positive
    /// mesh, for the extraction it was computed for.
    pub(crate) potential: Option<(ExtractionKey, std::sync::Arc<Vec<f32>>)>,
    /// A potential being computed in the background, for that extraction.
    pub(crate) potential_pending: Option<(ExtractionKey, std::sync::mpsc::Receiver<Vec<f32>>)>,
}

/// Whether a point on a face of the grid's box is beyond the isovalue:
/// the surface would be cut flat there.
fn reaches_edge(grid: &ScalarGrid, isovalue: f32, both_signs: bool) -> bool {
    let [nx, ny, nz] = grid.dims;
    let beyond = |i: usize, j: usize, k: usize| {
        let v = grid.value_at(i, j, k);
        v >= isovalue || (both_signs && -v >= isovalue)
    };
    let face = |a: usize, b: usize, at: &dyn Fn(usize, usize) -> bool| (0..a).any(|x| (0..b).any(|y| at(x, y)));
    face(ny, nz, &|j, k| beyond(0, j, k) || beyond(nx - 1, j, k))
        || face(nx, nz, &|i, k| beyond(i, 0, k) || beyond(i, ny - 1, k))
        || face(nx, ny, &|i, j| beyond(i, j, 0) || beyond(i, j, nz - 1))
}

impl Surface {
    pub(crate) fn new(label: String, grid: ScalarGrid, settings: SurfaceSettings, source: SurfaceSource) -> Self {
        Self {
            uid: crate::state::next_uid(),
            label,
            source,
            grid: std::sync::Arc::new(grid),
            visible: false,
            settings,
            fragment_tint: None,
            note: None,
            caption_facts: None,
            positive: None,
            negative: None,
            extracted_with: None,
            reaches_edge: false,
            potential: None,
            potential_pending: None,
        }
    }

    /// A copy for the history: the same surface (its grid shared, its
    /// meshes made again when it is drawn).
    pub(crate) fn history_copy(&self) -> Surface {
        Surface {
            uid: self.uid,
            label: self.label.clone(),
            source: self.source.clone(),
            grid: self.grid.clone(),
            visible: self.visible,
            settings: self.settings,
            fragment_tint: self.fragment_tint.clone(),
            note: self.note.clone(),
            caption_facts: self.caption_facts.clone(),
            positive: None,
            negative: None,
            extracted_with: None,
            reaches_edge: self.reaches_edge,
            potential: self.potential.clone(),
            potential_pending: None,
        }
    }

    /// A total density of the whole molecule: the surface the electrostatic
    /// potential can color.
    pub(crate) fn takes_potential(&self) -> bool {
        matches!(&self.source, SurfaceSource::Density { spin: false, part: None, .. })
    }

    /// The potential's colors are wanted and its values match the mesh.
    pub(crate) fn potential_values(&self) -> Option<&[f32]> {
        if !(self.settings.potential && self.takes_potential()) {
            return None;
        }
        match (&self.potential, self.extracted_with) {
            (Some((key, values)), Some(current)) if *key == current => Some(values),
            _ => None,
        }
    }

    /// The potential is wanted but not (yet) computed for the current mesh.
    pub(crate) fn needs_potential(&self) -> bool {
        self.visible && self.settings.potential && self.takes_potential() && self.extracted_with.is_some() && self.potential_values().is_none()
    }

    /// The color range of the potential: set, or automatic (the 95th
    /// percentile of its magnitude on the surface, to two significant
    /// digits).
    pub(crate) fn potential_range(&self) -> Option<f32> {
        if let Some(range) = self.settings.potential_range {
            return Some(range);
        }
        let values = self.potential_values()?;
        let mut magnitudes: Vec<f32> = values.iter().map(|v| v.abs()).collect();
        magnitudes.sort_by(f32::total_cmp);
        let p95 = *magnitudes.get(magnitudes.len() * 95 / 100)?;
        Some(round_up_two_digits(p95))
    }

    /// The unique corners of the positive mesh (bohr) and, per corner, its
    /// index among them.
    pub(crate) fn potential_points(&self) -> Option<(Vec<glam::DVec3>, Vec<usize>)> {
        let mesh = self.positive.as_ref()?;
        let mut index: std::collections::HashMap<[u32; 3], usize> = std::collections::HashMap::new();
        let mut points = Vec::new();
        let corners = mesh
            .positions
            .iter()
            .map(|p| {
                *index.entry([p.x.to_bits(), p.y.to_bits(), p.z.to_bits()]).or_insert_with(|| {
                    points.push(glam::DVec3::new(p.x as f64, p.y as f64, p.z as f64) / apost3dview_core::units::ANGSTROM_PER_BOHR);
                    points.len() - 1
                })
            })
            .collect();
        Some((points, corners))
    }

    /// The key of the mesh shown now.
    pub(crate) fn extraction(&self) -> Option<ExtractionKey> {
        self.extracted_with
    }

    /// A total or spin density, which has its own defaults
    /// (`density_settings`) rather than the orbitals' ones.
    pub(crate) fn density(&self) -> Option<bool> {
        match self.source {
            SurfaceSource::Density { spin, .. } => Some(spin),
            _ => None,
        }
    }

    /// A change in density between two calculations.
    pub(crate) fn is_density_change(&self) -> bool {
        matches!(self.source, SurfaceSource::DensityChange { .. })
    }

    /// "0.075", "±0.01": the isovalue as the surface list shows it.
    pub(crate) fn isovalue_text(&self) -> String {
        let value = format!("{:.4}", self.settings.isovalue);
        let value = value.trim_end_matches('0').trim_end_matches('.');
        if self.settings.both_signs { format!("\u{b1}{value}") } else { value.to_string() }
    }

    /// What the Default button goes back to, in the orbital colors `pair`.
    pub(crate) fn default_settings(&self, pair: OrbitalColors) -> SurfaceSettings {
        if self.is_density_change() {
            return change_settings(pair);
        }
        self.density().map_or_else(|| pair.surface_settings(), |spin| density_settings(spin, pair))
    }

    /// Drawn in the orbital colors (Appearance > Orbital colors): every
    /// surface but a total density, which has its own light blue.
    pub(crate) fn takes_orbital_colors(&self) -> bool {
        self.density() != Some(false)
    }

    /// What the Translucent checkbox sets.
    pub(crate) fn translucent_opacity(&self) -> f32 {
        if self.density().is_some() {
            TRANSLUCENT_DENSITY_OPACITY
        } else {
            TRANSLUCENT_ORBITAL_OPACITY
        }
    }

    fn extraction_key(&self) -> ExtractionKey {
        ExtractionKey { isovalue: self.settings.isovalue, refinement: self.settings.refinement, both_signs: self.settings.both_signs }
    }

    /// Shown, but its mesh doesn't match its current settings yet.
    fn needs_extraction(&self) -> bool {
        self.visible && self.extracted_with != Some(self.extraction_key())
    }

    /// Re-runs Surface Nets at the current isovalue/refinement/both-signs.
    /// The real cost here (tens of ms in a release build, more on a
    /// refined grid), so it only runs for visible surfaces whose settings
    /// changed — see `App::update_surfaces`.
    fn extract(&mut self) {
        let key = self.extraction_key();
        let refined;
        let grid = if key.refinement > 1 {
            refined = refine_grid(&self.grid, key.refinement);
            &refined
        } else {
            &self.grid
        };
        self.positive = Some(extract_isosurface(grid, key.isovalue));
        self.negative = key.both_signs.then(|| extract_isosurface(&grid.negated(), key.isovalue));
        self.extracted_with = Some(key);
        self.reaches_edge = reaches_edge(&self.grid, key.isovalue, key.both_signs);
    }

    fn push_vertices(&self, vertices: &mut Vec<IsosurfaceVertex>) {
        let s = &self.settings;
        if let (Some(values), Some(range), Some(mesh)) = (self.potential_values(), self.potential_range(), &self.positive) {
            let scale = potential_scale(range);
            for ((position, normal), &value) in mesh.positions.iter().zip(&mesh.normals).zip(values) {
                vertices.push(IsosurfaceVertex { position: position.to_array(), _padding0: 0.0, normal: normal.to_array(), _padding1: 0.0, color: scale.color(value as f64), opacity: s.opacity });
            }
            return;
        }
        if let (true, Some(tint)) = (s.by_fragment, &self.fragment_tint)
            && !tint.is_empty()
        {
            // Positive lobe in the fragment color, negative in a paler
            // tint of it: the phase stays visible, the fragment too.
            for (mesh, pale) in [(&self.positive, false), (&self.negative, true)] {
                if pale && !s.both_signs {
                    continue;
                }
                if let Some(mesh) = mesh {
                    push_tinted_vertices(vertices, mesh, tint, pale, s.opacity);
                }
            }
            return;
        }
        if let Some(mesh) = &self.positive {
            push_isosurface_vertices(vertices, mesh, color32_to_rgb(s.positive_color), s.opacity);
        }
        if s.both_signs
            && let Some(mesh) = &self.negative
        {
            push_isosurface_vertices(vertices, mesh, color32_to_rgb(s.negative_color), s.opacity);
        }
    }
}

/// Each vertex colored by the fragments near it: Gaussian weights on the
/// distance to each tint atom, so a shared orbital blends smoothly from
/// one fragment's color to the other's.
fn push_tinted_vertices(vertices: &mut Vec<IsosurfaceVertex>, mesh: &IsosurfaceMesh, tint: &[(Vec3, [f32; 3])], pale: bool, opacity: f32) {
    let single = tint.iter().all(|(_, c)| *c == tint[0].1);
    const WIDTH2: f32 = 0.8 * 0.8;
    for (position, normal) in mesh.positions.iter().zip(&mesh.normals) {
        let mut color = tint[0].1;
        if !single {
            let mut total = 0.0f32;
            let mut sum = [0.0f32; 3];
            let mut nearest = (f32::MAX, tint[0].1);
            for (atom, c) in tint {
                let d2 = position.distance_squared(*atom);
                if d2 < nearest.0 {
                    nearest = (d2, *c);
                }
                let w = (-d2 / WIDTH2).exp();
                total += w;
                for i in 0..3 {
                    sum[i] += w * c[i];
                }
            }
            color = if total > 1e-6 { sum.map(|v| v / total) } else { nearest.1 };
        }
        if pale {
            color = color.map(|v| v + (1.0 - v) * 0.55);
        }
        vertices.push(IsosurfaceVertex { position: position.to_array(), _padding0: 0.0, normal: normal.to_array(), _padding1: 0.0, color, opacity });
    }
}

impl App {
    /// Appearance > Orbital colors: orbitals, cubes and spin densities
    /// opened or generated from now on are drawn in `pair` (also after "Use
    /// for new surfaces", whose other settings are kept). Surfaces already
    /// drawn keep their colors until "Apply to drawn surfaces"
    /// (`apply_orbital_colors`).
    pub(crate) fn set_orbital_colors(&mut self, pair: OrbitalColors) {
        self.orbital_colors = pair;
        self.surfaces.defaults = self.surfaces.defaults.in_colors(pair);
    }

    /// "Apply to drawn surfaces": every surface of every structure, except
    /// total densities, in the current orbital colors. Returns how many
    /// changed.
    pub(crate) fn apply_orbital_colors(&mut self) -> usize {
        let pair = self.orbital_colors;
        let mut changed = 0;
        for surface in self.structures.iter_mut().flat_map(|s| s.surfaces.list.iter_mut()) {
            let recolored = surface.settings.in_colors(pair);
            if surface.takes_orbital_colors() && surface.settings != recolored {
                surface.settings = recolored;
                changed += 1;
            }
        }
        if changed > 0 {
            self.rebuild_isosurface();
        }
        changed
    }

    /// Whether any open structure has a surface "Apply to drawn surfaces"
    /// would recolor.
    pub(crate) fn has_surfaces_in_other_colors(&self) -> bool {
        let pair = self.orbital_colors;
        self.structures.iter().flat_map(|s| s.surfaces.list.iter()).any(|s| s.takes_orbital_colors() && s.settings != s.settings.in_colors(pair))
    }

    /// Adds surfaces to a structure and, when `show` is set, shows the
    /// first of them alone — what opening a `.cube` or generating orbitals
    /// leads to (several cubes opened at once show the first). A surface
    /// with the same label as an existing one replaces it (generating an
    /// orbital again at another accuracy updates it), keeping how it is
    /// drawn.
    pub(crate) fn add_surfaces(&mut self, structure_index: usize, new_surfaces: Vec<Surface>, show: bool) {
        let Some(structure) = self.structures.get_mut(structure_index) else { return };
        let mut first: Option<usize> = None;
        for mut surface in new_surfaces {
            let index = match structure.surfaces.list.iter().position(|s| s.label == surface.label) {
                Some(index) => {
                    surface.settings = structure.surfaces.list[index].settings;
                    structure.surfaces.list[index] = surface;
                    index
                }
                None => {
                    structure.surfaces.list.push(surface);
                    structure.surfaces.list.len() - 1
                }
            };
            first.get_or_insert(index);
        }
        if structure.surfaces.sorted {
            let first_label = first.map(|i| structure.surfaces.list[i].label.clone());
            sort_surfaces(&mut structure.surfaces);
            first = first_label.and_then(|label| structure.surfaces.list.iter().position(|s| s.label == label));
        }
        if let Some(index) = first.filter(|_| show) {
            structure.show_surface_alone(index);
        }
        if self.active_structure == Some(structure_index) {
            self.rebuild_isosurface();
        }
    }

    /// Extracts every shown surface of the active structure whose settings
    /// changed, then re-uploads. Called once per frame, so a change shows
    /// up by itself, without an "Update" button; while a value is being
    /// dragged (the isovalue field, a slider) extraction waits for the
    /// release, so it runs once per edit rather than on every frame of it.
    pub(crate) fn update_surfaces(&mut self, ctx: &egui::Context) {
        if ctx.dragged_id().is_some() {
            return;
        }
        let Some(active) = self.active_structure else { return };
        let Some(structure) = self.structures.get_mut(active) else { return };
        let mut changed = false;
        for surface in structure.surfaces.list.iter_mut().filter(|s| s.needs_extraction()) {
            surface.extract();
            changed = true;
        }
        changed |= self.update_potentials(active, false);
        if self.structures[active].surfaces.list.iter().any(|s| s.potential_pending.is_some()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if changed {
            self.rebuild_isosurface();
        }
    }

    /// The electrostatic potential on the shown total densities that ask
    /// for it: collected from finished background computations, started for
    /// meshes that lack it (in the background for large ones, unless
    /// `wait`, as for an export, which computes it at once). Whether any
    /// surface's colors changed.
    pub(crate) fn update_potentials(&mut self, index: usize, wait: bool) -> bool {
        let mut changed = false;
        let mut failure = None;
        let Some(structure) = self.structures.get_mut(index) else { return false };
        for surface in structure.surfaces.list.iter_mut() {
            let Some((key, receiver)) = &surface.potential_pending else { continue };
            let result = if wait { receiver.recv().map_err(|_| std::sync::mpsc::TryRecvError::Disconnected) } else { receiver.try_recv() };
            match result {
                Ok(values) => {
                    if surface.extraction() == Some(*key) {
                        surface.potential = Some((*key, std::sync::Arc::new(values)));
                        changed = true;
                    }
                    surface.potential_pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => surface.potential_pending = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let wanted: Vec<usize> = (0..structure.surfaces.list.len())
            .filter(|&i| {
                let s = &structure.surfaces.list[i];
                s.needs_potential() && s.potential_pending.as_ref().is_none_or(|(key, _)| s.extraction() != Some(*key))
            })
            .collect();
        for i in wanted {
            let kind = match &structure.surfaces.list[i].source {
                SurfaceSource::Density { natural, .. } => natural.clone(),
                _ => None,
            };
            let charge = match crate::orbitals::charge_distribution(structure, kind.as_deref()) {
                Ok(charge) => charge,
                Err(err) => {
                    structure.surfaces.list[i].settings.potential = false;
                    failure = Some(err);
                    continue;
                }
            };
            let surface = &mut structure.surfaces.list[i];
            let (Some((points, corners)), Some(key)) = (surface.potential_points(), surface.extraction()) else { continue };
            // Up to a few thousand points take well under a second: at once.
            if wait || points.len() < 4000 {
                let values = charge.potentials(&points);
                surface.potential = Some((key, std::sync::Arc::new(corners.iter().map(|&c| values[c] as f32).collect())));
                surface.potential_pending = None;
                changed = true;
            } else {
                let (sender, receiver) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let values = charge.potentials(&points);
                    let _ = sender.send(corners.iter().map(|&c| values[c] as f32).collect());
                });
                surface.potential_pending = Some((key, receiver));
            }
        }
        if let Some(err) = failure {
            self.show_warning(format!("The electrostatic potential could not be computed: {err}"));
        }
        changed
    }

    /// Extracts the shown surfaces of structure `index` whose meshes are
    /// out of date, at once (an export can't wait for the next frame).
    pub(crate) fn extract_shown_surfaces(&mut self, index: usize) {
        if let Some(structure) = self.structures.get_mut(index) {
            for surface in structure.surfaces.list.iter_mut().filter(|s| s.needs_extraction()) {
                surface.extract();
            }
        }
        // The potential at once (waiting for one being computed in the
        // background), and the colors it brings into the vertex buffer.
        if self.update_potentials(index, true) && self.active_structure == Some(index) {
            self.rebuild_isosurface();
        }
    }

    /// Combines the active structure's shown, already-extracted surfaces
    /// into one vertex buffer and uploads it — cheap (concatenating
    /// computed vertex data), safe to call whenever anything about how the
    /// surfaces look changes, unlike the extraction itself.
    pub(crate) fn rebuild_isosurface(&self) {
        let mut vertices: Vec<IsosurfaceVertex> = Vec::new();
        if let Some(structure) = self.active_structure.and_then(|i| self.structures.get(i)) {
            for surface in structure.surfaces.list.iter().filter(|s| s.visible) {
                surface.push_vertices(&mut vertices);
            }
        }
        let material = self.ao_render_isosurface_material();
        self.with_resources(|resources| {
            resources.update_isosurface(&self.render_state.device, &vertices);
            resources.update_isosurface_material(&self.render_state.queue, &material);
        });
    }
}

/// A point of a surface (bohr) and the electrostatic potential there (au).
pub type PotentialSample = ([f64; 3], f32);

/// Test hooks of the Surfaces area: what the tests read and set directly.
impl crate::app::App {
    /// The active structure's surfaces, with whether each is shown — for
    /// tests.
    pub fn surface_labels(&self) -> Vec<(String, bool)> {
        self.active_structure.and_then(|i| self.structures.get(i)).map(|s| s.surfaces.list.iter().map(|x| (x.label.clone(), x.visible)).collect()).unwrap_or_default()
    }

    /// The electrostatic potential on the active structure's first surface
    /// colored by it: its color range and every `step`-th vertex (bohr) with
    /// its value (au) — for tests.
    pub fn surface_potential(&self, step: usize) -> Option<(f32, Vec<PotentialSample>)> {
        let structure = self.active_structure.and_then(|i| self.structures.get(i))?;
        let surface = structure.surfaces.list.iter().find(|s| s.potential_values().is_some())?;
        let values = surface.potential_values()?;
        let (points, corners) = surface.potential_points()?;
        let samples = corners.iter().zip(values).step_by(step.max(1)).map(|(&c, &v)| (points[c].to_array(), v)).collect();
        Some((surface.potential_range()?, samples))
    }

    /// The active structure's surfaces' positive and negative colors, in
    /// list order — for tests.
    pub fn surface_colors(&self) -> Vec<([u8; 3], [u8; 3])> {
        let rgb = |c: egui::Color32| [c.r(), c.g(), c.b()];
        self.active_structure
            .and_then(|i| self.structures.get(i))
            .map(|s| s.surfaces.list.iter().map(|x| (rgb(x.settings.positive_color), rgb(x.settings.negative_color))).collect())
            .unwrap_or_default()
    }

    /// The active structure's surfaces' opacities (1 = opaque), in list
    /// order — for tests.
    pub fn surface_opacities(&self) -> Vec<f32> {
        self.active_structure.and_then(|i| self.structures.get(i)).map(|s| s.surfaces.list.iter().map(|x| x.settings.opacity).collect()).unwrap_or_default()
    }

    /// Shows exactly the active structure's surfaces named `labels`, as
    /// their tick boxes in the Surfaces window would — for tests.
    pub fn show_surfaces(&mut self, labels: &[&str]) {
        let Some(index) = self.active_structure else { return };
        for surface in &mut self.structures[index].surfaces.list {
            surface.visible = labels.contains(&surface.label.as_str());
        }
        self.extract_shown_surfaces(index);
        self.rebuild_isosurface();
    }

    /// Gives the active structure's surface `label` these positive and
    /// negative colors, as its Positive: and Negative: buttons would — for
    /// tests.
    pub fn set_surface_colors(&mut self, label: &str, positive: [u8; 3], negative: [u8; 3]) {
        let Some(index) = self.active_structure else { return };
        if let Some(surface) = self.structures[index].surfaces.list.iter_mut().find(|s| s.label == label) {
            surface.settings.positive_color = egui::Color32::from_rgb(positive[0], positive[1], positive[2]);
            surface.settings.negative_color = egui::Color32::from_rgb(negative[0], negative[1], negative[2]);
        }
        self.rebuild_isosurface();
    }

    /// Ticks exactly these orbitals (0-based) of the active structure's
    /// current analysis set — for tests.
    pub fn select_set_orbitals(&mut self, alpha: &[usize], beta: &[usize]) {
        let Some(structure) = self.active_structure.and_then(|i| self.structures.get_mut(i)) else { return };
        let Some(set) = structure.surfaces.active_orbital_set.checked_sub(1).and_then(|i| structure.apost.orbital_sets.get_mut(i)) else { return };
        set.selected_alpha = alpha.iter().copied().collect();
        set.selected_beta = beta.iter().copied().collect();
    }

    /// Whether surface `index` of the active structure is drawn in its
    /// fragment colors (rather than the positive/negative ones) — for tests.
    pub fn surface_colored_by_fragment(&self, index: usize) -> bool {
        self.active_structure
            .and_then(|i| self.structures.get(i))
            .and_then(|s| s.surfaces.list.get(index))
            .is_some_and(|x| x.settings.by_fragment && x.fragment_tint.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default pair is the one every surface was drawn in before the
    /// choice existed (2026-10-22), so pictures made before stay the same.
    #[test]
    fn the_default_orbital_colors_are_unchanged() {
        assert_eq!(OrbitalColors::default(), OrbitalColors::BlueRed);
        assert_eq!(OrbitalColors::BlueRed.colors(), (Color32::from_rgb(20, 95, 170), Color32::from_rgb(175, 25, 60)));
        assert_eq!(OrbitalColors::default().surface_settings(), SurfaceSettings::default());
        assert_eq!(density_settings(true, OrbitalColors::default()).positive_color, Color32::from_rgb(20, 95, 170));
        // The total density keeps its light blue in every pair.
        for pair in OrbitalColors::ALL {
            assert_eq!(density_settings(false, pair).positive_color, Color32::from_rgb(120, 160, 210));
        }
    }
}

/// Where a surface goes in a sorted list: densities first (total before
/// spin), then the wavefunction's orbitals, the analysis orbitals set by
/// set, and cube files, each by spin and orbital number, then by name with
/// numbers in their order ("MO 9" before "MO 10").
fn sort_key(surface: &Surface) -> (u8, String, bool, usize, Vec<NamePart>) {
    let name = natural_parts(&surface.label);
    match &surface.source {
        SurfaceSource::Density { spin, natural, .. } => (0, natural.clone().unwrap_or_default(), *spin, 0, name),
        SurfaceSource::DensityChange { natural, .. } => (0, natural.clone().unwrap_or_default(), true, 1, name),
        SurfaceSource::Orbital { choice, set: None, .. } => (1, String::new(), choice.beta, choice.mo_index, name),
        SurfaceSource::Orbital { choice, set: Some(set), .. } => (2, set.clone(), choice.beta, choice.mo_index, name),
        SurfaceSource::Cube(_) => (3, String::new(), false, 0, name),
    }
}

/// A name split into text and numbers, so numbers compare as numbers.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum NamePart {
    Number(u64),
    Text(String),
}

fn natural_parts(name: &str) -> Vec<NamePart> {
    let mut parts = Vec::new();
    let mut chars = name.chars().peekable();
    while let Some(&c) = chars.peek() {
        let digits = c.is_ascii_digit();
        let mut piece = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() != digits {
                break;
            }
            piece.push(c);
            chars.next();
        }
        parts.push(if digits { NamePart::Number(piece.parse().unwrap_or(u64::MAX)) } else { NamePart::Text(piece.to_lowercase()) });
    }
    parts
}

/// Sorts a structure's surfaces (`sort_key`), keeping the selected one
/// selected.
pub(crate) fn sort_surfaces(surfaces: &mut crate::state::StructureSurfaces) {
    let selected = surfaces.selected.and_then(|i| surfaces.list.get(i)).map(|s| s.label.clone());
    surfaces.list.sort_by_cached_key(sort_key);
    surfaces.selected = selected.and_then(|label| surfaces.list.iter().position(|s| s.label == label));
}

#[cfg(test)]
mod sort_tests {
    use super::natural_parts;

    #[test]
    fn numbers_in_names_sort_as_numbers() {
        let mut names = vec!["MO 10", "MO 9", "HOMO", "EFO 2 \u{3b1}", "MO 11"];
        names.sort_by_key(|n| natural_parts(n));
        assert_eq!(names, vec!["EFO 2 \u{3b1}", "HOMO", "MO 9", "MO 10", "MO 11"]);
    }
}

/// The electrostatic potential's colors: red negative, blue positive, from
/// -range to +range (au).
pub(crate) fn potential_scale(range: f32) -> apost3dview_render::ColorScale {
    apost3dview_render::ColorScale::Diverging { max_abs: range as f64, log: false, half: apost3dview_render::Half::Both, reversed: false }
}

/// `value` rounded up to two significant digits (0.0437 -> 0.044).
fn round_up_two_digits(value: f32) -> f32 {
    if value <= 0.0 {
        return 0.01;
    }
    let scale = 10f32.powf(value.log10().floor() - 1.0);
    (value / scale).ceil() * scale
}
