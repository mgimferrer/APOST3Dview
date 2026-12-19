//! The labels drawn over the molecule — atom names, measurements, APOST-3D
//! values — built the same way for the live view and for exports
//! (`App::scene_labels`), and placed so they never overlap
//! (`label_layout`).
//!
//! Since 2026-10-19 (item 4 of the improvement backlog) every label is
//! drawn on top, whole: a label is either shown complete or not at all,
//! never cut by a nearer atom. An atom's name or value is shown only when
//! a fair part of the atom is visible (`atom_visible_fraction`);
//! measurements always.

use apost3dview_core::{element_data, measure, MeasurementKind, Molecule};
use apost3dview_render::{
    atom_visible_fraction, glyph_scale_for_font_size, glyph_scale_for_world_size, label_extent, layout_label, line_instance, GlyphInstance, Halo, OrbitCamera,
};
use egui::{Pos2, Rect, Vec2};
use glam::Vec3;

use crate::app::App;
use crate::label_layout::{place, Request};
use crate::results_view::{label_position, LabelAnchor, FOCUS_COLOR};
use crate::state::AtomLabelMode;
use crate::util::{color32_to_rgb, format_measurement, project_to_screen};

/// SDF edge-threshold constants controlling stroke weight (see
/// `GlyphInstance::edge_bias`) — lower reads as thicker, since more of the
/// distance field counts as "inside" the glyph. Sampling the field once at
/// a shifted threshold gives a uniformly thicker, still crisply
/// antialiased stroke; the previous approach (stamping several offset
/// copies of the glyph) visibly pixelated once labels could be zoomed in
/// this close, since each copy's edge lands on a different sub-pixel and
/// their overlap dithers instead of blending.
pub(crate) const EDGE_BIAS_NORMAL: f32 = 0.5;
pub(crate) const EDGE_BIAS_BOLD: f32 = 0.38;
/// Atom labels have no weight toggle — they're always rendered noticeably
/// thicker than plain body text so a single digit reads clearly against a
/// CPK-colored sphere.
pub(crate) const EDGE_BIAS_ATOM_LABEL: f32 = 0.30;
/// APOST-3D values: a little bolder than plain text, outlined.
pub(crate) const VALUE_LABEL_EDGE: f32 = 0.40;
/// The share of an atom that must be visible for its label to show.
const MIN_VISIBLE_FRACTION: f32 = 0.3;
/// A chosen pair's value, against other values: larger, since it stands
/// alone beside its line and is the point of the picture.
const PAIR_VALUE_SIZE: f32 = 1.35;
/// The free space kept around a chosen pair's value (pixels of the live
/// view), from atoms, bonds, lines, bridges and other values.
const PAIR_VALUE_GAP: f32 = 4.0;
/// A value beside its atom or fragment is joined to it by a thin line (a
/// leader), so which value goes with which atom reads at a glance (Martí,
/// 2026-12-17): its half width and its outline's, in pixels of the live
/// view at the default value size; the free space it keeps from the
/// value's box; and how long it must be to be drawn at all.
const LEADER_HALF_WIDTH: f32 = 0.8;
const LEADER_OUTLINE: f32 = 1.0;
const LEADER_GAP: f32 = 2.0;
const LEADER_SHORTEST: f32 = 5.0;
/// The value size the leader widths above are for.
const LEADER_AT_SIZE: f32 = 34.0;

/// A leader from a value's box (`rect`) to the nearest of its targets
/// (circles on screen: an atom, or a fragment's atoms), as its two ends:
/// from just outside the box to the circle's edge. None when the box is
/// next to the circle already.
fn leader(rect: Rect, targets: &[(Pos2, f32)], gap: f32, shortest: f32) -> Option<(Pos2, Pos2)> {
    let center = rect.center();
    let &(c, r) = targets.iter().min_by(|a, b| ((a.0 - center).length() - a.1).total_cmp(&((b.0 - center).length() - b.1)))?;
    let to = c - center;
    let dir = to.normalized();
    if to.length() < 1e-3 {
        return None;
    }
    let half = rect.size() / 2.0 + Vec2::splat(gap);
    let exit = [half.x / dir.x.abs().max(1e-6), half.y / dir.y.abs().max(1e-6)].into_iter().fold(f32::INFINITY, f32::min);
    let start = center + dir * exit;
    let end = c - dir * r;
    ((end - start).dot(dir) >= shortest).then_some((start, end))
}

/// Whether the segment `a`-`b` passes through `rect` (Liang-Barsky
/// clipping): exact, so a thin line that only nicks a box's corner counts.
fn segment_hits_rect(a: Pos2, b: Pos2, rect: Rect) -> bool {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-d.x, a.x - rect.left()), (d.x, rect.right() - a.x), (-d.y, a.y - rect.top()), (d.y, rect.bottom() - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return false;
                }
                t0 = t0.max(r);
            } else {
                if r < t0 {
                    return false;
                }
                t1 = t1.min(r);
            }
        }
    }
    true
}

/// The distance from `p` to the segment `a`-`b`.
fn point_segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_sq().max(1e-9)).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

