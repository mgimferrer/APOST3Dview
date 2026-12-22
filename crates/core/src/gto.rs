//! Evaluates basis functions, molecular orbitals and densities at points
//! and on grids, directly from a parsed basis set + MO coefficients
//! (`.fchk` or `.molden`) — the "generate a cube ourselves" math of
//! Phase 3. S through pure g (Cartesian through f); each angular momentum
//! was validated against real reference cubes one at a time, and anything
//! else returns an error rather than a silently wrong result.
//!
//! Grids (backlog item 6, 2026-10-20): the basis is prepared once per grid
//! (`PreparedBasis`: normalizations folded into the primitives, far-away
//! primitives screened out below exp(-40)) and evaluated one line of
//! points at a time, the orbitals coming out of one matrix product per
//! line (`values_on_lines`).

use faer::linalg::matmul::matmul;
use faer::{Accum, Mat, MatRef, Par};
use glam::DVec3;

use crate::atomic_weights::{AtomCells, CellScratch};
use crate::wavefunction::{BasisSet, MolecularOrbitals};

/// Standard Gaussian primitive normalization constant, for a Cartesian
/// component with total angular momentum split (l, m, n) across x/y/z
/// and exponent `alpha`:
///
/// N = (2*alpha/pi)^(3/4) * (4*alpha)^((l+m+n)/2) / sqrt((2l-1)!! (2m-1)!! (2n-1)!!)
///
/// with the usual convention (2*0-1)!! = 1. The evaluator uses it factored
/// (`PreparedBasis` and `component_factor`); this whole form is the
/// reference the tests check that against.
#[cfg(test)]
fn primitive_normalization(alpha: f64, l: u32, m: u32, n: u32) -> f64 {
    fn double_factorial(k: u32) -> f64 {
        if k == 0 {
            1.0
        } else {
            (1..=k).map(|i| (2 * i - 1) as f64).product()
        }
    }
    let total_l = (l + m + n) as f64;
    (2.0 * alpha / std::f64::consts::PI).powf(0.75) * (4.0 * alpha).powf(total_l / 2.0)
        / (double_factorial(l) * double_factorial(m) * double_factorial(n)).sqrt()
}

/// (2k-1)!! for k = 0..=4, the double factorials in the normalization.
const DOUBLE_FACTORIAL: [f64; 5] = [1.0, 1.0, 3.0, 15.0, 105.0];

/// The part of a Cartesian component's normalization that depends on its
/// split (l, m, n) and not on the exponent: `primitive_normalization` =
/// (2*alpha/pi)^(3/4) * (4*alpha)^(L/2) (the same for every component of
/// a shell, folded into the primitives once by `PreparedBasis`) times
/// this. Each Cartesian component gets its own factor from its *own*
/// (l, m, n) split — not a single "canonical" one reused across the whole
/// shell — which is what gets the relative scaling between e.g. a d
/// shell's xx and xy components right.
pub(crate) fn component_factor(l: u32, m: u32, n: u32) -> f64 {
    1.0 / (DOUBLE_FACTORIAL[l as usize] * DOUBLE_FACTORIAL[m as usize] * DOUBLE_FACTORIAL[n as usize]).sqrt()
}

/// The Cartesian components of a shell of angular momentum `l`, as powers
/// (a, b, c) of x, y and z, in the order the evaluator gives a Cartesian
/// shell's functions (Gaussian's for d and f).
pub(crate) fn cartesian_components(l: u32) -> &'static [(u32, u32, u32)] {
    const S: [(u32, u32, u32); 1] = [(0, 0, 0)];
    const P: [(u32, u32, u32); 3] = [(1, 0, 0), (0, 1, 0), (0, 0, 1)];
    const D: [(u32, u32, u32); 6] = [(2, 0, 0), (0, 2, 0), (0, 0, 2), (1, 1, 0), (1, 0, 1), (0, 1, 1)];
    const F: [(u32, u32, u32); 10] = [(3, 0, 0), (0, 3, 0), (0, 0, 3), (1, 2, 0), (2, 1, 0), (2, 0, 1), (1, 0, 2), (0, 1, 2), (0, 2, 1), (1, 1, 1)];
    const G: [(u32, u32, u32); 15] = [
        (4, 0, 0),
        (0, 4, 0),
        (0, 0, 4),
        (3, 1, 0),
        (3, 0, 1),
        (1, 3, 0),
        (0, 3, 1),
        (1, 0, 3),
        (0, 1, 3),
        (2, 2, 0),
        (2, 0, 2),
        (0, 2, 2),
        (2, 1, 1),
        (1, 2, 1),
        (1, 1, 2),
    ];
    match l {
        0 => &S,
        1 => &P,
        2 => &D,
        3 => &F,
        4 => &G,
        _ => &[],
    }
}

/// A primitive is left out where exp(-alpha r^2) < exp(-40) = 4e-18: far
/// below what a grid stored as f32 can hold next to the orbital's values
/// near the molecule, even times the r^4 of a g function.
const SCREENING_EXPONENT: f64 = 40.0;

/// How many functions a shell has (Cartesian d 6, pure d 5, ...), or why
/// it isn't supported.
pub(crate) fn shell_function_count(shell: &crate::wavefunction::Shell) -> Result<usize, String> {
    match (shell.angular_momentum, shell.is_pure) {
        (0, _) => Ok(1),
        (1, _) => Ok(3),
        (2, false) => Ok(6),
        (2, true) => Ok(5),
        (3, false) => Ok(10),
        (3, true) => Ok(7),
        // Cartesian g (since 2026-12-17): the primitives of `.wfx`/`.wfn`
        // files, in the order of `cartesian_components`, checked against
        // the same orbitals from `.fchk` files (validation/wfx/). The
        // `.fchk` and `.molden` readers still refuse Cartesian g shells:
        // those files' own component order for them is unchecked.
        (4, false) => Ok(15),
        (4, true) => Ok(9),
        (l, _) => Err(format!("angular momentum {l} (h and above) isn't supported")),
    }
}

/// A basis set made ready for evaluation at many points (backlog item 6,
/// 2026-10-20): each primitive's contraction coefficient times the part
/// of its normalization that depends on the exponent, computed once
/// (it was recomputed with `powf` for every component at every point,
/// most of the evaluation time), and each shell's reach, beyond which it
/// is zero.
struct PreparedBasis<'a> {
    shells: Vec<PreparedShell<'a>>,
    /// The number of basis functions.
    count: usize,
}

