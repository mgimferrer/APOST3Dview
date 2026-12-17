//! The molecular electrostatic potential (2026-12-17), exactly: at a point
//! C, V(C) = sum_A Z_A / |C - R_A| - integral rho(r) / |r - C| dr, with the
//! nuclei's charges as the wavefunction file gives them (reduced by a
//! pseudopotential's core, whose electrons the density then leaves out).
//!
//! The density is written once as products of primitive pairs, each a
//! Gaussian charge distribution at the pair's center P with exponent
//! p = alpha + beta, expanded in Hermite Gaussians (McMurchie-Davidson):
//! rho(r) = sum_pairs sum_tuv D_tuv Lambda_tuv(r; p, P). The electrons'
//! potential at C is then sum_pairs (2 pi / p) sum_tuv D_tuv R_tuv(p, P - C),
//! where R_tuv are derivatives of the Boys function F_0(p |P - C|^2). Pairs
//! whose overlap is negligible are left out; everything else is exact.
//! Points are evaluated in parallel.

use glam::DVec3;

use crate::gto::{cartesian_components, component_factor, evaluate_shell, shell_function_count};
use crate::wavefunction::{BasisSet, MolecularOrbitals};

/// Pairs whose largest Hermite coefficient is below this are left out
/// (far below the 10^-6 au of a potential drawn as colors).
const PAIR_THRESHOLD: f64 = 1e-14;

/// One primitive pair's charge distribution.
struct PairDistribution {
    center: DVec3,
    exponent: f64,
    /// The highest Hermite order t + u + v.
    order: usize,
    /// Where its D_tuv (t + u + v <= order, in the order of
    /// `hermite_index`) start in `ChargeDistribution::coefficients`.
    start: usize,
}

/// Per-point working arrays.
struct Scratch {
    boys: [f64; 17],
    /// R^n_tuv, indexed [n][hermite_index].
    r: Vec<Vec<f64>>,
}

impl Scratch {
    fn new() -> Self {
        Self { boys: [0.0; 17], r: vec![vec![0.0; hermite_count(MULTIPOLE_ORDER.max(16))]; MULTIPOLE_ORDER.max(16) + 1] }
    }
}

/// The multipole expansion of a group of compact pairs about an atom: their
/// moments M_abc / (a! b! c!) about `center`, to `MULTIPOLE_ORDER`, valid
/// for points farther than `radius / ACCEPTANCE` (`radius`: the farthest
/// any of its pairs reaches, to exp(-36) of its density).
struct Group {
    center: DVec3,
    radius: f64,
    moments: Vec<f64>,
    pairs: Vec<usize>,
}

/// Up from R^n_000 (in `r[n][0]`, n <= order) to every R^0_tuv with
/// t + u + v <= order: R^n_{t+1,u,v} = t R^{n+1}_{t-1,u,v} + X R^{n+1}_{tuv}
/// (Helgaker), with `x` = (X, Y, Z).
fn hermite_recursion(order: usize, x: DVec3, r: &mut [Vec<f64>]) {
    for total in 1..=order {
        for n in 0..=(order - total) {
            for t in (0..=total).rev() {
                for u in (0..=(total - t)).rev() {
                    let v = total - t - u;
                    let value = if t > 0 {
                        let a = if t > 1 { (t - 1) as f64 * r[n + 1][hermite_index(t - 2, u, v)] } else { 0.0 };
                        a + x.x * r[n + 1][hermite_index(t - 1, u, v)]
                    } else if u > 0 {
                        let a = if u > 1 { (u - 1) as f64 * r[n + 1][hermite_index(t, u - 2, v)] } else { 0.0 };
                        a + x.y * r[n + 1][hermite_index(t, u - 1, v)]
                    } else {
                        let a = if v > 1 { (v - 1) as f64 * r[n + 1][hermite_index(t, u, v - 2)] } else { 0.0 };
                        a + x.z * r[n + 1][hermite_index(t, u, v - 1)]
                    };
                    r[n][hermite_index(t, u, v)] = value;
                }
            }
        }
    }
}

/// The reaches (bohr) that sort an atom's pairs into groups.
const REACH_CLASSES: [f64; 5] = [0.5, 1.0, 1.75, 2.75, 4.0];

