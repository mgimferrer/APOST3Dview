//! What the Build window draws for a library entry: a skeletal 2D drawing
//! (atoms other than hydrogen, with their hydrogens counted on their labels
//! and their formal charges), where it binds (donor atoms, η groups, the
//! metal, an open bond), how it binds (κ or η, L/X type, charge) and the
//! section of its tab it is listed under.
//!
//! The 2D positions come from `assets/library-layouts.toml`, written once
//! by `library/draw_layouts.py` (RDKit); everything else is worked out here
//! from the entry itself. An own group has no stored layout: it is drawn
//! flat, from its 3D shape seen along its smallest spread.

use std::collections::{HashMap, HashSet, VecDeque};

use apost3dview_core::{perceive_bonds, BondOrder};
use glam::{Vec2, Vec3};
use serde::Deserialize;

use crate::library::{LibraryEntry, Tab};
use crate::place::FragmentKind;

/// An atom of the drawing.
#[derive(Debug, Clone, PartialEq)]
pub struct DepictedAtom {
    /// Its number in the entry (0-based).
    pub entry_atom: usize,
    pub atomic_number: u32,
    /// Hydrogens on it (drawn in its label: NH₂, OH).
    pub hydrogens: u32,
    /// Its formal charge, as drawn (an X donor's is left out: its bond to
    /// the metal is drawn as a line instead).
    pub charge: i32,
    /// Where it is drawn: bond length 1, y pointing down.
    pub at: Vec2,
}

/// How a ligand binds.
#[derive(Debug, Clone, PartialEq)]
pub struct Binding {
    /// "κC", "κ²N,N′", "κ³P,N,P′", "η⁵", "η²:η²".
    pub hapto: String,
    /// The covalent bond classification: "L", "L₂X", "LX".
    pub lx: String,
    /// The charge of the free ligand: 0, −1, −2, +1.
    pub charge: i32,
}

/// The drawing of a library entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Depiction {
    pub atoms: Vec<DepictedAtom>,
    /// Bonds between the drawn atoms (indices into `atoms`).
    pub bonds: Vec<(usize, usize, Option<BondOrder>)>,
    /// Its rings (up to eight atoms), each in order round the ring.
    pub rings: Vec<Vec<usize>>,
    /// The rings whose bonds are all aromatic: drawn with a circle.
    pub aromatic_rings: Vec<usize>,
    /// Where a ligand binds: one atom per donor, or a ring or double bond
    /// (η) per group (indices into `atoms`).
    pub donors: Vec<Vec<usize>>,
    /// The single-atom donors that are anionic (X): a line to the metal,
    /// not an arrow.
    pub x_donors: HashSet<usize>,
    /// Where the metal is drawn (ligands).
    pub metal: Option<Vec2>,
    /// The open bond of a group: from its atom (index into `atoms`) to here.
    pub open_bond: Option<(usize, Vec2)>,
    pub binding: Option<Binding>,
}

#[derive(Deserialize)]
struct Layout {
    atoms: Vec<usize>,
    at: Vec<[f32; 2]>,
    #[serde(default)]
    metal: Option<[f32; 2]>,
    #[serde(default)]
    open_bond: Option<[f32; 2]>,
}

#[derive(Deserialize)]
struct LayoutFile {
    layout: HashMap<String, Layout>,
}

fn layouts() -> &'static HashMap<String, Layout> {
    static LAYOUTS: std::sync::OnceLock<HashMap<String, Layout>> = std::sync::OnceLock::new();
    LAYOUTS.get_or_init(|| toml::from_str::<LayoutFile>(include_str!("../assets/library-layouts.toml")).expect("the library's layouts read").layout)
}

/// Whether the entry has a stored layout (every built-in entry has one).
pub fn has_layout(key: &str) -> bool {
    layouts().contains_key(key)
}

/// The η ligands' charges as free ligands: what the ring or chain is
/// counted as (the drawing's bonds don't say).
fn eta_charge(key: &str) -> i32 {
    match key {
        "cp" | "cp-star" | "indenyl" | "allyl" => -1,
        "tropylium" => 1,
        "cot" => -2,
        _ => 0,
    }
}