struct PreparedShell<'a> {
    shell: &'a crate::wavefunction::Shell,
    /// (exponent, coefficient x (2*alpha/pi)^(3/4) x (4*alpha)^(L/2)).
    primitives: Vec<(f64, f64)>,
    /// Beyond this squared distance (bohr^2) every primitive is screened out.
    reach2: f64,
    functions: usize,
}

impl<'a> PreparedBasis<'a> {
    fn new(basis: &'a BasisSet) -> Result<Self, String> {
        let mut shells = Vec::with_capacity(basis.shells.len());
        let mut count = 0;
        for shell in &basis.shells {
            let functions = shell_function_count(shell)?;
            let total_l = shell.angular_momentum as f64;
            let primitives: Vec<(f64, f64)> = shell
                .primitive_exponents
                .iter()
                .zip(&shell.contraction_coefficients)
                .map(|(&alpha, &c)| (alpha, c * (2.0 * alpha / std::f64::consts::PI).powf(0.75) * (4.0 * alpha).powf(total_l / 2.0)))
                .collect();
            let least_exponent = shell.primitive_exponents.iter().copied().fold(f64::INFINITY, f64::min);
            shells.push(PreparedShell { shell, primitives, reach2: SCREENING_EXPONENT / least_exponent, functions });
            count += functions;
        }
        Ok(Self { shells, count })
    }

    /// The basis functions' values at `point` (bohr), in `out`.
    fn evaluate(&self, point: DVec3, out: &mut Vec<f64>) {
        out.clear();
        for prepared in &self.shells {
            let shell = prepared.shell;
            let d = point - shell.center;
            let r2 = d.length_squared();
            if r2 > prepared.reach2 {
                out.resize(out.len() + prepared.functions, 0.0);
                continue;
            }
            let radial: f64 = prepared.primitives.iter().filter(|(alpha, _)| alpha * r2 <= SCREENING_EXPONENT).map(|(alpha, c)| c * (-alpha * r2).exp()).sum();
            // One Cartesian component's contracted radial part.
            let cr = |l: u32, m: u32, n: u32| radial * component_factor(l, m, n);
            evaluate_shell(shell, d, cr, out);
        }
    }
}

/// Appends this basis set's function values at `point` (Bohr) to `out`,
/// in the same order the `.fchk`'s MO coefficients expect: shells in
/// file order, and within a shell, Gaussian's own Cartesian component
/// order — S: 1; P: x,y,z; Cartesian D: xx,yy,zz,xy,xz,yz.
pub fn evaluate_basis_functions(basis: &BasisSet, point: DVec3, out: &mut Vec<f64>) -> Result<(), String> {
    PreparedBasis::new(basis)?.evaluate(point, out);
    Ok(())
}

