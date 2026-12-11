//! Known molecules, built with their ideal symmetry, then shaken.

use super::*;

/// A molecule: (atomic number, x, y, z) in angstrom.
type Mol = Vec<(u32, [f64; 3])>;

fn ring(z: u32, n: usize, radius: f64, height: f64, offset_degrees: f64) -> Mol {
    (0..n)
        .map(|k| {
            let a = (offset_degrees + 360.0 * k as f64 / n as f64).to_radians();
            (z, [radius * a.cos(), radius * a.sin(), height])
        })
        .collect()
}

fn water() -> Mol {
    vec![(8, [0.0, 0.0, 0.117]), (1, [0.757, 0.0, -0.469]), (1, [-0.757, 0.0, -0.469])]
}

fn ammonia() -> Mol {
    let mut m = vec![(7, [0.0, 0.0, 0.10])];
    m.extend(ring(1, 3, 0.94, -0.27, 0.0));
    m
}

fn methane() -> Mol {
    let a = 0.629;
    vec![(6, [0.0; 3]), (1, [a, a, a]), (1, [a, -a, -a]), (1, [-a, a, -a]), (1, [-a, -a, a])]
}

fn ethane(staggered: bool) -> Mol {
    let mut m = vec![(6, [0.0, 0.0, 0.765]), (6, [0.0, 0.0, -0.765])];
    m.extend(ring(1, 3, 1.02, 1.16, 0.0));
    m.extend(ring(1, 3, 1.02, -1.16, if staggered { 60.0 } else { 0.0 }));
    m
}

fn benzene() -> Mol {
    let mut m = ring(6, 6, 1.39, 0.0, 0.0);
    m.extend(ring(1, 6, 2.47, 0.0, 0.0));
    m
}

fn ferrocene(staggered: bool) -> Mol {
    let mut m = vec![(26, [0.0; 3])];
    let turn = if staggered { 36.0 } else { 0.0 };
    m.extend(ring(6, 5, 1.22, 1.66, 0.0));
    m.extend(ring(1, 5, 2.30, 1.70, 0.0));
    m.extend(ring(6, 5, 1.22, -1.66, turn));
    m.extend(ring(1, 5, 2.30, -1.70, turn));
    m
}

fn sf6() -> Mol {
    let d = 1.56;
    vec![(16, [0.0; 3]), (9, [d, 0.0, 0.0]), (9, [-d, 0.0, 0.0]), (9, [0.0, d, 0.0]), (9, [0.0, -d, 0.0]), (9, [0.0, 0.0, d]), (9, [0.0, 0.0, -d])]
}

/// C60: the even (cyclic) permutations of (0, ±1, ±3φ), (±1, ±(2+φ), ±2φ),
/// (±φ, ±2, ±(2φ+1)), edge 2, scaled to 1.4 angstrom.
fn c60() -> Mol {
    let phi = (1.0 + 5f64.sqrt()) / 2.0;
    let mut m = Mol::new();
    let mut add = |v: [f64; 3]| {
        for shift in 0..3 {
            let p = [v[shift % 3], v[(shift + 1) % 3], v[(shift + 2) % 3]];
            for signs in 0..8 {
                let s = [if signs & 1 == 0 { 1.0 } else { -1.0 }, if signs & 2 == 0 { 1.0 } else { -1.0 }, if signs & 4 == 0 { 1.0 } else { -1.0 }];
                let q = [p[0] * s[0] * 0.7, p[1] * s[1] * 0.7, p[2] * s[2] * 0.7];
                if !m.iter().any(|(_, r)| (0..3).all(|k| (r[k] - q[k]).abs() < 1e-9)) {
                    m.push((6, q));
                }
            }
        }
    };
    add([0.0, 1.0, 3.0 * phi]);
    add([1.0, 2.0 + phi, 2.0 * phi]);
    add([phi, 2.0, 2.0 * phi + 1.0]);
    assert_eq!(m.len(), 60);
    m
}

fn allene() -> Mol {
    vec![
        (6, [0.0, 0.0, 0.0]),
        (6, [0.0, 0.0, 1.31]),
        (6, [0.0, 0.0, -1.31]),
        (1, [0.93, 0.0, 1.87]),
        (1, [-0.93, 0.0, 1.87]),
        (1, [0.0, 0.93, -1.87]),
        (1, [0.0, -0.93, -1.87]),
    ]
}