/// The usual valence of an element in a drawing, and the larger ones it
/// may have (S: 2, 4, 6; P: 3, 5).
fn valences(z: u32) -> Option<&'static [i32]> {
    Some(match z {
        1 | 9 | 17 | 35 | 53 => &[1],
        5 => &[3],
        6 | 14 => &[4],
        7 => &[3],
        8 => &[2],
        15 => &[3, 5],
        16 => &[2, 4, 6],
        _ => return None,
    })
}

fn order_value(order: Option<BondOrder>) -> f32 {
    match order {
        Some(BondOrder::Double) => 2.0,
        Some(BondOrder::Triple) => 3.0,
        Some(BondOrder::Aromatic) => 1.5,
        _ => 1.0,
    }
}

/// The formal charge of an atom with bonds adding to `valence`. A carbon
/// two short is a carbene (no charge); boron with four bonds is a borate.
fn formal_charge(z: u32, valence: i32) -> i32 {
    let Some(allowed) = valences(z) else { return 0 };
    if z == 5 {
        return -(valence - 3);
    }
    let usual = allowed[0];
    if valence < usual {
        if z == 6 && usual - valence == 2 { 0 } else { -(usual - valence) }
    } else {
        let fits = allowed.iter().copied().find(|&v| v >= valence).unwrap_or(*allowed.last().unwrap());
        valence - fits
    }
}

const SUPERSCRIPT: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
const SUBSCRIPT: [char; 10] = ['₀', '₁', '₂', '₃', '₄', '₅', '₆', '₇', '₈', '₉'];
const PRIMES: [&str; 4] = ["", "′", "″", "‴"];

fn superscript(n: usize) -> String {
    n.to_string().chars().map(|c| SUPERSCRIPT[c.to_digit(10).unwrap() as usize]).collect()
}

fn lx_text(l: i32, x: i32) -> String {
    let part = |letter: char, n: i32| match n {
        0 => String::new(),
        1 => letter.to_string(),
        n => format!("{letter}{}", n.to_string().chars().map(|c| SUBSCRIPT[c.to_digit(10).unwrap() as usize]).collect::<String>()),
    };
    format!("{}{}", part('L', l), part('X', x))
}

/// The rings of a graph of `n` atoms up to eight atoms: for each bond, the
/// shortest cycle through it; each ring once, in order round it.
fn small_rings(n: usize, bonds: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let mut neighbours = vec![Vec::new(); n];
    for &(a, b) in bonds {
        neighbours[a].push(b);
        neighbours[b].push(a);
    }
    let mut seen: HashSet<Vec<usize>> = HashSet::new();
    let mut rings = Vec::new();
    for &(a, b) in bonds {
        // The shortest path from b back to a without the bond itself.
        let mut previous = vec![usize::MAX; n];
        previous[b] = b;
        let mut queue = VecDeque::from([b]);
        while let Some(x) = queue.pop_front() {
            if x == a {
                break;
            }
            for &y in &neighbours[x] {
                if previous[y] == usize::MAX && !(x == b && y == a) {
                    previous[y] = x;
                    queue.push_back(y);
                }
            }
        }
        if previous[a] == usize::MAX {
            continue;
        }
        let mut ring = vec![a];
        let mut x = a;
        while x != b {
            x = previous[x];
            ring.push(x);
            if ring.len() > 8 {
                break;
            }
        }
        if ring.len() > 8 {
            continue;
        }
        let mut key = ring.clone();
        key.sort_unstable();
        if seen.insert(key) {
            rings.push(ring);
        }
    }
    rings
}

