//! Ligands on metals: a metal's free sites and the ways a ligand can take
//! them.
//!
//! The ligands already on a metal are its donors: an atom bonded to it, or
//! a group of its neighbours bonded to each other (an η ligand: Cp, an
//! arene, an alkene). A donor takes one corner of the metal's shape, except
//! that, while everything fits an octahedron, an η ring of five or more
//! takes a face (three corners: ferrocene, piano stools) and an allyl or a
//! diene an edge (two). The metal's shape is the ideal
//! polyhedron (linear, trigonal, tetrahedral, square planar, trigonal
//! bipyramidal, square pyramidal, octahedral) with as many corners as donors
//! once the ligand is on, turned to fit the donors already there; its other
//! corners are the free sites. With `MetalShape::Auto` the shape is the
//! smallest one the donors already there and the new ligand's bite fit
//! (square planar before tetrahedral for the usual d⁸ metals).
//!
//! A ligand takes as many sites as it has donors (an η ring is one donor):
//! every way of putting its donors on free sites is tried, the ligand moved
//! as one rigid piece onto them (Horn's fit of its donors' directions from
//! the metal onto the sites'), and the ways that fit are kept, best first,
//! one per distinct result. A one-donor ligand is turned about its bond to
//! where it has most room (staggered Cp rings).
//!
//! Metal–donor lengths are the covalent radii's (low-spin Mn, Fe, Co),
//! shortened where they are
//! known to be long: carbonyls, cyanides and isocyanides by 0.25 Å
//! (Fe–CO 1.83), carbenes by 0.12, other carbon donors by 0.10, phosphorus
//! by 0.15, sulfur, selenium and halides by 0.05; ring atoms of an η ligand
//! by 0.05 (Fe–C 2.03 in ferrocene, its ring 1.63 Å from Fe).

use std::collections::HashSet;

use apost3dview_core::{element_data, perceive_bonds, Bond, BondOrder, Molecule};
use glam::{DQuat, DVec3, Vec3};

use crate::clean::is_metal;
use crate::place::{bond_length, Fragment, FragmentKind, Placement, View};

/// How a ligand bonds to a metal: where the metal sits (in the fragment's
/// own frame) and its donors, each one atom (σ) or several (η: a ring or a
/// π bond, bonded to the metal through each of its atoms).
#[derive(Debug, Clone, PartialEq)]
pub struct Coordination {
    pub metal: Vec3,
    pub donors: Vec<Vec<usize>>,
}

/// The shape a metal's donors take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MetalShape {
    /// The smallest shape that fits (see the module's description).
    #[default]
    Auto,
    Linear,
    Trigonal,
    Tetrahedral,
    SquarePlanar,
    TrigonalBipyramidal,
    SquarePyramidal,
    Octahedral,
}

impl MetalShape {
    pub const ALL: [MetalShape; 8] = [
        MetalShape::Auto,
        MetalShape::Linear,
        MetalShape::Trigonal,
        MetalShape::Tetrahedral,
        MetalShape::SquarePlanar,
        MetalShape::TrigonalBipyramidal,
        MetalShape::SquarePyramidal,
        MetalShape::Octahedral,
    ];

    pub fn name(self) -> &'static str {
        match self {
            MetalShape::Auto => "Auto",
            MetalShape::Linear => "Linear",
            MetalShape::Trigonal => "Trigonal planar",
            MetalShape::Tetrahedral => "Tetrahedral",
            MetalShape::SquarePlanar => "Square planar",
            MetalShape::TrigonalBipyramidal => "Trigonal bipyramidal",
            MetalShape::SquarePyramidal => "Square pyramidal",
            MetalShape::Octahedral => "Octahedral",
        }
    }

    /// The corners, unit vectors in the shape's own frame.
    fn corners(self) -> Vec<DVec3> {
        let r3 = 3.0f64.sqrt();
        let trig = |a: f64| DVec3::new(a.to_radians().cos(), a.to_radians().sin(), 0.0);
        match self {
            MetalShape::Auto => Vec::new(),
            MetalShape::Linear => vec![DVec3::X, -DVec3::X],
            MetalShape::Trigonal => vec![trig(0.0), trig(120.0), trig(240.0)],
            MetalShape::Tetrahedral => {
                [DVec3::new(1.0, 1.0, 1.0), DVec3::new(1.0, -1.0, -1.0), DVec3::new(-1.0, 1.0, -1.0), DVec3::new(-1.0, -1.0, 1.0)].iter().map(|v| *v / r3).collect()
            }
            MetalShape::SquarePlanar => vec![DVec3::X, DVec3::Y, -DVec3::X, -DVec3::Y],
            MetalShape::TrigonalBipyramidal => vec![trig(0.0), trig(120.0), trig(240.0), DVec3::Z, -DVec3::Z],
            MetalShape::SquarePyramidal => vec![DVec3::X, DVec3::Y, -DVec3::X, -DVec3::Y, DVec3::Z],
            MetalShape::Octahedral => vec![DVec3::X, DVec3::Y, -DVec3::X, -DVec3::Y, DVec3::Z, -DVec3::Z],
        }
    }

    fn size(self) -> usize {
        self.corners().len()
    }
}