/// Appends one shell's function values, given the vector `d` from its
/// center and `cr(l, m, n)`, the contracted radial part of Cartesian
/// component (l, m, n).
pub(crate) fn evaluate_shell(shell: &crate::wavefunction::Shell, d: DVec3, cr: impl Fn(u32, u32, u32) -> f64, out: &mut Vec<f64>) {
    {
        match (shell.angular_momentum, shell.is_pure) {
            (0, _) => {
                out.push(cr(0, 0, 0));
            }
            (1, _) => {
                let radial = cr(1, 0, 0); // same for any single-axis P component by symmetry
                out.push(radial * d.x);
                out.push(radial * d.y);
                out.push(radial * d.z);
            }
            (2, false) => {
                // Cartesian d: xx, yy, zz, xy, xz, yz.
                out.push(cr(2, 0, 0) * d.x * d.x);
                out.push(cr(0, 2, 0) * d.y * d.y);
                out.push(cr(0, 0, 2) * d.z * d.z);
                out.push(cr(1, 1, 0) * d.x * d.y);
                out.push(cr(1, 0, 1) * d.x * d.z);
                out.push(cr(0, 1, 1) * d.y * d.z);
            }
            (2, true) => {
                // Pure (spherical-harmonic) d: Gaussian's order is
                // D0, D+1, D-1, D+2, D-2. Built from the *same*
                // individually-normalized Cartesian components as the
                // Cartesian case above (xx/yy/zz/xy/xz/yz) — three of the
                // five pure components (xz, yz, xy) turn out to already
                // equal one of those directly (each is proportional to a
                // single monomial, so its own per-component normalization
                // already makes it correctly normalized); only D0 and D+2
                // are genuine linear combinations, needing coefficients
                // derived from the actual overlap integrals between
                // Cartesian components (⟨xx|zz⟩ etc. are not zero, unlike
                // ⟨xx|xy⟩) rather than simple ad hoc weights — see the
                // module-level comment for the derivation.
                let xx = cr(2, 0, 0) * d.x * d.x;
                let yy = cr(0, 2, 0) * d.y * d.y;
                let zz = cr(0, 0, 2) * d.z * d.z;
                let xy = cr(1, 1, 0) * d.x * d.y;
                let xz = cr(1, 0, 1) * d.x * d.z;
                let yz = cr(0, 1, 1) * d.y * d.z;
                out.push(zz - 0.5 * xx - 0.5 * yy); // D0
                out.push(xz); // D+1
                out.push(yz); // D-1
                out.push(3f64.sqrt() / 2.0 * (xx - yy)); // D+2
                out.push(xy); // D-2
            }
            (3, false) => {
                // Cartesian f, Gaussian's order: xxx, yyy, zzz, xyy, xxy,
                // xxz, xzz, yzz, yyz, xyz.
                out.push(cr(3, 0, 0) * d.x * d.x * d.x);
                out.push(cr(0, 3, 0) * d.y * d.y * d.y);
                out.push(cr(0, 0, 3) * d.z * d.z * d.z);
                out.push(cr(1, 2, 0) * d.x * d.y * d.y);
                out.push(cr(2, 1, 0) * d.x * d.x * d.y);
                out.push(cr(2, 0, 1) * d.x * d.x * d.z);
                out.push(cr(1, 0, 2) * d.x * d.z * d.z);
                out.push(cr(0, 1, 2) * d.y * d.z * d.z);
                out.push(cr(0, 2, 1) * d.y * d.y * d.z);
                out.push(cr(1, 1, 1) * d.x * d.y * d.z);
            }
            (3, true) => {
                // Pure f, Gaussian's order: F0, F+1, F-1, F+2, F-2, F+3,
                // F-3. Same method as pure d above: each coefficient comes
                // from the overlap integrals between the individually-
                // normalized Cartesian components (not a memorized table),
                // derived from the standard real solid harmonics
                // (2z³-3x²z-3y²z, x(4z²-x²-y²), y(4z²-x²-y²), z(x²-y²),
                // xyz, x³-3xy², 3x²y-y³) — see the module-level comment.
                let xxx = cr(3, 0, 0) * d.x * d.x * d.x;
                let yyy = cr(0, 3, 0) * d.y * d.y * d.y;
                let zzz = cr(0, 0, 3) * d.z * d.z * d.z;
                let xyy = cr(1, 2, 0) * d.x * d.y * d.y;
                let xxy = cr(2, 1, 0) * d.x * d.x * d.y;
                let xxz = cr(2, 0, 1) * d.x * d.x * d.z;
                let xzz = cr(1, 0, 2) * d.x * d.z * d.z;
                let yzz = cr(0, 1, 2) * d.y * d.z * d.z;
                let yyz = cr(0, 2, 1) * d.y * d.y * d.z;
                let xyz = cr(1, 1, 1) * d.x * d.y * d.z;

                let sqrt5 = 5f64.sqrt();
                let sqrt6 = 6f64.sqrt();
                let sqrt10 = 10f64.sqrt();
                let sqrt30 = 30f64.sqrt();

                out.push(zzz - 3.0 / (2.0 * sqrt5) * (xxz + yyz)); // F0
                out.push(sqrt30 / 5.0 * xzz - sqrt6 / 4.0 * xxx - sqrt30 / 20.0 * xyy); // F+1
                out.push(sqrt30 / 5.0 * yzz - sqrt6 / 4.0 * yyy - sqrt30 / 20.0 * xxy); // F-1
                out.push(3f64.sqrt() / 2.0 * (xxz - yyz)); // F+2
                out.push(xyz); // F-2
                out.push(sqrt10 / 4.0 * xxx - 3.0 * 2f64.sqrt() / 4.0 * xyy); // F+3
                out.push(3.0 * 2f64.sqrt() / 4.0 * xxy - sqrt10 / 4.0 * yyy); // F-3
            }
            (4, false) => {
                // Cartesian g, in the order of `cartesian_components(4)`.
                for &(a, b, c) in cartesian_components(4) {
                    out.push(cr(a, b, c) * d.x.powi(a as i32) * d.y.powi(b as i32) * d.z.powi(c as i32));
                }
            }
            (4, true) => {
                // Pure g, Gaussian's order: G0, G+1, G-1, G+2, G-2, G+3,
                // G-3, G+4, G-4 (the same 0,+1,-1,...,+L,-L pattern
                // already confirmed for d/f). Same method as d/f: each
                // coefficient comes from the overlap integrals between
                // individually-normalized Cartesian components, derived
                // from the standard real solid harmonics of degree 4 —
                // but this time computed symbolically (exact rationals/
                // square roots, not hand arithmetic) and cross-checked
                // with an exact 9x9 Gram-matrix orthonormality proof
                // *before* ever touching real reference data, given how
                // much larger and more error-prone this stage is than d
                // or f (9 components, several genuine 3+-term
                // combinations) — see the module-level comment.
                let xxxx = cr(4, 0, 0) * d.x.powi(4);
                let yyyy = cr(0, 4, 0) * d.y.powi(4);
                let zzzz = cr(0, 0, 4) * d.z.powi(4);
                let xxyy = cr(2, 2, 0) * d.x.powi(2) * d.y.powi(2);
                let xxzz = cr(2, 0, 2) * d.x.powi(2) * d.z.powi(2);
                let yyzz = cr(0, 2, 2) * d.y.powi(2) * d.z.powi(2);
                let xxxy = cr(3, 1, 0) * d.x.powi(3) * d.y;
                let xyyy = cr(1, 3, 0) * d.x * d.y.powi(3);
                let xxxz = cr(3, 0, 1) * d.x.powi(3) * d.z;
                let xzzz = cr(1, 0, 3) * d.x * d.z.powi(3);
                let yyyz = cr(0, 3, 1) * d.y.powi(3) * d.z;
                let yzzz = cr(0, 1, 3) * d.y * d.z.powi(3);
                let xxyz = cr(2, 1, 1) * d.x.powi(2) * d.y * d.z;
                let xyyz = cr(1, 2, 1) * d.x * d.y.powi(2) * d.z;
                let xyzz = cr(1, 1, 2) * d.x * d.y * d.z.powi(2);

                let sqrt2 = 2f64.sqrt();
                let sqrt3 = 3f64.sqrt();
                let sqrt5 = 5f64.sqrt();
                let sqrt7 = 7f64.sqrt();
                let sqrt10 = 10f64.sqrt();
                let sqrt14 = 14f64.sqrt();
                let sqrt21 = 21f64.sqrt();
                let sqrt35 = 35f64.sqrt();
                let sqrt70 = 70f64.sqrt();
                let sqrt105 = 105f64.sqrt();

                out.push(0.375 * xxxx + 0.375 * yyyy + zzzz + (3.0 * sqrt105 / 140.0) * xxyy - (3.0 * sqrt105 / 35.0) * (xxzz + yyzz)); // G0
                out.push((sqrt70 / 7.0) * xzzz - (3.0 * sqrt70 / 28.0) * xxxz - (3.0 * sqrt14 / 28.0) * xyyz); // G+1
                out.push((sqrt70 / 7.0) * yzzz - (3.0 * sqrt14 / 28.0) * xxyz - (3.0 * sqrt70 / 28.0) * yyyz); // G-1
                out.push(-(sqrt5 / 4.0) * xxxx + (sqrt5 / 4.0) * yyyy + (3.0 * sqrt21 / 14.0) * (xxzz - yyzz)); // G+2
                out.push((3.0 * sqrt7 / 7.0) * xyzz - (sqrt35 / 14.0) * (xxxy + xyyy)); // G-2
                out.push((sqrt10 / 4.0) * xxxz - (3.0 * sqrt2 / 4.0) * xyyz); // G+3
                out.push((3.0 * sqrt2 / 4.0) * xxyz - (sqrt10 / 4.0) * yyyz); // G-3
                out.push((sqrt35 / 8.0) * (xxxx + yyyy) - (3.0 * sqrt3 / 4.0) * xxyy); // G+4
                out.push((sqrt5 / 2.0) * (xxxy - xyyy)); // G-4
            }
            _ => unreachable!("rejected by shell_function_count"),
        }
    }
}