/// The entry's 2D positions: stored, or flat from its 3D shape (own
/// groups). Indexed by entry atom; hydrogens get none.
fn positions_2d(entry: &LibraryEntry, heavy: &[usize]) -> (HashMap<usize, Vec2>, Option<Vec2>, Option<Vec2>) {
    if let Some(layout) = layouts().get(&entry.key)
        && layout.atoms.len() == layout.at.len()
    {
        let at = layout.atoms.iter().zip(&layout.at).map(|(&a, &[x, y])| (a - 1, Vec2::new(x, y))).collect();
        return (at, layout.metal.map(Vec2::from_array), layout.open_bond.map(Vec2::from_array));
    }
    // Flat: seen along the direction the atoms spread least.
    let f = &entry.fragment;
    let points: Vec<Vec3> = heavy.iter().map(|&a| f.positions[a]).collect();
    let centre = points.iter().copied().sum::<Vec3>() / points.len().max(1) as f32;
    let (u, v) = spread_axes(&points, centre);
    let flat = |p: Vec3| Vec2::new((p - centre).dot(u), -(p - centre).dot(v));
    let mut lengths = Vec::new();
    for &(a, b, _) in &f.bonds {
        if f.atomic_numbers[a] != 1 && f.atomic_numbers[b] != 1 {
            lengths.push(flat(f.positions[a]).distance(flat(f.positions[b])));
        }
    }
    let scale = if lengths.is_empty() { 1.0 / 1.5 } else { 1.0 / (lengths.iter().sum::<f32>() / lengths.len() as f32).max(0.2) };
    let at = heavy.iter().map(|&a| (a, flat(f.positions[a]) * scale)).collect();
    let metal = f.coordination.as_ref().map(|c| flat(c.metal) * scale);
    let open = f.attach.map(|a| flat(f.positions[a.atom] + a.toward * 1.5) * scale);
    (at, metal, open)
}

/// The two directions the points spread most along.
fn spread_axes(points: &[Vec3], centre: Vec3) -> (Vec3, Vec3) {
    let mut m = glam::Mat3::ZERO;
    for p in points {
        let d = *p - centre;
        m += glam::Mat3::from_cols(d * d.x, d * d.y, d * d.z);
    }
    let largest = |m: glam::Mat3, start: Vec3| {
        let mut v = start;
        for _ in 0..60 {
            let w = m * v;
            if w.length() < 1e-9 {
                return start;
            }
            v = w.normalize();
        }
        v
    };
    let u = largest(m, Vec3::new(1.0, 0.3, 0.2).normalize());
    // Remove u's share, then the next.
    let lu = (m * u).dot(u);
    let m2 = m - glam::Mat3::from_cols(u * u.x, u * u.y, u * u.z) * lu;
    let mut v = largest(m2, u.any_orthonormal_vector());
    v = (v - u * v.dot(u)).normalize_or(u.any_orthonormal_vector());
    (u, v)
}