/// The metals whose four-coordinate complexes are usually square planar
/// (d⁸): Ni, Pd, Pt, Rh, Ir, Au.
fn square_planar_metal(z: u32) -> bool {
    matches!(z, 28 | 46 | 78 | 45 | 77 | 79)
}

/// The shapes Auto tries for `k` donors, in order.
fn auto_shapes(metal: u32, k: usize) -> Vec<MetalShape> {
    use MetalShape::*;
    match k {
        0..=2 => vec![Linear],
        3 => vec![Trigonal],
        4 if square_planar_metal(metal) => vec![SquarePlanar, Tetrahedral],
        4 => vec![Tetrahedral, SquarePlanar],
        5 => vec![TrigonalBipyramidal, SquarePyramidal],
        _ => vec![Octahedral],
    }
}

/// One way a ligand can go on: which free sites each of its donors takes
/// (in donor order, indices into `LigandOptions::sites`; an η ring may take
/// three), its name ("cis", "mer"),
/// how far its donors are from the sites' directions, and the result.
#[derive(Clone)]
pub struct LigandChoice {
    pub sites: Vec<Vec<usize>>,
    pub name: String,
    pub error_degrees: f64,
    pub placement: Placement,
}

/// The free sites of a metal for a ligand, and the ways it can go on them.
#[derive(Clone)]
pub struct LigandOptions {
    /// The shape used (never `Auto`).
    pub shape: MetalShape,
    /// The free sites, as points 2 Å from the metal (for markers).
    pub sites: Vec<Vec3>,
    pub choices: Vec<LigandChoice>,
    /// Said when nothing fits well (the best choice is still offered).
    pub note: Option<String>,
}

impl Fragment {
    /// How this fragment bonds to a metal: its own description, or, for
    /// anything that bonds through one atom, that atom (the metal along
    /// its bond direction).
    pub fn coordination(&self) -> Option<Coordination> {
        if let Some(c) = &self.coordination {
            return Some(c.clone());
        }
        match (self.kind, self.attach) {
            (FragmentKind::Molecule, _) | (_, None) => None,
            (_, Some(a)) => Some(Coordination { metal: self.positions[a.atom] + a.toward.normalize() * 2.0, donors: vec![vec![a.atom]] }),
        }
    }

    /// The fragment's own bonds: as given, or found by distance.
    fn own_bonds(&self) -> Vec<(usize, usize, Option<BondOrder>)> {
        if self.bonds.is_empty() {
            perceive_bonds(&self.atomic_numbers, &self.positions).into_iter().map(|b| (b.atom_a, b.atom_b, None)).collect()
        } else {
            self.bonds.clone()
        }
    }
}

/// A metal's covalent radius in complexes: Cordero's low-spin value for
/// Mn, Fe and Co (the table's is the mean of low and high spin), the
/// table's otherwise.
fn complex_radius(metal: u32) -> f64 {
    match metal {
        25 => 1.39,
        26 => 1.32,
        27 => 1.26,
        _ => f64::from(element_data(metal).covalent_radius),
    }
}

/// The typical length of a metal–donor bond (see the module's description).
pub fn metal_donor_length(metal: u32, fragment: &Fragment, donor: usize, order: f64, haptic: bool) -> f64 {
    let z = &fragment.atomic_numbers;
    let element = z[donor];
    let order = if haptic { 1.0 } else { order };
    // The metal's radius in complexes (low-spin where Cordero gives two),
    // the donor's single-bond radius, and what a multiple bond takes off.
    let single = bond_length(metal, element, 1.0);
    let base = complex_radius(metal) + f64::from(element_data(element).covalent_radius) + (bond_length(metal, element, order) - single);
    if haptic {
        return base - 0.05;
    }
    let bonds = fragment.own_bonds();
    let neighbors: Vec<usize> = bonds.iter().filter_map(|&(a, b, _)| if a == donor { Some(b) } else if b == donor { Some(a) } else { None }).collect();
    let p = |i: usize| fragment.positions[i];
    base - match element {
        6 => {
            let heavy: Vec<usize> = neighbors.iter().copied().filter(|&j| z[j] != 1).collect();
            if neighbors.len() == 1 && p(donor).distance(p(neighbors[0])) < 1.25 {
                0.25
            } else if neighbors.len() == 2 && heavy.len() == 2 && heavy.iter().any(|&j| z[j] == 7) {
                0.12
            } else {
                0.10
            }
        }
        15 => 0.15,
        16 | 34 | 9 | 17 | 35 | 53 => 0.05,
        _ => 0.0,
    }
}