/// Evaluates MO `mo_index` (0-based) at `point` (Bohr), from `orbitals` —
/// pass `wfn.alpha` or `wfn.beta.as_ref().unwrap()` depending on which
/// spin channel is wanted (the basis set itself, `basis`, is shared by
/// both channels).
pub fn evaluate_mo(basis: &BasisSet, orbitals: &MolecularOrbitals, mo_index: usize, point: DVec3, scratch: &mut Vec<f64>) -> Result<f64, String> {
    evaluate_basis_functions(basis, point, scratch)?;
    let coefficients = orbitals.coefficients_for(mo_index);
    if scratch.len() != coefficients.len() {
        return Err(format!("basis function count ({}) doesn't match MO coefficient count ({})", scratch.len(), coefficients.len()));
    }
    Ok(scratch.iter().zip(coefficients).map(|(&b, &c)| b * c).sum())
}

/// Builds one `ScalarGrid` per requested `(orbitals, mo_index)` pair, all
/// sharing the same axis-aligned box enclosing the basis set's own shell
/// centers, padded on every side — the same shape of grid `cubegen`/
/// Chemcraft/APOST-3D produce, generated directly instead of needing one of
/// those as an external step. `spacing_bohr`/`padding_bohr` are in Bohr
/// (native to the evaluator); the returned grids are in Angstrom, like
/// every other `ScalarGrid` in the app (see `crate::cube`).
///
/// Requests are batched deliberately rather than evaluated one at a time:
/// the expensive part of this (looping over every shell/primitive of a
/// real basis set, which for a large molecule can be hundreds of contracted
/// shells) depends only on the *point*, not on which MO is being read out
/// of it — `evaluate_basis_functions` runs once per grid point and every
/// requested orbital reuses that same result, rather than each orbital
/// paying the full basis evaluation cost independently (an O(orbitals)
/// multiplier this replaces). Also parallelized over grid points with
/// rayon, since points are fully independent and the per-point cost easily
/// dwarfs the fork/join overhead on any basis set big enough to matter.
/// The grid box around a basis set's shell centers, padded on every side:
/// its corner (bohr) and point counts.
fn grid_box(basis: &BasisSet, spacing_bohr: f64, padding_bohr: f64) -> Result<(DVec3, [usize; 3]), String> {
    let Some(first) = basis.shells.first() else { return Err("wavefunction has no shells".to_string()) };
    let mut min = first.center;
    let mut max = first.center;
    for shell in &basis.shells {
        min = min.min(shell.center);
        max = max.max(shell.center);
    }
    let padding = DVec3::splat(padding_bohr);
    min -= padding;
    max += padding;
    let extent = max - min;
    let dims = [
        ((extent.x / spacing_bohr).ceil() as usize).max(2),
        ((extent.y / spacing_bohr).ceil() as usize).max(2),
        ((extent.z / spacing_bohr).ceil() as usize).max(2),
    ];
    Ok((min, dims))
}

/// A grid in angstrom with `values`, from a box in bohr.
fn grid_in_angstrom(min: DVec3, dims: [usize; 3], spacing_bohr: f64, values: Vec<f32>) -> crate::cube::ScalarGrid {
    let step = (spacing_bohr * crate::units::ANGSTROM_PER_BOHR) as f32;
    crate::cube::ScalarGrid::axis_aligned(crate::units::angstrom_from_bohr(min.to_array()), dims, step, values)
}

/// A density on a grid, rho(r) = sum over the channels' orbitals of
/// w_i |phi_i(r)|^2 (`terms`: the orbitals of each channel with one
/// weight per orbital, e.g. the occupations; see
/// `Wavefunction::total_density_weights`). In electrons/bohr^3, on the same
/// kind of box as the orbitals (`generate_mo_grids`).
pub fn generate_density_grid(basis: &BasisSet, terms: &[(&MolecularOrbitals, Vec<f64>)], spacing_bohr: f64, padding_bohr: f64) -> Result<crate::cube::ScalarGrid, String> {
    density_grid(basis, terms, None, spacing_bohr, padding_bohr)
}

/// The density of a part of the molecule, w_F(r) rho(r), with w_F the sum of
/// the atomic weights of `atoms` (0-based; real-space atoms, TFVC or Becke,
/// rebuilt from APOST-3D's results file): an atom's or a fragment's share of
/// the density (or of the spin density, with its `terms`), whose integral
/// is that part's electron population (spin population).
pub fn generate_density_part_grid(
    basis: &BasisSet,
    terms: &[(&MolecularOrbitals, Vec<f64>)],
    cells: &AtomCells,
    atoms: &[usize],
    spacing_bohr: f64,
    padding_bohr: f64,
) -> Result<crate::cube::ScalarGrid, String> {
    if let Some(bad) = atoms.iter().find(|&&a| a >= cells.n_atoms()) {
        return Err(format!("atom {} is not in the molecule", bad + 1));
    }
    density_grid(basis, terms, Some((cells, atoms)), spacing_bohr, padding_bohr)
}

/// A density as its basis set and the weighted orbitals that make it up.
pub type DensityTerms<'a> = (&'a BasisSet, &'a [(&'a MolecularOrbitals, Vec<f64>)]);

/// The change in density between two calculations at the same geometry,
/// rho(this) - rho(reference), point by point on one grid (this
/// calculation's box): each with its own basis set and orbitals,
/// subtracted in double precision. Its volume integral is the difference
/// in the number of electrons.
pub fn generate_density_change_grid(this: DensityTerms, reference: DensityTerms, spacing_bohr: f64, padding_bohr: f64) -> Result<crate::cube::ScalarGrid, String> {
    let (min, dims) = grid_box(this.0, spacing_bohr, padding_bohr)?;
    let values = |(basis, terms): DensityTerms| -> Result<Vec<Vec<f64>>, String> {
        let orbitals: Vec<(&[f64], f64)> = terms
            .iter()
            .flat_map(|(mo, weights)| weights.iter().enumerate().filter(|(_, w)| w.abs() > 1e-12).map(move |(i, &w)| (mo.coefficients_for(i), w)))
            .collect();
        if orbitals.is_empty() {
            return Err("no occupied orbitals".to_string());
        }
        let prepared = PreparedBasis::new(basis)?;
        let coefficients = coefficient_matrix(&prepared, orbitals.iter().map(|(c, _)| *c))?;
        Ok(values_on_lines(&prepared, min, dims, spacing_bohr, coefficients.as_ref(), |_, values| {
            (0..values.nrows()).map(|p| orbitals.iter().enumerate().map(|(k, (_, w))| w * values[(p, k)] * values[(p, k)]).sum::<f64>()).collect::<Vec<f64>>()
        }))
    };
    let (ours, theirs) = (values(this)?, values(reference)?);
    let change = ours.iter().flatten().zip(theirs.iter().flatten()).map(|(a, b)| (a - b) as f32).collect();
    Ok(grid_in_angstrom(min, dims, spacing_bohr, change))
}