fn hydrogen_peroxide() -> Mol {
    let t = 55.5f64.to_radians();
    vec![(8, [0.725, 0.0, 0.0]), (8, [-0.725, 0.0, 0.0]), (1, [0.975, 0.9 * t.cos(), 0.9 * t.sin()]), (1, [-0.975, 0.9 * t.cos(), -0.9 * t.sin()])]
}

fn chfclbr() -> Mol {
    let a = 0.629;
    vec![(6, [0.0; 3]), (1, [a, a, a]), (9, [-0.78, -0.78, 0.78]), (17, [-1.02, 1.02, -1.02]), (35, [1.12, -1.12, -1.12])]
}

fn boric_acid() -> Mol {
    let mut m = vec![(5, [0.0; 3])];
    m.extend(ring(8, 3, 1.37, 0.0, 0.0));
    m.extend(ring(1, 3, 1.95, 0.0, 28.0));
    m
}

fn s8() -> Mol {
    (0..8)
        .map(|k| {
            let a = (45.0 * k as f64).to_radians();
            (16, [2.0 * a.cos(), 2.0 * a.sin(), if k % 2 == 0 { 0.48 } else { -0.48 }])
        })
        .collect()
}

fn cyclohexane() -> Mol {
    let mut m = Mol::new();
    for k in 0..6 {
        let a = (60.0 * k as f64).to_radians();
        let up = if k % 2 == 0 { 1.0 } else { -1.0 };
        m.push((6, [1.45 * a.cos(), 1.45 * a.sin(), 0.25 * up]));
        m.push((1, [1.45 * a.cos(), 1.45 * a.sin(), (0.25 + 1.09) * up]));
        m.push((1, [2.47 * a.cos(), 2.47 * a.sin(), -0.10 * up]));
    }
    m
}

fn nitrogen() -> Mol {
    vec![(7, [0.0, 0.0, 0.55]), (7, [0.0, 0.0, -0.55])]
}

fn hcn() -> Mol {
    vec![(1, [0.0, 0.0, -1.59]), (6, [0.0, 0.0, -0.53]), (7, [0.0, 0.0, 0.62])]
}

/// Every known molecule with its group.
fn known() -> Vec<(&'static str, Mol, &'static str)> {
    vec![
        ("water", water(), "C2v"),
        ("ammonia", ammonia(), "C3v"),
        ("methane", methane(), "Td"),
        ("staggered ethane", ethane(true), "D3d"),
        ("eclipsed ethane", ethane(false), "D3h"),
        ("benzene", benzene(), "D6h"),
        ("eclipsed ferrocene", ferrocene(false), "D5h"),
        ("staggered ferrocene", ferrocene(true), "D5d"),
        ("SF6", sf6(), "Oh"),
        ("C60", c60(), "Ih"),
        ("allene", allene(), "D2d"),
        ("hydrogen peroxide", hydrogen_peroxide(), "C2"),
        ("CHFClBr", chfclbr(), "C1"),
        ("boric acid", boric_acid(), "C3h"),
        ("S8", s8(), "D4d"),
        ("cyclohexane chair", cyclohexane(), "D3d"),
        ("N2", nitrogen(), "D∞h"),
        ("HCN", hcn(), "C∞v"),
    ]
}

fn split(m: &Mol) -> (Vec<u32>, Vec<Vec3>) {
    (m.iter().map(|(z, _)| *z).collect(), m.iter().map(|(_, p)| DVec3::from_array(*p).as_vec3()).collect())
}

/// Every atom moved by up to `size` angstrom (a fixed pseudo-random walk).
fn shaken(m: &Mol, size: f64) -> Mol {
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % 2_000_001) as f64 / 1_000_000.0 - 1.0
    };
    m.iter().map(|(z, p)| (*z, [p[0] + size * next() / 3f64.sqrt(), p[1] + size * next() / 3f64.sqrt(), p[2] + size * next() / 3f64.sqrt()])).collect()
}

#[test]
fn known_molecules_have_their_groups() {
    for (name, m, group) in known() {
        let (z, p) = split(&m);
        let analysis = analyze(&z, &p);
        let found = analysis.group_within(PROGRAM_TOLERANCE);
        assert_eq!(found.label, group, "{name}: {:?}", analysis.candidates.iter().map(|c| (c.label.clone(), c.displacement)).collect::<Vec<_>>());
    }
}