/// The donors on a metal now: each a set of its neighbours (bonded to each
/// other: an η ligand), with the direction from the metal to their centre.
fn existing_donors(molecule: &Molecule, bonds: &[(usize, usize)], metal: usize) -> Vec<(Vec<usize>, DVec3)> {
    let around: Vec<usize> = bonds.iter().filter_map(|&(a, b)| if a == metal { Some(b) } else if b == metal { Some(a) } else { None }).collect();
    let bonded = |a: usize, b: usize| bonds.iter().any(|&(x, y)| (x, y) == (a, b) || (x, y) == (b, a));
    let mut seen = vec![false; around.len()];
    let mut out = Vec::new();
    for start in 0..around.len() {
        if seen[start] {
            continue;
        }
        seen[start] = true;
        let mut group = vec![around[start]];
        let mut k = 0;
        while k < group.len() {
            for (j, &other) in around.iter().enumerate() {
                if !seen[j] && bonded(group[k], other) {
                    seen[j] = true;
                    group.push(other);
                }
            }
            k += 1;
        }
        let centre = group.iter().map(|&i| molecule.positions[i].as_dvec3()).sum::<DVec3>() / group.len() as f64;
        let direction = (centre - molecule.positions[metal].as_dvec3()).normalize_or_zero();
        if direction != DVec3::ZERO {
            out.push((group, direction));
        }
    }
    out
}

/// How close a metal's donors are to the ideal shapes for their number.
#[derive(Debug, Clone)]
pub struct ShapeFit {
    pub metal: usize,
    /// How many donors (an η ligand counts once).
    pub donors: usize,
    /// The shapes with that many corners, each with the root mean square
    /// angle (degrees) between the donors' directions and its corners,
    /// closest first.
    pub shapes: Vec<(MetalShape, f64)>,
}

/// For each metal with two to six donors (`bonds`: the bonds drawn), how
/// close they are to each ideal shape with as many corners: "octahedral,
/// 12° off". An η ring of five or more takes a face of the octahedron and
/// an allyl or diene an edge, as when ligands are added (ferrocene,
/// piano stools), while that fits in six.
pub fn metal_shapes(molecule: &Molecule, bonds: &[(usize, usize)]) -> Vec<ShapeFit> {
    use MetalShape::*;
    let mut out = Vec::new();
    for metal in 0..molecule.atomic_numbers.len() {
        if !is_metal(molecule.atomic_numbers[metal]) {
            continue;
        }
        let existing = existing_donors(molecule, bonds, metal);
        let e = existing.len();
        if !(2..=6).contains(&e) {
            continue;
        }
        let weight = |atoms: usize| match atoms {
            0..=2 => 1,
            3 | 4 => 2,
            _ => 3,
        };
        let total: usize = existing.iter().map(|(atoms, _)| weight(atoms.len())).sum();
        let weighted = total > e && total <= 6;
        let donors: Vec<(DVec3, usize)> = existing.iter().map(|(atoms, d)| (*d, if weighted { weight(atoms.len()) } else { 1 })).collect();
        let tries: &[MetalShape] = match if weighted { 6 } else { e } {
            2 => &[Linear],
            3 => &[Trigonal],
            4 => &[Tetrahedral, SquarePlanar],
            5 => &[TrigonalBipyramidal, SquarePyramidal],
            _ => &[Octahedral],
        };
        let mut shapes: Vec<(MetalShape, f64)> = tries.iter().filter_map(|&shape| fit_shape(shape, &donors, &[], View::default()).map(|f| (shape, f.error))).collect();
        shapes.sort_by(|a, b| a.1.total_cmp(&b.1));
        if !shapes.is_empty() {
            out.push(ShapeFit { metal, donors: e, shapes });
        }
    }
    out
}