/// The drawing of `entry`.
pub fn depiction(entry: &LibraryEntry) -> Depiction {
    let f = &entry.fragment;
    let z = &f.atomic_numbers;
    let bonds: Vec<(usize, usize, Option<BondOrder>)> = if f.bonds.is_empty() {
        perceive_bonds(z, &f.positions).into_iter().map(|b| (b.atom_a, b.atom_b, b.order)).collect()
    } else {
        f.bonds.clone()
    };
    let heavy: Vec<usize> = (0..z.len()).filter(|&a| z[a] != 1 || z.len() == 1).collect();
    let index: HashMap<usize, usize> = heavy.iter().enumerate().map(|(k, &a)| (a, k)).collect();
    let mut hydrogens = vec![0u32; heavy.len()];
    let mut valence = vec![0.0f32; heavy.len()];
    let mut drawn_bonds = Vec::new();
    for &(a, b, order) in &bonds {
        match (index.get(&a), index.get(&b)) {
            (Some(&i), Some(&j)) => {
                drawn_bonds.push((i, j, order));
                valence[i] += order_value(order);
                valence[j] += order_value(order);
            }
            (Some(&i), None) | (None, Some(&i)) => {
                hydrogens[i] += 1;
                valence[i] += 1.0;
            }
            _ => {}
        }
    }
    // A group's open bond counts toward its atom's valence; a ligand's bond
    // to the metal doesn't (that is what makes an X donor anionic).
    let ligand = f.kind == FragmentKind::Ligand;
    if !ligand && let Some(a) = f.attach.and_then(|a| index.get(&a.atom)) {
        valence[*a] += f.attach.unwrap().order as f32;
    }
    let mut charges: Vec<i32> = heavy.iter().enumerate().map(|(k, &a)| formal_charge(z[a], valence[k].round() as i32)).collect();
    // The canceling pair of C≡O or C≡N-R is not drawn.
    for &(i, j, order) in &drawn_bonds {
        if order == Some(BondOrder::Triple) && charges[i] != 0 && charges[i] + charges[j] == 0 {
            charges[i] = 0;
            charges[j] = 0;
        }
    }
    let donors: Vec<Vec<usize>> = if !ligand {
        Vec::new()
    } else if let Some(c) = &f.coordination {
        c.donors.iter().map(|d| d.iter().filter_map(|a| index.get(a).copied()).collect()).collect()
    } else {
        f.attach.and_then(|a| index.get(&a.atom)).map(|&k| vec![vec![k]]).unwrap_or_default()
    };
    let eta = donors.iter().any(|d| d.len() > 1);
    let binding = ligand.then(|| {
        if eta {
            let q = eta_charge(&entry.key);
            let atoms: i32 = donors.iter().map(|d| d.len() as i32).sum();
            let x = (-q).max(0);
            let l = (atoms - q) / 2 - x;
            let hapto = donors.iter().map(|d| format!("η{}", superscript(d.len()))).collect::<Vec<_>>().join(":");
            Binding { hapto, lx: lx_text(l, x), charge: q }
        } else {
            let charge: i32 = charges.iter().sum();
            let x = (-charge).max(0).min(donors.len() as i32);
            let l = donors.len() as i32 - x;
            let mut count: HashMap<u32, usize> = HashMap::new();
            let names: Vec<String> = donors
                .iter()
                .map(|d| {
                    let el = apost3dview_core::element_data(z[heavy[d[0]]]).symbol;
                    let k = count.entry(z[heavy[d[0]]]).or_insert(0);
                    *k += 1;
                    format!("{el}{}", PRIMES[(*k - 1).min(3)])
                })
                .collect();
            let hapto = if donors.len() == 1 { format!("κ{}", names[0]) } else { format!("κ{}{}", superscript(donors.len()), names.join(",")) };
            Binding { hapto, lx: lx_text(l, x), charge }
        }
    });
    // An X donor's charge goes with its line to the metal; an η group's
    // charge is spread over it (the card says it).
    let mut x_donors = HashSet::new();
    for d in &donors {
        if d.len() == 1 && charges[d[0]] < 0 {
            x_donors.insert(d[0]);
            charges[d[0]] = 0;
        } else if d.len() > 1 {
            for &a in d {
                charges[a] = 0;
            }
        }
    }
    let (at, metal, open) = positions_2d(entry, &heavy);
    let atoms = heavy
        .iter()
        .enumerate()
        .map(|(k, &a)| DepictedAtom { entry_atom: a, atomic_number: z[a], hydrogens: hydrogens[k], charge: charges[k], at: at.get(&a).copied().unwrap_or(Vec2::ZERO) })
        .collect();
    let pairs: Vec<(usize, usize)> = drawn_bonds.iter().map(|&(a, b, _)| (a, b)).collect();
    let rings = small_rings(heavy.len(), &pairs);
    let aromatic: HashSet<(usize, usize)> = drawn_bonds.iter().filter(|b| b.2 == Some(BondOrder::Aromatic)).map(|&(a, b, _)| (a.min(b), a.max(b))).collect();
    let aromatic_rings = (0..rings.len())
        .filter(|&r| {
            let ring = &rings[r];
            (0..ring.len()).all(|t| {
                let (a, b) = (ring[t], ring[(t + 1) % ring.len()]);
                aromatic.contains(&(a.min(b), a.max(b)))
            })
        })
        .collect();
    let open_bond = if ligand || entry.tab == Tab::Molecules { None } else { f.attach.and_then(|a| index.get(&a.atom).copied()).zip(open) };
    Depiction { atoms, bonds: drawn_bonds, rings, aromatic_rings, donors, x_donors, metal: if ligand { metal } else { None }, open_bond, binding }
}