#[test]
fn shaken_molecules_are_c1_and_symmetrize_back() {
    for (name, m, group) in known() {
        if name == "N2" {
            continue; // two like atoms are always D∞h
        }
        let (z, p) = split(&shaken(&m, 0.02));
        let analysis = analyze(&z, &p);
        // Three atoms always lie in a plane: Cs stays exact.
        let lowest = if m.len() == 3 { "Cs" } else { "C1" };
        assert_eq!(analysis.group_within(PROGRAM_TOLERANCE).label, lowest, "{name}");
        let candidate = analysis
            .candidates
            .iter()
            .find(|c| c.label == group)
            .unwrap_or_else(|| panic!("{name}: no {group} among {:?}", analysis.candidates.iter().map(|c| (c.label.clone(), c.displacement)).collect::<Vec<_>>()));
        assert!(candidate.displacement < 0.03, "{name}: {group} needs {}", candidate.displacement);
        // Symmetrized: exactly that group, nobody moved more than said, the
        // centroid in place.
        let symmetric = candidate.symmetrized();
        let again = analyze(&z, symmetric);
        assert_eq!(again.group_within(PROGRAM_TOLERANCE).label, group, "{name} symmetrized");
        let moved = p.iter().zip(symmetric).map(|(a, b)| a.as_dvec3().distance(b.as_dvec3())).fold(0.0, f64::max);
        assert!((moved - candidate.displacement).abs() < 1e-5, "{name}: moved {moved} vs {}", candidate.displacement);
        let centroid = |v: &[Vec3]| v.iter().map(|x| x.as_dvec3()).sum::<DVec3>() / v.len() as f64;
        assert!(centroid(&p).distance(centroid(symmetric)) < 1e-5, "{name}: the centroid moved");
    }
}

#[test]
fn standard_orientation_puts_the_main_axis_along_z() {
    for (name, m, group) in known() {
        // Turned and moved away first.
        let turn = glam::DQuat::from_euler(glam::EulerRot::XYZ, 0.7, -1.1, 0.4);
        let moved: Mol = m.iter().map(|(z, p)| (*z, (turn * DVec3::from_array(*p) + DVec3::new(3.0, -2.0, 5.0)).to_array())).collect();
        let (z, p) = split(&moved);
        let analysis = analyze(&z, &p);
        let found = analysis.group_within(PROGRAM_TOLERANCE);
        let oriented = standard_orientation(&z, &p, found);
        let (rotation, _) = standard_frame(&z, &p, found);
        assert!((rotation.determinant() - 1.0).abs() < 1e-9, "{name}: not a rotation");
        // The same shape, the same group, the center of charge at the origin.
        let again = analyze(&z, &oriented);
        assert_eq!(again.group_within(PROGRAM_TOLERANCE).label, group, "{name}");
        let charge: f64 = z.iter().map(|&k| f64::from(k)).sum();
        let center = oriented.iter().zip(&z).map(|(v, &k)| v.as_dvec3() * f64::from(k)).sum::<DVec3>() / charge;
        assert!(center.length() < 1e-4, "{name}: center {center:?}");
        // The main axis (or the plane's normal) is z.
        // (Cubic and icosahedral groups and D2h have several equal axes.)
        if let Some(axis) = again.group_within(PROGRAM_TOLERANCE).main_axis()
            && !matches!(group, "Td" | "Oh" | "Ih" | "D2h" | "D2")
        {
            assert!(axis.z.abs() > 0.999, "{name}: main axis {axis:?}");
        }
    }
}

#[test]
fn a_distorted_water_is_cs_and_close_to_c2v() {
    // Water with one H pulled 0.02 Å out of the plane: the molecular plane
    // stays exact (Cs), C2v needs a move.
    let mut m = water();
    m[1].1[2] += 0.02;
    let (z, p) = split(&m);
    let analysis = analyze(&z, &p);
    assert_eq!(analysis.group_within(PROGRAM_TOLERANCE).label, "Cs");
    let c2v = analysis.candidates.iter().find(|c| c.label == "C2v").expect("C2v listed");
    assert!(c2v.displacement > 0.005 && c2v.displacement < 0.02);
}

fn labels(analysis: &Analysis) -> Vec<(String, f64)> {
    analysis.candidates.iter().map(|c| (c.label.clone(), c.displacement)).collect()
}

#[test]
fn an_exact_group_lists_nothing_below_it() {
    // Its subgroups (benzene has 27), and other orientations of its own
    // group needing a move (ammonia's C3v about an N-H bond), are no choices.
    for (name, m, group) in known() {
        let (z, p) = split(&m);
        let analysis = analyze(&z, &p);
        assert_eq!(analysis.candidates.len(), 1, "{name}: {:?}", labels(&analysis));
        assert_eq!(analysis.candidates[0].label, group, "{name}");
    }
}