/// The order of the groups' multipole expansions.
const MULTIPOLE_ORDER: usize = 10;
/// A group's expansion is used beyond radius / ACCEPTANCE.
const ACCEPTANCE: f64 = 0.6;
/// Pairs reaching farther than this from their center (bohr, to exp(-36)
/// of their density) are always evaluated exactly.
const COMPACT_WIDTH: f64 = 3.0;

/// The density's charge distribution, ready to give its potential anywhere.
pub struct ChargeDistribution {
    pairs: Vec<PairDistribution>,
    coefficients: Vec<f64>,
    groups: Vec<Group>,
    /// Pairs too diffuse for a group.
    diffuse: Vec<usize>,
    nuclei: Vec<(DVec3, f64)>,
}

/// The position of (t, u, v) in a list of all t + u + v <= order, by total
/// order and then t, u.
fn hermite_index(t: usize, u: usize, v: usize) -> usize {
    HERMITE_INDEX.get_or_init(|| {
        let mut table = vec![0u16; 17 * 17 * 17];
        for t in 0..17 {
            for u in 0..17 - t {
                for v in 0..17 - t - u {
                    table[(t * 17 + u) * 17 + v] = hermite_index_slow(t, u, v) as u16;
                }
            }
        }
        table
    })[(t * 17 + u) * 17 + v] as usize
}

static HERMITE_INDEX: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();

fn hermite_index_slow(t: usize, u: usize, v: usize) -> usize {
    let n = t + u + v;
    // Terms of lower total order: n(n+1)(n+2)/6; within order n, by t
    // descending... any fixed order works as long as it is used throughout.
    let before = n * (n + 1) * (n + 2) / 6;
    let within_t = (0..(n - t)).map(|k| k + 1).sum::<usize>(); // t from n down
    before + within_t + (n - t - u)
}

fn hermite_count(order: usize) -> usize {
    (order + 1) * (order + 2) * (order + 3) / 6
}

/// McMurchie-Davidson expansion coefficients E^{ij}_t along one axis (the
/// Gaussian product's prefactor left out): `e[i][j][t]` for i <= li,
/// j <= lj, t <= i + j.
fn hermite_expansion(li: usize, lj: usize, p: f64, pa: f64, pb: f64) -> Vec<Vec<Vec<f64>>> {
    let mut e = vec![vec![vec![0.0; li + lj + 2]; lj + 1]; li + 1];
    e[0][0][0] = 1.0;
    let half = 0.5 / p;
    for i in 0..=li {
        for j in 0..=lj {
            if i == 0 && j == 0 {
                continue;
            }
            for t in 0..=(i + j) {
                // Up from (i-1, j) when i > 0, else from (i, j-1).
                let (source, x) = if i > 0 { (&e[i - 1][j], pa) } else { (&e[i][j - 1], pb) };
                let lower = if t > 0 { source[t - 1] } else { 0.0 };
                let same = source[t];
                let upper = (t + 1) as f64 * source.get(t + 1).copied().unwrap_or(0.0);
                e[i][j][t] = half * lower + x * same + upper;
            }
        }
    }
    e
}

/// The Boys table: F_n(x) at x = k * BOYS_STEP, k up to BOYS_POINTS, n up
/// to BOYS_ORDERS - 1 (the highest order needed, 8 for a g-g pair, plus the
/// Taylor terms).
const BOYS_STEP: f64 = 0.05;
const BOYS_POINTS: usize = 701;
const BOYS_ORDERS: usize = 16;
const BOYS_TAYLOR: usize = 7;

fn boys_table() -> &'static Vec<[f64; BOYS_ORDERS]> {
    static TABLE: std::sync::OnceLock<Vec<[f64; BOYS_ORDERS]>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        (0..BOYS_POINTS)
            .map(|k| {
                let mut row = [0.0; BOYS_ORDERS];
                boys_exact(BOYS_ORDERS - 1, k as f64 * BOYS_STEP, &mut row);
                row
            })
            .collect()
    })
}

