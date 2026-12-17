//! From a `.wfx` alone to APOST-3D's numbers: the TFVC atoms computed from
//! the density of the `.wfx` (`tfvc_weights`) equal the ones APOST-3D
//! derived from the `.fchk` of the same calculation, and the shares of each
//! atom (or fragment) in the density and the spin density integrate to the
//! electron and spin populations APOST-3D reports. Water triplet, BiCl3
//! (pseudopotential), and the two nitroprusside anions (local fixtures).

use std::path::PathBuf;

use apost3dview_core::*;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The integral of a grid's values (per bohr^3, a step in angstrom).
fn integral(grid: &ScalarGrid) -> f64 {
    let step_bohr = f64::from(grid.steps[0].x) / units::ANGSTROM_PER_BOHR;
    grid.values.iter().map(|&v| f64::from(v)).sum::<f64>() * step_bohr.powi(3)
}

#[test]
fn shares_from_a_wfx_integrate_to_apost3d_populations() {
    let cases = [
        ("validation/wfx/gaussian/H2O-T-ccpVTZ-wfx.wfx", "validation/wfx/apost3d/H2O-T-ccpVTZ-wfx.apost.json"),
        ("validation/wfx/gaussian/BiCl3-def2TZVPP-wfx.wfx", "validation/wfx/apost3d/BiCl3-def2TZVPP-wfx.apost.json"),
        ("fixtures/wfx/NP-wfx.wfx", "fixtures/wfx/NP-wfx.apost.json"),
        ("fixtures/wfx/RNP-wfx.wfx", "fixtures/wfx/RNP-wfx.apost.json"),
    ];
    for (wfx, json) in cases {
        let (wfx, json) = (root().join(wfx), root().join(json));
        if !wfx.exists() || !json.exists() {
            println!("{}: not here, skipped", wfx.display());
            continue;
        }
        let name = wfx.file_name().unwrap().to_string_lossy().to_string();
        let file = parse_aim(&wfx).unwrap();
        let wfn = &file.wavefunction;
        let terms = wfn.total_density_weights();
        let (weights, notes) = tfvc_weights(&file.atomic_numbers, &file.nuclear_charges, &file.coordinates_bohr, |b| density_at_points(&wfn.basis, &terms, b)).unwrap();
        // The atoms equal APOST-3D's, pair by pair.
        let text = std::fs::read_to_string(&json).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
        let expected: Vec<Vec<f64>> = serde_json::from_value(raw["atomic_weights"]["radius_ratios"].clone()).unwrap();
        let n = file.atomic_numbers.len();
        let mut largest = 0f64;
        for i in 0..n {
            for j in (0..n).filter(|&j| j != i) {
                let d = (weights.radius_ratios[i][j] - expected[i][j]).abs() / expected[i][j];
                assert!(d < 1e-6, "{name}: chi {}-{}: {} here, {} from APOST-3D", i + 1, j + 1, weights.radius_ratios[i][j], expected[i][j]);
                largest = largest.max(d);
            }
        }
        // The shares integrate to APOST-3D's populations.
        let results = parse_apost_results(&text).unwrap();
        let coordinates: Vec<[f64; 3]> = file.coordinates_bohr.iter().map(|p| p.to_array()).collect();
        let cells = AtomCells::new(&weights, &coordinates).unwrap();
        let fragments: Vec<Vec<usize>> = if results.fragments().is_empty() { (0..n).map(|a| vec![a]).collect() } else { results.fragments().iter().map(|f| f.atoms.iter().map(|a| a - 1).collect()).collect() };
        let level = if results.fragments().is_empty() { "atoms" } else { "fragments" };
        let vector = |id: &str| match results.entry(id).map(|e| results.quantity(e)) {
            Some(Ok(Quantity::Vector(v))) => Some(v),
            _ => None,
        };
        let electrons = vector(&format!("populations.{level}.electrons")).unwrap();
        let spins = vector(&format!("populations.{level}.spin"));
        let spin_terms = wfn.spin_density_weights();
        let spacing = 0.15;
        let mut report = format!("{name}: chi {largest:.1e} ({} notes);", notes.len());
        for (f, atoms) in fragments.iter().enumerate() {
            let part = integral(&generate_density_part_grid(&wfn.basis, &terms, &cells, atoms, spacing, 5.0).unwrap());
            let want = electrons[f].unwrap();
            report += &format!(" {} {part:.3}/{want:.3}", f + 1);
            // A plain grid integral of the density: within 0.06 electrons at
            // 0.15 bohr for atoms without a core (H, and an atom whose core a
            // pseudopotential replaced: Bi 21.489 against 21.492). A core
            // density (1s of N, O, Cl, Fe) is far narrower than any grid step,
            // so those counts can't be checked this way (a few tenths off);
            // their spin, below, can: cores carry none.
            let coreless = atoms.iter().all(|&a| file.atomic_numbers[a] <= 2 || file.nuclear_charges[a] < file.atomic_numbers[a] as f64 - 0.5);
            if coreless {
                assert!((part - want).abs() < 0.06, "{name}: part {}: {part} vs {want}", f + 1);
            }
            if let (Some(spins), Some(spin_terms)) = (&spins, &spin_terms) {
                let spin = integral(&generate_density_part_grid(&wfn.basis, spin_terms, &cells, atoms, spacing, 5.0).unwrap());
                let want = spins[f].unwrap();
                report += &format!(" (spin {spin:.4}/{want:.4})");
                // The same grid error, relative for a large spin (O of the
                // triplet: 1.5575 against 1.5598).
                assert!((spin - want).abs() < 2e-3f64.max(4e-3 * want.abs()), "{name}: spin of part {}: {spin} vs {want}", f + 1);
            }
        }
        println!("{report}");
    }
}
