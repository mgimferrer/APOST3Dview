//! The density of a part of the molecule, w_F(r) rho(r), with the TFVC
//! weights rebuilt from APOST-3D's results file: its integral must give the
//! electron population APOST-3D reports for that fragment, and the parts
//! must add up to the whole molecule (Martí, 2026-12-17: atomic and
//! fragment densities with TFVC).

use std::path::PathBuf;

use apost3dview_core::*;

fn example(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name)
}

/// The integral of a grid's values, in electrons (values per bohr^3, a step
/// in angstrom).
fn integral(grid: &ScalarGrid) -> f64 {
    let step_bohr = f64::from(grid.steps[0].x) / units::ANGSTROM_PER_BOHR;
    grid.values.iter().map(|&v| f64::from(v)).sum::<f64>() * step_bohr.powi(3)
}

#[test]
fn fragment_densities_integrate_to_apost3d_populations() {
    let dir = example("CH3F-GEOS");
    let results = parse_apost_results(&std::fs::read_to_string(dir.join("CH3F-GEOS.apost.json")).unwrap()).unwrap();
    let cells = results.atom_cells().unwrap().unwrap();
    let wfn = parse_fchk_wavefunction(&dir.join("CH3F-GEOS.fchk")).unwrap();
    let terms = wfn.total_density_weights();
    let spacing = 0.1;
    let whole = integral(&generate_density_grid(&wfn.basis, &terms, spacing, 4.0).unwrap());
    let Ok(Quantity::Vector(populations)) = results.quantity(results.entry("populations.fragments.electrons").unwrap()) else { panic!("no fragment populations") };
    let mut sum = 0.0;
    for (f, fragment) in results.fragments().iter().enumerate() {
        let atoms: Vec<usize> = fragment.atoms.iter().map(|a| a - 1).collect();
        let part = integral(&generate_density_part_grid(&wfn.basis, &terms, &cells, &atoms, spacing, 4.0).unwrap());
        let expected = populations[f].unwrap();
        println!("fragment {}: grid {part:.4}, APOST-3D {expected:.4}", fragment.id);
        // A plain grid integral of a density with nuclear cusps: within
        // 0.05 electrons at 0.1 bohr.
        assert!((part - expected).abs() < 0.05, "fragment {}: {part} vs {expected}", fragment.id);
        sum += part;
    }
    println!("parts {sum:.4}, whole {whole:.4}");
    assert!((sum - whole).abs() < 1e-3 * whole, "the parts add up to the whole: {sum} vs {whole}");
}

/// The same for a spin density, on the reduced nitroprusside of the paper
/// (the case-study folder, local only: skipped without it): the shares of
/// Fe and NO in the spin density integrate to the fragment spin populations
/// APOST-3D reports.
#[test]
fn fragment_spin_densities_integrate_to_apost3d_spin_populations() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/case-studies/reduced-nitroprusside");
    let Ok(text) = std::fs::read_to_string(dir.join("FeCN5NO-3-wB97xD-u.apost.json")) else {
        println!("no case studies here: skipped");
        return;
    };
    let results = parse_apost_results(&text).unwrap();
    let cells = results.atom_cells().unwrap().unwrap();
    let wfn = parse_fchk_wavefunction(&dir.join("FeCN5NO-3-wB97xD-u.fchk")).unwrap();
    let terms = wfn.spin_density_weights().unwrap();
    let Ok(Quantity::Vector(spins)) = results.quantity(results.entry("populations.fragments.spin").unwrap()) else { panic!("no fragment spins") };
    for (f, fragment) in results.fragments().iter().enumerate().filter(|(f, _)| [0, 6].contains(f)) {
        let atoms: Vec<usize> = fragment.atoms.iter().map(|a| a - 1).collect();
        let part = integral(&generate_density_part_grid(&wfn.basis, &terms, &cells, &atoms, 0.15, 5.0).unwrap());
        let expected = spins[f].unwrap();
        println!("fragment {}: grid {part:.4}, APOST-3D {expected:.4}", fragment.id);
        // Fe -0.1719 against -0.1717, NO +1.1183 against +1.1183.
        assert!((part - expected).abs() < 2e-3, "fragment {}: {part} vs {expected}", fragment.id);
    }
}

/// The change between two calculations, on the paper's ferrocene and
/// ferrocenium (the case-study folder, local only: skipped without it):
/// each fragment's share of the electrons and of the spin, integrated here
/// from the two wavefunctions, changes by what APOST-3D's populations say,
/// and the change in density integrates to the electron removed.
#[test]
fn fragment_changes_integrate_to_apost3d_changes() {
    let cases = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/case-studies");
    let files = [cases.join("Ferrocenium/FcPv-EOS"), cases.join("FeCp2/FeCp2-EOS-OSLO")];
    if !files[0].with_extension("apost.json").exists() {
        println!("no case studies here: skipped");
        return;
    }
    let read = |job: &PathBuf| {
        let results = parse_apost_results(&std::fs::read_to_string(job.with_extension("apost.json")).unwrap()).unwrap();
        (results, parse_fchk_wavefunction(&job.with_extension("fchk")).unwrap())
    };
    let ((cation, cation_wfn), (neutral, neutral_wfn)) = (read(&files[0]), read(&files[1]));
    let (spacing, padding) = (0.15, 6.0);
    let values = |results: &ApostResults, id: &str| match results.quantity(results.entry(id).unwrap()) {
        Ok(Quantity::Vector(v)) => v.iter().map(|x| x.unwrap()).collect::<Vec<f64>>(),
        _ => panic!("no {id}"),
    };
    let share = |wfn: &Wavefunction, spin: bool, results: &ApostResults, atoms: &[usize]| {
        let terms = if spin { wfn.spin_density_weights().unwrap() } else { wfn.total_density_weights() };
        integral(&generate_density_part_grid(&wfn.basis, &terms, &results.atom_cells().unwrap().unwrap(), atoms, spacing, padding).unwrap())
    };
    let (q, q0) = (values(&cation, "populations.fragments.electrons"), values(&neutral, "populations.fragments.electrons"));
    let spins = values(&cation, "populations.fragments.spin");
    let mut total = 0.0;
    for (f, fragment) in cation.fragments().iter().enumerate() {
        let atoms: Vec<usize> = fragment.atoms.iter().map(|a| a - 1).collect();
        let before = share(&neutral_wfn, false, &neutral, &atoms);
        let change = share(&cation_wfn, false, &cation, &atoms) - before;
        // With ferrocene's own atoms for both densities (APOST-3D finds the
        // TFVC boundaries of each density).
        let same_atoms = share(&cation_wfn, false, &neutral, &atoms) - before;
        let spin = share(&cation_wfn, true, &cation, &atoms);
        println!("fragment {}: electrons {change:+.4} (APOST-3D {:+.4}), {same_atoms:+.4} with ferrocene's atoms; spin {spin:+.4} (APOST-3D {:+.4})", fragment.id, q[f] - q0[f], spins[f]);
        assert!((change - (q[f] - q0[f])).abs() < 5e-3, "fragment {}", fragment.id);
        assert!((spin - spins[f]).abs() < 5e-3, "fragment {}", fragment.id);
        total += change;
    }
    let (now, then) = (cation_wfn.total_density_weights(), neutral_wfn.total_density_weights());
    let whole = integral(&generate_density_change_grid((&cation_wfn.basis, &now), (&neutral_wfn.basis, &then), spacing, padding).unwrap());
    println!("all fragments {total:+.4}, the change in density {whole:+.4}");
    assert!((whole + 1.0).abs() < 5e-3 && (total - whole).abs() < 5e-3);
}