fn density_grid(
    basis: &BasisSet,
    terms: &[(&MolecularOrbitals, Vec<f64>)],
    part: Option<(&AtomCells, &[usize])>,
    spacing_bohr: f64,
    padding_bohr: f64,
) -> Result<crate::cube::ScalarGrid, String> {
    let (min, dims) = grid_box(basis, spacing_bohr, padding_bohr)?;
    // Only the orbitals that contribute.
    let orbitals: Vec<(&[f64], f64)> = terms
        .iter()
        .flat_map(|(mo, weights)| weights.iter().enumerate().filter(|(_, w)| w.abs() > 1e-12).map(move |(i, &w)| (mo.coefficients_for(i), w)))
        .collect();
    if orbitals.is_empty() {
        return Err("no occupied orbitals".to_string());
    }
    let prepared = PreparedBasis::new(basis)?;
    let coefficients = coefficient_matrix(&prepared, orbitals.iter().map(|(c, _)| *c))?;
    let weights: Vec<f64> = orbitals.iter().map(|(_, w)| *w).collect();
    let lines = values_on_lines(&prepared, min, dims, spacing_bohr, coefficients.as_ref(), |line, values| {
        let mut scratch = CellScratch::default();
        let mut atom_weights = part.map(|(cells, _)| vec![0.0; cells.n_atoms()]).unwrap_or_default();
        (0..values.nrows())
            .map(|p| {
                let rho = weights.iter().enumerate().map(|(k, w)| w * values[(p, k)] * values[(p, k)]).sum::<f64>();
                match part {
                    // Weights only where the density counts.
                    Some((cells, atoms)) if rho.abs() >= UNWEIGHTED_BELOW => {
                        cells.atom_weights(line_point(min, dims, spacing_bohr, line, p), &mut scratch, &mut atom_weights);
                        (rho * atoms.iter().map(|&a| atom_weights[a]).sum::<f64>()) as f32
                    }
                    _ => rho as f32,
                }
            })
            .collect::<Vec<f32>>()
    });
    Ok(grid_in_angstrom(min, dims, spacing_bohr, lines.concat()))
}

/// The density at arbitrary points (bohr), given in batches (e.g. the
/// points along each atom pair), the batches in parallel, each with one
/// matrix product: rho = sum over the channels' orbitals of w_i |phi_i|^2,
/// as `generate_density_grid`.
pub fn density_at_points(basis: &BasisSet, terms: &[(&MolecularOrbitals, Vec<f64>)], batches: &[Vec<DVec3>]) -> Result<Vec<Vec<f64>>, String> {
    use rayon::prelude::*;
    let orbitals: Vec<(&[f64], f64)> = terms
        .iter()
        .flat_map(|(mo, weights)| weights.iter().enumerate().filter(|(_, w)| w.abs() > 1e-12).map(move |(i, &w)| (mo.coefficients_for(i), w)))
        .collect();
    if orbitals.is_empty() {
        return Err("no occupied orbitals".to_string());
    }
    let prepared = PreparedBasis::new(basis)?;
    let coefficients = coefficient_matrix(&prepared, orbitals.iter().map(|(c, _)| *c))?;
    let weights: Vec<f64> = orbitals.iter().map(|(_, w)| *w).collect();
    Ok(batches
        .par_iter()
        .map_init(Vec::new, |scratch, points| {
            let mut basis_values = Mat::<f64>::zeros(prepared.count, points.len());
            for (k, &p) in points.iter().enumerate() {
                prepared.evaluate(p, scratch);
                for (b, &value) in scratch.iter().enumerate() {
                    basis_values[(b, k)] = value;
                }
            }
            let mut values = Mat::<f64>::zeros(points.len(), coefficients.ncols());
            matmul(values.as_mut(), Accum::Replace, basis_values.transpose(), coefficients.as_ref(), 1.0, Par::Seq);
            (0..points.len()).map(|p| weights.iter().enumerate().map(|(k, w)| w * values[(p, k)] * values[(p, k)]).sum()).collect()
        })
        .collect())
}

pub fn generate_mo_grids(basis: &BasisSet, requests: &[(&MolecularOrbitals, usize)], spacing_bohr: f64, padding_bohr: f64) -> Result<Vec<crate::cube::ScalarGrid>, String> {
    mo_grids(basis, requests, None, spacing_bohr, padding_bohr)
}

/// Below this magnitude an orbital value is left as it is rather than
/// weighted (an error under 1e-8, far below any isovalue drawn): the
/// atomic weights are only computed where some orbital is larger.
const UNWEIGHTED_BELOW: f64 = 1e-8;

/// `generate_mo_grids`, with each orbital multiplied by the weight of a
/// group of atoms, w_F(r) = sum of w_A(r) over `atoms[r]` (0-based; `None`
/// leaves that orbital as it is): APOST-3D's EOS/GEOS orbitals times their
/// fragment's weight, which removes the tails the basis-set fit leaves on
/// other fragments (see `atomic_weights`). The atom weights are computed
/// once per point for all the orbitals.
pub fn generate_weighted_mo_grids(
    basis: &BasisSet,
    requests: &[(&MolecularOrbitals, usize)],
    cells: &AtomCells,
    atoms: &[Option<Vec<usize>>],
    spacing_bohr: f64,
    padding_bohr: f64,
) -> Result<Vec<crate::cube::ScalarGrid>, String> {
    if atoms.len() != requests.len() {
        return Err("one atom group per orbital is needed".to_string());
    }
    if let Some(bad) = atoms.iter().flatten().flatten().find(|&&a| a >= cells.n_atoms()) {
        return Err(format!("atom {} is not in the molecule", bad + 1));
    }
    mo_grids(basis, requests, Some((cells, atoms)), spacing_bohr, padding_bohr)
}