/// The 4×4 symmetric matrix's eigenvector of the largest eigenvalue
/// (cyclic Jacobi).
fn largest_eigenvector(mut a: [[f64; 4]; 4]) -> [f64; 4] {
    let mut v = [[0.0; 4]; 4];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _ in 0..60 {
        let off: f64 = (0..4).flat_map(|i| (0..4).filter(move |&j| j != i).map(move |j| (i, j))).map(|(i, j)| a[i][j] * a[i][j]).sum();
        if off < 1e-24 {
            break;
        }
        for p in 0..4 {
            for q in (p + 1)..4 {
                if a[p][q].abs() < 1e-30 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let t = if theta == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in a.iter_mut() {
                    let (akp, akq) = (row[p], row[q]);
                    row[p] = c * akp - s * akq;
                    row[q] = s * akp + c * akq;
                }
                for k in 0..4 {
                    let (apk, aqk) = (a[p][k], a[q][k]);
                    a[p][k] = c * apk - s * aqk;
                    a[q][k] = s * apk + c * aqk;
                }
                for row in v.iter_mut() {
                    let (vkp, vkq) = (row[p], row[q]);
                    row[p] = c * vkp - s * vkq;
                    row[q] = s * vkp + c * vkq;
                }
            }
        }
    }
    let best = (0..4).max_by(|&i, &j| a[i][i].total_cmp(&a[j][j])).unwrap();
    [v[0][best], v[1][best], v[2][best], v[3][best]]
}

/// The rotation turning the unit vectors `from` onto `to` as well as one
/// rotation can (Horn's quaternion method, about the origin).
pub(crate) fn fit_rotation(from: &[DVec3], to: &[DVec3]) -> DQuat {
    let mut s = [[0.0f64; 3]; 3];
    for (m, r) in from.iter().zip(to) {
        let (a, b) = (m.to_array(), r.to_array());
        for i in 0..3 {
            for j in 0..3 {
                s[i][j] += a[i] * b[j];
            }
        }
    }
    let [[sxx, sxy, sxz], [syx, syy, syz], [szx, szy, szz]] = s;
    let k = [
        [sxx + syy + szz, syz - szy, szx - sxz, sxy - syx],
        [syz - szy, sxx - syy - szz, sxy + syx, szx + sxz],
        [szx - sxz, sxy + syx, -sxx + syy - szz, syz + szy],
        [sxy - syx, szx + sxz, syz + szy, -sxx - syy + szz],
    ];
    let [w, x, y, z] = largest_eigenvector(k);
    DQuat::from_xyzw(x, y, z, w).normalize()
}

/// The RMS angle (degrees) between unit vectors paired up.
fn angle_error(a: &[DVec3], b: &[DVec3]) -> f64 {
    let sum: f64 = a.iter().zip(b).map(|(u, v)| u.angle_between(*v).to_degrees().powi(2)).sum();
    (sum / a.len().max(1) as f64).sqrt()
}

/// Every set of `w` corners all within 100° of each other: one corner, a
/// cis edge, a fac face (sorted indices).
fn slots(ideal: &[DVec3], w: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    fn walk(ideal: &[DVec3], w: usize, from: usize, current: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        if current.len() == w {
            out.push(current.clone());
            return;
        }
        for i in from..ideal.len() {
            if current.iter().all(|&j| ideal[i].angle_between(ideal[j]).to_degrees() < 100.0) {
                current.push(i);
                walk(ideal, w, i + 1, current, out);
                current.pop();
            }
        }
    }
    walk(ideal, w, 0, &mut Vec::new(), &mut out);
    out
}

/// The direction a donor on a slot points: the mean of its corners.
fn slot_direction(corners: &[DVec3], slot: &[usize]) -> DVec3 {
    slot.iter().map(|&k| corners[k]).sum::<DVec3>().normalize()
}

/// Every way of giving each weight (in order) a slot of that many corners
/// among `allowed`, no corner twice.
fn assignments(ideal: &[DVec3], weights: &[usize], allowed: &[usize]) -> Vec<Vec<Vec<usize>>> {
    let by_weight: Vec<Vec<Vec<usize>>> =
        (0..=6).map(|w| if w > 0 && weights.contains(&w) { slots(ideal, w).into_iter().filter(|s| s.iter().all(|k| allowed.contains(k))).collect() } else { Vec::new() }).collect();
    let mut out = Vec::new();
    fn walk(weights: &[usize], by_weight: &[Vec<Vec<usize>>], current: &mut Vec<Vec<usize>>, out: &mut Vec<Vec<Vec<usize>>>) {
        if current.len() == weights.len() {
            out.push(current.clone());
            return;
        }
        for slot in &by_weight[weights[current.len()]] {
            if current.iter().all(|taken| taken.iter().all(|k| !slot.contains(k))) {
                current.push(slot.clone());
                walk(weights, by_weight, current, out);
                current.pop();
            }
        }
    }
    walk(weights, &by_weight, &mut Vec::new(), &mut out);
    out
}

/// A shape turned to fit the donors there: its corners (world directions),
/// which corners are taken, and how far the donors are from them.
struct Fitted {
    corners: Vec<DVec3>,
    taken: Vec<usize>,
    error: f64,
}