/// The Boys functions F_0(x) .. F_nmax(x): below x = 35 by a Taylor
/// expansion about the nearest point of a table (F_n(x) = sum_k
/// F_{n+k}(x0) (x0 - x)^k / k!, |x - x0| <= 0.025: relative error ~1e-14),
/// above it from the asymptote. Several times faster than the series.
fn boys(nmax: usize, x: f64, out: &mut [f64]) {
    if x < 35.0 && nmax + BOYS_TAYLOR <= BOYS_ORDERS {
        let k = (x / BOYS_STEP).round() as usize;
        let row = &boys_table()[k];
        let d = k as f64 * BOYS_STEP - x;
        for n in 0..=nmax {
            // Horner: sum_k F_{n+k} d^k / k!.
            let mut sum = row[n + BOYS_TAYLOR - 1];
            for j in (0..BOYS_TAYLOR - 1).rev() {
                sum = row[n + j] + sum * d / (j + 1) as f64;
            }
            out[n] = sum;
        }
        return;
    }
    boys_exact(nmax, x, out);
}

/// The Boys functions by their series and recursions (the table's source).
fn boys_exact(nmax: usize, x: f64, out: &mut [f64]) {
    if x < 1e-12 {
        for (n, f) in out.iter_mut().enumerate().take(nmax + 1) {
            *f = 1.0 / (2 * n + 1) as f64;
        }
        return;
    }
    let ex = (-x).exp();
    if x > 35.0 {
        // F_0 = sqrt(pi / x) / 2 (erf(sqrt x) = 1 to double precision), up.
        out[0] = 0.5 * (std::f64::consts::PI / x).sqrt();
        for n in 0..nmax {
            out[n + 1] = ((2 * n + 1) as f64 * out[n] - ex) / (2.0 * x);
        }
        return;
    }
    // The series for F_nmax, then down: F_n = (2x F_{n+1} + e^-x) / (2n + 1).
    let m = nmax as f64;
    let mut term = 1.0 / (2.0 * m + 1.0);
    let mut sum = term;
    let mut k = 1.0;
    while term > 1e-17 * sum {
        term *= 2.0 * x / (2.0 * m + 2.0 * k + 1.0);
        sum += term;
        k += 1.0;
    }
    out[nmax] = ex * sum;
    for n in (0..nmax).rev() {
        out[n] = (2.0 * x * out[n + 1] + ex) / (2 * n + 1) as f64;
    }
}

/// The pairs grouped by the nucleus nearest their center, each atom's in
/// two groups by reach (within 1.5 bohr, within 4 bohr), with their
/// moments; pairs reaching farther stay apart (exact).
fn build_groups(pairs: &[PairDistribution], coefficients: &[f64], nuclei: &[(DVec3, f64)]) -> (Vec<Group>, Vec<usize>) {
    use rayon::prelude::*;
    let mut diffuse = Vec::new();
    // (site, reach class) -> pairs and reach.
    let mut members: std::collections::BTreeMap<(usize, usize), (Vec<usize>, f64)> = std::collections::BTreeMap::new();
    for (i, pair) in pairs.iter().enumerate() {
        let width = (36.0 / pair.exponent).sqrt();
        let site = nuclei.iter().enumerate().min_by(|a, b| (a.1.0 - pair.center).length_squared().total_cmp(&(b.1.0 - pair.center).length_squared())).map(|(k, _)| k);
        let Some(site) = site.filter(|_| width <= COMPACT_WIDTH) else {
            diffuse.push(i);
            continue;
        };
        let reach = (pair.center - nuclei[site].0).length() + width;
        if reach > 4.0 {
            diffuse.push(i);
            continue;
        }
        let class = REACH_CLASSES.iter().position(|&r| reach <= r).unwrap_or(REACH_CLASSES.len());
        let entry = members.entry((site, class)).or_insert((Vec::new(), 0.0));
        entry.0.push(i);
        entry.1 = entry.1.max(reach);
    }
    let groups = members
        .into_par_iter()
        .map(|((site, _), (indices, radius))| {
            let center = nuclei[site].0;
            let mut moments = vec![0.0; hermite_count(MULTIPOLE_ORDER)];
            for &i in &indices {
                let pair = &pairs[i];
                add_moments(pair, &coefficients[pair.start..pair.start + hermite_count(pair.order)], center, &mut moments);
            }
            Group { center, radius, moments, pairs: indices }
        })
        .collect();
    (groups, diffuse)
}

