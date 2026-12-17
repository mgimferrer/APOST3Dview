//! `.wfx` and `.wfn` files against the `.fchk` of the same calculation
//! (validation/wfx/: Gaussian 16 writing all three in one job, ORCA 6.1.1
//! through orca_2aim and APOST-3D's orca2fchk.py): the same molecule, the
//! same occupied orbitals (up to their sign) and the same total and spin
//! densities at every point of a grid. Closed and open shell, Cartesian and
//! pure d, f and g functions (the latter on Bi), a pseudopotential, an MP2
//! density (Gaussian's natural orbitals) and a CASSCF one (ORCA's).

use std::path::PathBuf;

use apost3dview_core::*;

/// validation/wfx/<program>/, or for the larger transition-metal cases the
/// local fixtures/wfx/ (not in the repository; skipped without it).
fn dir(program: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    if program == "fixtures" { root.join("fixtures/wfx") } else { root.join("validation/wfx").join(program) }
}

const SPACING: f64 = 0.3;
const PADDING: f64 = 4.0;

/// The largest difference between two grids on the same points, over the
/// largest magnitude of the first (and the same with the second's sign
/// flipped, for orbitals, whose sign is arbitrary).
fn relative_difference(a: &ScalarGrid, b: &ScalarGrid, either_sign: bool) -> f64 {
    assert_eq!(a.dims, b.dims, "the grids have the same points");
    let peak = a.values.iter().fold(0f32, |m, v| m.max(v.abs())) as f64;
    let diff = |sign: f32| a.values.iter().zip(&b.values).fold(0f32, |m, (x, y)| m.max((x - sign * y).abs())) as f64 / peak;
    if either_sign { diff(1.0).min(diff(-1.0)) } else { diff(1.0) }
}

/// The density the `.fchk` holds: its correlated density matrix (through
/// natural orbitals), when it has one, else the occupied orbitals. With
/// `kept`, only the `kept` most occupied natural orbitals: ORCA's
/// orca_2aim writes only the natural orbitals occupied by more than one
/// electron, so its file's density lacks the weakly occupied ones.
fn fchk_density(path: &std::path::Path, wfn: &Wavefunction, kept: Option<usize>) -> ScalarGrid {
    let densities = scan_fchk_densities(path).unwrap();
    let correlated = densities.kinds.iter().rev().find(|k| k.as_str() != "SCF").cloned().or_else(|| densities.correlated_scf.then(|| "SCF".to_string()));
    match correlated {
        Some(kind) => {
            let matrix = read_fchk_density(path, &kind).unwrap();
            let natural = natural_orbitals(&wfn.alpha, &matrix.total).unwrap();
            let mut order: Vec<usize> = (0..natural.occupations.len()).collect();
            order.sort_by(|&a, &b| natural.occupations[b].total_cmp(&natural.occupations[a]));
            let keep = kept.unwrap_or(order.len());
            let weights: Vec<f64> = (0..natural.occupations.len()).map(|i| if order[..keep].contains(&i) { natural.occupations[i] } else { 0.0 }).collect();
            generate_density_grid(&wfn.basis, &[(&natural, weights)], SPACING, PADDING).unwrap()
        }
        None => generate_density_grid(&wfn.basis, &wfn.total_density_weights(), SPACING, PADDING).unwrap(),
    }
}

struct Case {
    program: &'static str,
    job: &'static str,
    /// Correlated: only densities compare (the files hold natural orbitals).
    correlated: bool,
}

const CASES: &[Case] = &[
    Case { program: "gaussian", job: "H2O-ccpVTZ", correlated: false },
    Case { program: "gaussian", job: "H2O-631Gstar", correlated: false },
    Case { program: "gaussian", job: "H2O-T-ccpVTZ", correlated: false },
    Case { program: "gaussian", job: "H2O-MP2-ccpVTZ", correlated: true },
    Case { program: "gaussian", job: "BiCl3-def2TZVPP", correlated: false },
    Case { program: "gaussian", job: "BiCl3-def2QZVPP", correlated: false },
    Case { program: "fixtures", job: "NP", correlated: false },
    Case { program: "fixtures", job: "RNP", correlated: false },
    Case { program: "orca", job: "H2O-ccpVTZ", correlated: false },
    Case { program: "orca", job: "H2O-T-ccpVTZ", correlated: false },
    Case { program: "orca", job: "BiCl3-def2TZVPP", correlated: false },
    Case { program: "orca", job: "H2O-CAS44-def2SVP", correlated: true },
];

/// Gaussian writes one format per job (`<job>-wfx`, `<job>-wfn`), each with
/// the .fchk of the same step; ORCA both from one .gbw.
fn files(case: &Case, extension: &str) -> (PathBuf, PathBuf) {
    let d = dir(case.program);
    if case.program == "orca" {
        (d.join(format!("{}.fchk", case.job)), d.join(format!("{}.{extension}", case.job)))
    } else {
        (d.join(format!("{}-{extension}.fchk", case.job)), d.join(format!("{}-{extension}.{extension}", case.job)))
    }
}

