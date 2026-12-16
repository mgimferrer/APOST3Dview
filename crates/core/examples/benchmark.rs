//! The cost of what the viewer computes, for the Supporting Information's
//! benchmark table (Chemistry-Methods revision, Reviewer 2, point 4): for
//! one wavefunction file at one grid spacing, the time to open it, to
//! evaluate one orbital, ten orbitals, the total density (from the natural
//! orbitals of a correlated density matrix), an exact effective fragment
//! orbital (w_F phi, with the results file), and to extract an isosurface,
//! with the grid's size and what it would take as a text cube file. One
//! process per file and spacing, so its peak memory is that line's (measure
//! it from outside, e.g. `/usr/bin/time -l` on macOS). Run in release:
//!
//!     cargo run --release -p apost3dview-core --example benchmark -- <file.fchk> <spacing bohr> [<results.apost.json>]
//!
//! Prints one tab-separated line: atoms, basis functions, spacing, grid
//! points, cube MB, then seconds for open, 1 orbital, 10 orbitals, density,
//! exact EFO, isosurface, and the isosurface's triangles.
use std::path::Path;
use std::time::Instant;

use apost3dview_core::*;

fn seconds<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let start = Instant::now();
    let out = f();
    (out, start.elapsed().as_secs_f64())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = Path::new(&args[1]);
    let spacing: f64 = args[2].parse().unwrap();
    let results = args.get(3).map(Path::new);
    let padding = 4.0;

    let ((molecule, wfn, densities), open) = seconds(|| {
        (Molecule::from_fchk(path).unwrap(), parse_fchk_wavefunction(path).unwrap(), scan_fchk_densities(path).unwrap())
    });
    let homo = wfn.alpha.homo_index() - 1;
    let (one, t_one) = seconds(|| generate_mo_grids(&wfn.basis, &[(&wfn.alpha, homo)], spacing, padding).unwrap());
    let ten: Vec<_> = (homo.saturating_sub(9)..=homo).map(|i| (&wfn.alpha, i)).collect();
    let (_, t_ten) = seconds(|| generate_mo_grids(&wfn.basis, &ten, spacing, padding).unwrap());
    // The density the viewer draws: from the occupied orbitals, or for a
    // correlated file from the natural orbitals of its density matrix.
    let (_, t_density) = seconds(|| {
        if densities.correlated_scf {
            let matrix = read_fchk_density(path, "SCF").unwrap();
            let natural = natural_orbitals(&wfn.alpha, &matrix.total).unwrap();
            // As the viewer: occupations below 1e-6 left out.
            let weights: Vec<f64> = natural.occupations.iter().map(|&n| if n.abs() < 1e-6 { 0.0 } else { n }).collect();
            generate_density_grid(&wfn.basis, &[(&natural, weights)], spacing, padding).unwrap()
        } else {
            generate_density_grid(&wfn.basis, &wfn.total_density_weights(), spacing, padding).unwrap()
        }
    });
    // An exact EFO: the first labeled one of the EOS set, times its
    // fragment's weight, from the unweighted orbital file.
    let t_efo = results.map(|results_path| {
        let parsed = parse_apost_results(&std::fs::read_to_string(results_path).unwrap()).unwrap();
        let cells = parsed.atom_cells().unwrap().unwrap();
        let set = parsed.orbital_sets().into_iter().find(|s| s.analysis == "eos").unwrap();
        let file = results_path.parent().unwrap().join(set.unweighted_file.as_ref().unwrap());
        let unweighted = parse_fchk_wavefunction(&file).unwrap();
        let (column, label) = set.alpha.iter().enumerate().find_map(|(i, l)| l.as_ref().map(|l| (i, l.clone()))).unwrap();
        let atoms = parsed.fragment_atoms(&label.fragments);
        seconds(|| generate_weighted_mo_grids(&unweighted.basis, &[(&unweighted.alpha, column)], &cells, &[Some(atoms)], spacing, padding).unwrap()).1
    });
    let (mesh, t_surface) = seconds(|| extract_isosurface(&one[0], 0.05));
    let points = one[0].values.len();
    // A text cube file: 13 characters per value, six to a line.
    let cube_mb = (points as f64 * 13.0 + (points as f64 / 6.0).ceil()) / 1e6;
    println!(
        "{}\t{}\t{spacing}\t{points}\t{cube_mb:.1}\t{open:.2}\t{t_one:.2}\t{t_ten:.2}\t{t_density:.2}\t{}\t{t_surface:.3}\t{}",
        molecule.atomic_numbers.len(),
        wfn.alpha.num_basis_functions,
        t_efo.map(|t| format!("{t:.2}")).unwrap_or_else(|| "-".to_string()),
        mesh.positions.len() / 3
    );
}