/// The sections of the Ligands tab, in order.
pub const LIGAND_SECTIONS: [&str; 10] = [
    "Carbon donors",
    "Carbenes",
    "Nitrogen donors",
    "Phosphorus donors",
    "Oxygen and sulfur donors",
    "Anionic",
    "Bidentate",
    "Pincers (mer)",
    "Facial tridentate",
    "Tetradentate and macrocycles",
];

/// The η ligands' section, last.
pub const PI_SECTION: &str = "π ligands";

/// The sections of the Groups tab, in order.
pub const GROUP_SECTIONS: [&str; 6] = ["Alkyl", "Aryl", "Alkenyl, alkynyl, cyano", "Carbonyl", "O, N, S", "Si, B, P"];

/// The section of its tab `entry` is listed under ("" for tabs without
/// sections: Rings, Molecules, Mine).
pub fn section(entry: &LibraryEntry, drawing: &Depiction) -> &'static str {
    let f = &entry.fragment;
    match entry.tab {
        Tab::Ligands => {
            let donors = &drawing.donors;
            if donors.iter().any(|d| d.len() > 1) {
                return PI_SECTION;
            }
            match donors.len() {
                0 | 1 => {
                    let Some(&d) = donors.first().and_then(|d| d.first()) else { return LIGAND_SECTIONS[0] };
                    let atom = &drawing.atoms[d];
                    let heavy_neighbours = drawing.bonds.iter().filter(|b| b.0 == d || b.1 == d).count();
                    let carbene = atom.atomic_number == 6 && atom.hydrogens == 0 && heavy_neighbours == 2 && drawing.bonds.iter().filter(|b| b.0 == d || b.1 == d).all(|b| b.2 != Some(BondOrder::Double) && b.2 != Some(BondOrder::Triple));
                    if carbene {
                        "Carbenes"
                    } else if drawing.binding.as_ref().is_some_and(|b| b.charge < 0) {
                        "Anionic"
                    } else {
                        match atom.atomic_number {
                            6 => "Carbon donors",
                            7 => "Nitrogen donors",
                            15 => "Phosphorus donors",
                            _ => "Oxygen and sulfur donors",
                        }
                    }
                }
                2 => "Bidentate",
                3 => {
                    // Two donors across the metal (pincers about 150 degrees, terpy 166):
                    // meridional; facial ones about 90.
                    let Some(c) = &f.coordination else { return "Facial tridentate" };
                    let dirs: Vec<Vec3> = c.donors.iter().map(|d| (f.positions[d[0]] - c.metal).normalize()).collect();
                    let widest = (0..3).flat_map(|i| (i + 1..3).map(move |j| (i, j))).map(|(i, j)| dirs[i].angle_between(dirs[j]).to_degrees()).fold(0.0, f32::max);
                    if widest > 120.0 { "Pincers (mer)" } else { "Facial tridentate" }
                }
                _ => "Tetradentate and macrocycles",
            }
        }
        Tab::Groups => {
            let Some(attach) = f.attach else { return GROUP_SECTIONS[0] };
            let a = attach.atom;
            match f.atomic_numbers[a] {
                5 | 14 | 15 => "Si, B, P",
                7 | 8 | 16 => "O, N, S",
                _ => {
                    let own: Vec<&(usize, usize, Option<BondOrder>)> = f.bonds.iter().filter(|b| b.0 == a || b.1 == a).collect();
                    let other = |b: &(usize, usize, Option<BondOrder>)| if b.0 == a { b.1 } else { b.0 };
                    if own.iter().any(|b| b.2 == Some(BondOrder::Aromatic)) {
                        "Aryl"
                    } else if own.iter().any(|b| b.2 == Some(BondOrder::Double) && f.atomic_numbers[other(b)] == 8) {
                        "Carbonyl"
                    } else if own.iter().any(|b| matches!(b.2, Some(BondOrder::Double) | Some(BondOrder::Triple))) {
                        "Alkenyl, alkynyl, cyano"
                    } else {
                        "Alkyl"
                    }
                }
            }
        }
        _ => "",
    }
}

#[cfg(test)]
mod tests;
