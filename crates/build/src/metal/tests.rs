//! Ligands on metals whose result is known.

use super::*;
use crate::place::{element_fragment, place, Attachment, Site};

fn pairs(m: &Molecule) -> Vec<(usize, usize)> {
    m.bonds.iter().map(|b| (b.atom_a, b.atom_b)).collect()
}

fn bare(z: u32) -> Molecule {
    Molecule { atomic_numbers: vec![z], positions: vec![Vec3::ZERO], bonds: Vec::new() }
}

fn carbonyl() -> Fragment {
    Fragment {
        kind: FragmentKind::Ligand,
        atomic_numbers: vec![6, 8],
        positions: vec![Vec3::ZERO, Vec3::new(0.0, 0.0, 1.13)],
        attach: Some(Attachment { atom: 0, toward: Vec3::NEG_Z, order: 1.0 }),
        bonds: vec![(0, 1, Some(BondOrder::Triple))],
        coordination: None,
    }
}

fn add(m: &Molecule, f: &Fragment) -> Molecule {
    place(m, &pairs(m), f, Site::On(0), View::default()).unwrap().molecule
}

/// The angles (degrees) between the metal's (atom 0) donors.
fn donor_angles(m: &Molecule) -> Vec<f64> {
    let dirs: Vec<DVec3> = existing_donors(m, &pairs(m), 0).into_iter().map(|(_, d)| d).collect();
    let mut out = Vec::new();
    for i in 0..dirs.len() {
        for j in (i + 1)..dirs.len() {
            out.push(dirs[i].angle_between(dirs[j]).to_degrees());
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

#[test]
fn jacobi_fit_recovers_a_rotation() {
    let q = DQuat::from_axis_angle(DVec3::new(0.3, -0.5, 0.8).normalize(), 1.1);
    let from = [DVec3::X, DVec3::Y, DVec3::new(0.0, 0.6, 0.8)];
    let to: Vec<DVec3> = from.iter().map(|v| q * *v).collect();
    let fit = fit_rotation(&from, &to);
    for (a, b) in from.iter().zip(&to) {
        assert!((fit * *a).distance(*b) < 1e-9);
    }
}

#[test]
fn six_carbonyls_one_by_one_make_an_octahedron() {
    let mut m = bare(26);
    for _ in 0..6 {
        m = add(&m, &carbonyl());
    }
    let angles = donor_angles(&m);
    assert_eq!(angles.len(), 15);
    for a in &angles[..12] {
        assert!((a - 90.0).abs() < 1.0, "{angles:?}");
    }
    for a in &angles[12..] {
        assert!((a - 180.0).abs() < 1.0, "{angles:?}");
    }
    // Fe-C at the carbonyl length.
    let c = m.positions[1].length();
    assert!((c - 1.83).abs() < 0.02, "Fe-C {c}");
}

#[test]
fn a_carbonyl_offers_cis_and_trans() {
    let mut m = bare(46);
    m = add(&m, &element_fragment(17));
    let options = ligand_options(&m, &pairs(&m), 0, &carbonyl(), MetalShape::SquarePlanar, View::default()).unwrap();
    assert_eq!(options.sites.len(), 3);
    assert_eq!(options.choices.len(), 3);
    let forced = ligand_options(&m, &pairs(&m), 0, &carbonyl(), MetalShape::Linear, View::default()).unwrap();
    assert_eq!(forced.sites.len(), 1);
}

#[test]
fn a_full_metal_says_so() {
    let mut m = bare(26);
    for _ in 0..6 {
        m = add(&m, &carbonyl());
    }
    let err = ligand_options(&m, &pairs(&m), 0, &carbonyl(), MetalShape::Auto, View::default()).err().unwrap();
    assert!(err.contains("no room"), "{err}");
}

fn entry(key: &str) -> Fragment {
    crate::library().iter().find(|e| e.key == key).unwrap_or_else(|| panic!("{key}")).fragment.clone()
}

/// The point group of a molecule within `tolerance` angstrom.
fn group(m: &Molecule, tolerance: f64) -> String {
    crate::analyze(&m.atomic_numbers, &m.positions).group_within(tolerance).label.clone()
}

/// Angles (degrees) at the metal between the donors of the atoms added by
/// the last placement.
fn ligand_donor_angles(before: usize, m: &Molecule) -> Vec<f64> {
    let dirs: Vec<DVec3> = existing_donors(m, &pairs(m), 0).into_iter().filter(|(atoms, _)| atoms[0] >= before).map(|(_, d)| d).collect();
    let mut out = Vec::new();
    for i in 0..dirs.len() {
        for j in (i + 1)..dirs.len() {
            out.push(dirs[i].angle_between(dirs[j]).to_degrees());
        }
    }
    out.sort_by(f64::total_cmp);
    out
}

#[test]
fn two_cyclopentadienyls_make_staggered_ferrocene() {
    let m = add(&add(&bare(26), &entry("cp")), &entry("cp"));
    assert_eq!(m.atomic_numbers.len(), 21);
    assert_eq!(m.bonds.iter().filter(|b| b.atom_a == 0 || b.atom_b == 0).count(), 10);
    // The rings across the metal (linear), 1.63 A from it, staggered.
    let angles = donor_angles(&m);
    assert!((angles[0] - 180.0).abs() < 1.0, "{angles:?}");
    let carbons: Vec<usize> = (1..m.atomic_numbers.len()).filter(|&i| m.atomic_numbers[i] == 6).collect();
    let centre = carbons[..5].iter().map(|&i| m.positions[i]).sum::<Vec3>() / 5.0;
    assert!((centre.length() - 1.63).abs() < 0.03, "ring centre at {}", centre.length());
    // Exactly: the Cp is exactly C5v about its metal, the turn found to 1e-6 degree.
    assert_eq!(group(&m, crate::PROGRAM_TOLERANCE), "D5d");
}

#[test]
fn benzene_and_three_carbonyls_make_a_piano_stool() {
    let mut m = add(&bare(24), &entry("eta6-benzene"));
    for _ in 0..3 {
        m = add(&m, &carbonyl());
    }
    assert_eq!(group(&m, crate::PROGRAM_TOLERANCE), "C3v");
}

/// Fe(CO)4 as an octahedron missing two cis corners (+z and +x).
fn cis_divacant_iron_tetracarbonyl() -> Molecule {
    let mut atoms = vec![26];
    let mut positions = vec![Vec3::ZERO];
    for d in [Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::NEG_Z] {
        atoms.extend([6, 8]);
        positions.extend([d * 1.83, d * 2.96]);
    }
    Molecule::from_atoms(atoms, positions)
}

#[test]
fn bipyridine_goes_cis_on_iron_tetracarbonyl() {
    let m = cis_divacant_iron_tetracarbonyl();
    let options = ligand_options(&m, &pairs(&m), 0, &entry("bpy"), MetalShape::Auto, View::default()).unwrap();
    assert_eq!(options.shape, MetalShape::Octahedral);
    assert_eq!(options.sites.len(), 2);
    assert_eq!(options.choices[0].name, "cis");
    let before = m.atomic_numbers.len();
    let m = options.choices[0].placement.molecule.clone();
    let bite = ligand_donor_angles(before, &m);
    assert!((bite[0] - 78.0).abs() < 8.0, "bite {bite:?}");
}

#[test]
fn terpyridine_goes_mer_and_tp_fac() {
    let tp = ligand_options(&bare(26), &[], 0, &entry("tp"), MetalShape::Octahedral, View::default()).unwrap();
    assert_eq!(tp.choices[0].name, "fac");
    let terpy = ligand_options(&bare(26), &[], 0, &entry("terpy"), MetalShape::Octahedral, View::default()).unwrap();
    assert_eq!(terpy.choices[0].name, "mer");
}

#[test]
fn a_pincer_on_palladium_is_square_planar() {
    let m = add(&bare(46), &entry("pcp-tbu"));
    let m = add(&m, &element_fragment(17));
    let angles = donor_angles(&m);
    // Four donors: four near 90 (cis) and two wide (trans).
    assert_eq!(angles.len(), 6);
    assert!(angles[..4].iter().all(|a| (a - 90.0).abs() < 15.0), "{angles:?}");
    assert!(angles[4..].iter().all(|a| *a > 145.0), "{angles:?}");
}

#[test]
fn porphine_leaves_two_axial_sites() {
    let m = add(&bare(26), &entry("porphine"));
    let options = ligand_options(&m, &pairs(&m), 0, &carbonyl(), MetalShape::Octahedral, View::default()).unwrap();
    assert_eq!(options.sites.len(), 2);
    // Each axial site is perpendicular to the ring.
    let n: Vec<Vec3> = (1..m.atomic_numbers.len()).filter(|&i| m.atomic_numbers[i] == 7).map(|i| m.positions[i]).collect();
    let normal = (n[0] - n[2]).cross(n[1] - n[3]).normalize();
    for s in &options.sites {
        assert!(s.normalize().dot(normal).abs() > 0.98, "site {s:?}");
    }
}

#[test]
fn a_metal_says_how_close_it_is_to_its_shape() {
    // Six carbonyls: octahedral exactly; one turned 15 degrees off its
    // corner: still octahedral, a few degrees off (RMS over six donors).
    let mut m = bare(26);
    for _ in 0..6 {
        m = add(&m, &carbonyl());
    }
    let fits = metal_shapes(&m, &pairs(&m));
    assert_eq!(fits.len(), 1);
    assert_eq!(fits[0].donors, 6);
    assert_eq!(fits[0].shapes[0].0, MetalShape::Octahedral);
    assert!(fits[0].shapes[0].1 < 0.5, "{fits:?}");
    let turn = DQuat::from_axis_angle(m.positions[1].as_dvec3().any_orthonormal_vector(), 15f64.to_radians());
    for k in [1, 2] {
        m.positions[k] = (turn * m.positions[k].as_dvec3()).as_vec3();
    }
    let off = metal_shapes(&m, &pairs(&m))[0].shapes[0].1;
    assert!((off - 15.0 / 6f64.sqrt()).abs() < 1.0, "{off}");
    // Five: both five-corner shapes, the closer first (a square pyramid
    // here, one carbonyl taken away from the octahedron).
    let five = crate::atoms::delete_atoms(&m, &[11, 12]).molecule;
    let fits = metal_shapes(&five, &pairs(&five));
    assert_eq!(fits[0].shapes.iter().map(|s| s.0).collect::<Vec<_>>()[0], MetalShape::SquarePyramidal, "{fits:?}");
    assert_eq!(fits[0].shapes.len(), 2);
}

#[test]
fn ferrocene_is_two_faces_of_an_octahedron() {
    let mut m = bare(26);
    let cp = crate::library::library().iter().find(|e| e.key == "cp").unwrap().fragment.clone();
    for _ in 0..2 {
        m = place(&m, &pairs(&m), &cp, Site::On(0), View::default()).unwrap().molecule;
    }
    let fits = metal_shapes(&m, &pairs(&m));
    assert_eq!(fits[0].donors, 2);
    assert_eq!(fits[0].shapes[0].0, MetalShape::Octahedral, "{fits:?}");
    assert!(fits[0].shapes[0].1 < 1.0, "{fits:?}");
}