/// Adds a pair's moments about `center`, M_abc / (a! b! c!) with M_abc =
/// integral (x - Sx)^a (y - Sy)^b (z - Sz)^c rho dr, for its Hermite
/// distribution: per axis, integral (x - S)^a d^t/dP^t exp(-p (x - P)^2) dx
/// = d^t/dd^t sum_k C(a, k) d^(a - k) G_k (d = P - S, G_k the Gaussian's
/// k-th moment).
fn add_moments(pair: &PairDistribution, coefficients: &[f64], center: DVec3, moments: &mut [f64]) {
    let p = pair.exponent;
    let k_max = MULTIPOLE_ORDER;
    // G_k = integral y^k exp(-p y^2) dy.
    let mut gaussian = vec![0.0; k_max + 1];
    gaussian[0] = (std::f64::consts::PI / p).sqrt();
    for k in (2..=k_max).step_by(2) {
        gaussian[k] = gaussian[k - 2] * (k - 1) as f64 / (2.0 * p);
    }
    let factorial = |n: usize| (1..=n).map(|i| i as f64).product::<f64>();
    let binomial = |n: usize, k: usize| factorial(n) / (factorial(k) * factorial(n - k));
    let axis = |d: f64| -> Vec<Vec<f64>> {
        // h[a][t], t <= order.
        (0..=k_max)
            .map(|a| {
                (0..=pair.order)
                    .map(|t| {
                        (0..=a)
                            .step_by(2)
                            .filter(|&k| a - k >= t)
                            .map(|k| binomial(a, k) * gaussian[k] * factorial(a - k) / factorial(a - k - t) * d.powi((a - k - t) as i32))
                            .sum()
                    })
                    .collect()
            })
            .collect()
    };
    let d = pair.center - center;
    let (hx, hy, hz) = (axis(d.x), axis(d.y), axis(d.z));
    for a in 0..=k_max {
        for b in 0..=(k_max - a) {
            for c in 0..=(k_max - a - b) {
                let mut sum = 0.0;
                for t in 0..=pair.order.min(a) {
                    for u in 0..=(pair.order - t).min(b) {
                        for v in 0..=(pair.order - t - u).min(c) {
                            sum += coefficients[hermite_index(t, u, v)] * hx[a][t] * hy[b][u] * hz[c][v];
                        }
                    }
                }
                moments[hermite_index(a, b, c)] += sum / (factorial(a) * factorial(b) * factorial(c));
            }
        }
    }
}