/// `existing`: the donors there, their directions and how many corners
/// each takes.
fn fit_shape(shape: MetalShape, existing: &[(DVec3, usize)], around: &[(u32, DVec3)], view: View) -> Option<Fitted> {
    let ideal = shape.corners();
    if existing.iter().map(|e| e.1).sum::<usize>() > ideal.len() {
        return None;
    }
    let right = view.right.as_dvec3().normalize();
    let toward = view.toward_viewer.as_dvec3().normalize();
    let up = toward.cross(right).normalize();
    // The shape's own frame: X right, Y up, Z toward the viewer.
    let facing = DQuat::from_mat3(&glam::DMat3::from_cols(right, up, toward));
    let all: Vec<usize> = (0..ideal.len()).collect();
    match existing {
        [] => Some(Fitted { corners: ideal.iter().map(|c| facing * *c).collect(), taken: Vec::new(), error: 0.0 }),
        [(d, w)] => {
            // A slot onto the donor, then turned about it so another corner
            // is as near as can be to up (or right).
            let slot = slots(&ideal, *w).into_iter().next()?;
            let d = *d;
            let first = crate::place::rotation_between(facing * slot_direction(&ideal, &slot), d);
            let corners: Vec<DVec3> = ideal.iter().map(|c| first * (facing * *c)).collect();
            let next = corners.iter().copied().find(|c| (*c - d * c.dot(d)).length() > 1e-3);
            let corners = match next {
                Some(c) => {
                    let from = (c - d * c.dot(d)).normalize();
                    let want = [up, right].iter().map(|w| *w - d * w.dot(d)).find(|w| w.length() > 1e-3).unwrap_or(from).normalize();
                    let angle = from.cross(want).dot(d).atan2(from.dot(want));
                    let spin = DQuat::from_axis_angle(d, angle);
                    corners.iter().map(|c| spin * *c).collect()
                }
                None => corners,
            };
            // Then turned about the donor to where the free corners have
            // most room from the atoms already there (the legs of a piano
            // stool staggered against its ring: C3v). With nothing to tell
            // the turns apart (a lone CO), the view's choice stays.
            let free: Vec<DVec3> = (0..corners.len()).filter(|k| !slot.contains(k)).map(|k| corners[k] * 2.0).collect();
            let room = |degrees: f64| {
                let spin = DQuat::from_axis_angle(d, degrees.to_radians());
                let points: Vec<(u32, DVec3)> = free.iter().map(|c| (6, spin * *c)).collect();
                crowding(&points, around)
            };
            let spin = DQuat::from_axis_angle(d, crate::place::best_turn(room).to_radians());
            let corners = corners.iter().map(|c| spin * *c).collect();
            Some(Fitted { corners, taken: slot, error: 0.0 })
        }
        _ => {
            let weights: Vec<usize> = existing.iter().map(|e| e.1).collect();
            let to: Vec<DVec3> = existing.iter().map(|e| e.0).collect();
            let mut best: Option<Fitted> = None;
            for assignment in assignments(&ideal, &weights, &all) {
                let from: Vec<DVec3> = assignment.iter().map(|slot| slot_direction(&ideal, slot)).collect();
                let rotation = fit_rotation(&from, &to);
                let turned: Vec<DVec3> = from.iter().map(|c| rotation * *c).collect();
                let error = angle_error(&turned, &to);
                if best.as_ref().is_none_or(|b| error < b.error - 1e-9) {
                    best = Some(Fitted { corners: ideal.iter().map(|c| rotation * *c).collect(), taken: assignment.concat(), error });
                }
            }
            best
        }
    }
}

/// How crowded the placed atoms are against the rest: a soft r⁻⁶ sum.
fn crowding(placed: &[(u32, DVec3)], rest: &[(u32, DVec3)]) -> f64 {
    let mut total = 0.0;
    for (zi, pi) in placed {
        for (zj, pj) in rest {
            let sigma = 0.5 * f64::from(element_data(*zi).vdw_radius + element_data(*zj).vdw_radius);
            let d2 = pi.distance_squared(*pj).max(1e-6);
            total += (sigma * sigma / d2).powi(3);
        }
    }
    total
}

/// The ligand's donors in its own frame: centre, unit direction from the
/// metal, and the target distance of the centre from the metal.
struct Donor {
    atoms: Vec<usize>,
    centre: DVec3,
    direction: DVec3,
    distance: f64,
}

fn donors_of(metal_z: u32, fragment: &Fragment, coordination: &Coordination, order: f64) -> Vec<Donor> {
    let metal = coordination.metal.as_dvec3();
    coordination
        .donors
        .iter()
        .map(|atoms| {
            let points: Vec<DVec3> = atoms.iter().map(|&a| fragment.positions[a].as_dvec3()).collect();
            let centre = points.iter().copied().sum::<DVec3>() / points.len() as f64;
            let haptic = atoms.len() > 1;
            let distance = if haptic {
                let length = atoms.iter().map(|&a| metal_donor_length(metal_z, fragment, a, 1.0, true)).sum::<f64>() / atoms.len() as f64;
                let radius2 = points.iter().map(|q| q.distance_squared(centre)).sum::<f64>() / points.len() as f64;
                (length * length - radius2).max(0.25).sqrt()
            } else {
                metal_donor_length(metal_z, fragment, atoms[0], order, false)
            };
            Donor { atoms: atoms.clone(), centre, direction: (centre - metal).normalize_or_zero(), distance }
        })
        .collect()
}