/// The distance between the segments `a`-`b` and `c`-`d` (0 when they
/// cross).
fn segments_distance(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> f32 {
    let side = |p: Pos2, q: Pos2, r: Pos2| (q - p).x * (r - p).y - (q - p).y * (r - p).x;
    let (d1, d2, d3, d4) = (side(c, d, a), side(c, d, b), side(a, b, c), side(a, b, d));
    if d1 * d2 < 0.0 && d3 * d4 < 0.0 {
        return 0.0;
    }
    [point_segment_distance(a, c, d), point_segment_distance(b, c, d), point_segment_distance(c, a, b), point_segment_distance(d, a, b)].into_iter().fold(f32::INFINITY, f32::min)
}

/// A name above a value is this much smaller than the value.
const NAME_OVER_VALUE: f32 = 0.8;
/// A value on an atom, against one on a fragment (atoms are smaller and
/// closer together).
const ATOM_VALUE_SIZE: f32 = 0.85;
/// An atom name may be this much wider than its atom before it shrinks,
/// and shrinks at most to this fraction of its size.
const NAME_WIDTH_PER_DIAMETER: f32 = 1.6;
const NAME_LEAST_SHRINK: f32 = 0.6;

/// Every label over the molecule, placed: the glyphs to draw, where each
/// measurement label landed (for dragging it), and every label's text and
/// screen box (for tests).
pub(crate) struct SceneLabels {
    pub(crate) glyphs: Vec<GlyphInstance>,
    pub(crate) measurement_hits: Vec<(usize, Rect)>,
    /// Where each chosen pair's label landed (on fragments?, its index in
    /// the chosen list), for dragging it.
    pub(crate) pair_hits: Vec<((bool, usize), Rect)>,
    /// Where each value beside its atom or fragment landed (on a fragment?,
    /// its index), and where it sits from its atom's center (pixels of the
    /// live view), for dragging it.
    pub(crate) value_hits: Vec<((bool, usize), Rect, Vec2)>,
    /// The lines from values to their atoms, on screen (for tests).
    pub(crate) leaders: Vec<(Pos2, Pos2)>,
    pub(crate) placed: Vec<(String, Rect)>,
}

/// One line of a label.
struct Line {
    text: String,
    /// World size per raster pixel (`layout_label`'s scale).
    scale: f32,
    color: [f32; 3],
    edge_bias: f32,
    halo: Halo,
}

/// A label before placement: where it is attached, its lines (top to
/// bottom), and how the placement may treat it.
struct Pending {
    anchor: Vec3,
    /// From the anchor's place on screen (pixels, y down): a
    /// measurement's default place beside its bond, plus the user's drag.
    shift: Vec2,
    lines: Vec<Line>,
    world_per_px: f32,
    order: f32,
    may_move: bool,
    required: bool,
    measurement: Option<usize>,
    chosen: Option<(bool, usize)>,
    /// A value beside its atom or fragment: the circles (on screen) its
    /// leader goes to, the nearest of them.
    leader: Option<Vec<(Pos2, f32)>>,
    /// A value beside its atom or fragment (on a fragment?, its index),
    /// and its atom's or fragment's center on screen: it can be dragged.
    value: Option<((bool, usize), Pos2)>,
}

impl App {
    /// Every label over the molecule of structure `active`, seen by
    /// `camera` in a view of `viewport` (pixels: the live viewport, or
    /// `0, 0, width, height` for an export), placed so none overlaps, as
    /// glyphs drawn on top. Also where each measurement label landed on
    /// screen, for dragging it in the live view.
    ///
    /// Text sizes (measurement and value labels, in pixels of the live
    /// view) are scaled with the view's height against the live view's, so
    /// an export of any size shows the labels as large, against the
    /// molecule, as the screen does (before, a 3250 px figure had them at
    /// screen pixels, a third of the size), the same as the legend.
    pub(crate) fn scene_labels(&self, active: usize, camera: &OrbitCamera, viewport: Rect) -> SceneLabels {
        let structure = &self.structures[active];
        let molecule = &structure.molecule;
        let aspect = viewport.width() / viewport.height().max(1.0);
        let text_scale = viewport.height() / self.last_viewport_height.max(1.0);
        let eye = camera.eye();
        let (right, up) = camera.screen_basis();
        let world_per_px = |p: Vec3| camera.world_units_per_pixel((p - eye).length(), viewport.height());
        let project = |p: Vec3| project_to_screen(camera, aspect, viewport, p);
        // An atom counts as visible when a fair part of it can be seen
        // (a hydrogen in front of a carbon's center doesn't hide it).
        let sizes = self.drawn_sizes(structure);
        let hidden_bonds = structure.drawn_hidden_bonds();
        let visible = |a: usize| atom_visible_fraction(molecule, eye, a, &sizes, &structure.hidden_atoms, &hidden_bonds) >= MIN_VISIBLE_FRACTION;
        let (ink, background) = self.label_colors();
        let mut pending: Vec<Pending> = Vec::new();

        // Measurements: beside what they measure, wherever it is.
        let measurement_color = color32_to_rgb(self.measurement_style.text_color);
        let molecule_center = project(molecule.bounding_sphere().0).unwrap_or(viewport.center());
        for (index, measurement) in structure.measurements.iter().enumerate() {
            let plain_anchor = measurement_anchor(molecule, measurement.kind);
            let wpp = world_per_px(plain_anchor);
            let px = self.measurement_style.font_size * text_scale;
            let text = format_measurement(measurement.kind, measure(molecule, measurement.kind), self.coordinate_unit, self.measurement_style.decimal_places);
            let scale = glyph_scale_for_font_size(px, wpp);
            let (width, height) = label_extent(&self.glyph_atlas, &text, scale);
            let size = Vec2::new(width, height) / wpp;
            // Clear of the bond (or the vertex atom) by a few pixels.
            let clearance = match measurement.kind {
                MeasurementKind::Angle(_, v, _) => sizes.radius(v) / wpp,
                _ => sizes.bond_radius.unwrap_or(0.0) / wpp,
            } + 4.0 * text_scale;
            // With an arc, the value goes the same way (inside the angle along
            // its bisector on screen, or beside the central bond) but past
            // the arc's middle as it is seen: an arc seen edge-on is short
            // on screen and moves it little.
            let arc = self.measurement_arc(active, molecule, measurement.kind);
            let arc_px = arc.as_ref().and_then(|a| Some((project(a.middle)? - project(a.center)?).length())).unwrap_or(0.0);
            let clearance = clearance.max(arc_px + 4.0 * text_scale);
            let anchor = plain_anchor;
            let shift = measurement_shift(measurement.kind, molecule, &project, molecule_center, size, clearance);
            // Moved away (dragged, or pushed by other labels), the value
            // keeps a thin line to what it measures: a distance's bond
            // middle, an angle's or dihedral's arc (or, without arcs, the
            // angle's atom and the dihedral's central bond).
            let p_ = |i: usize| molecule.positions[i];
            let target = match (measurement.kind, &arc) {
                (_, Some(arc)) => project(arc.middle).map(|c| (c, 2.0 * text_scale)),
                (MeasurementKind::Distance(a, b), None) | (MeasurementKind::Dihedral(_, a, b, _), None) => project((p_(a) + p_(b)) / 2.0).map(|c| (c, sizes.bond_radius.unwrap_or(0.0) / wpp)),
                (MeasurementKind::Angle(_, v, _), None) => project(p_(v)).map(|c| (c, sizes.radius(v) / wpp)),
            };
            let shift = shift + measurement.label_offset * text_scale;
            pending.push(Pending {
                anchor,
                shift,
                lines: vec![Line {
                    text,
                    scale,
                    color: measurement_color,
                    edge_bias: if self.measurement_style.bold { EDGE_BIAS_BOLD } else { EDGE_BIAS_NORMAL },
                    halo: Halo { color: background, width: 0.2 },
                }],
                world_per_px: wpp,
                order: 0.0,
                may_move: false,
                required: true,
                measurement: Some(index),
                chosen: None,
                leader: target.map(|t| vec![t]),
                value: None,
            });
        }

        // APOST-3D values, with the atom's or fragment's name above when
        // asked for; they then replace the atom names below.
        let mut values_on_atoms = false;
        let mut leader_size = LEADER_AT_SIZE;
        if let (Some(scene), Some(attachment)) = (self.results_scene(structure), structure.apost.results.as_ref())
            && let (Ok(results), Some(view)) = (&attachment.results, attachment.view.as_ref())
        {
            values_on_atoms = scene.labels.iter().any(|l| matches!(l.anchor, LabelAnchor::Atom(_)));
            leader_size = view.label_size;
            // What a chosen pair's value must stay clear of, on screen:
            // atoms (circles), bonds, pair lines and bridges (thick
            // segments), and the values placed before it.
            let gap = PAIR_VALUE_GAP * text_scale;
            let mut circles: Vec<(Pos2, f32, usize)> = Vec::new();
            let mut segments: Vec<(Pos2, Pos2, f32)> = Vec::new();
            let mut taken: Vec<Rect> = Vec::new();
            let mut placed_leaders: Vec<(Pos2, Pos2, f32)> = Vec::new();
            // The legend (bottom left, as `paint_legend` and the exports
            // draw it) is no place for a value either.
            if let Some(legend) = &scene.legend {
                let k = legend.size * text_scale;
                let title = legend.title.chars().count() as f32 * 7.5 * k;
                let wide = (24.0 * k + title.max(240.0 * k) + 12.0 * k).min(viewport.width());
                let lines = (title / (viewport.width() - 48.0 * k).max(1.0)).ceil().max(1.0);
                let tall = 52.0 * k + 20.0 * k * lines + 8.0 * k;
                taken.push(Rect::from_min_max(Pos2::new(viewport.left(), viewport.bottom() - tall), Pos2::new(viewport.left() + wide, viewport.bottom())));
                // As exports draw it (sized by the picture, not the screen).
                let [l, top, r, b] = apost3dview_render::legend_box(legend, viewport.width().round() as u32, viewport.height().round() as u32);
                taken.push(Rect::from_min_max(Pos2::new(viewport.left() + l, viewport.top() + top), Pos2::new(viewport.left() + r, viewport.top() + b)));
            }
            let beside = view.values_beside;
            if beside || scene.labels.iter().any(|l| l.chosen.is_some()) {
                for (a, &p) in molecule.positions.iter().enumerate() {
                    if !structure.hidden_atoms.contains(&a)
                        && let Some(c) = project(p)
                    {
                        circles.push((c, sizes.radius(a) / world_per_px(p), a));
                    }
                }
                let bond_radius = sizes.bond_radius.unwrap_or(0.0);
                for (b, bond) in molecule.bonds.iter().enumerate() {
                    if hidden_bonds.contains(&b) || structure.hidden_atoms.contains(&bond.atom_a) || structure.hidden_atoms.contains(&bond.atom_b) || bond_radius == 0.0 {
                        continue;
                    }
                    let (pa, pb) = (molecule.positions[bond.atom_a], molecule.positions[bond.atom_b]);
                    if let (Some(a), Some(b)) = (project(pa), project(pb)) {
                        segments.push((a, b, bond_radius / world_per_px((pa + pb) * 0.5)));
                    }
                }
                let mut path_segments = |a: usize, b: usize, on_fragments: bool, radius: f32| {
                    if let Some(path) = crate::results_view::pair_path(results, molecule, a, b, on_fragments) {
                        for w in path.windows(2) {
                            if let (Some(p), Some(q)) = (project(w[0]), project(w[1])) {
                                segments.push((p, q, radius / world_per_px((w[0] + w[1]) * 0.5)));
                            }
                        }
                    }
                };
                for line in &scene.lines {
                    path_segments(line.a, line.b, line.on_fragments, line.radius_scale * sizes.bond_radius.unwrap_or(0.16));
                }
                for bridge in &scene.bridges {
                    // The drawn envelope reaches a little beyond its radius.
                    path_segments(bridge.a, bridge.b, bridge.on_fragments, crate::results_view::BRIDGE_RADIUS + 0.25);
                    let atoms: Vec<usize> = if bridge.on_fragments {
                        [bridge.a, bridge.b].iter().filter_map(|&f| results.fragments().get(f)).flat_map(|f| f.atoms.iter().map(|a| a - 1)).collect()
                    } else {
                        vec![bridge.a, bridge.b]
                    };
                    for a in atoms {
                        if let Some(&p) = molecule.positions.get(a)
                            && let Some(c) = project(p)
                        {
                            circles.push((c, (sizes.radius_at_least_ball(a) + 0.2) / world_per_px(p), a));
                        }
                    }
                }
                // Values beside: also clear of halos and envelopes.
                if beside {
                    let mut around = |a: usize, margin: f32| {
                        if !structure.hidden_atoms.contains(&a)
                            && let Some(&p) = molecule.positions.get(a)
                            && let Some(c) = project(p)
                        {
                            circles.push((c, (sizes.radius_at_least_ball(a) + margin) / world_per_px(p), a));
                        }
                    };
                    for &(a, _) in &scene.halos {
                        around(a, crate::results_view::HALO_MARGIN);
                    }
                    for &(f, _) in &scene.envelopes {
                        for a in results.fragments().get(f).map(|f| f.atoms.clone()).unwrap_or_default() {
                            around(a - 1, crate::results_view::ENVELOPE_MARGIN);
                        }
                    }
                }
            }
            let free = |rect: Rect, taken: &[Rect], segments: &[(Pos2, Pos2, f32)]| -> bool {
                let rect = rect.expand(gap);
                let inside = viewport.shrink(4.0 * text_scale);
                if !inside.contains_rect(rect) {
                    return false;
                }
                let distance = |p: Pos2| {
                    let q = Pos2::new(p.x.clamp(rect.left(), rect.right()), p.y.clamp(rect.top(), rect.bottom()));
                    (p - q).length()
                };
                if circles.iter().any(|&(c, r, _)| distance(c) < r) {
                    return false;
                }
                !segments.iter().any(|&(a, b, r)| segment_hits_rect(a, b, rect.expand(r))) && !taken.iter().any(|t| t.intersects(rect))
            };
            // Beside their atoms, the largest values choose first.
            let mut ordered: Vec<&crate::results_view::ValueLabel> = scene.labels.iter().collect();
            if beside {
                ordered.sort_by(|a, b| b.weight.total_cmp(&a.weight));
                // Values the user dragged keep their places: placed first.
                let moved = |l: &crate::results_view::ValueLabel| match l.anchor {
                    LabelAnchor::Atom(a) => view.moved_values.contains_key(&crate::results_view::moved_value_key(false, a)),
                    LabelAnchor::Fragment(f) => view.moved_values.contains_key(&crate::results_view::moved_value_key(true, f)),
                    LabelAnchor::Pair(..) => false,
                };
                ordered.sort_by_key(|l| !moved(l));
            }
            for label in ordered {
                let mut left_out = false;
                let mut leader_targets: Option<Vec<(Pos2, f32)>> = None;
                let mut leader_segments: Vec<(Pos2, Pos2, f32)> = Vec::new();
                let mut value_target: Option<((bool, usize), Pos2)> = None;
                let on_atom = match label.anchor {
                    LabelAnchor::Atom(a) if structure.hidden_atoms.contains(&a) || !visible(a) => continue,
                    LabelAnchor::Atom(_) => true,
                    LabelAnchor::Pair(a, b, false) if [a, b].iter().any(|x| structure.hidden_atoms.contains(x)) => continue,
                    LabelAnchor::Pair(..) => false,
                    LabelAnchor::Fragment(_) => false,
                };
                let pair = matches!(label.anchor, LabelAnchor::Pair(..));
                // Beside its atom or fragment: placed from its center below.
                let position = match label.anchor {
                    LabelAnchor::Atom(a) if beside => molecule.positions.get(a).copied(),
                    LabelAnchor::Fragment(f) if beside => crate::results_view::fragment_center(results, molecule, f),
                    anchor => label_position(anchor, results, molecule, &sizes, eye),
                };
                let Some(position) = position else { continue };
                let wpp = world_per_px(position);
                let px = text_scale
                    * if on_atom {
                        view.label_size * ATOM_VALUE_SIZE
                    } else if pair {
                        view.label_size * PAIR_VALUE_SIZE
                    } else {
                        view.label_size
                    };
                let focus = label.color == FOCUS_COLOR;
                // The focus's name in ink like the others: gold text on a
                // metal's orange (or on its gold envelope) read poorly; the
                // gold envelope or halo already marks the focus.
                let color = if label.color == [0.0; 3] || focus { ink } else { label.color };
                let line = |text: String, px: f32, color: [f32; 3]| Line {
                    text,
                    scale: glyph_scale_for_font_size(px, wpp),
                    color,
                    edge_bias: VALUE_LABEL_EDGE,
                    halo: Halo { color: background, width: 0.2 },
                };
                let mut lines = Vec::new();
                if view.names && !focus && !pair {
                    let name = match label.anchor {
                        LabelAnchor::Atom(a) => self.atom_name_text(molecule, a, true),
                        LabelAnchor::Fragment(f) => results.fragments().get(f).map(|f| crate::names::fragment_name(f, &molecule.atomic_numbers)).unwrap_or_default(),
                        LabelAnchor::Pair(..) => String::new(),
                    };
                    lines.push(line(name, px * NAME_OVER_VALUE, ink));
                }
                lines.push(line(label.text.clone(), px, color));
                // A chosen pair's value beside its line, in the first spot
                // that touches nothing (atoms, bonds, lines, bridges, other
                // values): both sides of the line, nearest first, sliding
                // along it if needed; then wherever the user dragged it.
                let shift = match label.anchor {
                    LabelAnchor::Pair(i, j, on_fragments) => (|| {
                        let path = crate::results_view::pair_path(results, molecule, i, j, on_fragments)?;
                        let (pa, pb) = (project(path[0])?, project(*path.last()?)?);
                        let middle = project(position)?;
                        let size = lines.iter().fold(Vec2::ZERO, |size, l| {
                            let (w, h) = label_extent(&self.glyph_atlas, &l.text, l.scale);
                            Vec2::new(size.x.max(w / wpp), size.y + h / wpp)
                        });
                        let along = (pb - pa).normalized();
                        let mut across = if along.length() > 0.5 { Vec2::new(-along.y, along.x) } else { Vec2::Y };
                        if (middle - molecule_center).dot(across) < 0.0 {
                            across = -across;
                        }
                        let length = (pb - pa).length();
                        let half = |d: Vec2| d.x.abs() * size.x / 2.0 + d.y.abs() * size.y / 2.0;
                        let clearance = label.clearance / wpp + gap;
                        let mut first = None;
                        // Near its own line first: sliding along it (both
                        // sides) before moving away from it.
                        for extra in [0.0, 10.0, 24.0, 42.0, 65.0, 90.0] {
                            for slide in [0.0, -0.15, 0.15, -0.3, 0.3, -0.45, 0.45] {
                                for side in [across, -across] {
                                    let center = middle + along * (slide * length) + side * (half(side) + clearance + extra * text_scale);
                                    let rect = Rect::from_center_size(center, size);
                                    first.get_or_insert(center);
                                    if free(rect, &taken, &segments) {
                                        taken.push(rect);
                                        return Some(center - middle);
                                    }
                                }
                            }
                        }
                        let center = first?;
                        taken.push(Rect::from_center_size(center, size));
                        Some(center - middle)
                    })()
                    .unwrap_or(Vec2::ZERO)
                        + Vec2::new(label.offset[0], label.offset[1]) * text_scale,
                    // Beside its atom (outside its halo) or its fragment
                    // (outside the envelopes), away from the molecule's
                    // center first, turning round it, then farther out.
                    LabelAnchor::Atom(_) | LabelAnchor::Fragment(_) if beside => (|| {
                        let middle = project(position)?;
                        let size = lines.iter().fold(Vec2::ZERO, |size, l| {
                            let (w, h) = label_extent(&self.glyph_atlas, &l.text, l.scale);
                            Vec2::new(size.x.max(w / wpp), size.y + h / wpp)
                        });
                        let start = match label.anchor {
                            LabelAnchor::Atom(a) => (sizes.radius_at_least_ball(a) + crate::results_view::HALO_MARGIN) / wpp,
                            _ => 0.0,
                        };
                        let out = (middle - molecule_center).normalized();
                        let out = if out.length() > 0.5 { out } else { -Vec2::Y };
                        // Where its leader goes: the atom's edge, or the
                        // nearest edge of its fragment's envelope.
                        let own: Vec<usize> = match label.anchor {
                            LabelAnchor::Atom(a) => vec![a],
                            LabelAnchor::Fragment(f) => results.fragments().get(f).map(|f| f.atoms.iter().map(|a| a - 1).collect()).unwrap_or_default(),
                            LabelAnchor::Pair(..) => Vec::new(),
                        };
                        let targets: Vec<(Pos2, f32)> = own
                            .iter()
                            .filter(|a| !structure.hidden_atoms.contains(a))
                            .filter_map(|&a| {
                                let p = *molecule.positions.get(a)?;
                                let r = match label.anchor {
                                    LabelAnchor::Atom(_) => sizes.radius(a),
                                    _ => sizes.radius_at_least_ball(a) + crate::results_view::ENVELOPE_MARGIN,
                                };
                                Some((project(p)?, r / world_per_px(p)))
                            })
                            .collect();
                        let leader_gap = LEADER_GAP * text_scale;
                        let shortest = LEADER_SHORTEST * text_scale;
                        let leader_width = (LEADER_HALF_WIDTH + LEADER_OUTLINE) * text_scale * view.label_size / LEADER_AT_SIZE;
                        // A leader crosses no other value or leader, and,
                        // when `strict`, no other atom, bond or pair line
                        // either (it may pass through its own atom's halo
                        // or its own fragment's envelope). Its last few
                        // pixels, at its own atom, are not tested.
                        let clear_leader = |rect: Rect, taken: &[Rect], segments: &[(Pos2, Pos2, f32)], leaders: &[(Pos2, Pos2, f32)], strict: bool| -> bool {
                            let Some((start, end)) = leader(rect, &targets, leader_gap, shortest) else { return true };
                            let end = end - (end - start).normalized() * (3.0 * text_scale).min((end - start).length() * 0.5);
                            let clear_of = |lines: &[(Pos2, Pos2, f32)]| lines.iter().all(|&(a, b, r)| segments_distance(start, end, a, b) >= r + leader_width);
                            !taken.iter().any(|t| segment_hits_rect(start, end, t.expand(leader_width)))
                                && clear_of(leaders)
                                && (!strict
                                    || (!circles.iter().any(|&(c, r, owner)| !own.contains(&owner) && point_segment_distance(c, start, end) < r + leader_width) && clear_of(segments)))
                        };
                        let half = |d: Vec2| d.x.abs() * size.x / 2.0 + d.y.abs() * size.y / 2.0;
                        // An atom's value stays near its atom (or is left
                        // out, in a crowded view); a fragment's may go
                        // round the whole envelope.
                        let key = match label.anchor {
                            LabelAnchor::Fragment(f) => (true, f),
                            LabelAnchor::Atom(a) => (false, a),
                            LabelAnchor::Pair(..) => (false, usize::MAX),
                        };
                        value_target = Some((key, middle));
                        leader_targets = Some(targets.clone());
                        // Dragged by the user: where it was put, from its
                        // atom's center, whatever it covers.
                        if let Some(&[x, y]) = view.moved_values.get(&crate::results_view::moved_value_key(key.0, key.1)) {
                            let center = middle + Vec2::new(x, y) * text_scale;
                            let rect = Rect::from_center_size(center, size);
                            taken.push(rect);
                            if let Some((a, b)) = leader(rect, &targets, leader_gap, shortest) {
                                leader_segments.push((a, b, leader_width));
                            }
                            return Some(center - middle);
                        }
                        let steps = if matches!(label.anchor, LabelAnchor::Atom(_)) { 10 } else { 48 };
                        // First a place whose line crosses nothing; else one
                        // whose line crosses only atoms and bonds (so a large
                        // value in a crowded molecule is still shown, before
                        // the smaller ones take the room).
                        for strict in [true, false] {
                            for step in 0..steps {
                                let extra = step as f32 * 8.0 * text_scale;
                                for k in [0, 1, -1, 2, -2, 3, -3, 4, -4, 5, -5, 6] {
                                    let angle = k as f32 * std::f32::consts::PI / 6.0;
                                    let (sin, cos) = angle.sin_cos();
                                    let d = Vec2::new(out.x * cos - out.y * sin, out.x * sin + out.y * cos);
                                    let center = middle + d * (start + half(d) + gap + extra);
                                    let rect = Rect::from_center_size(center, size);
                                    if free(rect, &taken, &segments) && clear_leader(rect, &taken, &segments, &placed_leaders, strict) {
                                        taken.push(rect);
                                        if let Some((a, b)) = leader(rect, &targets, leader_gap, shortest) {
                                            leader_segments.push((a, b, leader_width));
                                        }
                                        return Some(center - middle);
                                    }
                                }
                            }
                        }
                        left_out = true;
                        leader_targets = None;
                        value_target = None;
                        None
                    })()
                    .unwrap_or(Vec2::ZERO),
                    _ => Vec2::ZERO,
                };
                placed_leaders.extend(leader_segments.iter().copied());
                segments.extend(leader_segments);
                if left_out {
                    continue;
                }
                pending.push(Pending {
                    anchor: position,
                    shift,
                    lines,
                    world_per_px: wpp,
                    // The focused one first, then the nearest.
                    order: if focus { -1.0 } else { (position - eye).length() },
                    // A chosen pair's value is always shown (the user asked
                    // for it), where it was placed above, and can be dragged.
                    may_move: !pair && !beside,
                    required: pair || beside,
                    measurement: None,
                    chosen: match label.anchor {
                        LabelAnchor::Pair(_, _, on_fragments) => label.chosen.map(|k| (on_fragments, k)),
                        _ => None,
                    },
                    leader: leader_targets,
                    value: value_target,
                });
            }
        }

        // Atom names, sized with their atom, shown whole on visible atoms
        // (with values on the atoms, the name goes with the value, or not
        // at all).
        if self.atom_label_mode != AtomLabelMode::None && !values_on_atoms {
            let color = color32_to_rgb(self.atom_label_style.text_color);
            for (index, &position) in molecule.positions.iter().enumerate() {
                if structure.hidden_atoms.contains(&index) || !visible(index) {
                    continue;
                }
                // Sized as on a ball-and-stick ball at least (a name on a
                // thin stick would be unreadable), in front of the atom
                // as drawn.
                let radius = sizes.radius_at_least_ball(index);
                let text = self.atom_name_text(molecule, index, false);
                let mut scale = glyph_scale_for_world_size(radius * self.atom_label_style.relative_size);
                // Shrunk a little to fit a small atom (a hydrogen with a
                // two-digit number).
                let (width, _) = label_extent(&self.glyph_atlas, &text, scale);
                let room = 2.0 * radius * NAME_WIDTH_PER_DIAMETER;
                if width > room {
                    scale *= (room / width).max(NAME_LEAST_SHRINK);
                }
                let anchor = position + (eye - position).normalize_or_zero() * (sizes.radius(index) * 1.15 + 0.02);
                pending.push(Pending {
                    anchor,
                    shift: Vec2::ZERO,
                    lines: vec![Line { text, scale, color, edge_bias: EDGE_BIAS_ATOM_LABEL, halo: Halo::NONE }],
                    world_per_px: world_per_px(anchor),
                    order: (anchor - eye).length(),
                    may_move: false,
                    required: false,
                    measurement: None,
                    chosen: None,
                    leader: None,
                    value: None,
                });
            }
        }

        // Placement on screen, then glyphs at the placed spots.
        let sizes: Vec<Vec2> = pending
            .iter()
            .map(|p| {
                p.lines.iter().fold(Vec2::ZERO, |size, line| {
                    let (w, h) = label_extent(&self.glyph_atlas, &line.text, line.scale);
                    Vec2::new(size.x.max(w / p.world_per_px), size.y + h / p.world_per_px)
                })
            })
            .collect();
        let requests: Vec<Option<Request>> = pending
            .iter()
            .zip(&sizes)
            .map(|(p, &size)| {
                project(p.anchor).map(|center| Request { center: center + p.shift, size, order: p.order, may_move: p.may_move, required: p.required })
            })
            .collect();
        let shown: Vec<usize> = (0..pending.len()).filter(|&i| requests[i].is_some()).collect();
        let placed = place(&shown.iter().map(|&i| requests[i].unwrap()).collect::<Vec<_>>());

        let mut glyphs = Vec::new();
        let mut hits = Vec::new();
        let mut pair_hits = Vec::new();
        let mut value_hits = Vec::new();
        let mut leaders = Vec::new();
        let mut placed_boxes = Vec::new();
        for (&i, offset) in shown.iter().zip(placed) {
            let Some(mut offset) = offset else { continue };
            let (p, request) = (&pending[i], requests[i].unwrap());
            // Kept inside the view (a label pushed out from the molecule's
            // center could leave the picture), a few pixels from its edge.
            let margin = 4.0 * text_scale;
            let inside = viewport.shrink(margin);
            let rect = Rect::from_center_size(request.center + offset, sizes[i]);
            if rect.width() <= inside.width() && rect.height() <= inside.height() {
                offset.x += (inside.left() - rect.left()).max(0.0) - (rect.right() - inside.right()).max(0.0);
                offset.y += (inside.top() - rect.top()).max(0.0) - (rect.bottom() - inside.bottom()).max(0.0);
            }
            let shift = p.shift + offset;
            let center = p.anchor + right * (shift.x * p.world_per_px) - up * (shift.y * p.world_per_px);
            let mut y = -sizes[i].y / 2.0;
            for line in &p.lines {
                let (_, h) = label_extent(&self.glyph_atlas, &line.text, line.scale);
                let h = h / p.world_per_px;
                let line_center = center - up * ((y + h / 2.0) * p.world_per_px);
                y += h;
                let mut instances = layout_label(&self.glyph_atlas, &line.text, line_center, line.scale, line.color, line.edge_bias, line.halo);
                instances.iter_mut().for_each(|g| g.on_top = 1.0);
                glyphs.extend(instances);
            }
            let rect = Rect::from_center_size(request.center + offset, sizes[i]);
            // The leader to its atom or fragment, from the box as placed
            // (dragged or not), in ink, to the atom's edge.
            // A measurement's only when its value moved from its own place
            // (dragged, or pushed by other labels).
            let moved = p.measurement.is_none_or(|m| structure.measurements.get(m).is_some_and(|m| m.label_offset != Vec2::ZERO) || offset.length() > 2.0 * text_scale);
            if moved
                && let Some(targets) = &p.leader
                && let Some((a, b)) = leader(rect, targets, LEADER_GAP * text_scale, LEADER_SHORTEST * text_scale)
            {
                let k = text_scale * leader_size / LEADER_AT_SIZE;
                // In the measurement's own text color, for a measurement.
                let color = if p.measurement.is_some() { measurement_color } else { ink };
                leaders.push((a, b));
                let local = |q: Pos2| [(q.x - rect.center().x) * p.world_per_px, -(q.y - rect.center().y) * p.world_per_px];
                glyphs.push(line_instance(
                    center,
                    local(a),
                    local(b),
                    LEADER_HALF_WIDTH * k * p.world_per_px,
                    color,
                    Halo { color: background, width: 0.0 },
                    LEADER_OUTLINE * k * p.world_per_px,
                    p.world_per_px,
                ));
            }
            if let Some(index) = p.measurement {
                hits.push((index, rect));
            }
            if let Some(chosen) = p.chosen {
                pair_hits.push((chosen, rect));
            }
            if let Some((key, middle)) = p.value {
                value_hits.push((key, rect, (rect.center() - middle) / text_scale));
            }
            placed_boxes.push((p.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n"), rect));
        }
        SceneLabels { glyphs, measurement_hits: hits, pair_hits, value_hits, leaders, placed: placed_boxes }
    }

    /// The lines from values to their atoms in the live view, each from
    /// its value's box to its atom's edge, in the window's points — for
    /// tests.
    pub fn leaders_in_view(&self) -> Vec<(Pos2, Pos2)> {
        let Some(active) = self.active_structure else { return Vec::new() };
        self.scene_labels(active, &self.camera, self.last_viewport_rect).leaders
    }

    /// The labels of the live view, each as its text and its box in the
    /// window's points — for tests that drag one.
    pub fn labels_in_view(&self) -> Vec<(String, Rect)> {
        let Some(active) = self.active_structure else { return Vec::new() };
        self.scene_labels(active, &self.camera, self.last_viewport_rect).placed
    }

    /// The labels an export of `width` x `height` shows, each as its text
    /// (lines joined by newlines) and its box on the image — for tests.
    /// Where the 3D view was drawn last (test hook).
    pub fn viewport_rect(&self) -> Rect {
        self.last_viewport_rect
    }

    pub fn placed_labels(&self, width: f32, height: f32) -> Vec<(String, Rect)> {
        let Some(active) = self.active_structure else { return Vec::new() };
        self.scene_labels(active, &self.camera, Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))).placed
    }

    /// An atom's name as the Molecule window's Labels setting asks
    /// ("12", "C", "C12"); with `fallback`, "C12" when that setting is
    /// None (a name above a value always has one).
    fn atom_name_text(&self, molecule: &Molecule, index: usize, fallback: bool) -> String {
        let z = molecule.atomic_numbers[index];
        match self.atom_label_mode {
            AtomLabelMode::Number => format!("{}", index + 1),
            AtomLabelMode::Type => element_data(z).symbol.to_string(),
            AtomLabelMode::NumberType => crate::names::atom_name(&molecule.atomic_numbers, index),
            AtomLabelMode::None if fallback => crate::names::atom_name(&molecule.atomic_numbers, index),
            AtomLabelMode::None => String::new(),
        }
    }

    /// The labels of an export (or a GIF frame) of `width` x `height`.
    pub(crate) fn build_export_label_instances(&self, active: usize, camera: &OrbitCamera, width: f32, height: f32) -> Vec<GlyphInstance> {
        self.scene_labels(active, camera, Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))).glyphs
    }
}