fn mo_grids(
    basis: &BasisSet,
    requests: &[(&MolecularOrbitals, usize)],
    weighting: Option<(&AtomCells, &[Option<Vec<usize>>])>,
    spacing_bohr: f64,
    padding_bohr: f64,
) -> Result<Vec<crate::cube::ScalarGrid>, String> {
    let (min, dims) = grid_box(basis, spacing_bohr, padding_bohr)?;
    let total_points = dims[0] * dims[1] * dims[2];
    let prepared = PreparedBasis::new(basis)?;
    let coefficients = coefficient_matrix(&prepared, requests.iter().map(|(orbitals, mo_index)| orbitals.coefficients_for(*mo_index)))?;
    // Each line's values, point by point, one column per requested orbital.
    let lines = values_on_lines(&prepared, min, dims, spacing_bohr, coefficients.as_ref(), |line, values| {
        let mut values = values.to_owned();
        if let Some((cells, atoms)) = weighting {
            let mut scratch = CellScratch::default();
            let mut weights = vec![0.0; cells.n_atoms()];
            for p in 0..values.nrows() {
                if !atoms.iter().enumerate().any(|(r, group)| group.is_some() && values[(p, r)].abs() >= UNWEIGHTED_BELOW) {
                    continue;
                }
                cells.atom_weights(line_point(min, dims, spacing_bohr, line, p), &mut scratch, &mut weights);
                for (r, group) in atoms.iter().enumerate() {
                    if let Some(group) = group {
                        values[(p, r)] *= group.iter().map(|&a| weights[a]).sum::<f64>();
                    }
                }
            }
        }
        values
    });

    let mut grids: Vec<crate::cube::ScalarGrid> = requests.iter().map(|_| grid_in_angstrom(min, dims, spacing_bohr, vec![0.0; total_points])).collect();
    let line_length = dims[2];
    for (line, values) in lines.iter().enumerate() {
        for (r, grid) in grids.iter_mut().enumerate() {
            for p in 0..line_length {
                grid.values[line * line_length + p] = values[(p, r)] as f32;
            }
        }
    }
    Ok(grids)
}

/// Point `k` of grid line `line` (the lines run along z, x slowest), bohr.
fn line_point(min: DVec3, dims: [usize; 3], spacing_bohr: f64, line: usize, k: usize) -> DVec3 {
    let (i, j) = (line / dims[1], line % dims[1]);
    min + DVec3::new(i as f64, j as f64, k as f64) * spacing_bohr
}

/// The orbitals' coefficients as the columns of a matrix (basis functions
/// by orbitals), checked against the basis.
fn coefficient_matrix<'c>(prepared: &PreparedBasis, columns: impl Iterator<Item = &'c [f64]>) -> Result<Mat<f64>, String> {
    let columns: Vec<&[f64]> = columns.collect();
    if let Some(bad) = columns.iter().find(|c| c.len() != prepared.count) {
        return Err(format!("basis function count ({}) doesn't match MO coefficient count ({})", prepared.count, bad.len()));
    }
    Ok(Mat::from_fn(prepared.count, columns.len(), |i, k| columns[k][i]))
}

