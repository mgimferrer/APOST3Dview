use std::collections::HashSet;

use bytemuck::{Pod, Zeroable};

use apost3dview_core::{element_data, BondOrder, Molecule};
use glam::Vec3;

use crate::style::DrawnSizes;

/// Selection-highlight overlay color — drawn translucent, on top of the
/// normal opaque render, via a separate alpha-blended pass.
pub const HIGHLIGHT_COLOR: [f32; 3] = [1.0, 0.84, 0.0];

/// Transition-state bonds are always this flat black, regardless of the
/// two atoms they connect.
pub const TRANSITION_STATE_COLOR: [f32; 3] = [0.05, 0.05, 0.05];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BondVisualStyle {
    /// Solid cylinder — the default.
    Single,
    /// Dashed cylinder, for depicting a bond being formed/broken in a
    /// transition state.
    TransitionState,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct AtomInstance {
    pub center: [f32; 3],
    pub vdw_radius: f32,
    pub color: [f32; 3],
    pub _padding: f32,
}

/// One half of a bond's cylinder — split at the midpoint so each half can
/// take its nearer atom's color (CPK, or its override) (matches VMD's default CPK-coloring
/// convention for bonds).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct BondInstance {
    pub center: [f32; 3],
    pub length: f32,
    pub axis: [f32; 3],
    /// 0.0 = solid (Single), 1.0 = dashed (TransitionState).
    pub dashed: f32,
    pub color: [f32; 3],
    /// Multiplies the bond radius (1.0 = the style's bond radius): bonds
    /// drawn thicker or thinner by a value such as the bond order.
    pub radius_scale: f32,
}

/// An atom's display color: its entry in `atom_colors` when given (e.g.
/// coloring by fragment), otherwise its element's CPK color. Both sRGB.
fn atom_color(molecule: &Molecule, atom_colors: Option<&[[f32; 3]]>, index: usize) -> [f32; 3] {
    atom_colors
        .and_then(|colors| colors.get(index).copied())
        .unwrap_or_else(|| element_data(molecule.atomic_numbers[index]).cpk_color)
}

