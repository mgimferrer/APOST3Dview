//! TFVC atoms from the density alone (2026-12-17): the radius ratios
//! chi_AB that APOST-3D derives from the density along each atom pair
//! (`khi` in APOST-3D's `wat.f`, TFVC = BECKE-RHO + NEWBEC + stiffness 4),
//! ported step by step so that the fragments' shares of a density can be
//! drawn for a wavefunction without an APOST-3D run (a `.wfx`, a `.molden`,
//! a `.fchk` alone). With an APOST-3D results file the viewer keeps using
//! the ratios that file gives; the two agree (core test `tfvc_ratios`).
//!
//! For each pair A, B:
//! - if another atom lies inside the sphere with the pair as diameter,
//!   chi = 1;
//! - else the density at 51 points from A to B; its interior minima and
//!   maxima; the dividing point is the single minimum when there is no
//!   maximum, else (no pseudopotential on A or B, one more minimum than
//!   maxima or the reverse) the central maximum or minimum, else the
//!   extremum nearest the midpoint (minima first);
//! - refined on 41 points spanning the two coarse intervals around it (the
//!   first extremum of the same kind found); the ratio is the fraction of
//!   the distance there, r_A / r_B (with no extremum, chi = 1 for atoms
//!   more than 10 bohr apart, an error otherwise).

use glam::DVec3;

use crate::atomic_weights::AtomicWeights;

const DIVISIONS: usize = 50;
const SUBDIVISIONS: usize = 40;

/// What a pair's ratio came from, for the cases APOST-3D notes.
#[derive(Debug, Clone, PartialEq)]
pub struct RatioNote {
    /// The atoms, 0-based.
    pub atoms: (usize, usize),
    pub note: String,
}

/// The TFVC atomic weights of a molecule (positions in bohr, the nuclei's
/// charges as the wavefunction file gives them: less than the atomic number
/// for a pseudopotential), from `density`, which evaluates the density at
/// batches of points. Also the notes of pairs whose extrema were unusual.
pub fn tfvc_weights(
    atomic_numbers: &[u32],
    nuclear_charges: &[f64],
    positions: &[DVec3],
    density: impl Fn(&[Vec<DVec3>]) -> Result<Vec<Vec<f64>>, String>,
) -> Result<(AtomicWeights, Vec<RatioNote>), String> {
    let n = positions.len();
    let mut chi = vec![vec![1.0; n]; n];
    let mut notes = Vec::new();
    // The pairs that need the density: no third atom inside their sphere.
    let mut pairs = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            let middle = (positions[i] + positions[j]) * 0.5;
            let half = positions[i].distance(positions[j]) / 2.0;
            let blocked = (0..n).any(|k| k != i && k != j && positions[k].distance(middle) < half);
            if !blocked {
                pairs.push((i, j));
            }
        }
    }
    let along = |(i, j): (usize, usize), t: f64| positions[i] + (positions[j] - positions[i]) * t;
    let step = 1.0 / DIVISIONS as f64;
    let coarse_points: Vec<Vec<DVec3>> = pairs.iter().map(|&pair| (0..=DIVISIONS).map(|k| along(pair, step * k as f64)).collect()).collect();
    let coarse = density(&coarse_points)?;
    // The coarse dividing point of each pair (1-based k as in APOST-3D) and
    // whether it is a maximum.
    let mut choices = Vec::with_capacity(pairs.len());
    for (&(i, j), rho) in pairs.iter().zip(&coarse) {
        // rho[k - 1] is APOST-3D's rho(k).
        let r = |k: usize| rho[k - 1];
        let minima: Vec<usize> = (2..=DIVISIONS).filter(|&k| r(k) < r(k - 1) && r(k) < r(k + 1)).collect();
        let maxima: Vec<usize> = (2..=DIVISIONS).filter(|&k| r(k) > r(k - 1) && r(k) > r(k + 1)).collect();
        let mut note = String::new();
        if !maxima.is_empty() || minima.is_empty() {
            note = format!("{} max / {} min extrema", maxima.len(), minima.len());
        }
        let pseudo = [i, j].iter().any(|&a| nuclear_charges[a].trunc() as i64 != atomic_numbers[a] as i64);
        let (kc, maximum) = if maxima.is_empty() && minima.len() == 1 {
            (minima[0], false)
        } else {
            if pseudo {
                note = join(&note, "pseudopotential present");
            }
            if !pseudo && !maxima.is_empty() && minima.len().abs_diff(maxima.len()) == 1 {
                if maxima.len() % 2 == 1 {
                    note = join(&note, "using central maximum as dividing point");
                    (maxima[maxima.len().div_ceil(2) - 1], true)
                } else {
                    note = join(&note, "using central minimum as dividing point");
                    (minima[minima.len().div_ceil(2) - 1], false)
                }
            } else {
                note = join(&note, "inconsistent extrema");
                let middle = DIVISIONS / 2;
                let (mut best, mut at, mut maximum) = (DIVISIONS, middle, false);
                for &k in &minima {
                    if k.abs_diff(middle) < best {
                        (best, at, maximum) = (k.abs_diff(middle), k, false);
                    }
                }
                for &k in &maxima {
                    if k.abs_diff(middle) < best {
                        (best, at, maximum) = (k.abs_diff(middle), k, true);
                    }
                }
                note += if maximum { ", selecting maximum closest to midpoint" } else { ", selecting minimum closest to midpoint" };
                (at, maximum)
            }
        };
        if !note.is_empty() {
            notes.push(RatioNote { atoms: (i, j), note });
        }
        choices.push((kc, maximum));
    }
    // Refined around each dividing point: 41 points over the two coarse
    // intervals around it.
    let substep = 2.0 / (DIVISIONS * SUBDIVISIONS) as f64;
    let start = |kc: usize| step * (kc as f64 - 2.0);
    let fine_points: Vec<Vec<DVec3>> = pairs.iter().zip(&choices).map(|(&pair, &(kc, _))| (0..=SUBDIVISIONS).map(|k| along(pair, start(kc) + substep * k as f64)).collect()).collect();
    let fine = density(&fine_points)?;
    for ((&(i, j), &(kc, maximum)), rho) in pairs.iter().zip(&choices).zip(&fine) {
        let r = |k: usize| rho[k - 1];
        let found = (2..=SUBDIVISIONS).find(|&k| if maximum { r(k) > r(k - 1) && r(k) > r(k + 1) } else { r(k) < r(k - 1) && r(k) < r(k + 1) });
        let Some(kc1) = found else {
            if positions[i].distance(positions[j]) > 10.0 {
                notes.push(RatioNote { atoms: (i, j), note: "no density extremum found, atoms too far apart, using 1:1 ratio".to_string() });
                continue;
            }
            return Err(format!("no extremum of the density between atoms {} and {}", i + 1, j + 1));
        };
        let ri = start(kc) + substep * (kc1 as f64 - 1.0);
        let rj = 1.0 - ri;
        chi[i][j] = ri / rj;
        chi[j][i] = rj / ri;
    }
    Ok((AtomicWeights { profile: "tfvc".to_string(), stiffness: 4, radius_ratios: chi }, notes))
}

fn join(note: &str, more: &str) -> String {
    if note.is_empty() { more.to_string() } else { format!("{note}; {more}") }
}