/// "Fe1": an atom's element and 1-based number.
fn atom_label(z: &[u32], i: usize) -> String {
    format!("{}{}", element_data(z[i]).symbol, i + 1)
}

/// The ways `fragment` can bond to the metal atom `metal` of `molecule`
/// (`bonds`: the bonds drawn), on the metal's free sites for `shape`.
pub fn ligand_options(molecule: &Molecule, bonds: &[(usize, usize)], metal: usize, fragment: &Fragment, shape: MetalShape, view: View) -> Result<LigandOptions, String> {
    let n = molecule.atomic_numbers.len();
    if metal >= n || !is_metal(molecule.atomic_numbers[metal]) {
        return Err("Ligands go on a metal: point at a metal atom.".into());
    }
    let coordination = fragment.coordination().ok_or("A whole molecule is added in empty space, as a separate piece.")?;
    if coordination.donors.is_empty() || coordination.donors.iter().any(|d| d.is_empty() || d.iter().any(|&a| a >= fragment.atomic_numbers.len())) {
        return Err("This ligand doesn't say which atoms bond.".into());
    }
    let z = &molecule.atomic_numbers;
    let name = atom_label(z, metal);
    let order = fragment.attach.map_or(1.0, |a| a.order);
    let donors = donors_of(z[metal], fragment, &coordination, order);
    let existing: Vec<(DVec3, usize)> = existing_donors(molecule, bonds, metal).into_iter().map(|(atoms, d)| (d, atoms.len())).collect();
    let (m, e) = (donors.len(), existing.len());
    // How many corners an η ligand takes: a ring of five or more a face of
    // the octahedron (three corners: ferrocene, piano stools), an allyl or
    // diene an edge (two), an alkene one. Used while it all fits in six;
    // beyond (Cp2ZrCl2) every donor takes one corner.
    let weight = |atoms: usize| match atoms {
        0..=2 => 1,
        3 | 4 => 2,
        _ => 3,
    };
    let old_weights: Vec<usize> = existing.iter().map(|x| weight(x.1)).collect();
    let new_weights: Vec<usize> = donors.iter().map(|d| weight(d.atoms.len())).collect();
    let total = old_weights.iter().sum::<usize>() + new_weights.iter().sum::<usize>();
    let weighted = (shape == MetalShape::Auto || shape == MetalShape::Octahedral) && total > e + m && total <= 6;
    let (old_weights, new_weights) = if weighted { (old_weights, new_weights) } else { (vec![1; e], vec![1; m]) };
    let existing: Vec<(DVec3, usize)> = existing.iter().zip(&old_weights).map(|(x, w)| (x.0, *w)).collect();
    let forced = shape != MetalShape::Auto;
    let plural = |k: usize| if k == 1 { "" } else { "s" };
    let needed = if weighted { total } else { e + m };
    if forced && shape.size() < needed {
        let free = shape.size().saturating_sub(needed - new_weights.iter().sum::<usize>());
        return Err(format!("{name} has {free} free site{} as {} ({} needed)", plural(free), shape.name().to_lowercase(), new_weights.iter().sum::<usize>()));
    }
    if !forced && needed > 6 {
        return Err(format!("{name} has no room for {m} more donor{}: it has {e} already", plural(m)));
    }
    let tries: Vec<MetalShape> = if forced {
        vec![shape]
    } else if weighted {
        vec![MetalShape::Octahedral]
    } else {
        (needed.max(2)..=6).flat_map(|k| auto_shapes(z[metal], k)).collect()
    };
    // The shapes the donors already there have (within 20°), in order; if
    // none, the one they come closest to.
    let around: Vec<(u32, DVec3)> = (0..molecule.atomic_numbers.len()).filter(|&i| i != metal).map(|i| (molecule.atomic_numbers[i], (molecule.positions[i] - molecule.positions[metal]).as_dvec3())).collect();
    let fitted: Vec<(MetalShape, Fitted)> = tries.into_iter().filter_map(|s| fit_shape(s, &existing, &around, view).map(|f| (s, f))).collect();
    let mut shapes: Vec<&(MetalShape, Fitted)> = fitted.iter().filter(|(_, f)| forced || f.error <= 20.0).collect();
    if shapes.is_empty() {
        shapes.extend(fitted.iter().min_by(|a, b| a.1.error.total_cmp(&b.1.error)));
    }
    let mut fallback: Option<LigandOptions> = None;
    for (shape, fit) in shapes {
        let free: Vec<usize> = (0..fit.corners.len()).filter(|k| !fit.taken.contains(k)).collect();
        let options = choices_on(molecule, metal, fragment, &donors, &new_weights, coordination.metal.as_dvec3(), fit, &free, *shape);
        let Some(best) = options.choices.first().map(|c| c.error_degrees) else { continue };
        if forced || m == 1 || best <= 13.0 {
            return Ok(options);
        }
        if fallback.as_ref().is_none_or(|f| best < f.choices[0].error_degrees) {
            fallback = Some(options);
        }
    }
    match fallback {
        Some(mut options) => {
            options.note = Some(format!("It fits the free sites poorly as {}: Clean (C) with ideal metals tidies it", options.shape.name().to_lowercase()));
            Ok(options)
        }
        None => Err(format!("{name} has no free sites for this ligand")),
    }
}