/// `base_radii`: each atom's instance radius in the drawing style
/// (`DrawnSizes::base`), which the GPU multiplies by the style's scale.
pub fn build_atom_instances(molecule: &Molecule, hidden_atoms: &HashSet<usize>, atom_colors: Option<&[[f32; 3]]>, base_radii: &[f32]) -> Vec<AtomInstance> {
    molecule
        .positions
        .iter()
        .enumerate()
        .filter(|(index, _)| !hidden_atoms.contains(index))
        .map(|(index, &position)| AtomInstance {
            center: position.to_array(),
            vdw_radius: base_radii[index],
            color: atom_color(molecule, atom_colors, index),
            _padding: 0.0,
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn build_bond_instances(
    molecule: &Molecule,
    hidden_atoms: &HashSet<usize>,
    hidden_bonds: &HashSet<usize>,
    bond_styles: &[BondVisualStyle],
    atom_colors: Option<&[[f32; 3]]>,
    bond_scales: Option<&[f32]>,
    multiples: Option<(crate::MultipleBonds, f32)>,
) -> Vec<BondInstance> {
    let mut instances = Vec::with_capacity(molecule.bonds.len() * 2);
    // Neighbours, for the plane multiple bonds lie in.
    let mut neighbors: Vec<Vec<(usize, Option<BondOrder>)>> = vec![Vec::new(); molecule.positions.len()];
    if multiples.is_some() {
        for b in &molecule.bonds {
            neighbors[b.atom_a].push((b.atom_b, b.order));
            neighbors[b.atom_b].push((b.atom_a, b.order));
        }
    }
    for (bond_index, bond) in molecule.bonds.iter().enumerate() {
        if hidden_bonds.contains(&bond_index) {
            continue;
        }
        if hidden_atoms.contains(&bond.atom_a) || hidden_atoms.contains(&bond.atom_b) {
            continue;
        }

        let is_transition_state = bond_styles.get(bond_index) == Some(&BondVisualStyle::TransitionState);
        let dashed = if is_transition_state { 1.0 } else { 0.0 };

        let a = molecule.positions[bond.atom_a];
        let b = molecule.positions[bond.atom_b];
        // Transition-state bonds are a plain black dashed line (matching
        // the CYLview/textbook convention for a forming/breaking bond),
        // not CPK-colored — a single flat color reads as "this isn't a
        // real bond" much more clearly than a two-tone dash would.
        let (color_a, color_b) = if is_transition_state {
            (TRANSITION_STATE_COLOR, TRANSITION_STATE_COLOR)
        } else {
            (atom_color(molecule, atom_colors, bond.atom_a), atom_color(molecule, atom_colors, bond.atom_b))
        };
        let scale = bond_scales.and_then(|s| s.get(bond_index).copied()).unwrap_or(1.0);
        // The sticks: (offset from the axis, radius scale, dashed). One,
        // as always, unless the order is known and multiple.
        let sticks: Vec<(Vec3, f32, f32)> = match (multiples, bond.order, is_transition_state) {
            (Some((look, radius)), Some(order), false) if order != BondOrder::Single => {
                let side = bond_side(molecule, &neighbors, bond.atom_a, bond.atom_b);
                let step = side * (look.spacing * radius * scale);
                let (d, t) = (look.double_stick * scale, look.triple_stick * scale);
                match order {
                    BondOrder::Double => vec![(-step * 0.5, d, 0.0), (step * 0.5, d, 0.0)],
                    BondOrder::Triple => vec![(-step, t, 0.0), (Vec3::ZERO, t, 0.0), (step, t, 0.0)],
                    _ => vec![(-step * 0.5, d, 0.0), (step * 0.5, d, 1.0)],
                }
            }
            _ => vec![(Vec3::ZERO, scale, dashed)],
        };
        let midpoint = (a + b) * 0.5;
        for (offset, radius_scale, dashed) in sticks {
            for (start, end, color) in [(a, midpoint, color_a), (midpoint, b, color_b)] {
                let segment = end - start;
                let length = segment.length();
                if length < 1e-5 {
                    continue;
                }
                let axis = segment / length;
                let center = (start + end) * 0.5 + offset;
                instances.push(BondInstance { center: center.to_array(), length, axis: axis.to_array(), dashed, color, radius_scale });
            }
        }
    }
    instances
}

/// The unit direction, perpendicular to bond a-b, its extra sticks are set
/// along: toward a neighbour's bond, in its plane (into the ring for a
/// ring bond: a neighbour bonded by a known aromatic or double order first,
/// then a heavy one); any perpendicular for a bond with no other neighbours
/// (CO2).
fn bond_side(molecule: &Molecule, neighbors: &[Vec<(usize, Option<BondOrder>)>], a: usize, b: usize) -> Vec3 {
    let p = &molecule.positions;
    let axis = (p[b] - p[a]).normalize_or_zero();
    let from_a = neighbors[a].iter().filter(|&&(c, _)| c != b).map(|&(c, o)| (a, c, o));
    let from_b = neighbors[b].iter().filter(|&&(c, _)| c != a).map(|&(c, o)| (b, c, o));
    let mut best: Option<(i32, Vec3)> = None;
    for (from, c, order) in from_a.chain(from_b) {
        let v = p[c] - p[from];
        let perp = v - axis * v.dot(axis);
        if perp.length() < 1e-3 {
            continue;
        }
        let rank = match order {
            Some(BondOrder::Aromatic) => 3,
            Some(BondOrder::Double) => 2,
            _ if molecule.atomic_numbers[c] != 1 => 1,
            _ => 0,
        };
        if best.is_none_or(|(r, _)| rank > r) {
            best = Some((rank, perp.normalize()));
        }
    }
    best.map_or_else(|| axis.any_orthonormal_vector(), |(_, v)| v)
}

/// Slightly larger than the real atoms, so the halo peeks out as a visible
/// rim rather than being fully hidden behind the opaque atom underneath.
const HIGHLIGHT_ATOM_SCALE: f32 = 1.18;

/// Same shape as the real atoms (scaled up a little), just the selected
/// subset with a fixed highlight color — drawn as a second, translucent
/// pass on top.
///
/// Never smaller than a ball-and-stick ball, so a selected atom stands out
/// on a thin stick too.
pub fn build_atom_highlight_instances(molecule: &Molecule, selected_atoms: &[usize], sizes: &DrawnSizes) -> Vec<AtomInstance> {
    selected_atoms
        .iter()
        .filter_map(|&index| {
            let position = *molecule.positions.get(index)?;
            let base = *sizes.base.get(index)? * HIGHLIGHT_ATOM_SCALE;
            Some(AtomInstance {
                center: position.to_array(),
                vdw_radius: base.max(sizes.ball[index] / sizes.scale.max(1e-3)),
                color: HIGHLIGHT_COLOR,
                _padding: 0.0,
            })
        })
        .collect()
}

pub fn build_bond_highlight_instances(molecule: &Molecule, selected_bonds: &[usize]) -> Vec<BondInstance> {
    let mut instances = Vec::with_capacity(selected_bonds.len() * 2);
    for &bond_index in selected_bonds {
        let Some(bond) = molecule.bonds.get(bond_index) else { continue };
        let a = molecule.positions[bond.atom_a];
        let b = molecule.positions[bond.atom_b];
        let segment = b - a;
        let length = segment.length();
        if length < 1e-5 {
            continue;
        }
        let axis = segment / length;
        let center = (a + b) * 0.5;
        instances.push(BondInstance {
            center: center.to_array(),
            length,
            axis: axis.to_array(),
            dashed: 0.0,
            color: HIGHLIGHT_COLOR,
            radius_scale: 1.0,
        });
    }
    instances
}

/// Measure-window lines (distance/angle/dihedral) — thin
/// dashed segments in a user-chosen color, drawn via the same cylinder
/// pipeline as everything else (dashing/thinning is already tied to the
/// `dashed` flag there). Not molecular bonds, so not stored on
/// `Molecule` — the caller passes whichever atom-index pairs it wants
/// connected.
/// A path drawn as thin cylinders from each point to the next (a
/// measurement's arc): solid at `radius_scale` of the bond radius, or
/// dashed as measurement lines are.
pub fn build_path_instances(points: &[Vec3], color: [f32; 3], dashed: bool, radius_scale: f32) -> Vec<BondInstance> {
    points
        .windows(2)
        .filter_map(|pair| {
            let segment = pair[1] - pair[0];
            let length = segment.length();
            (length > 1e-6).then(|| BondInstance { center: ((pair[0] + pair[1]) * 0.5).to_array(), length, axis: (segment / length).to_array(), dashed: if dashed { 1.0 } else { 0.0 }, color, radius_scale })
        })
        .collect()
}

pub fn build_measurement_instances(molecule: &Molecule, segments: &[(usize, usize)], color: [f32; 3]) -> Vec<BondInstance> {
    segments
        .iter()
        .filter_map(|&(a, b)| {
            let start = *molecule.positions.get(a)?;
            let end = *molecule.positions.get(b)?;
            let segment = end - start;
            let length = segment.length();
            if length < 1e-5 {
                return None;
            }
            let axis = segment / length;
            let center = (start + end) * 0.5;
            Some(BondInstance { center: center.to_array(), length, axis: axis.to_array(), dashed: 1.0, color, radius_scale: 1.0 })
        })
        .collect()
}