/// Where a measurement is attached: a distance's bond middle, an angle's
/// vertex, a dihedral's central bond middle.
fn measurement_anchor(molecule: &Molecule, kind: MeasurementKind) -> Vec3 {
    let p = |i: usize| molecule.positions[i];
    match kind {
        MeasurementKind::Distance(a, b) | MeasurementKind::Dihedral(_, a, b, _) => (p(a) + p(b)) / 2.0,
        MeasurementKind::Angle(_, v, _) => p(v),
    }
}

/// A measurement label's place on screen from its anchor (pixels, y
/// down): beside a bond, on the side away from the molecule's center; for
/// an angle, inside it along the bisector, clear of the vertex atom. The
/// label (`size`) keeps `clearance` pixels from the bond's axis or the
/// vertex's center.
fn measurement_shift(
    kind: MeasurementKind,
    molecule: &Molecule,
    project: &dyn Fn(Vec3) -> Option<Pos2>,
    molecule_center: Pos2,
    size: Vec2,
    clearance: f32,
) -> Vec2 {
    // How far the label's center must be, along `direction`, for its box
    // to stay `clearance` away.
    let away = |direction: Vec2| direction * (direction.x.abs() * size.x / 2.0 + direction.y.abs() * size.y / 2.0 + clearance);
    let screen = |i: usize| project(molecule.positions[i]);
    let beside = |a: usize, b: usize| -> Option<Vec2> {
        let (pa, pb) = (screen(a)?, screen(b)?);
        let along = (pb - pa).normalized();
        let mut across = if along.length() > 0.5 { Vec2::new(-along.y, along.x) } else { Vec2::Y };
        let middle = pa + (pb - pa) / 2.0;
        if (middle - molecule_center).dot(across) < 0.0 {
            across = -across;
        }
        Some(away(across))
    };
    let shift = match kind {
        MeasurementKind::Distance(a, b) | MeasurementKind::Dihedral(_, a, b, _) => beside(a, b),
        MeasurementKind::Angle(a, v, b) => (|| {
            let (pa, pv, pb) = (screen(a)?, screen(v)?, screen(b)?);
            let bisector = (pa - pv).normalized() + (pb - pv).normalized();
            let direction = if bisector.length() > 0.1 { bisector.normalized() } else { Vec2::new(-(pa - pv).normalized().y, (pa - pv).normalized().x) };
            Some(away(direction))
        })(),
    };
    shift.unwrap_or(Vec2::ZERO)
}