/// The orbitals (the columns of `coefficients`) at every grid point, one
/// line of points along z at a time: the basis functions at the line's
/// points as the columns of a matrix, times the coefficients in one
/// matrix product (faer), rather than one dot product per point and
/// orbital — the density of an 83-atom complex (1844 basis functions,
/// 152 occupied orbitals) went from 32 s to ~1 s at the default spacing
/// (backlog item 6, 2026-10-20). Lines run in parallel (rayon), each
/// product sequentially. `per_line` turns a line's values (points by
/// orbitals) into its result, given the line's number (`line_point`);
/// results come in grid order.
fn values_on_lines<T: Send>(
    prepared: &PreparedBasis,
    min: DVec3,
    dims: [usize; 3],
    spacing_bohr: f64,
    coefficients: MatRef<'_, f64>,
    per_line: impl Fn(usize, MatRef<'_, f64>) -> T + Sync,
) -> Vec<T> {
    use rayon::prelude::*;

    let line_length = dims[2];
    (0..dims[0] * dims[1])
        .into_par_iter()
        .map_init(
            || (Vec::new(), Mat::<f64>::zeros(prepared.count, line_length), Mat::<f64>::zeros(line_length, coefficients.ncols())),
            |(scratch, basis_values, values), line| {
                for k in 0..line_length {
                    prepared.evaluate(line_point(min, dims, spacing_bohr, line, k), scratch);
                    for (b, &value) in scratch.iter().enumerate() {
                        basis_values[(b, k)] = value;
                    }
                }
                matmul(values.as_mut(), Accum::Replace, basis_values.transpose(), coefficients, 1.0, Par::Seq);
                per_line(line, values.as_ref())
            },
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primitive_normalization_matches_known_s_value() {
        // A normalized S primitive should have self-overlap 1: integral
        // of (N * exp(-a r^2))^2 over all space = N^2 * (pi/(2a))^(3/2).
        // Solving N^2 * (pi/(2a))^(3/2) = 1 gives N = (2a/pi)^(3/4),
        // exactly the l=m=n=0 case (double factorials are all 1).
        let alpha = 1.3;
        let n = primitive_normalization(alpha, 0, 0, 0);
        let self_overlap = n * n * (std::f64::consts::PI / (2.0 * alpha)).powf(1.5);
        assert!((self_overlap - 1.0).abs() < 1e-10, "expected self-overlap 1.0, got {self_overlap}");
    }

    /// The factored normalization the evaluator uses equals the whole one.
    #[test]
    fn factored_normalization_is_the_same() {
        for alpha in [0.03, 0.7, 12.5, 4000.0] {
            for (l, m, n) in [(0, 0, 0), (1, 0, 0), (2, 0, 0), (1, 1, 0), (3, 0, 0), (2, 1, 0), (1, 1, 1), (4, 0, 0), (2, 2, 0), (2, 1, 1)] {
                let total_l = (l + m + n) as f64;
                let factored = (2.0 * alpha / std::f64::consts::PI).powf(0.75) * (4.0 * alpha).powf(total_l / 2.0) * component_factor(l, m, n);
                let whole = primitive_normalization(alpha, l, m, n);
                assert!((factored / whole - 1.0).abs() < 1e-13, "alpha {alpha}, ({l},{m},{n}): {factored} vs {whole}");
            }
        }
    }

    #[test]
    fn primitive_normalization_matches_known_p_value() {
        // Self-overlap of a normalized x*exp(-a r^2) primitive:
        // integral of (N*x*exp(-a r^2))^2 = N^2 * (pi/(2a))^(3/2) * 1/(4a).
        let alpha = 0.7;
        let n = primitive_normalization(alpha, 1, 0, 0);
        let self_overlap = n * n * (std::f64::consts::PI / (2.0 * alpha)).powf(1.5) * (1.0 / (4.0 * alpha));
        assert!((self_overlap - 1.0).abs() < 1e-10, "expected self-overlap 1.0, got {self_overlap}");
    }

    #[test]
    fn cartesian_g_components_are_their_normalized_primitives() {
        // Cartesian g (for `.wfx`/`.wfn` primitives): each component, in
        // the order of `cartesian_components(4)`, is the normalized
        // primitive N x^a y^b z^c exp(-alpha r^2).
        use crate::wavefunction::{BasisSet, Shell};
        let alpha = 0.8;
        let basis = BasisSet {
            shells: vec![Shell { angular_momentum: 4, is_pure: false, center: DVec3::ZERO, primitive_exponents: vec![alpha], contraction_coefficients: vec![1.0] }],
        };
        let p = DVec3::new(0.3, -0.7, 0.45);
        let mut values = Vec::new();
        evaluate_basis_functions(&basis, p, &mut values).unwrap();
        assert_eq!(values.len(), 15);
        for (&(a, b, c), value) in cartesian_components(4).iter().zip(values) {
            let expected = primitive_normalization(alpha, a, b, c) * p.x.powi(a as i32) * p.y.powi(b as i32) * p.z.powi(c as i32) * (-alpha * p.length_squared()).exp();
            assert!((value - expected).abs() < 1e-14 * expected.abs().max(1e-12), "({a},{b},{c}): {value} vs {expected}");
        }
    }

    #[test]
    fn pure_h_shell_returns_an_error_not_a_wrong_answer() {
        // S through g are all implemented; h is not yet — should still
        // fail loudly rather than silently evaluate wrong.
        use crate::wavefunction::{BasisSet, Shell};
        let basis = BasisSet {
            shells: vec![Shell { angular_momentum: 5, is_pure: true, center: DVec3::ZERO, primitive_exponents: vec![1.0], contraction_coefficients: vec![1.0] }],
        };
        let mut scratch = Vec::new();
        assert!(evaluate_basis_functions(&basis, DVec3::ZERO, &mut scratch).is_err());
    }

    // Indices a, b address the Gram matrix: clearer than iterators.
    #[allow(clippy::needless_range_loop)]
    #[test]
    fn pure_g_components_are_orthonormal() {
        // Same method as the pure-d/pure-f checks above, extended to g's
        // 9 components — the direct numerical check that the G0..G+4/-4
        // linear-combination coefficients derived in
        // `evaluate_basis_functions` are actually correct, complementing
        // (not replacing) the exact symbolic Gram-matrix proof done
        // before writing this code (see the module comment) — this one
        // exercises the *actual Rust evaluation path*, not just the
        // paper derivation.
        use crate::wavefunction::{BasisSet, Shell};
        let alpha = 0.9;
        let basis = BasisSet {
            shells: vec![Shell { angular_momentum: 4, is_pure: true, center: DVec3::ZERO, primitive_exponents: vec![alpha], contraction_coefficients: vec![1.0] }],
        };

        let extent = 6.0;
        let n = 60usize;
        let step = 2.0 * extent / n as f32;
        let mut gram = [[0.0f64; 9]; 9];
        let mut scratch = Vec::new();
        for i in 0..n {
            for j in 0..n {
                for k in 0..n {
                    let p = DVec3::new(
                        (-extent + i as f32 * step) as f64,
                        (-extent + j as f32 * step) as f64,
                        (-extent + k as f32 * step) as f64,
                    );
                    evaluate_basis_functions(&basis, p, &mut scratch).unwrap();
                    for a in 0..9 {
                        for b in 0..9 {
                            gram[a][b] += scratch[a] * scratch[b];
                        }
                    }
                }
            }
        }
        let cell_volume = (step as f64).powi(3);
        for row in gram.iter_mut() {
            for v in row.iter_mut() {
                *v *= cell_volume;
            }
        }

        for a in 0..9 {
            assert!((gram[a][a] - 1.0).abs() < 0.02, "component {a} self-overlap should be ~1.0, got {}", gram[a][a]);
            for b in 0..9 {
                if a != b {
                    assert!(gram[a][b].abs() < 0.02, "components {a},{b} should be ~orthogonal, got overlap {}", gram[a][b]);
                }
            }
        }
    }

    // Indices a, b address the Gram matrix: clearer than iterators.
    #[allow(clippy::needless_range_loop)]
    #[test]
    fn pure_f_components_are_orthonormal() {
        // Same method as the pure-d check above, extended to f's 7
        // components — the direct numerical check that the F0/F+1/F-1/
        // F+2/F+3/F-3 linear-combination coefficients derived in
        // `evaluate_basis_functions` are actually correct (F-2 is a bare
        // monomial, needing no combination).
        use crate::wavefunction::{BasisSet, Shell};
        let alpha = 0.9;
        let basis = BasisSet {
            shells: vec![Shell { angular_momentum: 3, is_pure: true, center: DVec3::ZERO, primitive_exponents: vec![alpha], contraction_coefficients: vec![1.0] }],
        };

        let extent = 6.0;
        let n = 60usize;
        let step = 2.0 * extent / n as f32;
        let mut gram = [[0.0f64; 7]; 7];
        let mut scratch = Vec::new();
        for i in 0..n {
            for j in 0..n {
                for k in 0..n {
                    let p = DVec3::new(
                        (-extent + i as f32 * step) as f64,
                        (-extent + j as f32 * step) as f64,
                        (-extent + k as f32 * step) as f64,
                    );
                    evaluate_basis_functions(&basis, p, &mut scratch).unwrap();
                    for a in 0..7 {
                        for b in 0..7 {
                            gram[a][b] += scratch[a] * scratch[b];
                        }
                    }
                }
            }
        }
        let cell_volume = (step as f64).powi(3);
        for row in gram.iter_mut() {
            for v in row.iter_mut() {
                *v *= cell_volume;
            }
        }

        for a in 0..7 {
            assert!((gram[a][a] - 1.0).abs() < 0.02, "component {a} self-overlap should be ~1.0, got {}", gram[a][a]);
            for b in 0..7 {
                if a != b {
                    assert!(gram[a][b].abs() < 0.02, "components {a},{b} should be ~orthogonal, got overlap {}", gram[a][b]);
                }
            }
        }
    }

    // Indices a, b address the Gram matrix: clearer than iterators.
    #[allow(clippy::needless_range_loop)]
    #[test]
    fn pure_d_components_are_orthonormal() {
        // Numerically integrate ⟨pure_d_i | pure_d_j⟩ on a coarse 3D grid
        // for a single primitive — should come out ≈ identity (each
        // properly normalized, all mutually orthogonal), the direct
        // check that the D0/D+2 linear-combination coefficients derived
        // in `evaluate_basis_functions` are actually correct, not just
        // plausible-looking.
        use crate::wavefunction::{BasisSet, Shell};
        let alpha = 0.9;
        let basis = BasisSet {
            shells: vec![Shell { angular_momentum: 2, is_pure: true, center: DVec3::ZERO, primitive_exponents: vec![alpha], contraction_coefficients: vec![1.0] }],
        };

        let extent = 6.0;
        let n = 60usize;
        let step = 2.0 * extent / n as f32;
        let mut gram = [[0.0f64; 5]; 5];
        let mut scratch = Vec::new();
        for i in 0..n {
            for j in 0..n {
                for k in 0..n {
                    let p = DVec3::new(
                        (-extent + i as f32 * step) as f64,
                        (-extent + j as f32 * step) as f64,
                        (-extent + k as f32 * step) as f64,
                    );
                    evaluate_basis_functions(&basis, p, &mut scratch).unwrap();
                    for a in 0..5 {
                        for b in 0..5 {
                            gram[a][b] += scratch[a] * scratch[b];
                        }
                    }
                }
            }
        }
        let cell_volume = (step as f64).powi(3);
        for row in gram.iter_mut() {
            for v in row.iter_mut() {
                *v *= cell_volume;
            }
        }

        for a in 0..5 {
            assert!((gram[a][a] - 1.0).abs() < 0.02, "component {a} self-overlap should be ~1.0, got {}", gram[a][a]);
            for b in 0..5 {
                if a != b {
                    assert!(gram[a][b].abs() < 0.02, "components {a},{b} should be ~orthogonal, got overlap {}", gram[a][b]);
                }
            }
        }
    }

    #[test]
    fn cartesian_d_xx_matches_direct_formula() {
        use crate::wavefunction::{BasisSet, Shell};
        let alpha = 0.8;
        let basis = BasisSet {
            shells: vec![Shell { angular_momentum: 2, is_pure: false, center: DVec3::ZERO, primitive_exponents: vec![alpha], contraction_coefficients: vec![1.0] }],
        };
        let point = DVec3::new(0.3, 0.0, 0.0);
        let mut scratch = Vec::new();
        evaluate_basis_functions(&basis, point, &mut scratch).unwrap();
        // xx component (index 0): N(alpha,2,0,0) * x^2 * exp(-alpha*x^2).
        let expected = primitive_normalization(alpha, 2, 0, 0) * point.x * point.x * (-alpha * point.length_squared()).exp();
        assert!((scratch[0] - expected).abs() < 1e-12, "xx: {} vs {expected}", scratch[0]);
        // yy and zz should be exactly 0 at this point (y=z=0).
        assert!(scratch[1].abs() < 1e-12);
        assert!(scratch[2].abs() < 1e-12);
    }

    #[test]
    fn generate_mo_grids_batched_matches_evaluate_mo_per_point() {
        // The whole point of batching (see the function doc): evaluating
        // several orbitals in one `generate_mo_grids` call must give
        // exactly the same numbers as evaluating each one separately via
        // `evaluate_mo`, point for point — this is what actually proves
        // the shared per-point basis evaluation and the row->column
        // transpose at the end didn't mix values up between orbitals.
        use crate::wavefunction::{BasisSet, MolecularOrbitals, Shell};
        let basis = BasisSet {
            shells: vec![
                Shell { angular_momentum: 0, is_pure: false, center: DVec3::new(0.0, 0.0, 0.0), primitive_exponents: vec![0.9, 0.3], contraction_coefficients: vec![0.6, 0.4] },
                Shell { angular_momentum: 1, is_pure: false, center: DVec3::new(0.5, -0.2, 0.1), primitive_exponents: vec![0.5], contraction_coefficients: vec![1.0] },
            ],
        };
        // 4 basis functions total (1 S + 3 P), 3 made-up MOs.
        let orbitals = MolecularOrbitals {
            num_basis_functions: 4,
            orbital_energies: vec![-1.0, -0.5, 0.2],
            coefficients: vec![
                0.5, 0.1, -0.2, 0.3, // MO 0
                -0.3, 0.7, 0.05, -0.1, // MO 1
                0.2, -0.4, 0.6, 0.15, // MO 2
            ],
            num_occupied: 2,
            occupations: vec![2.0, 2.0, 0.0],
        };

        let requests = [(&orbitals, 0usize), (&orbitals, 2usize)];
        let spacing_bohr = 0.6;
        let padding_bohr = 1.5;
        let grids = generate_mo_grids(&basis, &requests, spacing_bohr, padding_bohr).unwrap();
        assert_eq!(grids.len(), 2);
        assert_eq!(grids[0].dims, grids[1].dims);

        // Reconstruct each grid point's Bohr-space position the same way
        // `generate_mo_grids` does internally, and check every point of
        // both returned grids against a direct `evaluate_mo` call.
        let mut min = basis.shells[0].center;
        let mut max = basis.shells[0].center;
        for shell in &basis.shells {
            min = min.min(shell.center);
            max = max.max(shell.center);
        }
        min -= DVec3::splat(padding_bohr);
        max += DVec3::splat(padding_bohr);
        let dims = grids[0].dims;

        let mut scratch = Vec::new();
        let mut checked = 0;
        for i in 0..dims[0] {
            for j in 0..dims[1] {
                for k in 0..dims[2] {
                    let point = min + DVec3::new(i as f64, j as f64, k as f64) * spacing_bohr;
                    let idx = i * dims[1] * dims[2] + j * dims[2] + k;
                    for (request_idx, &(orbitals, mo_index)) in requests.iter().enumerate() {
                        let expected = evaluate_mo(&basis, orbitals, mo_index, point, &mut scratch).unwrap() as f32;
                        let got = grids[request_idx].values[idx];
                        assert!((got - expected).abs() < 1e-5, "request {request_idx}, point ({i},{j},{k}): {got} vs {expected}");
                        checked += 1;
                    }
                }
            }
        }
        assert!(checked > 0);
    }
}
