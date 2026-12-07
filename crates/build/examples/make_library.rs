//! Writes `crates/build/assets/library.toml`, the Build window's groups,
//! rings, ligands and molecules, from their sources:
//!
//! - Avogadro's fragment collection (github.com/OpenChemistry/fragments,
//!   BSD-3-Clause, licence in `assets/library-avogadro-LICENSE.txt`): its
//!   `.cjson` files mark the attaching atom with a dummy atom;
//! - PubChem 3D conformers (public domain), listed in `library/pubchem.txt`
//!   and downloaded by `library/fetch_pubchem.sh`;
//! - the cAAC and its Dipp groups from the DFT structure of Be(cAAC)2
//!   (M. Gimferrer et al., Chem. Sci. 2022, 13, 6583);
//! - groups composed here from those with `place`, then tidied with
//!   `clean` (NHCs, NMe2, SiMe3, PPh2, ...), and the pincers, dppe, Cp*,
//!   C6Me6 and p-cymene (see `library/README.md`).
//!
//! ```text
//! cargo run -p apost3dview-build --example make_library -- \
//!     <avogadro fragments folder> <pubchem folder> <Be-cAAC .fchk>
//! ```

use std::path::{Path, PathBuf};

use apost3dview_build::{
    add_hydrogens, analyze, PROGRAM_TOLERANCE, clean, Coordination, element_fragment, free_direction, place, write_library, Attachment, CleanOptions, Fragment, FragmentKind, Graph, LibraryEntry, Site, Tab, View,
};
use apost3dview_core::{atomic_number_from_symbol, perceive_bonds, Bond, BondOrder, Molecule};
use glam::Vec3;

struct Sources {
    avogadro: PathBuf,
    pubchem: PathBuf,
    caac: PathBuf,
}

fn pairs(z: &[u32], p: &[Vec3]) -> Vec<(usize, usize)> {
    perceive_bonds(z, p).iter().map(|b| (b.atom_a, b.atom_b)).collect()
}