impl ChargeDistribution {
    /// The charge distribution of a density, rho = sum over the channels'
    /// orbitals of w_i |phi_i|^2 (`terms`, as for the density grids), and
    /// of the nuclei (positions in bohr, charges).
    pub fn new(basis: &BasisSet, terms: &[(&MolecularOrbitals, Vec<f64>)], nuclei: Vec<(DVec3, f64)>) -> Result<Self, String> {
        // Each shell's functions as combinations of its Cartesian
        // components: weights[f][k] (identity for a Cartesian shell).
        struct ShellInfo {
            offset: usize,
            functions: usize,
            components: &'static [(u32, u32, u32)],
            weights: Vec<Vec<f64>>,
        }
        let mut shells = Vec::with_capacity(basis.shells.len());
        let mut offset = 0;
        for shell in &basis.shells {
            let functions = shell_function_count(shell)?;
            let components = cartesian_components(shell.angular_momentum);
            let mut weights = vec![vec![0.0; components.len()]; functions];
            // s and p (and Cartesian shells): each function is one component.
            // (The evaluator gives p functions one shared radial factor, so
            // probing it component by component would miss y and z.)
            if shell.angular_momentum <= 1 || !shell.is_pure {
                for (f, row) in weights.iter_mut().enumerate() {
                    row[f] = 1.0;
                }
                shells.push(ShellInfo { offset, functions, components, weights });
                offset += functions;
                continue;
            }
            for (k, &comp) in components.iter().enumerate() {
                let mut out = Vec::with_capacity(functions);
                evaluate_shell(shell, DVec3::ONE, |l, m, n| if (l, m, n) == comp { 1.0 } else { 0.0 }, &mut out);
                for (f, value) in out.into_iter().enumerate() {
                    weights[f][k] = value;
                }
            }
            shells.push(ShellInfo { offset, functions, components, weights });
            offset += functions;
        }
        let n = offset;
        // The density matrix P = C diag(w) C^T.
        let mut density = vec![0.0; n * n];
        for (mo, weights) in terms {
            if mo.num_basis_functions != n {
                return Err(format!("basis function count ({n}) doesn't match MO coefficient count ({})", mo.num_basis_functions));
            }
            for (i, &w) in weights.iter().enumerate() {
                if w.abs() < 1e-12 {
                    continue;
                }
                let c = mo.coefficients_for(i);
                for mu in 0..n {
                    let a = w * c[mu];
                    if a == 0.0 {
                        continue;
                    }
                    let row = &mut density[mu * n..(mu + 1) * n];
                    for (r, &cn) in row.iter_mut().zip(c) {
                        *r += a * cn;
                    }
                }
            }
        }
        // Every pair of shells (A <= B), every pair of their primitives.
        let mut pairs = Vec::new();
        let mut all_coefficients: Vec<f64> = Vec::new();
        for (sa, (shell_a, info_a)) in basis.shells.iter().zip(&shells).enumerate() {
            for (sb, (shell_b, info_b)) in basis.shells.iter().zip(&shells).enumerate().skip(sa) {
                // The block of P in Cartesian components: W_A^T P_AB W_B.
                let factor = if sa == sb { 1.0 } else { 2.0 };
                let (na, nb) = (info_a.components.len(), info_b.components.len());
                let mut block = vec![0.0; na * nb];
                let mut largest = 0f64;
                for fa in 0..info_a.functions {
                    for fb in 0..info_b.functions {
                        let value = density[(info_a.offset + fa) * n + info_b.offset + fb] * factor;
                        if value == 0.0 {
                            continue;
                        }
                        for ka in 0..na {
                            let wa = info_a.weights[fa][ka];
                            if wa == 0.0 {
                                continue;
                            }
                            for kb in 0..nb {
                                block[ka * nb + kb] += value * wa * info_b.weights[fb][kb];
                            }
                        }
                    }
                }
                for v in &block {
                    largest = largest.max(v.abs());
                }
                if largest == 0.0 {
                    continue;
                }
                let (la, lb) = (shell_a.angular_momentum as usize, shell_b.angular_momentum as usize);
                let ab = shell_a.center - shell_b.center;
                let order = la + lb;
                for (&alpha, &ca) in shell_a.primitive_exponents.iter().zip(&shell_a.contraction_coefficients) {
                    let na_ = ca * (2.0 * alpha / std::f64::consts::PI).powf(0.75) * (4.0 * alpha).powf(la as f64 / 2.0);
                    for (&beta, &cb) in shell_b.primitive_exponents.iter().zip(&shell_b.contraction_coefficients) {
                        let nb_ = cb * (2.0 * beta / std::f64::consts::PI).powf(0.75) * (4.0 * beta).powf(lb as f64 / 2.0);
                        let p = alpha + beta;
                        let k = (-alpha * beta / p * ab.length_squared()).exp();
                        let scale = k * na_ * nb_;
                        if (scale * largest).abs() < PAIR_THRESHOLD {
                            continue;
                        }
                        let center = (shell_a.center * alpha + shell_b.center * beta) / p;
                        let pa = center - shell_a.center;
                        let pb = center - shell_b.center;
                        let ex = hermite_expansion(la, lb, p, pa.x, pb.x);
                        let ey = hermite_expansion(la, lb, p, pa.y, pb.y);
                        let ez = hermite_expansion(la, lb, p, pa.z, pb.z);
                        let mut coefficients = vec![0.0; hermite_count(order)];
                        for (ka, &(ax, ay, az)) in info_a.components.iter().enumerate() {
                            let fa = component_factor(ax, ay, az);
                            for (kb, &(bx, by, bz)) in info_b.components.iter().enumerate() {
                                let c = block[ka * nb + kb];
                                if c == 0.0 {
                                    continue;
                                }
                                let c = c * scale * fa * component_factor(bx, by, bz);
                                let (ax, ay, az, bx, by, bz) = (ax as usize, ay as usize, az as usize, bx as usize, by as usize, bz as usize);
                                for t in 0..=(ax + bx) {
                                    let et = ex[ax][bx][t];
                                    if et == 0.0 {
                                        continue;
                                    }
                                    for u in 0..=(ay + by) {
                                        let eu = ey[ay][by][u];
                                        if eu == 0.0 {
                                            continue;
                                        }
                                        for v in 0..=(az + bz) {
                                            coefficients[hermite_index(t, u, v)] += c * et * eu * ez[az][bz][v];
                                        }
                                    }
                                }
                            }
                        }
                        if coefficients.iter().all(|d| d.abs() < PAIR_THRESHOLD) {
                            continue;
                        }
                        pairs.push(PairDistribution { center, exponent: p, order, start: all_coefficients.len() });
                        all_coefficients.extend(coefficients);
                    }
                }
            }
        }
        let (groups, diffuse) = build_groups(&pairs, &all_coefficients, &nuclei);
        Ok(Self { pairs, coefficients: all_coefficients, groups, diffuse, nuclei })
    }