#[test]
fn noise_does_not_multiply_the_choices() {
    // Shaken by a few hundredths of an Å, every lower group needs nearly
    // D6h's move: D6h is the choice, with at most a couple of groups much
    // closer, and C1.
    for size in [0.01, 0.02, 0.03] {
        let (z, p) = split(&shaken(&benzene(), size));
        let analysis = analyze(&z, &p);
        assert_eq!(analysis.candidates[0].label, "D6h", "{:?}", labels(&analysis));
        assert!(analysis.candidates.len() <= 4, "{:?}", labels(&analysis));
        // Each one listed needs under half the move of every higher one.
        for (i, a) in analysis.candidates.iter().enumerate() {
            for b in &analysis.candidates[..i] {
                if b.order > a.order {
                    assert!(a.displacement < b.displacement * 0.5, "{} next to {}: {:?}", a.label, b.label, labels(&analysis));
                }
            }
        }
    }
    // A program's noise (1e-5 Å) keeps no subgroup apart.
    let (z, p) = split(&shaken(&ferrocene(true), 1e-5));
    let analysis = analyze(&z, &p);
    assert_eq!(labels(&analysis).into_iter().map(|l| l.0).collect::<Vec<_>>(), vec!["D5d"]);
}

/// Writes the known molecules as .xyz into `APOST3DVIEW_SYMMETRY_XYZ` (for
/// the comparison with pymatgen in validation/symmetry/).
#[test]
#[ignore]
fn write_known_molecules() {
    let Some(dir) = std::env::var_os("APOST3DVIEW_SYMMETRY_XYZ") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let symbol = |z: u32| match z {
        1 => "H",
        5 => "B",
        6 => "C",
        7 => "N",
        8 => "O",
        9 => "F",
        16 => "S",
        17 => "Cl",
        26 => "Fe",
        35 => "Br",
        _ => panic!("no symbol for {z}"),
    };
    for (name, m, group) in known() {
        let mut text = format!("{}\n{name}, {group}\n", m.len());
        for (z, p) in &m {
            text.push_str(&format!("{:<2} {:16.10} {:16.10} {:16.10}\n", symbol(*z), p[0], p[1], p[2]));
        }
        std::fs::write(dir.join(format!("{}.xyz", name.replace(' ', "-"))), text).unwrap();
    }
}




#[test]
fn every_group_found_is_listed_closest_first() {
    // The full list: each group once, sorted by the largest move, with every
    // offered group in it; the RMS move never above the largest.
    for (name, m, _) in [("benzene", shaken(&benzene(), 0.02), ""), ("ammonia", ammonia(), ""), ("methane", shaken(&methane(), 0.01), "")] {
        let (z, p) = split(&m);
        let analysis = analyze(&z, &p);
        assert!(analysis.all.len() >= analysis.candidates.len(), "{name}");
        assert!(analysis.all.windows(2).all(|w| w[0].displacement <= w[1].displacement), "{name}");
        for c in &analysis.candidates {
            assert!(analysis.all.iter().any(|a| a.label == c.label && (a.displacement - c.displacement).abs() < 1e-12), "{name}: {} missing", c.label);
        }
        for c in &analysis.all {
            assert!(c.rms <= c.displacement + 1e-9, "{name} {}: rms {} > {}", c.label, c.rms, c.displacement);
            let moved: Vec<f64> = c.symmetrized().iter().zip(&p).map(|(a, b)| f64::from(a.distance(*b))).collect();
            let rms = (moved.iter().map(|d| d * d).sum::<f64>() / moved.len() as f64).sqrt();
            assert!((rms - c.rms).abs() < 1e-6, "{name} {}", c.label);
        }
    }
    // Benzene's subgroups are all there (only D6h is offered).
    let (z, p) = split(&benzene());
    let analysis = analyze(&z, &p);
    let names: std::collections::HashSet<&str> = analysis.all.iter().map(|c| c.label.as_str()).collect();
    for g in ["D6h", "D3h", "D2h", "C6v", "C2v", "Cs", "Ci", "C2", "C1"] {
        assert!(names.contains(g), "benzene: {g} not in {names:?}");
    }
}