/// An Avogadro fragment: its dummy atom (element 0) marks where it bonds.
fn avogadro(dir: &Path, name: &str, kind: FragmentKind) -> Fragment {
    let text = std::fs::read_to_string(dir.join(format!("{name}.cjson"))).unwrap_or_else(|e| panic!("{name}: {e}"));
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let numbers: Vec<u32> = json["atoms"]["elements"]["number"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect();
    let coords: Vec<f32> = json["atoms"]["coords"]["3d"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
    let index: Vec<usize> = json["bonds"]["connections"]["index"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
    let orders: Vec<f64> = json["bonds"]["order"].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap()).collect()).unwrap_or_else(|| vec![1.0; index.len() / 2]);
    let at = |k: usize| Vec3::new(coords[3 * k], coords[3 * k + 1], coords[3 * k + 2]);
    let dummy = numbers.iter().position(|&z| z == 0).unwrap_or_else(|| panic!("{name}: no dummy atom"));
    let (attach, order) = (0..index.len() / 2)
        .find_map(|k| match (index[2 * k], index[2 * k + 1]) {
            (a, b) if a == dummy => Some((b, orders[k])),
            (a, b) if b == dummy => Some((a, orders[k])),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{name}: dummy atom not bonded"));
    let kept: Vec<usize> = (0..numbers.len()).filter(|&k| numbers[k] != 0).collect();
    let toward = (at(dummy) - at(attach)).normalize();
    let index_of = |k: usize| kept.iter().position(|&x| x == k);
    let bonds = (0..index.len() / 2).filter_map(|k| Some((index_of(index[2 * k])?, index_of(index[2 * k + 1])?, BondOrder::from_value(orders[k])))).collect();
    Fragment {
        kind,
        atomic_numbers: kept.iter().map(|&k| numbers[k]).collect(),
        positions: kept.iter().map(|&k| at(k) - at(attach)).collect(),
        attach: Some(Attachment { atom: index_of(attach).unwrap(), toward, order }),
        bonds,
        coordination: None,
    }
}

type Bonds = Vec<(usize, usize, Option<BondOrder>)>;

/// A PubChem 3D conformer (SDF, V2000), with its bonds' orders.
fn sdf(dir: &Path, key: &str) -> (Vec<u32>, Vec<Vec3>, Bonds) {
    let text = std::fs::read_to_string(dir.join(format!("{key}.sdf"))).unwrap_or_else(|e| panic!("{key}: {e} (run library/fetch_pubchem.sh)"));
    let lines: Vec<&str> = text.lines().collect();
    let count: usize = lines[3][..3].trim().parse().unwrap();
    let mut z = Vec::new();
    let mut p = Vec::new();
    for line in &lines[4..4 + count] {
        let parts: Vec<&str> = line.split_whitespace().collect();
        p.push(Vec3::new(parts[0].parse().unwrap(), parts[1].parse().unwrap(), parts[2].parse().unwrap()));
        z.push(atomic_number_from_symbol(parts[3]).unwrap());
    }
    let bond_count: usize = lines[3][3..6].trim().parse().unwrap();
    let bonds = lines[4 + count..4 + count + bond_count]
        .iter()
        .map(|line| {
            let field = |k: usize| line[3 * k..3 * k + 3].trim().parse::<usize>().unwrap();
            let order = match field(2) {
                1 => BondOrder::Single,
                2 => BondOrder::Double,
                3 => BondOrder::Triple,
                _ => BondOrder::Aromatic,
            };
            (field(0) - 1, field(1) - 1, Some(order))
        })
        .collect();
    (z, p, bonds)
}

fn centred(p: &[Vec3]) -> Vec<Vec3> {
    let c = p.iter().copied().sum::<Vec3>() / p.len() as f32;
    p.iter().map(|v| *v - c).collect()
}

fn whole(z: Vec<u32>, p: Vec<Vec3>, bonds: Bonds) -> Fragment {
    Fragment { kind: FragmentKind::Molecule, positions: centred(&p), atomic_numbers: z, attach: None, bonds, coordination: None }
}

/// A ligand bonding through `donor`, toward its lone pair.
fn ligand(z: Vec<u32>, p: Vec<Vec3>, bonds: Bonds, donor: usize) -> Fragment {
    let toward = free_direction(&z, &p, &pairs(&z, &p), donor, 1.0, View::default());
    let p: Vec<Vec3> = p.iter().map(|v| *v - p[donor]).collect();
    Fragment { kind: FragmentKind::Ligand, atomic_numbers: z, positions: p, attach: Some(Attachment { atom: donor, toward, order: 1.0 }), bonds, coordination: None }
}

/// The only atom of element `element` with `neighbours` neighbours.
fn find(z: &[u32], p: &[Vec3], element: u32, neighbours: usize) -> usize {
    let bonds = pairs(z, p);
    let count = |i: usize| bonds.iter().filter(|&&(a, b)| a == i || b == i).count();
    let found: Vec<usize> = (0..z.len()).filter(|&i| z[i] == element && count(i) == neighbours).collect();
    assert_eq!(found.len(), 1, "element {element} with {neighbours} neighbours: {found:?}");
    found[0]
}

/// `base` with the hydrogens bonded to `on` (atoms of `base`) replaced by
/// `group`, one per hydrogen, then tidied. The attaching atom and its
/// direction are kept (groups get a hydrogen on their open bond while
/// cleaning).
fn substituted(base: &Fragment, on: &[usize], group: &Fragment) -> Fragment {
    let mut z = base.atomic_numbers.clone();
    let mut p = base.positions.clone();
    // While composing, the open bond holds an atom: a hydrogen for a group,
    // a metal for a ligand (so nothing turns into the metal's place).
    // A ligand bonding through several atoms keeps its bonding atoms where
    // they are (held while tidying), so its metal stays where it was.
    let donor_atoms: Vec<usize> = base.coordination.as_ref().map(|c| c.donors.concat()).unwrap_or_default();
    let cap = base.attach.map(|a| {
        let element = if base.kind == FragmentKind::Ligand { 26 } else { 1 };
        let length = if element == 26 { 2.0 } else { apost3dview_build::bond_length(z[a.atom], 1, a.order) as f32 };
        z.push(element);
        p.push(p[a.atom] + a.toward * length);
        z.len() - 1
    });
    let mut molecule = if base.bonds.is_empty() {
        Molecule::from_atoms(z, p)
    } else {
        let mut bonds: Vec<Bond> = base.bonds.iter().map(|&(a, b, order)| Bond { atom_a: a, atom_b: b, order }).collect();
        if let (Some(c), Some(a)) = (cap, base.attach) {
            bonds.push(Bond { atom_a: a.atom, atom_b: c, order: Some(BondOrder::Single) });
        }
        Molecule { atomic_numbers: z, positions: p, bonds }
    };

    let mut track: Vec<usize> = (0..molecule.atomic_numbers.len()).collect();
    for &atom in on {
        let bonds: Vec<(usize, usize)> = molecule.bonds.iter().map(|b| (b.atom_a, b.atom_b)).collect();
        let host = track[atom];
        let hydrogen = bonds
            .iter()
            .filter_map(|&(a, b)| if a == host { Some(b) } else if b == host { Some(a) } else { None })
            .find(|&h| molecule.atomic_numbers[h] == 1 && Some(h) != cap.map(|c| track[c]))
            .unwrap_or_else(|| panic!("no hydrogen left on atom {atom}"));
        let placed = place(&molecule, &bonds, group, Site::Replace(hydrogen), View::default()).unwrap();
        track = track.iter().map(|&t| placed.atom_map.get(t).copied().flatten().unwrap_or(usize::MAX)).collect();
        molecule = placed.molecule;
    }
    let bonds: Vec<(usize, usize)> = molecule.bonds.iter().map(|b| (b.atom_a, b.atom_b)).collect();
    let held: Vec<usize> = cap.map(|c| track[c]).into_iter().chain(donor_atoms.iter().map(|&d| track[d])).collect();
    let orders = molecule.bonds.iter().filter_map(|b| Some((b.atom_a, b.atom_b, b.order?.value()))).collect();
    let tidy = clean(&molecule.atomic_numbers, &molecule.positions, &bonds, &CleanOptions { twist: true, held, orders, ..Default::default() }).positions;
    let attach = base.attach.map(|a| track[a.atom]);
    let mut keep: Vec<usize> = (0..tidy.len()).collect();
    let toward = match (cap.map(|c| track[c]), attach) {
        (Some(c), Some(a)) => {
            keep.retain(|&k| k != c);
            Some((tidy[c] - tidy[a]).normalize())
        }
        _ => None,
    };
    let origin = attach.map_or(Vec3::ZERO, |a| tidy[a]);
    let coordination = base.coordination.as_ref().map(|c| Coordination {
        metal: c.metal - origin,
        donors: c.donors.iter().map(|d| d.iter().map(|&a| keep.iter().position(|&k| k == track[a]).unwrap()).collect()).collect(),
    });
    Fragment {
        kind: base.kind,
        atomic_numbers: keep.iter().map(|&k| molecule.atomic_numbers[k]).collect(),
        positions: keep.iter().map(|&k| tidy[k] - origin).collect(),
        attach: attach.zip(toward).map(|(a, t)| Attachment { atom: keep.iter().position(|&k| k == a).unwrap(), toward: t, order: base.attach.unwrap().order }),
        bonds: molecule
            .bonds
            .iter()
            .filter_map(|b| Some((keep.iter().position(|&k| k == b.atom_a)?, keep.iter().position(|&k| k == b.atom_b)?, b.order)))
            .collect(),
        coordination,
    }
}

/// The cAAC of the Be(cAAC)2 structure (bonding through its carbene C,
/// toward Be) and one of its Dipp groups (bonding through the ipso C,
/// toward N).
fn caac_and_dipp(path: &Path) -> (Fragment, Fragment) {
    let m = Molecule::from_fchk(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let (z, p) = (&m.atomic_numbers, &m.positions);
    let bonds = pairs(z, p);
    let graph = Graph::new(z.len(), bonds.iter().copied());
    let be = z.iter().position(|&x| x == 4).expect("a Be atom");
    let neighbours = |i: usize| -> Vec<usize> { bonds.iter().filter_map(|&(a, b)| if a == i { Some(b) } else if b == i { Some(a) } else { None }).collect() };
    let carbene = *neighbours(be).iter().filter(|&&c| z[c] == 6).min().expect("a carbene C on Be");
    let caac = graph.side(be, carbene).expect("the cAAC is a side");
    // Bonds by distance; the benzene rings' (two three-connected carbons,
    // short) aromatic, the others single.
    let order_of = |a: usize, b: usize| {
        let aromatic = z[a] == 6 && z[b] == 6 && neighbours(a).len() == 3 && neighbours(b).len() == 3 && p[a].distance(p[b]) < 1.45;
        Some(if aromatic { BondOrder::Aromatic } else { BondOrder::Single })
    };
    let fragment_of = |atoms: &[usize], attach: usize, toward_atom: usize, kind: FragmentKind| Fragment {
        kind,
        atomic_numbers: atoms.iter().map(|&a| z[a]).collect(),
        positions: atoms.iter().map(|&a| p[a] - p[attach]).collect(),
        attach: Some(Attachment { atom: atoms.iter().position(|&a| a == attach).unwrap(), toward: (p[toward_atom] - p[attach]).normalize(), order: 1.0 }),
        bonds: bonds
            .iter()
            .filter_map(|&(a, b)| Some((atoms.iter().position(|&x| x == a)?, atoms.iter().position(|&x| x == b)?, order_of(a, b))))
            .collect(),
        coordination: None,
    };
    let n = *neighbours(carbene).iter().find(|&&a| z[a] == 7).expect("the cAAC N");
    let ipso = *neighbours(n).iter().find(|&&a| a != carbene && z[a] == 6 && neighbours(a).len() == 3).expect("the Dipp ipso C");
    let dipp = graph.side(n, ipso).expect("the Dipp is a side");
    (fragment_of(&caac, carbene, be, FragmentKind::Ligand), fragment_of(&dipp, ipso, n, FragmentKind::Group))
}

/// An N-heterocyclic carbene from a ring whose C between the two N lost
/// its hydrogens: `ring` (imidazole or imidazolidine) with R on both N.
fn nhc(ring: (Vec<u32>, Vec<Vec3>, Bonds), r: Option<&Fragment>) -> Fragment {
    let (mut z, mut p, _) = ring;
    let bonds = pairs(&z, &p);
    let neighbours = |i: usize| -> Vec<usize> { bonds.iter().filter_map(|&(a, b)| if a == i { Some(b) } else if b == i { Some(a) } else { None }).collect() };
    let carbene = (0..z.len()).find(|&i| z[i] == 6 && neighbours(i).iter().filter(|&&j| z[j] == 7).count() == 2).expect("the C between the N");
    let nitrogens: Vec<usize> = neighbours(carbene).into_iter().filter(|&j| z[j] == 7).collect();
    // Imidazole has one N without H: give it one.
    for &nn in &nitrogens {
        if !neighbours(nn).iter().any(|&j| z[j] == 1) {
            let m = Molecule::from_atoms(z.clone(), p.clone());
            let b: Vec<(usize, usize)> = m.bonds.iter().map(|b| (b.atom_a, b.atom_b)).collect();
            let placed = place(&m, &b, &element_fragment(1), Site::On(nn), View::default()).unwrap();
            z = placed.molecule.atomic_numbers;
            p = placed.molecule.positions;
        }
    }
    let gone: Vec<usize> = neighbours(carbene).into_iter().filter(|&j| z[j] == 1).collect();
    let keep: Vec<usize> = (0..z.len()).filter(|k| !gone.contains(k)).collect();
    let index = |a: usize| keep.iter().position(|&k| k == a).unwrap();
    let (z, p): (Vec<u32>, Vec<Vec3>) = keep.iter().map(|&k| (z[k], p[k])).unzip();
    // The carbene's ring: C4=C5 double in an imidazol-2-ylidene (short),
    // every other bond single.
    let bonds: Bonds = pairs(&z, &p)
        .into_iter()
        .map(|(a, b)| {
            let double = z[a] == 6 && z[b] == 6 && p[a].distance(p[b]) < 1.42;
            (a, b, Some(if double { BondOrder::Double } else { BondOrder::Single }))
        })
        .collect();
    let base = ligand(z, p, bonds, index(carbene));
    match r {
        Some(group) => substituted(&base, &[index(nitrogens[0]), index(nitrogens[1])], group),
        None => base,
    }
}

/// An Avogadro ligand bonding through several atoms. Chelates: one dummy
/// atom (the metal) bonded to every donor. η ligands (`hapto`: how many
/// atoms bond): two dummies, the metal and the ring's centre; the bonding
/// atoms are the `hapto` heavy atoms nearest the metal, one donor per
/// piece of them (cyclooctadiene: two C=C). Donors are listed central one
/// first (the one along the donors' mean direction: a pincer's middle).
fn avogadro_multi(dir: &Path, name: &str, hapto: Option<usize>) -> Fragment {
    let text = std::fs::read_to_string(dir.join(format!("{name}.cjson"))).unwrap_or_else(|e| panic!("{name}: {e}"));
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let numbers: Vec<u32> = json["atoms"]["elements"]["number"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect();
    let coords: Vec<f32> = json["atoms"]["coords"]["3d"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
    let index: Vec<usize> = json["bonds"]["connections"]["index"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect();
    let orders: Vec<f64> = json["bonds"]["order"].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap()).collect()).unwrap_or_else(|| vec![1.0; index.len() / 2]);
    let at = |k: usize| Vec3::new(coords[3 * k], coords[3 * k + 1], coords[3 * k + 2]);
    let dummies: Vec<usize> = (0..numbers.len()).filter(|&k| numbers[k] == 0).collect();
    let kept: Vec<usize> = (0..numbers.len()).filter(|&k| numbers[k] != 0).collect();
    let index_of = |k: usize| kept.iter().position(|&x| x == k);
    let mut bonds: Bonds = (0..index.len() / 2).filter_map(|k| Some((index_of(index[2 * k])?, index_of(index[2 * k + 1])?, BondOrder::from_value(orders[k])))).collect();
    let (metal, mut donors): (Vec3, Vec<Vec<usize>>) = match hapto {
        None => {
            assert_eq!(dummies.len(), 1, "{name}: one dummy atom");
            let d = dummies[0];
            let donors = (0..index.len() / 2)
                .filter_map(|k| match (index[2 * k], index[2 * k + 1]) {
                    (a, b) if a == d => index_of(b),
                    (a, b) if b == d => index_of(a),
                    _ => None,
                })
                .map(|a| vec![a])
                .collect();
            (at(d), donors)
        }
        Some(count) => {
            let heavy: Vec<usize> = kept.iter().copied().filter(|&k| numbers[k] > 1).collect();
            let centre = heavy.iter().map(|&k| at(k)).sum::<Vec3>() / heavy.len() as f32;
            let metal = *dummies.iter().max_by(|&&a, &&b| at(a).distance(centre).total_cmp(&at(b).distance(centre))).unwrap();
            let mut near = heavy.clone();
            near.sort_by(|&a, &b| at(a).distance(at(metal)).total_cmp(&at(b).distance(at(metal))));
            near.truncate(count);
            // One donor per connected piece of the bonding atoms.
            let near: Vec<usize> = near.iter().map(|&k| index_of(k).unwrap()).collect();
            let mut donors: Vec<Vec<usize>> = Vec::new();
            for &a in &near {
                let joined: Vec<usize> = donors.iter().enumerate().filter(|(_, d)| d.iter().any(|&x| bonds.iter().any(|&(p, q, _)| (p, q) == (a, x) || (p, q) == (x, a)))).map(|(i, _)| i).collect();
                match joined.as_slice() {
                    [] => donors.push(vec![a]),
                    [first, rest @ ..] => {
                        let mut merged = std::mem::take(&mut donors[*first]);
                        merged.push(a);
                        for &r in rest.iter().rev() {
                            merged.extend(donors.remove(r));
                        }
                        donors[*first] = merged;
                    }
                }
            }
            donors.retain(|d| !d.is_empty());
            for d in &mut donors {
                d.sort_unstable();
            }
            // A ring bonded through all its atoms (Cp, arenes, C7H7, COT)
            // is aromatic, whatever Kekulé structure the file draws.
            for d in &donors {
                let inside: Vec<usize> = (0..bonds.len()).filter(|&k| d.contains(&bonds[k].0) && d.contains(&bonds[k].1)).collect();
                if d.len() >= 5 && inside.len() == d.len() {
                    for k in inside {
                        bonds[k].2 = Some(BondOrder::Aromatic);
                    }
                }
            }
            (at(metal), donors)
        }
    };
    let positions: Vec<Vec3> = kept.iter().map(|&k| at(k) - metal).collect();
    let centre_of = |d: &Vec<usize>| d.iter().map(|&a| positions[a]).sum::<Vec3>() / d.len() as f32;
    let mean: Vec3 = donors.iter().map(|d| centre_of(d).normalize()).sum();
    if donors.len() > 2 && mean.length() > 0.1 {
        let m = mean.normalize();
        let first = (0..donors.len()).max_by(|&a, &b| centre_of(&donors[a]).normalize().dot(m).total_cmp(&centre_of(&donors[b]).normalize().dot(m))).unwrap();
        let central = donors.remove(first);
        donors.insert(0, central);
    }
    Fragment {
        kind: FragmentKind::Ligand,
        atomic_numbers: kept.iter().map(|&k| numbers[k]).collect(),
        positions,
        attach: None,
        bonds,
        coordination: Some(Coordination { metal: Vec3::ZERO, donors }),
    }
}

/// A mer pincer: a six-membered ring whose atom 0 is the central donor,
/// with an arm on atoms 1 and 5 (ring atom, linker, donor), each arm closing
/// a five-membered ring with the metal. `extra`: a five-membered ring the
/// donor and linker belong to (an NHC or cAAC: its other three atoms from
/// the donor round to the linker, and the four bonds' orders). `groups`:
/// which atoms' hydrogens become which group (donor, linker, extra atom k).
struct Pincer<'a> {
    ring: [u32; 6],
    linker: u32,
    donor: u32,
    linker_donor: BondOrder,
    extra: Option<([u32; 3], [BondOrder; 4])>,
    groups: Vec<(Arm, &'a Fragment)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Arm {
    Donor,
    Linker,
    Extra(usize),
}

/// The vertices of a regular polygon of `n` sides on the edge a-b (in the
/// xy plane), on the side away from `away`: a, b, then the others in turn.
fn polygon_on_edge(a: Vec3, b: Vec3, n: usize, away: Vec3) -> Vec<Vec3> {
    let turn = std::f32::consts::TAU / n as f32;
    let walk = |sign: f32| {
        let mut points = vec![a, b];
        for _ in 2..n {
            let (p, q) = (points[points.len() - 2], points[points.len() - 1]);
            let d = q - p;
            let (s, c) = (sign * turn).sin_cos();
            points.push(q + Vec3::new(d.x * c - d.y * s, d.x * s + d.y * c, 0.0));
        }
        points
    };
    let centre = |pts: &[Vec3]| pts.iter().copied().sum::<Vec3>() / pts.len() as f32;
    let (left, right) = (walk(1.0), walk(-1.0));
    if centre(&left).distance(away) > centre(&right).distance(away) { left } else { right }
}

/// A pincer composed on a placeholder Pd (with a Cl across from the central
/// donor), tidied by Clean with ideal metals; then the Pd and Cl removed
/// and the Pd's place kept as where the metal sits.
fn pincer(spec: &Pincer) -> Fragment {
    let edge = 1.40f32;
    // The central ring: atom 0 at the origin, the ring toward -x.
    let ring_centre = Vec3::new(-edge, 0.0, 0.0);
    let ring: Vec<Vec3> = (0..6).map(|k| ring_centre + edge * Vec3::new((60.0 * k as f32).to_radians().cos(), (60.0 * k as f32).to_radians().sin(), 0.0)).collect();
    let mut z: Vec<u32> = spec.ring.to_vec();
    let mut p = ring.clone();
    let mut bonds: Vec<Bond> = (0..6).map(|k| Bond { atom_a: k, atom_b: (k + 1) % 6, order: Some(BondOrder::Aromatic) }).collect();
    let mut metal_points = Vec::new();
    let mut arms = Vec::new();
    for side in [1usize, 5] {
        // The chelate ring: centre donor, ring atom, linker, donor, metal.
        let five = polygon_on_edge(ring[0], ring[side], 5, ring_centre);
        let (linker, donor) = (z.len(), z.len() + 1);
        z.extend([spec.linker, spec.donor]);
        p.extend([five[2], five[3]]);
        bonds.push(Bond { atom_a: side, atom_b: linker, order: Some(BondOrder::Single) });
        bonds.push(Bond { atom_a: linker, atom_b: donor, order: Some(spec.linker_donor) });
        metal_points.push(five[4]);
        let mut extra = Vec::new();
        if let Some((atoms, orders)) = spec.extra {
            let other = polygon_on_edge(p[donor], p[linker], 5, five[4]);
            let first = z.len();
            z.extend(atoms);
            p.extend(&other[2..5]);
            extra = (first..first + 3).collect();
            let chain = [donor, first, first + 1, first + 2, linker];
            for k in 0..4 {
                bonds.push(Bond { atom_a: chain[k], atom_b: chain[k + 1], order: Some(orders[k]) });
            }
        }
        arms.push((linker, donor, extra));
    }
    let metal_at = (metal_points[0] + metal_points[1]) * 0.5;
    let metal = z.len();
    z.push(46);
    p.push(metal_at);
    let chloride = z.len();
    z.push(17);
    p.push(metal_at + (metal_at - ring[0]).normalize() * 2.3);
    for d in [0, arms[0].1, arms[1].1, chloride] {
        bonds.push(Bond { atom_a: metal, atom_b: d, order: Some(BondOrder::Single) });
    }
    let mut m = Molecule { atomic_numbers: z, positions: p, bonds };
    // Hydrogens everywhere but on the donors that bond as carbon (the
    // deprotonated ring carbon, carbenes) and the metal.
    let pairs = |m: &Molecule| -> Vec<(usize, usize)> { m.bonds.iter().map(|b| (b.atom_a, b.atom_b)).collect() };
    let skip: Vec<usize> = [0, arms[0].1, arms[1].1].into_iter().filter(|&a| m.atomic_numbers[a] == 6).chain([metal, chloride]).collect();
    let targets: Vec<usize> = (0..m.atomic_numbers.len()).filter(|a| !skip.contains(a)).collect();
    let mut track: Vec<usize> = (0..m.atomic_numbers.len()).collect();
    let step = add_hydrogens(&m, &pairs(&m), &targets, View::default());
    track = track.iter().map(|&t| step.atom_map[t].unwrap()).collect();
    m = step.molecule;
    // Groups in place of hydrogens.
    for &(arm, group) in &spec.groups {
        for (linker, donor, extra) in &arms {
            let host = match arm {
                Arm::Donor => *donor,
                Arm::Linker => *linker,
                Arm::Extra(k) => extra[k],
            };
            loop {
                let at = track[host];
                let pairs = pairs(&m);
                let hydrogen = pairs.iter().filter_map(|&(a, b)| if a == at { Some(b) } else if b == at { Some(a) } else { None }).find(|&h| m.atomic_numbers[h] == 1);
                let Some(h) = hydrogen else { break };
                let placed = place(&m, &pairs, group, Site::Replace(h), View::default()).unwrap();
                track = track.iter().map(|&t| placed.atom_map[t].unwrap_or(usize::MAX)).collect();
                m = placed.molecule;
            }
        }
    }
    let (metal, chloride) = (track[metal], track[chloride]);
    let orders = m.bonds.iter().filter_map(|b| Some((b.atom_a, b.atom_b, b.order?.value()))).collect();
    let options = CleanOptions { twist: true, ideal_metals: true, held: vec![metal, chloride], orders, ..Default::default() };
    let mut positions = m.positions.clone();
    for _ in 0..3 {
        positions = clean(&m.atomic_numbers, &positions, &pairs(&m), &options).positions;
    }
    let keep: Vec<usize> = (0..m.atomic_numbers.len()).filter(|&k| k != metal && k != chloride).collect();
    let origin = positions[metal];
    let new_index = |k: usize| keep.iter().position(|&x| x == k).unwrap();
    let donors = vec![vec![new_index(track[0])], vec![new_index(track[arms[0].1])], vec![new_index(track[arms[1].1])]];
    Fragment {
        kind: FragmentKind::Ligand,
        atomic_numbers: keep.iter().map(|&k| m.atomic_numbers[k]).collect(),
        positions: keep.iter().map(|&k| positions[k] - origin).collect(),
        attach: None,
        bonds: m.bonds.iter().filter_map(|b| Some((keep.iter().position(|&k| k == b.atom_a)?, keep.iter().position(|&k| k == b.atom_b)?, b.order))).collect(),
        coordination: Some(Coordination { metal: Vec3::ZERO, donors }),
    }
}

/// A ligand tidied by Clean with a placeholder metal bonded to its donors,
/// both held (so its other atoms keep clear of the metal).
fn tidied(mut f: Fragment) -> Fragment {
    let c = f.coordination.clone().unwrap();
    let n = f.atomic_numbers.len();
    let mut z = f.atomic_numbers.clone();
    z.push(26);
    let mut positions = f.positions.clone();
    positions.push(c.metal);
    let mut pairs: Vec<(usize, usize)> = f.bonds.iter().map(|&(a, b, _)| (a, b)).collect();
    pairs.extend(c.donors.concat().into_iter().map(|d| (d, n)));
    let held: Vec<usize> = c.donors.concat().into_iter().chain([n]).collect();
    let orders = f.bonds.iter().filter_map(|&(a, b, o)| Some((a, b, o?.value()))).collect();
    let options = CleanOptions { twist: true, held, orders, ..Default::default() };
    for _ in 0..3 {
        positions = clean(&z, &positions, &pairs, &options).positions;
    }
    positions.truncate(n);
    f.positions = positions;
    f
}

/// A bidentate ligand closing a five-membered ring with the metal (M, donor,
/// linker, linker, donor), composed on a placeholder square-planar Pd (two
/// Cl across from the donors) and tidied; `group` replaces the donors'
/// hydrogens.
fn chelate_five(donor: u32, linker: u32, group: &Fragment) -> Fragment {
    let five = polygon_on_edge(Vec3::ZERO, Vec3::new(1.5, 0.0, 0.0), 5, Vec3::new(0.0, -5.0, 0.0));
    // five[0] is the metal; then donor, linker, linker, donor.
    let mut z = vec![46, donor, linker, linker, donor, 17, 17];
    let metal = five[0];
    let away = |d: Vec3| metal + (metal - d).normalize() * 2.3;
    let mut p = vec![metal, five[1], five[2], five[3], five[4], away(five[1]), away(five[4])];
    let single = Some(BondOrder::Single);
    let bonds: Vec<Bond> = [(0, 1), (1, 2), (2, 3), (3, 4), (4, 0), (0, 5), (0, 6)].iter().map(|&(a, b)| Bond { atom_a: a, atom_b: b, order: single }).collect();
    let mut m = Molecule { atomic_numbers: std::mem::take(&mut z), positions: std::mem::take(&mut p), bonds };
    let pairs = |m: &Molecule| -> Vec<(usize, usize)> { m.bonds.iter().map(|b| (b.atom_a, b.atom_b)).collect() };
    let step = add_hydrogens(&m, &pairs(&m), &[1, 2, 3, 4], View::default());
    let mut track: Vec<usize> = (0..7).map(|t| step.atom_map[t].unwrap()).collect();
    m = step.molecule;
    for donor_index in [1, 4] {
        loop {
            let at = track[donor_index];
            let pairs = pairs(&m);
            let Some(h) = pairs.iter().filter_map(|&(a, b)| if a == at { Some(b) } else if b == at { Some(a) } else { None }).find(|&h| m.atomic_numbers[h] == 1) else { break };
            let placed = place(&m, &pairs, group, Site::Replace(h), View::default()).unwrap();
            track = track.iter().map(|&t| placed.atom_map[t].unwrap()).collect();
            m = placed.molecule;
        }
    }
    let held = vec![track[0], track[5], track[6]];
    let orders = m.bonds.iter().filter_map(|b| Some((b.atom_a, b.atom_b, b.order?.value()))).collect();
    let options = CleanOptions { twist: true, ideal_metals: true, held: held.clone(), orders, ..Default::default() };
    let mut positions = m.positions.clone();
    for _ in 0..3 {
        positions = clean(&m.atomic_numbers, &positions, &pairs(&m), &options).positions;
    }
    let keep: Vec<usize> = (0..m.atomic_numbers.len()).filter(|k| !held.contains(k)).collect();
    let origin = positions[track[0]];
    let index = |k: usize| keep.iter().position(|&x| x == k).unwrap();
    Fragment {
        kind: FragmentKind::Ligand,
        atomic_numbers: keep.iter().map(|&k| m.atomic_numbers[k]).collect(),
        positions: keep.iter().map(|&k| positions[k] - origin).collect(),
        attach: None,
        bonds: m.bonds.iter().filter_map(|b| Some((keep.iter().position(|&k| k == b.atom_a)?, keep.iter().position(|&k| k == b.atom_b)?, b.order))).collect(),
        coordination: Some(Coordination { metal: Vec3::ZERO, donors: vec![vec![index(track[1])], vec![index(track[4])]] }),
    }
}

/// Prints how a composed ligand sits on its metal: donor distances and
/// angles, and the closest non-bonded contact to the metal.
/// An N-H on every amine N of a ligand that has fewer than three bonds,
/// pointing away from its neighbours and the metal (sp3, as when bound).
fn amine_hydrogens(mut f: Fragment) -> Fragment {
    let metal = f.coordination.as_ref().map(|c| c.metal);
    let n = f.atomic_numbers.len();
    for a in 0..n {
        if f.atomic_numbers[a] != 7 {
            continue;
        }
        let neighbours: Vec<usize> = f.bonds.iter().filter_map(|&(x, y, _)| if x == a { Some(y) } else if y == a { Some(x) } else { None }).collect();
        if neighbours.len() >= 3 {
            continue;
        }
        let mut directions: Vec<Vec3> = neighbours.iter().map(|&b| (f.positions[b] - f.positions[a]).normalize()).collect();
        if let Some(m) = metal {
            directions.push((m - f.positions[a]).normalize());
        }
        let mut away = -directions.iter().copied().sum::<Vec3>();
        // N, its carbons and the metal nearly in one plane (a flat
        // macrocycle): out of the plane, up and down in turn round the ring.
        if away.length() < 0.5 && directions.len() >= 2 {
            let normal = directions[0].cross(directions[1]).normalize();
            let k = f.atomic_numbers[..a].iter().filter(|&&z| z == 7).count();
            away = if k % 2 == 0 { normal } else { -normal };
        }
        let h = f.atomic_numbers.len();
        f.atomic_numbers.push(1);
        f.positions.push(f.positions[a] + away.normalize() * 1.01);
        f.bonds.push((a, h, Some(BondOrder::Single)));
    }
    f
}

/// dmgH2 to dmgH-: the first O-H hydrogen goes.
fn one_oxime_proton_removed(mut f: Fragment) -> Fragment {
    let z = f.atomic_numbers.clone();
    let h = f
        .bonds
        .iter()
        .find_map(|&(a, b, _)| if z[a] == 8 && z[b] == 1 { Some(b) } else if z[b] == 8 && z[a] == 1 { Some(a) } else { None })
        .expect("dmgH2 has an O-H");
    f.atomic_numbers.remove(h);
    f.positions.remove(h);
    let shift = |i: usize| if i > h { i - 1 } else { i };
    f.bonds = f.bonds.iter().filter(|&&(a, b, _)| a != h && b != h).map(|&(a, b, o)| (shift(a), shift(b), o)).collect();
    if let Some(c) = f.coordination.as_mut() {
        c.donors = c.donors.iter().map(|d| d.iter().map(|&i| shift(i)).collect()).collect();
    }
    f
}

fn report(key: &str, f: &Fragment) {
    let c = f.coordination.as_ref().unwrap();
    let centres: Vec<Vec3> = c.donors.iter().map(|d| d.iter().map(|&a| f.positions[a]).sum::<Vec3>() / d.len() as f32 - c.metal).collect();
    let lengths: Vec<String> = centres.iter().map(|v| format!("{:.2}", v.length())).collect();
    let mut angles = Vec::new();
    for i in 0..centres.len() {
        for j in (i + 1)..centres.len() {
            angles.push(format!("{:.0}", centres[i].angle_between(centres[j]).to_degrees()));
        }
    }
    let donor_atoms: Vec<usize> = c.donors.concat();
    let closest = (0..f.atomic_numbers.len()).filter(|a| !donor_atoms.contains(a)).map(|a| f.positions[a].distance(c.metal)).fold(f32::INFINITY, f32::min);
    eprintln!("{key:<14} donors at {} A, angles {} deg, nearest other atom {closest:.2} A", lengths.join(" "), angles.join(" "));
}

fn entry(key: &str, label: &str, name: &str, tab: Tab, find: &str, source: &str, fragment: Fragment) -> LibraryEntry {
    LibraryEntry { key: key.into(), label: label.into(), name: name.into(), tab, find: find.into(), source: source.into(), fragment: symmetrized(key, aromatized(fragment)) }
}

/// How far (angstrom) an entry may be from a higher point group and still
/// be made exactly that symmetric: the sources give 4 decimals (PubChem) or
/// slightly irregular rings (Avogadro's Cp), and a benzene that is only
/// "D6h within 0.0001 A" would make everything built from it C2v.
const SYMMETRY_TOLERANCE: f64 = 0.05;

/// The entry made exactly as symmetric as it nearly is, its open bond (or
/// where its metal sits) counted as an atom of its own, so a group keeps
/// the symmetry it has about its bond (CH3 C3v, phenyl C2v, Cp C5v with the
/// metal on its axis).
fn symmetrized(key: &str, mut f: Fragment) -> Fragment {
    let n = f.atomic_numbers.len();
    let mut z = f.atomic_numbers.clone();
    let mut p = f.positions.clone();
    let open = match (&f.coordination, f.attach) {
        (Some(c), _) => Some(c.metal),
        (None, Some(a)) => Some(f.positions[a.atom] + a.toward * 1.5),
        (None, None) => None,
    };
    if let Some(x) = open {
        z.push(0);
        p.push(x);
    }
    let analysis = analyze(&z, &p);
    let exact = analysis.group_within(PROGRAM_TOLERANCE);
    let target = analysis.highest_above(exact, SYMMETRY_TOLERANCE).unwrap_or(exact);
    if target.displacement < 1e-6 {
        return f;
    }
    let s = target.symmetrized();
    eprintln!("{key:<24} {} -> {} (atoms moved up to {:.4} A)", exact.label, target.label, target.displacement);
    f.positions = s[..n].to_vec();
    if let Some(c) = &mut f.coordination {
        c.metal = s[n];
    } else if let Some(a) = &mut f.attach {
        a.toward = (s[n] - s[a.atom]).normalize();
    }
    f
}

/// Six-membered rings of C and N drawn as a Kekulé structure (every ring
/// atom with a double bond inside the ring) made aromatic: benzene, pyridine,
/// the aryl groups, both rings of naphthalene; not a quinone.
fn aromatized(mut f: Fragment) -> Fragment {
    let n = f.atomic_numbers.len();
    let mut neighbours = vec![Vec::new(); n];
    for (k, &(a, b, _)) in f.bonds.iter().enumerate() {
        neighbours[a].push((b, k));
        neighbours[b].push((a, k));
    }
    // Every six-membered ring, as its bonds, found once.
    let mut rings: Vec<Vec<usize>> = Vec::new();
    fn walk(start: usize, at: usize, path: &mut Vec<usize>, bonds: &mut Vec<usize>, neighbours: &[Vec<(usize, usize)>], rings: &mut Vec<Vec<usize>>) {
        for &(next, k) in &neighbours[at] {
            if bonds.contains(&k) {
                continue;
            }
            if next == start && path.len() == 6 {
                let mut ring = bonds.clone();
                ring.push(k);
                ring.sort_unstable();
                if !rings.contains(&ring) {
                    rings.push(ring);
                }
            } else if path.len() < 6 && !path.contains(&next) && next > start {
                path.push(next);
                bonds.push(k);
                walk(start, next, path, bonds, neighbours, rings);
                path.pop();
                bonds.pop();
            }
        }
    }
    for start in 0..n {
        walk(start, start, &mut vec![start], &mut Vec::new(), &neighbours, &mut rings);
    }
    // Again until nothing changes: a fused ring qualifies once its
    // neighbour's shared bond is aromatic (naphthalene).
    loop {
        let mut aromatic = Vec::new();
        for ring in &rings {
            let atoms: std::collections::BTreeSet<usize> = ring.iter().flat_map(|&k| [f.bonds[k].0, f.bonds[k].1]).collect();
            let light = atoms.iter().all(|&a| matches!(f.atomic_numbers[a], 6 | 7));
            let every_double = atoms.iter().all(|&a| ring.iter().any(|&k| (f.bonds[k].0 == a || f.bonds[k].1 == a) && matches!(f.bonds[k].2, Some(BondOrder::Double | BondOrder::Aromatic))));
            if light && every_double && ring.iter().any(|&k| f.bonds[k].2 != Some(BondOrder::Aromatic)) {
                aromatic.extend(ring.iter().copied());
            }
        }
        if aromatic.is_empty() {
            return f;
        }
        for k in aromatic {
            f.bonds[k].2 = Some(BondOrder::Aromatic);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    assert_eq!(args.len(), 3, "usage: make_library <avogadro fragments folder> <pubchem folder> <Be-cAAC .fchk>");
    let s = Sources { avogadro: PathBuf::from(&args[0]), pubchem: PathBuf::from(&args[1]), caac: PathBuf::from(&args[2]) };
    let av = |name: &str| avogadro(&s.avogadro, name, FragmentKind::Group);
    let avl = |name: &str| avogadro(&s.avogadro, name, FragmentKind::Ligand);
    let pc = |key: &str| sdf(&s.pubchem, key);
    let avo = |name: &str| format!("Avogadro fragments: {name}");
    let pub_ = |key: &str| format!("PubChem 3D conformer: {key}");
    let (caac, dipp) = caac_and_dipp(&s.caac);
    let dft = "DFT structure of Be(cAAC)2, Chem. Sci. 2022, 13, 6583";
    let composed = "composed with place and clean";
    let methyl = av("ligands/monodentate/methyl");
    let phenyl = av("groups/aromatics/phenyl");
    let mut e = Vec::new();
    use Tab::*;
    // Groups.
    for (key, label, name, find, path) in [
        ("methyl", "CH3", "Methyl", "Me", "ligands/monodentate/methyl"),
        ("ethyl", "Et", "Ethyl", "C2H5", "groups/alkanes/ethyl"),
        ("propyl", "nPr", "n-Propyl", "propyl C3H7", "groups/alkanes/propyl"),
        ("isopropyl", "iPr", "Isopropyl", "C3H7", "groups/alkanes/iso-propyl"),
        ("tert-butyl", "tBu", "tert-Butyl", "C4H9", "groups/alkanes/t-butyl"),
        ("vinyl", "vinyl", "Vinyl", "ethenyl C2H3", "groups/alkenes/ethylene"),
        ("ethynyl", "ethynyl", "Ethynyl", "alkyne C2H", "groups/alkynes/ethyne"),
        ("phenyl", "Ph", "Phenyl", "C6H5 aryl", "groups/aromatics/phenyl"),
        ("mesityl", "Mes", "Mesityl", "2,4,6-trimethylphenyl aryl", "groups/aromatics/mesityl"),
    ] {
        e.push(entry(key, label, name, Groups, find, &avo(path), av(path)));
    }
    e.push(entry("benzyl", "Bn", "Benzyl", Groups, "CH2Ph", composed, substituted(&element_fragment(6), &[0], &phenyl)));
    e.push(entry("dipp", "Dipp", "2,6-Diisopropylphenyl", Groups, "Dip aryl", dft, dipp.clone()));
    e.push(entry("hydroxy", "OH", "Hydroxy", Groups, "alcohol", "element with its hydrogens", element_fragment(8)));
    e.push(entry("methoxy", "OMe", "Methoxy", Groups, "OCH3 ether", &avo("groups/alkoxy/methoxy"), av("groups/alkoxy/methoxy")));
    e.push(entry("amino", "NH2", "Amino", Groups, "amine", "element with its hydrogens", element_fragment(7)));
    e.push(entry("dimethylamino", "NMe2", "Dimethylamino", Groups, "amine N(CH3)2", composed, substituted(&element_fragment(7), &[0, 0], &methyl)));
    for (key, label, name, find, path) in [
        ("nitro", "NO2", "Nitro", "", "groups/nitrogen/nitro"),
        ("cyano", "CN", "Cyano", "nitrile", "groups/nitrogen/nitrile"),
        ("isocyano", "NC", "Isocyano", "isonitrile", "groups/nitrogen/isocyano"),
        ("trifluoromethyl", "CF3", "Trifluoromethyl", "", "groups/halogens/trifluoromethyl"),
        ("formyl", "CHO", "Formyl", "aldehyde", "groups/oxygen/aldehyde"),
        ("acetyl", "COMe", "Acetyl", "Ac ketone", "groups/oxygen/ketone"),
        ("carboxy", "COOH", "Carboxy", "carboxylic acid", "groups/oxygen/carboxylate"),
        ("methoxycarbonyl", "COOMe", "Methoxycarbonyl", "ester CO2Me", "groups/oxygen/ester"),
        ("carbamoyl", "CONH2", "Carbamoyl", "amide", "groups/oxygen/amide"),
        ("methylthio", "SMe", "Methylthio", "thioether sulfide", "groups/sulfur/sulfide"),
        ("sulfo", "SO3H", "Sulfo", "sulfonic acid", "groups/sulfur/sulfonate"),
        ("triflate", "OTf", "Triflate", "trifluoromethanesulfonate", "groups/sulfur/triflate"),
        ("mesylate", "OMs", "Mesylate", "methanesulfonate", "groups/sulfur/mesyl"),
        ("tosyl", "Ts", "Tosyl", "p-toluenesulfonyl", "groups/sulfur/tosyl"),
        ("dimethoxyboryl", "B(OMe)2", "Dimethoxyboryl", "boronic ester", "groups/boron/boronic_ester"),
    ] {
        e.push(entry(key, label, name, Groups, find, &avo(path), av(path)));
    }
    e.push(entry("thiol", "SH", "Sulfanyl", Groups, "thiol mercapto", "element with its hydrogens", element_fragment(16)));
    e.push(entry("trimethylsilyl", "SiMe3", "Trimethylsilyl", Groups, "TMS", composed, substituted(&element_fragment(14), &[0, 0, 0], &methyl)));
    e.push(entry("dimethylphosphino", "PMe2", "Dimethylphosphino", Groups, "phosphine", composed, substituted(&element_fragment(15), &[0, 0], &methyl)));
    e.push(entry("diphenylphosphino", "PPh2", "Diphenylphosphino", Groups, "phosphine", composed, substituted(&element_fragment(15), &[0, 0], &phenyl)));
    // Rings.
    for (key, label, name, find, path) in [
        ("cyclopropyl", "cPr", "Cyclopropyl", "C3H5", "groups/cycloalkanes/cyclopropane"),
        ("cyclobutyl", "cBu", "Cyclobutyl", "C4H7", "groups/cycloalkanes/cyclobutane"),
        ("cyclopentyl", "cPent", "Cyclopentyl", "C5H9", "groups/cycloalkanes/cyclopentane"),
        ("cyclohexyl", "Cy", "Cyclohexyl", "C6H11 chair", "groups/cycloalkanes/cyclohexane"),
        ("ring-phenyl", "Ph", "Phenyl", "benzene C6H5", "groups/aromatics/phenyl"),
        ("naphthyl", "Naph", "Naphthyl", "naphthalene", "groups/aromatics/naphthalene"),
        ("pyridyl", "2-Py", "2-Pyridyl", "pyridine", "groups/heteroaromatics/pyridine"),
        ("furyl", "2-Fur", "2-Furyl", "furan", "groups/heteroaromatics/furan"),
        ("thienyl", "2-Th", "2-Thienyl", "thiophene", "groups/heteroaromatics/thiophene"),
        ("pyrrolyl", "2-Pyr", "2-Pyrrolyl", "pyrrole", "groups/heteroaromatics/pyrrole"),
        ("imidazolyl", "2-Im", "2-Imidazolyl", "imidazole", "groups/heteroaromatics/imidazole"),
        ("adamantyl", "Ad", "1-Adamantyl", "adamantane", "groups/bicyclics/adamantyl"),
        ("norbornyl", "Nb", "Norbornyl", "norbornane bicyclo", "groups/bicyclics/norbornyl"),
    ] {
        e.push(entry(key, label, name, Rings, find, &avo(path), av(path)));
    }
    // Ligands.
    for (key, label, name, find, path) in [
        ("carbonyl", "CO", "Carbonyl", "carbon monoxide", "ligands/monodentate/carbonyl"),
        ("cyanido", "CN-", "Cyanido", "cyanide", "ligands/monodentate/cyano"),
        ("nitrosyl", "NO", "Nitrosyl", "nitric oxide", "ligands/monodentate/nitrosyl"),
        ("ammine", "NH3", "Ammine", "ammonia", "ligands/monodentate/ammine"),
        ("aqua", "H2O", "Aqua", "water", "ligands/monodentate/aqua"),
        ("thf", "THF", "Tetrahydrofuran", "solvent ether", "ligands/monodentate/tetrahydrofurane"),
        ("diethyl-ether", "Et2O", "Diethyl ether", "solvent ether", "ligands/monodentate/diethylether"),
        ("dimethyl-sulfide", "SMe2", "Dimethyl sulfide", "thioether", "ligands/monodentate/dimethylsulfide"),
        ("pyridine", "py", "Pyridine", "", "ligands/monodentate/pyridyl"),
        ("phosphine", "PH3", "Phosphine", "", "ligands/monodentate/phosphine"),
        ("trimethylphosphine", "PMe3", "Trimethylphosphine", "phosphine", "ligands/monodentate/trimethylphosphine"),
        ("triphenylphosphine", "PPh3", "Triphenylphosphine", "phosphine", "ligands/monodentate/triphenylphosphine"),
        ("azido", "N3-", "Azido", "azide", "ligands/monodentate/azido"),
        ("thiocyanato-n", "NCS-", "Thiocyanato-N", "isothiocyanate", "ligands/monodentate/thiocyanato-N"),
    ] {
        e.push(entry(key, label, name, Ligands, find, &avo(path), avl(path)));
    }
    let n2 = Fragment {
        kind: FragmentKind::Ligand,
        atomic_numbers: vec![7, 7],
        positions: vec![Vec3::ZERO, Vec3::new(0.0, 0.0, 1.10)],
        attach: Some(Attachment { atom: 0, toward: Vec3::NEG_Z, order: 1.0 }),
        bonds: vec![(0, 1, Some(BondOrder::Triple))],
        coordination: None,
    };
    e.push(entry("dinitrogen", "N2", "Dinitrogen", Ligands, "end-on", "N-N 1.10 A", n2));
    for (key, label, name, find, element, neighbours) in [
        ("acetonitrile", "MeCN", "Acetonitrile", "solvent nitrile", 7, 1),
        ("dmap", "DMAP", "4-Dimethylaminopyridine", "pyridine", 7, 2),
        ("triethylphosphine", "PEt3", "Triethylphosphine", "phosphine", 15, 3),
        ("tricyclohexylphosphine", "PCy3", "Tricyclohexylphosphine", "phosphine", 15, 3),
        ("tri-tert-butylphosphine", "PtBu3", "Tri-tert-butylphosphine", "phosphine", 15, 3),
        ("trimethyl-phosphite", "P(OMe)3", "Trimethyl phosphite", "phosphite", 15, 3),
        ("tert-butyl-isocyanide", "CNtBu", "tert-Butyl isocyanide", "isonitrile", 6, 1),
        ("xylyl-isocyanide", "CNXyl", "2,6-Dimethylphenyl isocyanide", "isonitrile xylyl", 6, 1),
    ] {
        let (z, p, bonds) = pc(key);
        let donor = find_donor(&z, &p, element, neighbours);
        e.push(entry(key, label, name, Ligands, find, &pub_(key), ligand(z, p, bonds, donor)));
    }
    let imidazole = || pc("imidazole");
    let carbene_find = "NHC carbene";
    e.push(entry("ime", "IMe", "IMe", Ligands, &format!("{carbene_find} 1,3-dimethylimidazol-2-ylidene"), composed, nhc(imidazole(), Some(&methyl))));
    e.push(entry("itbu", "ItBu", "ItBu", Ligands, &format!("{carbene_find} 1,3-di-tert-butylimidazol-2-ylidene"), composed, nhc(imidazole(), Some(&av("groups/alkanes/t-butyl")))));
    e.push(entry("imes", "IMes", "IMes", Ligands, &format!("{carbene_find} 1,3-dimesitylimidazol-2-ylidene"), composed, nhc(imidazole(), Some(&av("groups/aromatics/mesityl")))));
    e.push(entry("ipr", "IPr", "IPr", Ligands, &format!("{carbene_find} 1,3-bis(2,6-diisopropylphenyl)imidazol-2-ylidene"), composed, nhc(imidazole(), Some(&dipp))));
    e.push(entry("simes", "SIMes", "SIMes", Ligands, &format!("{carbene_find} 1,3-dimesitylimidazolidin-2-ylidene"), composed, nhc(pc("imidazolidine"), Some(&av("groups/aromatics/mesityl")))));
    e.push(entry("sipr", "SIPr", "SIPr", Ligands, &format!("{carbene_find} 1,3-bis(2,6-diisopropylphenyl)imidazolidin-2-ylidene"), composed, nhc(pc("imidazolidine"), Some(&dipp))));
    e.push(entry("caac", "cAAC", "cAAC (Me2, Dipp)", Ligands, "carbene cyclic alkyl amino carbene CAAC", dft, caac));
    // Ligands bonding through several atoms: chelates, pincers, tripodal,
    // macrocycles (Avogadro), then pincers composed here.
    let multi = |name: &str| avogadro_multi(&s.avogadro, name, None);
    for (key, label, name, find, path) in [
        ("bpy", "bpy", "2,2'-Bipyridine", "bipyridine bidentate chelate", "ligands/bidentate/bpy-bipyridine"),
        ("phen", "phen", "1,10-Phenanthroline", "phenanthroline bidentate chelate", "ligands/bidentate/phenanthroline"),
        ("en", "en", "Ethylenediamine", "ethane-1,2-diamine bidentate chelate", "ligands/bidentate/en-ethylenediamine"),
        ("tmeda", "tmeda", "TMEDA", "tetramethylethylenediamine bidentate chelate", "ligands/bidentate/tmeda-tetramethylethylenediamine"),
        ("acac", "acac", "Acetylacetonate", "pentane-2,4-dionate bidentate chelate O,O", "ligands/bidentate/acac-acetylacetonate"),
        ("oxalate", "ox", "Oxalate", "bidentate chelate O,O", "ligands/bidentate/oxalate"),
        ("dmg", "dmgH", "Dimethylglyoximate", "dimethylglyoxime bidentate chelate", "ligands/bidentate/dimethylglyoxime"),
        ("quinolinolate", "quin", "8-Quinolinolate", "8-hydroxyquinoline oxine bidentate chelate N,O", "ligands/bidentate/8-hydroxyquinoline"),
        ("dithiolene", "S2C2H2", "Ethenedithiolate", "dithiolene bidentate chelate S,S", "ligands/bidentate/dithiolene"),
        ("dmpe", "dmpe", "dmpe", "1,2-bis(dimethylphosphino)ethane diphosphine bidentate chelate", "ligands/bidentate/dmpe-1,2-bis(dimethylphosphino)ethane"),
        ("dppe", "dppe", "dppe", "1,2-bis(diphenylphosphino)ethane diphosphine bidentate chelate", "ligands/bidentate/dppe-1,2-bis(diphenylphosphino)ethane"),
        ("terpy", "terpy", "2,2':6',2''-Terpyridine", "terpyridine pincer tridentate NNN mer", "ligands/tridentate/terpyridine"),
        ("tp", "Tp", "Hydrotris(pyrazolyl)borate", "scorpionate tridentate fac", "ligands/tridentate/tp-scorpionate"),
        ("tacn", "tacn", "1,4,7-Triazacyclononane", "tridentate fac macrocycle", "ligands/tridentate/tacn-147-triazacyclononane"),
        ("triphos", "triphos", "Triphos, PhP(CH2CH2PPh2)2", "bis(2-diphenylphosphinoethyl)phenylphosphine linear triphos tridentate phosphine", "ligands/tridentate/triphos"),
        ("porphine", "porph", "Porphinato", "porphyrin porphine tetradentate macrocycle", "ligands/tetradentate/porphin"),
        ("phthalocyanine", "Pc", "Phthalocyaninato", "phthalocyanine tetradentate macrocycle", "ligands/tetradentate/phthalocyanine"),
        ("salen", "salen", "Salen", "N,N'-bis(salicylidene)ethylenediamine tetradentate", "ligands/tetradentate/salen"),
        ("cyclam", "cyclam", "Cyclam", "1,4,8,11-tetraazacyclotetradecane tetradentate macrocycle", "ligands/tetradentate/cyclam"),
        ("cyclen", "cyclen", "Cyclen", "1,4,7,10-tetraazacyclododecane tetradentate macrocycle", "ligands/tetradentate/cyclen"),
    ] {
        // Avogadro's dppe is broken (P-C 1.55, P-P 2.53 A): composed here
        // instead. Its triphos has phenyl H's at the metal: tidied.
        // Avogadro's tacn, cyclam and cyclen have no N-H (they would be
        // amides), and its dmgH is the neutral dmgH2.
        let (f, source) = match key {
            "dppe" => (chelate_five(15, 6, &phenyl), composed.to_string()),
            "triphos" => (tidied(multi(path)), format!("{}, tidied with clean", avo(path))),
            "tacn" => (tidied(amine_hydrogens(multi(path))), format!("{}, N-H added, tidied with clean", avo(path))),
            "cyclam" | "cyclen" => (amine_hydrogens(multi(path)), format!("{}, N-H added", avo(path))),
            "dmg" => (one_oxime_proton_removed(multi(path)), format!("{}, one O-H removed (dmgH-)", avo(path))),
            _ => (multi(path), avo(path)),
        };
        if key == "dppe" {
            report(key, &f);
        }
        e.push(entry(key, label, name, Ligands, find, &source, f));
    }
    let tbu = av("groups/alkanes/t-butyl");
    let ipr = av("groups/alkanes/iso-propyl");
    let (n, c, o, p) = (7, 6, 8, 15);
    let single = BondOrder::Single;
    let aromatic_c = [c, c, c, c, c, c];
    let pyridine = [n, c, c, c, c, c];
    let pincers: Vec<(&str, &str, &str, &str, Pincer)> = vec![
        ("pnp-ipr", "PNP-iPr", "PNP (iPr)", "2,6-bis(diisopropylphosphinomethyl)pyridine pincer tridentate", Pincer { ring: pyridine, linker: c, donor: p, linker_donor: single, extra: None, groups: vec![(Arm::Donor, &ipr)] }),
        ("pnp-tbu", "PNP-tBu", "PNP (tBu)", "2,6-bis(di-tert-butylphosphinomethyl)pyridine pincer tridentate", Pincer { ring: pyridine, linker: c, donor: p, linker_donor: single, extra: None, groups: vec![(Arm::Donor, &tbu)] }),
        ("pcp-tbu", "PCP-tBu", "PCP (tBu)", "2,6-bis(di-tert-butylphosphinomethyl)phenyl pincer tridentate cyclometalated", Pincer { ring: aromatic_c, linker: c, donor: p, linker_donor: single, extra: None, groups: vec![(Arm::Donor, &tbu)] }),
        ("pocop-tbu", "POCOP-tBu", "POCOP (tBu)", "2,6-bis(di-tert-butylphosphinito)phenyl pincer tridentate", Pincer { ring: aromatic_c, linker: o, donor: p, linker_donor: single, extra: None, groups: vec![(Arm::Donor, &tbu)] }),
        ("ncn", "NCN", "NCN", "2,6-bis(dimethylaminomethyl)phenyl van Koten pincer tridentate cyclometalated", Pincer { ring: aromatic_c, linker: c, donor: n, linker_donor: single, extra: None, groups: vec![(Arm::Donor, &methyl)] }),
        ("pdi-dipp", "PDI-Dipp", "Bis(imino)pyridine (Dipp)", "PDI pyridine diimine NNN pincer tridentate", Pincer { ring: pyridine, linker: c, donor: n, linker_donor: BondOrder::Double, extra: None, groups: vec![(Arm::Linker, &methyl), (Arm::Donor, &dipp)] }),
        ("cnc-dipp", "CNC-Dipp", "CNC bis(NHC)pyridine (Dipp)", "2,6-bis(imidazol-2-ylidene)pyridine NHC carbene pincer tridentate", Pincer {
            ring: pyridine,
            linker: n,
            donor: c,
            linker_donor: single,
            extra: Some(([n, c, c], [single, single, BondOrder::Double, single])),
            groups: vec![(Arm::Extra(0), &dipp)],
        }),
    ];
    for (key, label, name, find, spec) in &pincers {
        let f = pincer(spec);
        report(key, &f);
        e.push(entry(key, label, name, Ligands, find, composed, f));
    }
    // η ligands (Avogadro), and ring-methylated ones composed here.
    let eta = |name: &str, hapto: usize| avogadro_multi(&s.avogadro, name, Some(hapto));
    for (key, label, name, find, path, hapto) in [
        ("cp", "Cp", "η5-Cyclopentadienyl", "cyclopentadienyl eta5 haptic C5H5", "ligands/haptic/eta5-Cp-cyclopentyl", 5),
        ("indenyl", "Ind", "η5-Indenyl", "indenyl eta5 haptic", "ligands/haptic/eta5-indenyl", 5),
        ("eta6-benzene", "C6H6", "η6-Benzene", "arene benzene eta6 haptic piano stool", "ligands/haptic/eta6-benzene", 6),
        ("eta2-ethylene", "C2H4", "η2-Ethylene", "alkene olefin ethene eta2 haptic", "ligands/haptic/eta2-ethylene", 2),
        ("eta2-acetylene", "C2H2", "η2-Acetylene", "alkyne ethyne eta2 haptic", "ligands/haptic/eta2-acetylene", 2),
        ("allyl", "allyl", "η3-Allyl", "allyl eta3 haptic C3H5", "ligands/haptic/eta3-alyl", 3),
        ("butadiene", "C4H6", "η4-Butadiene", "diene eta4 haptic", "ligands/haptic/eta4-butadiene", 4),
        ("cod", "COD", "1,5-Cyclooctadiene", "cyclooctadiene cod eta2 eta2 diene haptic", "ligands/haptic/eta4-cyclo-octadiene", 4),
        ("tropylium", "C7H7", "η7-Cycloheptatrienyl", "tropylium cycloheptatrienyl eta7 haptic", "ligands/haptic/eta7-cycloheptyl", 7),
        ("cot", "COT", "η8-Cyclooctatetraene", "cyclooctatetraene eta8 haptic", "ligands/haptic/eta8-cyclooctyl", 8),
    ] {
        e.push(entry(key, label, name, Ligands, find, &avo(path), eta(path, hapto)));
    }
    let ring_atoms = |f: &Fragment| f.coordination.as_ref().unwrap().donors[0].clone();
    let cp = eta("ligands/haptic/eta5-Cp-cyclopentyl", 5);
    let cp_star = substituted(&cp, &ring_atoms(&cp), &methyl);
    report("cp*", &cp_star);
    e.push(entry("cp-star", "Cp*", "η5-Pentamethylcyclopentadienyl", Ligands, "Cp* pentamethylcyclopentadienyl C5Me5 eta5 haptic", composed, cp_star));
    let benzene = eta("ligands/haptic/eta6-benzene", 6);
    let hexamethyl = substituted(&benzene, &ring_atoms(&benzene), &methyl);
    report("c6me6", &hexamethyl);
    e.push(entry("c6me6", "C6Me6", "η6-Hexamethylbenzene", Ligands, "hexamethylbenzene arene eta6 haptic piano stool", composed, hexamethyl));
    let ring = ring_atoms(&benzene);
    let para = *ring.iter().max_by(|&&a, &&b| benzene.positions[a].distance(benzene.positions[ring[0]]).total_cmp(&benzene.positions[b].distance(benzene.positions[ring[0]]))).unwrap();
    let toluene = substituted(&benzene, &[ring[0]], &methyl);
    // The para carbon, found again by position (indices moved).
    let para_at = benzene.positions[para];
    let para_now = (0..toluene.atomic_numbers.len()).min_by(|&a, &b| toluene.positions[a].distance(para_at).total_cmp(&toluene.positions[b].distance(para_at))).unwrap();
    let cymene = substituted(&toluene, &[para_now], &ipr);
    report("p-cymene", &cymene);
    e.push(entry("p-cymene", "p-cymene", "η6-p-Cymene", Ligands, "cymene 4-isopropyltoluene arene eta6 haptic piano stool", composed, cymene));
    // Molecules.
    for (key, label, name, find) in [
        ("water", "H2O", "Water", ""),
        ("ammonia", "NH3", "Ammonia", ""),
        ("methane", "CH4", "Methane", ""),
        ("carbon-dioxide", "CO2", "Carbon dioxide", ""),
        ("hydrogen-sulfide", "H2S", "Hydrogen sulfide", ""),
        ("formaldehyde", "H2CO", "Formaldehyde", "methanal"),
        ("methanol", "MeOH", "Methanol", "solvent"),
        ("ethanol", "EtOH", "Ethanol", "solvent"),
        ("ethylene", "C2H4", "Ethylene", "ethene"),
        ("acetylene", "C2H2", "Acetylene", "ethyne"),
        ("benzene", "C6H6", "Benzene", "solvent"),
        ("toluene", "PhMe", "Toluene", "solvent"),
        ("pyridine", "Py", "Pyridine", "solvent"),
        ("acetone", "acetone", "Acetone", "solvent"),
        ("acetonitrile", "MeCN", "Acetonitrile", "solvent"),
        ("thf", "THF", "Tetrahydrofuran", "solvent"),
        ("diethyl-ether", "Et2O", "Diethyl ether", "solvent"),
        ("dmso", "DMSO", "Dimethyl sulfoxide", "solvent"),
        ("dichloromethane", "CH2Cl2", "Dichloromethane", "DCM solvent"),
        ("chloroform", "CHCl3", "Chloroform", "solvent"),
    ] {
        let (z, p, bonds) = pc(key);
        e.push(entry(&format!("molecule-{key}"), label, name, Molecules, find, &pub_(key), whole(z, p, bonds)));
    }
    let header = "# The Build window's groups, rings, ligands and molecules.\n\
                  # Written by crates/build/examples/make_library.rs from its sources;\n\
                  # each entry names its source. Avogadro fragments: BSD-3-Clause\n\
                  # (library-avogadro-LICENSE.txt). PubChem 3D conformers: public domain.\n\
                  # Coordinates in angstrom; attach is the 1-based bonding atom, toward\n\
                  # the direction from it to the atom it bonds to. A ligand bonding\n\
                  # through several atoms has metal (where the metal sits) and donors\n\
                  # (lists of 1-based atoms: one for a sigma donor, several for eta).\n\n";
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/library.toml");
    std::fs::write(&out, write_library(header, &e)).unwrap();
    println!("{} entries written to {}", e.len(), out.display());
}

/// The donor atom of a PubChem ligand: the only atom of `element` with
/// `neighbours` neighbours.
fn find_donor(z: &[u32], p: &[Vec3], element: u32, neighbours: usize) -> usize {
    find(z, p, element, neighbours)
}