    /// The electrons the distribution holds (its integral), for checks.
    pub fn electrons(&self) -> f64 {
        self.pairs.iter().map(|p| self.coefficients[p.start] * (std::f64::consts::PI / p.exponent).powf(1.5)).sum()
    }

    /// The number of primitive pairs kept (for timings).
    pub fn pair_count(&self) -> usize {
        self.pairs.len()
    }

    /// The potential of the electrons of one pair at `point`, exactly
    /// (without the electrons' minus sign).
    fn pair_potential(&self, pair: &PairDistribution, point: DVec3, scratch: &mut Scratch) -> f64 {
        let pc = pair.center - point;
        let p = pair.exponent;
        let order = pair.order;
        boys(order, p * pc.length_squared(), &mut scratch.boys);
        let prefactor = 2.0 * std::f64::consts::PI / p;
        let coefficients = &self.coefficients[pair.start..pair.start + hermite_count(order)];
        if order == 0 {
            return prefactor * coefficients[0] * scratch.boys[0];
        }
        // R^n_000 = (-2p)^n F_n, then up in t, u, v (Helgaker).
        let mut power = 1.0;
        for n in 0..=order {
            scratch.r[n][0] = power * scratch.boys[n];
            power *= -2.0 * p;
        }
        hermite_recursion(order, pc, &mut scratch.r);
        prefactor * coefficients.iter().zip(&scratch.r[0]).map(|(d, rv)| d * rv).sum::<f64>()
    }

    fn nuclear_potential(&self, point: DVec3) -> f64 {
        self.nuclei.iter().map(|&(r, z)| z / (point - r).length().max(1e-10)).sum()
    }

    /// The electrostatic potential (au) at `point` (bohr), every pair
    /// evaluated exactly: the reference for `potential`.
    pub fn potential_exact(&self, point: DVec3) -> f64 {
        let mut scratch = Scratch::new();
        let electronic: f64 = self.pairs.iter().map(|pair| self.pair_potential(pair, point, &mut scratch)).sum();
        self.nuclear_potential(point) - electronic
    }

    /// The electrostatic potential (au) at `point` (bohr): each compact
    /// group of pairs far enough away through its multipole moments (to
    /// order `MULTIPOLE_ORDER`, exact moments of the Hermite
    /// distributions), the others pair by pair, exactly.
    pub fn potential(&self, point: DVec3) -> f64 {
        let mut scratch = Scratch::new();
        let mut electronic: f64 = self.diffuse.iter().map(|&i| self.pair_potential(&self.pairs[i], point, &mut scratch)).sum();
        for group in &self.groups {
            let sc = group.center - point;
            if sc.length() * ACCEPTANCE > group.radius {
                // T_abc = d^a/dSx d^b/dSy d^c/dSz 1/|S - C|.
                let rho2 = sc.length_squared();
                let rho = rho2.sqrt();
                let mut value = 1.0 / rho;
                let mut double_factorial = 1.0;
                for (n, row) in scratch.r.iter_mut().enumerate().take(MULTIPOLE_ORDER + 1) {
                    row[0] = value * double_factorial;
                    value *= -1.0 / rho2;
                    double_factorial *= (2 * n + 1) as f64;
                }
                hermite_recursion(MULTIPOLE_ORDER, sc, &mut scratch.r);
                electronic += group.moments.iter().zip(&scratch.r[0]).map(|(m, t)| m * t).sum::<f64>();
            } else {
                electronic += group.pairs.iter().map(|&i| self.pair_potential(&self.pairs[i], point, &mut scratch)).sum::<f64>();
            }
        }
        self.nuclear_potential(point) - electronic
    }