/// Fe(CO)5(SBr): an octahedron of five carbonyls and a bent S-Br, the S-Br
/// in the xz plane (Cs, the mirror y = 0).
fn carbonyl_thiolate() -> Mol {
    let mut m = vec![(26, [0.0; 3])];
    for d in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]] {
        m.push((6, [d[0] * 1.83, d[1] * 1.83, d[2] * 1.83]));
        m.push((8, [d[0] * 2.98, d[1] * 2.98, d[2] * 2.98]));
    }
    m.push((16, [0.0, 0.0, -2.30]));
    let a = 105f64.to_radians();
    m.push((35, [2.2 * a.sin(), 0.0, -2.30 + 2.2 * a.cos()]));
    m
}

/// A water dimer, the donor in the xz plane, its free O-H up, the
/// acceptor's hydrogens either side of the plane (Cs, as it is in fact).
fn water_dimer() -> Mol {
    vec![
        (8, [0.0, 0.0, 0.0]),
        (1, [0.97, 0.0, 0.0]),
        (1, [-0.24, 0.0, 0.94]),
        (8, [2.91, 0.0, 0.0]),
        (1, [3.22, 0.76, 0.52]),
        (1, [3.22, -0.76, 0.52]),
    ]
}

fn bonds_of(z: &[u32], p: &[Vec3]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for i in 0..z.len() {
        for j in i + 1..z.len() {
            let r = f64::from(apost3dview_core::element_data(z[i]).covalent_radius + apost3dview_core::element_data(z[j]).covalent_radius);
            if f64::from(p[i].distance(p[j])) < 1.25 * r {
                out.push((i, j));
            }
        }
    }
    out
}

#[test]
fn a_rough_drawing_finds_its_group_further_out() {
    // Drawn by hand: every atom off by up to 0.6 Å. Nothing within 0.3 Å,
    // but searched further out its mirror is there.
    let ideal = carbonyl_thiolate();
    let (z, drawn) = split(&shaken(&ideal, 0.6));
    let bonds = bonds_of(&z, &drawn);
    let near = analyze(&z, &drawn);
    assert!(near.candidates.iter().all(|c| c.label == "C1"), "{:?}", labels(&near));
    let started = std::time::Instant::now();
    let far = analyze_further(&z, &drawn, &bonds);
    eprintln!("rough Fe(CO)5(SBr): {:?} in {:?}, reach {}", labels(&far), started.elapsed(), far.reach);
    assert!(far.reach > FIND_TOLERANCE);
    let cs = far.candidates.iter().find(|c| c.label == "Cs").unwrap_or_else(|| panic!("{:?}", labels(&far)));
    // The mirror pairs atoms the way the bonds do: the symmetrized structure
    // keeps every bond a bond (no length changed by more than the moves).
    for &(i, j) in &bonds {
        let before = drawn[i].distance(drawn[j]);
        let after = cs.symmetrized()[i].distance(cs.symmetrized()[j]);
        assert!((before - after).abs() < 2.0 * cs.displacement as f32 + 1e-3, "{i}-{j}: {before} -> {after}");
    }
    // Symmetrized, it is Cs within the programs' tolerance.
    let again = analyze(&z, cs.symmetrized());
    assert!(again.group_within(PROGRAM_TOLERANCE).label == "Cs" || rank(again.group_within(PROGRAM_TOLERANCE)) > 2, "{:?}", labels(&again));
}

#[test]
fn the_wider_search_maps_bonds_onto_bonds() {
    // Two carbonyls related by a turn about z. Searched loosely, a mirror
    // x -> -x pairs the carbons and leaves each O where it is: by distance
    // alone that passes, but each C-O bond would land on a C and the other
    // carbonyl's O, 2.3 Å apart.
    let m: Mol = vec![(6, [1.0, 0.0, 0.0]), (6, [-1.0, 0.0, 0.0]), (8, [1.0, 1.15, 0.0]), (8, [-1.0, -1.15, 0.0])];
    let (z, p) = split(&m);
    let q: Vec<DVec3> = p.iter().map(|v| v.as_dvec3()).collect();
    let mirror = reflection(DVec3::X);
    assert!(image_map(&z, &q, &mirror, 2.1, None).is_some());
    let graph = Bonded::new(&z, &p, &[(0, 2), (1, 3)]);
    assert!(image_map(&z, &q, &mirror, 2.1, Some(&graph)).is_none());
    // The turn itself sends each bond onto the other.
    let turn = rotation(DVec3::Z, 2);
    assert_eq!(image_map(&z, &q, &turn, 2.1, Some(&graph)).map(|(perm, _)| perm), Some(vec![1, 0, 3, 2]));
    // A bond drawn too long constrains nothing.
    let graph = Bonded::new(&z, &p, &[(0, 3)]);
    assert!(image_map(&z, &q, &mirror, 2.1, Some(&graph)).is_some());
}