/// The choices for a ligand (`origin`: where the metal sits in its own
/// frame; `weights`: how many corners each donor takes) on the free
/// corners `free` of a fitted shape.
#[allow(clippy::too_many_arguments)]
fn choices_on(molecule: &Molecule, metal: usize, fragment: &Fragment, donors: &[Donor], weights: &[usize], origin: DVec3, fitted: &Fitted, free: &[usize], shape: MetalShape) -> LigandOptions {
    let centre = molecule.positions[metal].as_dvec3();
    let m = donors.len();
    let frag: Vec<DVec3> = fragment.positions.iter().map(|v| v.as_dvec3()).collect();
    let rest: Vec<(u32, DVec3)> = (0..molecule.atomic_numbers.len()).map(|i| (molecule.atomic_numbers[i], molecule.positions[i].as_dvec3())).collect();
    let donor_atoms: HashSet<usize> = donors.iter().flat_map(|d| d.atoms.iter().copied()).collect();
    let room = |atoms: &[DVec3]| -> f64 {
        let moving: Vec<(u32, DVec3)> = atoms.iter().enumerate().filter(|(k, _)| !donor_atoms.contains(k)).map(|(k, q)| (fragment.atomic_numbers[k], *q)).collect();
        crowding(&moving, &rest)
    };
    // The free sites are numbered as `free` lists them.
    let site_of = |corner: usize| free.iter().position(|&k| k == corner).unwrap();
    // Each candidate: the corners each donor takes, the ligand's atoms
    // placed, the fit, the crowding.
    struct Candidate {
        slots: Vec<Vec<usize>>,
        atoms: Vec<DVec3>,
        error: f64,
        crowding: f64,
    }
    let mut candidates: Vec<Candidate> = Vec::new();
    let ways = assignments(&fitted.corners, weights, free);
    if m == 1 {
        // One donor: on its slot, turned about it to where it has most room.
        let d = &donors[0];
        for slots in ways {
            let site = slot_direction(&fitted.corners, &slots[0]);
            let lined_up = crate::place::rotation_between(d.direction, site);
            let anchor = centre + site * d.distance;
            let relative: Vec<DVec3> = frag.iter().map(|q| lined_up * (*q - d.centre)).collect();
            let turned = |degrees: f64| -> Vec<DVec3> {
                let turn = DQuat::from_axis_angle(site, degrees.to_radians());
                relative.iter().map(|q| anchor + turn * *q).collect()
            };
            let degrees = crate::place::best_turn(|d| room(&turned(d)));
            let atoms = turned(degrees);
            let crowding = room(&atoms);
            candidates.push(Candidate { slots, atoms, error: 0.0, crowding });
        }
    } else {
        // Several donors: the ligand turned as one piece so its donors'
        // directions fit the slots'; only the ways that fit about as well
        // as the best are placed.
        let from: Vec<DVec3> = donors.iter().map(|d| d.direction).collect();
        let mut fits: Vec<(Vec<Vec<usize>>, DQuat, f64)> = ways
            .into_iter()
            .map(|slots| {
                let targets: Vec<DVec3> = slots.iter().map(|s| slot_direction(&fitted.corners, s)).collect();
                let rotation = fit_rotation(&from, &targets);
                let turned: Vec<DVec3> = from.iter().map(|v| rotation * *v).collect();
                let error = angle_error(&turned, &targets);
                (slots, rotation, error)
            })
            .collect();
        let best = fits.iter().map(|f| f.2).fold(f64::INFINITY, f64::min);
        let limit = best.max(13.0) + 3.0;
        fits.retain(|f| f.2 <= limit);
        for (slots, rotation, error) in fits {
            // The ligand's metal point onto the metal, then moved out (or
            // in) along the slots' mean direction to its donors' lengths.
            let mut atoms: Vec<DVec3> = frag.iter().map(|q| centre + rotation * (*q - origin)).collect();
            let mean: DVec3 = slots.iter().map(|s| slot_direction(&fitted.corners, s)).sum();
            if mean.length() > 0.2 {
                let shift = donors.iter().map(|d| d.distance - (rotation * (d.centre - origin)).length()).sum::<f64>() / m as f64;
                let u = mean.normalize();
                atoms.iter_mut().for_each(|q| *q += u * shift);
            }
            let crowding = room(&atoms);
            candidates.push(Candidate { slots, atoms, error, crowding });
        }
    }
    // Best first: the fit (in steps of 2°), then the room.
    candidates.sort_by(|a, b| (a.error / 2.0).round().total_cmp(&(b.error / 2.0).round()).then(a.crowding.total_cmp(&b.crowding)));
    // One per distinct result (a symmetric ligand's equivalent ways).
    let mut kept: Vec<Candidate> = Vec::new();
    for c in candidates {
        if !kept.iter().any(|k| same_atoms(&fragment.atomic_numbers, &k.atoms, &c.atoms)) {
            kept.push(c);
        }
        if kept.len() >= 24 {
            break;
        }
    }
    let choices = kept
        .into_iter()
        .map(|c| {
            let targets: Vec<DVec3> = c.slots.iter().map(|s| slot_direction(&fitted.corners, s)).collect();
            LigandChoice {
                name: arrangement_name(&targets, shape),
                error_degrees: c.error,
                placement: bound(molecule, metal, fragment, donors, &c.atoms),
                sites: c.slots.iter().map(|s| s.iter().map(|&k| site_of(k)).collect()).collect(),
            }
        })
        .collect();
    LigandOptions { shape, sites: free.iter().map(|&k| (centre + fitted.corners[k] * 2.0).as_vec3()).collect(), choices, note: None }
}