    /// The potential at many points, in parallel.
    pub fn potentials(&self, points: &[DVec3]) -> Vec<f64> {
        use rayon::prelude::*;
        points.par_iter().map(|&p| self.potential(p)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wavefunction::Shell;

    #[test]
    fn hermite_indices_cover_each_order_once() {
        for order in 0..=8 {
            let mut seen = vec![false; hermite_count(order)];
            assert_eq!(hermite_index(order, 0, 0), hermite_index_slow(order, 0, 0));
            for t in 0..=order {
                for u in 0..=(order - t) {
                    for v in 0..=(order - t - u) {
                        let i = hermite_index(t, u, v);
                        assert!(!seen[i], "({t},{u},{v}) twice");
                        seen[i] = true;
                    }
                }
            }
            assert!(seen.iter().all(|&s| s), "order {order}");
        }
    }

    #[test]
    fn boys_functions_against_their_integral() {
        // F_n(x) = integral_0^1 t^2n exp(-x t^2) dt, by Simpson's rule.
        for &x in &[0.0, 1e-8, 0.3, 0.0249, 2.0, 7.7777, 10.0, 22.4126, 34.9, 34.99, 35.1, 60.0] {
            let mut f = [0.0; 9];
            boys(8, x, &mut f);
            let mut exact = [0.0; 9];
            boys_exact(8, x, &mut exact);
            for (n, (table, series)) in f.iter().zip(&exact).enumerate() {
                assert!((table - series).abs() < 1e-13 * series.max(1e-30), "table F_{n}({x}) = {table} vs {series}");
            }
            for (n, &value) in f.iter().enumerate() {
                let steps = 20000;
                let h = 1.0 / steps as f64;
                let g = |t: f64| t.powi(2 * n as i32) * (-x * t * t).exp();
                let simpson = (0..steps).map(|k| {
                    let a = k as f64 * h;
                    (g(a) + 4.0 * g(a + h / 2.0) + g(a + h)) * h / 6.0
                });
                let exact: f64 = simpson.sum();
                assert!((value - exact).abs() < 1e-12 * exact.max(1e-30) + 1e-16, "F_{n}({x}) = {value} vs {exact}");
            }
        }
    }

    #[test]
    fn one_gaussian_electron_has_the_erf_potential() {
        // One electron in phi = (2a/pi)^(3/4) exp(-a r^2): rho is a normalized
        // Gaussian of exponent 2a, whose potential is erf(sqrt(2a) r) / r.
        let a = 0.7;
        let basis = BasisSet { shells: vec![Shell { angular_momentum: 0, is_pure: false, center: DVec3::ZERO, primitive_exponents: vec![a], contraction_coefficients: vec![1.0] }] };
        let mo = MolecularOrbitals { num_basis_functions: 1, orbital_energies: vec![0.0], coefficients: vec![1.0], num_occupied: 1, occupations: vec![1.0] };
        let charge = ChargeDistribution::new(&basis, &[(&mo, vec![1.0])], vec![]).unwrap();
        for &r in &[0.1, 0.5, 1.3, 2.0] {
            let v = charge.potential(DVec3::new(r, 0.0, 0.0));
            let erf = libm_erf((2.0 * a).sqrt() * r);
            assert!((v + erf / r).abs() < 1e-12, "r {r}: {v} vs {}", -erf / r);
        }
        // Far away, a point charge (erf = 1 - 1e-11 at r = 4).
        let v = charge.potential(DVec3::new(0.0, 0.0, 4.0));
        assert!((v + 0.25).abs() < 1e-10, "{v}");
    }

    /// erf by its series (enough for the test's arguments).
    fn libm_erf(x: f64) -> f64 {
        let mut term = x;
        let mut sum = x;
        let mut n = 0.0;
        while term.abs() > 1e-18 {
            n += 1.0;
            term *= -x * x / n;
            sum += term / (2.0 * n + 1.0);
        }
        sum * 2.0 / std::f64::consts::PI.sqrt()
    }
}