#[test]
fn an_atom_left_in_place_lies_on_the_element() {
    // An octahedron drawn roughly: searched 1 Å wide, a turn by 30 degrees
    // moves its fluorines less than that, but no 12-fold axis may come out.
    let (z, p) = split(&shaken(&sf6(), 0.7));
    let bonds = bonds_of(&z, &p);
    let far = analyze_further(&z, &p, &bonds);
    assert!(far.all.iter().all(|c| !c.label.contains("12") && !c.label.contains("10") && !c.label.contains('8')), "{:?}", labels(&far));
    assert_eq!(far.candidates.iter().filter(|c| c.label == "Oh").count(), 1, "{:?}", labels(&far));
    assert!(far.candidates.iter().any(|c| c.label == "Oh"));
}

#[test]
fn a_water_dimer_drawn_about_cs_is_found_at_once() {
    // Its hydrogen bond isn't drawn: the two waters are separate pieces.
    // Drawn roughly (0.1 Å off), it is close to Cs within 0.3 Å, so no wider
    // search is needed; exact, it is Cs.
    let (z, p) = split(&water_dimer());
    assert_eq!(analyze(&z, &p).group_within(PROGRAM_TOLERANCE).label, "Cs");
    let (z, p) = split(&shaken(&water_dimer(), 0.1));
    let analysis = analyze(&z, &p);
    assert!(analysis.candidates.iter().any(|c| c.label == "Cs"), "{:?}", labels(&analysis));
}

#[test]
fn the_wider_search_is_quick_enough() {
    // A C1 drawing of 40 atoms with no symmetry at all: all three widened
    // steps run. Timed in release builds only.
    let mut m = benzene();
    m.extend(ring(6, 6, 1.39, 3.5, 13.0));
    m.extend(ring(1, 6, 2.47, 3.5, 13.0));
    m.extend(ring(8, 5, 1.2, -3.0, 7.0));
    m.extend(ring(1, 5, 2.2, -3.0, 7.0));
    m.extend([(17, [4.0, 1.0, 0.5]), (35, [-3.0, 2.5, -1.0]), (9, [0.3, -4.0, 1.7]), (53, [2.0, 3.0, -2.5])]);
    let (z, p) = split(&shaken(&m, 0.9));
    let bonds = bonds_of(&z, &p);
    let started = std::time::Instant::now();
    let far = analyze_further(&z, &p, &bonds);
    let took = started.elapsed();
    eprintln!("{} atoms: {:?} in {took:?}", z.len(), labels(&far));
    if !cfg!(debug_assertions) {
        assert!(took.as_secs_f64() < 2.0, "{took:?}");
    }
}

#[test]
#[ignore]
fn time_the_wider_search() {
    for (name, m) in [("benzene 0.5", shaken(&benzene(), 0.5)), ("benzene 0.8", shaken(&benzene(), 0.8)), ("ferrocene 0.6", shaken(&ferrocene(true), 0.6)), ("SF6 0.7", shaken(&sf6(), 0.7)), ("C60 0.5", shaken(&c60(), 0.5)), ("cyclohexane 0.6", shaken(&cyclohexane(), 0.6))] {
        let (z, p) = split(&m);
        let ideal = split(&known().into_iter().map(|k| k.1).chain([c60()]).find(|k| k.len() == m.len()).unwrap()).1;
        let ideal_bonds = bonds_of(&z, &ideal);
        let bonds = bonds_of(&z, &p);
        let drawn_bonds = bonds_of(&z, &p);
        eprintln!("{name}: {} bonds ideal, {} as drawn, {} in common", ideal_bonds.len(), drawn_bonds.len(), ideal_bonds.iter().filter(|b| drawn_bonds.contains(b)).count());
        let t = std::time::Instant::now();
        let near = analyze(&z, &p);
        let t1 = t.elapsed();
        let t = std::time::Instant::now();
        let far = analyze_further(&z, &p, &bonds);
        eprintln!("{name}: near {:?} {t1:?}; further reach {} {:?} {:?}", labels(&near).into_iter().take(3).collect::<Vec<_>>(), far.reach, labels(&far).into_iter().take(5).collect::<Vec<_>>(), t.elapsed());
    }
}
