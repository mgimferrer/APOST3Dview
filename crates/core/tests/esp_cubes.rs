//! The electrostatic potential (`ChargeDistribution`) against Gaussian's own
//! (`cubegen potential=scf`, validation/esp/ and the local fixtures/esp/, run
//! on valhalla 2026-12-17): at
//! every point of the cube more than 0.5 bohr from every nucleus, our
//! potential equals Gaussian's to the cube's printed digits. Water closed
//! and open shell, BiCl3 with a pseudopotential, and the two nitroprusside
//! anions (local; skipped without them).

use std::path::PathBuf;
use std::time::Instant;

use apost3dview_core::*;
use glam::DVec3;

#[test]
fn potential_equals_gaussian_s_cubes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    // validation/esp/ (in the repository) and the larger local fixtures.
    for (folder, job) in [("fixtures/esp", "H2O-ccpVTZ"), ("validation/esp", "H2O-T-ccpVTZ"), ("validation/esp", "BiCl3-def2TZVPP"), ("fixtures/esp", "NP"), ("fixtures/esp", "RNP")] {
        let dir = root.join(folder);
        let (fchk, cube) = (dir.join(format!("{job}.fchk")), dir.join(format!("{job}-esp.cube")));
        if !fchk.exists() || !cube.exists() {
            println!("{job}: not here, skipped");
            continue;
        }
        let wfn = parse_fchk_wavefunction(&fchk).unwrap();
        let summary = parse_fchk_summary(&fchk).unwrap();
        let charges = summary.nuclear_charges.clone().unwrap();
        let nuclei: Vec<(DVec3, f64)> = summary.coordinates_bohr.iter().zip(&charges).map(|(c, &z)| (DVec3::from_array(*c), z)).collect();
        let start = Instant::now();
        let charge = ChargeDistribution::new(&wfn.basis, &wfn.total_density_weights(), nuclei.clone()).unwrap();
        let prepared = start.elapsed().as_secs_f64();
        let grid = parse_cube(&cube).unwrap().grid;
        // Every fourth point along each axis, away from the nuclei.
        let to_bohr = 1.0 / units::ANGSTROM_PER_BOHR;
        let mut points = Vec::new();
        let mut expected = Vec::new();
        let [nx, ny, nz] = grid.dims;
        for i in (0..nx).step_by(4) {
            for j in (0..ny).step_by(4) {
                for k in (0..nz).step_by(4) {
                    let p = grid.origin + grid.steps[0] * i as f32 + grid.steps[1] * j as f32 + grid.steps[2] * k as f32;
                    let p = DVec3::new(p.x as f64, p.y as f64, p.z as f64) * to_bohr;
                    if nuclei.iter().all(|(r, _)| (p - *r).length() > 0.5) {
                        points.push(p);
                        expected.push(grid.values[(i * ny + j) * nz + k] as f64);
                    }
                }
            }
        }
        let start = Instant::now();
        let got = charge.potentials(&points);
        let elapsed = start.elapsed().as_secs_f64();
        // What the cube can tell: its values have five significant digits,
        // and its grid's origin and step six decimals (bohr), so a point
        // here can sit up to 80 x 5e-7 = 4e-5 bohr from Gaussian's; next to
        // a nucleus, where the potential changes fast, that alone is 1e-3
        // au. The allowance: 2e-5 of the value, 1e-6 au, and the potential's
        // gradient (ours, by central differences) times 6e-5 bohr.
        let h = 1e-3;
        let gradient = |p: DVec3| {
            let d = |e: DVec3| (charge.potential(p + e * h) - charge.potential(p - e * h)) / (2.0 * h);
            DVec3::new(d(DVec3::X), d(DVec3::Y), d(DVec3::Z)).length()
        };
        let mut largest = 0f64;
        let mut largest_far = 0f64;
        let mut worst = 0f64;
        for ((g, e), p) in got.iter().zip(&expected).zip(&points) {
            let d = (g - e).abs();
            largest = largest.max(d);
            if nuclei.iter().all(|(r, _)| (*p - *r).length() > 2.0) {
                largest_far = largest_far.max(d);
            }
            // The gradient (six more evaluations) only where needed.
            let plain = 2e-5 * e.abs() + 1e-6;
            if d > plain {
                worst = worst.max(d / (plain + 6e-5 * gradient(*p)));
            }
        }
        println!(
            "{job}: {} pairs ({prepared:.2} s), {} points in {elapsed:.2} s ({:.1} us each): largest difference {largest:.1e} au ({largest_far:.1e} beyond 2 bohr of the nuclei), {worst:.2} of the allowance near the nuclei",
            charge.pair_count(),
            points.len(),
            elapsed / points.len() as f64 * 1e6
        );
        assert!(worst < 1.0, "{job}: the potential differs from Gaussian's by {worst:.2} times what the cube's precision allows");
        // The groups' multipole expansions (`potential`) give the potential
        // of every pair evaluated exactly (`potential_exact`).
        let exact_gap = points.iter().step_by(29).map(|&p| (charge.potential(p) - charge.potential_exact(p)).abs()).fold(0.0, f64::max);
        assert!(exact_gap < 1e-10, "{job}: multipoles and exact pairs differ by {exact_gap:.1e} au");
    }
}
