//! TFVC atoms from the density alone (`tfvc_weights`, a port of APOST-3D's
//! `khi`) against APOST-3D itself: for every reference result with TFVC
//! atoms (fixtures/apost3d/, fetched from APOST-3D's repository at the
//! pinned commit), the radius ratios recomputed from the density APOST-3D
//! analysed equal those it wrote in `atomic_weights`, pair by pair.

use std::path::PathBuf;

use apost3dview_core::*;

#[test]
fn tfvc_ratios_from_the_density_equal_apost3d_s() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/apost3d");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        println!("no APOST-3D fixtures: skipped");
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.to_string_lossy().ends_with(".apost.json")).collect();
    paths.sort();
    let (mut runs, mut pairs, mut largest) = (0, 0, (0f64, String::new()));
    for path in paths {
        let text = std::fs::read_to_string(&path).unwrap();
        let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
        if raw["atomic_weights"]["profile"] != "tfvc" {
            continue;
        }
        let results = parse_apost_results(&text).unwrap();
        let Some(fchk) = wavefunction_path_for(&path, &results).filter(|p| p.exists()) else { continue };
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let wfn = parse_fchk_wavefunction(&fchk).unwrap();
        let summary = parse_fchk_summary(&fchk).unwrap();
        // The density APOST-3D analysed, through the natural orbitals of its
        // density matrix (the SCF density of a single determinant included).
        let kind = results.wavefunction.as_ref().and_then(|w| w.density.as_ref()).and_then(|d| d.kind().map(str::to_string)).unwrap_or_else(|| "SCF".to_string());
        let Ok(matrix) = read_fchk_density(&fchk, &kind) else {
            println!("{name}: no {kind} density block, skipped");
            continue;
        };
        let natural = natural_orbitals(&wfn.alpha, &matrix.total).unwrap();
        let weights: Vec<f64> = natural.occupations.iter().map(|&n| if n.abs() < 1e-10 { 0.0 } else { n }).collect();
        let terms = [(&natural, weights)];
        let positions: Vec<glam::DVec3> = summary.coordinates_bohr.iter().map(|c| glam::DVec3::from_array(*c)).collect();
        let charges = summary.nuclear_charges.clone().unwrap_or_else(|| summary.atomic_numbers.iter().map(|&z| z as f64).collect());
        let (weights, _notes) = tfvc_weights(&summary.atomic_numbers, &charges, &positions, |batches| density_at_points(&wfn.basis, &terms, batches)).unwrap_or_else(|e| panic!("{name}: {e}"));
        let expected: Vec<Vec<f64>> = serde_json::from_value(raw["atomic_weights"]["radius_ratios"].clone()).unwrap();
        let n = positions.len();
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                let (got, want) = (weights.radius_ratios[i][j], expected[i][j]);
                let d = (got - want).abs() / want;
                assert!(d < 1e-6, "{name}: chi between atoms {} and {}: {got} here, {want} from APOST-3D", i + 1, j + 1);
                if d > largest.0 {
                    largest = (d, format!("{name} {}-{}", i + 1, j + 1));
                }
                pairs += 1;
            }
        }
        runs += 1;
    }
    println!("{runs} runs, {pairs} ordered pairs: largest relative difference {:.1e} ({})", largest.0, largest.1);
}