/// Whether two placements of the same atoms coincide (each atom has one of
/// its element within 0.15 Å in the other).
fn same_atoms(z: &[u32], a: &[DVec3], b: &[DVec3]) -> bool {
    a.iter().enumerate().all(|(i, p)| b.iter().enumerate().any(|(j, q)| z[i] == z[j] && p.distance(*q) < 0.15))
}

/// "cis", "trans", "fac", "mer", or nothing.
fn arrangement_name(targets: &[DVec3], shape: MetalShape) -> String {
    let angles: Vec<f64> = (0..targets.len()).flat_map(|i| ((i + 1)..targets.len()).map(move |j| (i, j))).map(|(i, j)| targets[i].angle_between(targets[j]).to_degrees()).collect();
    let square = matches!(shape, MetalShape::SquarePlanar | MetalShape::SquarePyramidal | MetalShape::Octahedral);
    match targets.len() {
        2 if square && angles[0] < 100.0 => "cis".into(),
        2 if angles[0] > 150.0 => "trans".into(),
        3 if shape == MetalShape::Octahedral && angles.iter().any(|&a| a > 150.0) => "mer".into(),
        3 if shape == MetalShape::Octahedral => "fac".into(),
        _ => String::new(),
    }
}

/// `molecule` with the ligand's atoms (placed at `atoms`) added and bonded
/// to the metal: σ donors by a bond of the ligand's order, η donors through
/// each of their atoms.
fn bound(molecule: &Molecule, metal: usize, fragment: &Fragment, donors: &[Donor], atoms: &[DVec3]) -> Placement {
    let n = molecule.atomic_numbers.len();
    let mut atomic_numbers = molecule.atomic_numbers.clone();
    let mut positions = molecule.positions.clone();
    let mut new_bonds = molecule.bonds.clone();
    for (k, q) in atoms.iter().enumerate() {
        atomic_numbers.push(fragment.atomic_numbers[k]);
        positions.push(q.as_vec3());
    }
    for (a, b, order) in fragment.own_bonds() {
        new_bonds.push(Bond { atom_a: n + a, atom_b: n + b, order });
    }
    let order = fragment.attach.and_then(|a| BondOrder::from_value(a.order)).or(Some(BondOrder::Single));
    for d in donors {
        for &a in &d.atoms {
            new_bonds.push(Bond { atom_a: metal, atom_b: n + a, order: if d.atoms.len() > 1 { None } else { order } });
        }
    }
    Placement {
        molecule: Molecule { atomic_numbers, positions, bonds: new_bonds },
        atom_map: (0..n).map(Some).collect(),
        bond_map: (0..molecule.bonds.len()).map(Some).collect(),
        added: (n..n + atoms.len()).collect(),
    }
}

#[cfg(test)]
mod tests;
