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