#[test]
fn wfx_and_wfn_files_match_the_fchk_of_the_same_calculation() {
    let mut worst = (0f64, String::new());
    let only = std::env::var("AIM_ONLY").ok();
    for case in CASES.iter().filter(|c| only.as_deref().is_none_or(|o| o == c.program)) {
        for extension in ["wfx", "wfn"] {
            let (fchk_path, path) = files(case, extension);
            if !fchk_path.exists() {
                println!("{} {} ({extension}): not here, skipped", case.program, case.job);
                continue;
            }
            let summary = parse_fchk_summary(&fchk_path).unwrap();
            let fchk = parse_fchk_wavefunction(&fchk_path).unwrap();
            let full_density = fchk_density(&fchk_path, &fchk, None);
            let fchk_spin = fchk.spin_density_weights().filter(|_| !case.correlated).map(|w| generate_density_grid(&fchk.basis, &w, SPACING, PADDING).unwrap());
            let label = format!("{} {}.{extension}", case.program, case.job);
            let aim = parse_aim(&path).unwrap_or_else(|e| panic!("{label}: {e}"));
            // The molecule.
            assert_eq!(aim.atomic_numbers, summary.atomic_numbers, "{label}: atoms");
            for (a, b) in aim.coordinates_bohr.iter().zip(&summary.coordinates_bohr) {
                assert!((*a - glam::DVec3::from_array(*b)).length() < 1e-5, "{label}: coordinates {a} vs {b:?}");
            }
            let wfn = &aim.wavefunction;
            let mut report = format!("{label}:");
            // The occupied orbitals, one by one (single determinants).
            if !case.correlated {
                let channels = [(&fchk.alpha, Some(&wfn.alpha)), (fchk.beta.as_ref().unwrap_or(&fchk.alpha), wfn.beta.as_ref())];
                let mut largest = 0f64;
                for (k, (reference, read)) in channels.into_iter().enumerate() {
                    let Some(read) = read else { continue };
                    if k == 1 && fchk.beta.is_none() {
                        continue;
                    }
                    // A restricted file lists its occupied orbitals.
                    let occupied = if fchk.beta.is_some() { reference.num_occupied } else { read.num_orbitals() };
                    assert_eq!(read.num_orbitals(), occupied, "{label}: occupied orbitals of channel {k}");
                    // Orbitals of one energy (degenerate, or nearly so) are
                    // defined only together: the .fchk and the .wfx/.wfn may
                    // be written by two steps of one job, whose orbitals can
                    // turn within such a set. Each set is compared by the
                    // sum of its orbitals' squares, a single orbital by
                    // itself (up to sign).
                    let mut sets: Vec<Vec<usize>> = Vec::new();
                    for i in 0..occupied {
                        match sets.last_mut() {
                            Some(set) if (reference.orbital_energies[i] - reference.orbital_energies[*set.last().unwrap()]).abs() < 1e-3 => set.push(i),
                            _ => sets.push(vec![i]),
                        }
                    }
                    for set in &sets {
                        // The same orbitals of the file, by energy.
                        let energy = reference.orbital_energies[set[0]];
                        let mine: Vec<usize> = (0..occupied).filter(|&j| (read.orbital_energies[j] - energy).abs() < 1e-3 + (reference.orbital_energies[*set.last().unwrap()] - energy).abs()).collect();
                        assert_eq!(mine.len(), set.len(), "{label}: orbitals of energy {energy}");
                        let d = if set.len() == 1 {
                            let e = generate_mo_grids(&fchk.basis, &[(reference, set[0])], SPACING, PADDING).unwrap();
                            let g = generate_mo_grids(&wfn.basis, &[(read, mine[0])], SPACING, PADDING).unwrap();
                            relative_difference(&e[0], &g[0], true)
                        } else {
                            let ones = |n: usize, chosen: &[usize]| (0..n).map(|k| if chosen.contains(&k) { 1.0 } else { 0.0 }).collect::<Vec<f64>>();
                            let e = generate_density_grid(&fchk.basis, &[(reference, ones(reference.num_orbitals(), set))], SPACING, PADDING).unwrap();
                            let g = generate_density_grid(&wfn.basis, &[(read, ones(read.num_orbitals(), &mine))], SPACING, PADDING).unwrap();
                            relative_difference(&e, &g, false)
                        };
                        assert!(d < 1e-5, "{label}: orbitals {:?} of channel {k} differ by {d:.2e} of their peak", set.iter().map(|i| i + 1).collect::<Vec<_>>());
                        largest = largest.max(d);
                    }
                }
                report += &format!(" orbitals {largest:.1e}");
            }
            // The densities: for natural orbitals, of the ones the file holds.
            let density = generate_density_grid(&wfn.basis, &wfn.total_density_weights(), SPACING, PADDING).unwrap();
            let electrons: f64 = wfn.alpha.occupations.iter().chain(wfn.beta.iter().flat_map(|b| &b.occupations)).sum();
            let reference = if case.correlated { fchk_density(&fchk_path, &fchk, Some(wfn.alpha.num_orbitals())) } else { full_density.clone() };
            if case.correlated {
                report += &format!(" {} natural orbitals, {electrons:.4} electrons,", wfn.alpha.num_orbitals());
            }
            let d = relative_difference(&reference, &density, false);
            report += &format!(", density {d:.1e}");
            assert!(d < 1e-5, "{label}: density differs by {d:.2e} of its peak");
            if d > worst.0 {
                worst = (d, label.clone());
            }
            match (&fchk_spin, wfn.spin_density_weights()) {
                (Some(expected), Some(weights)) => {
                    let spin = generate_density_grid(&wfn.basis, &weights, SPACING, PADDING).unwrap();
                    let d = relative_difference(expected, &spin, false);
                    report += &format!(", spin density {d:.1e}");
                    assert!(d < 1e-5, "{label}: spin density differs by {d:.2e} of its peak");
                }
                (None, None) => {}
                (expected, got) => panic!("{label}: spin density in the .fchk: {}, in the file: {}", expected.is_some(), got.is_some()),
            }
            println!("{report}");
        }
    }
    println!("largest density difference: {:.1e} ({})", worst.0, worst.1);
}
