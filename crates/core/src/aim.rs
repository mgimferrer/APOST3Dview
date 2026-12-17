//! `.wfx` and `.wfn` wavefunction files: the AIM formats of AIMAll and
//! AIMPAC, written by Gaussian (`output=wfx`, `output=wfn`), ORCA
//! (`orca_2aim`) and many other programs (2026-12-17, Reviewer 2 of the
//! Chemistry-Methods manuscript).
//!
//! Both hold the occupied orbitals (molecular or natural) as coefficients of
//! uncontracted Cartesian Gaussian primitives, x^a y^b z^c exp(-alpha r^2),
//! not normalized (their normalization is in the coefficients), each with a
//! center, a type (the Cartesian component, AIMPAC's numbering) and an
//! exponent. Here every distinct (center, angular momentum, exponent)
//! becomes a one-primitive Cartesian shell of the usual `BasisSet`, and each
//! coefficient is divided by its primitive's normalization, so everything
//! drawn from `.fchk` and `.molden` files (orbitals, densities, the shares
//! of fragments) works unchanged. S through g; h and above are refused.
//!
//! Spin: `.wfx` says it for every orbital ("Alpha and Beta", "Alpha",
//! "Beta"). `.wfn` doesn't: when every occupation is at most 1 and the
//! orbital energies start again from low values partway through the list
//! (Gaussian and ORCA write the beta orbitals after the alpha ones), the
//! orbitals from there on are taken as beta; otherwise the file is read as
//! spin-summed (no spin density).
//!
//! Pseudopotentials: the orbitals describe the valence electrons only, as in
//! the `.fchk`. The core density a `.wfx` may add (its EDF section) is read
//! but not drawn, so a density from a `.wfx` is the one APOST-3D and the
//! `.fchk` see.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use glam::{DVec3, Vec3};

use crate::invalid_data;
use crate::units::angstrom_from_bohr;
use crate::wavefunction::{BasisSet, MolecularOrbitals, Shell, Wavefunction};

/// AIMPAC's primitive types 1 to 35: the Cartesian powers (a, b, c) of
/// x, y and z. Types 36 and above (h) are not read.
const TYPES: [(u32, u32, u32); 35] = [
    (0, 0, 0),
    (1, 0, 0),
    (0, 1, 0),
    (0, 0, 1),
    (2, 0, 0),
    (0, 2, 0),
    (0, 0, 2),
    (1, 1, 0),
    (1, 0, 1),
    (0, 1, 1),
    (3, 0, 0),
    (0, 3, 0),
    (0, 0, 3),
    (2, 1, 0),
    (2, 0, 1),
    (0, 2, 1),
    (1, 2, 0),
    (1, 0, 2),
    (0, 1, 2),
    (1, 1, 1),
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

/// A wavefunction read from a `.wfx` or `.wfn` file, with its molecule.
#[derive(Clone)]
pub struct AimFile {
    pub atomic_numbers: Vec<u32>,
    pub coordinates_bohr: Vec<DVec3>,
    /// The charges of the nuclei as the file gives them: the atomic number,
    /// or less for an atom with a pseudopotential.
    pub nuclear_charges: Vec<f64>,
    pub wavefunction: Wavefunction,
    /// Electrons in pseudopotential cores (`.wfx`; 0 for `.wfn`).
    pub core_electrons: u32,
    /// The electrons the orbitals should hold, as a `.wfx` states them (its
    /// "Number of Electrons": the valence electrons with pseudopotentials).
    pub stated_electrons: Option<f64>,
}

impl AimFile {
    /// The electrons the file's orbitals hold (the sum of their
    /// occupations).
    pub fn held_electrons(&self) -> f64 {
        let w = &self.wavefunction;
        w.alpha.occupations.iter().chain(w.beta.iter().flat_map(|b| &b.occupations)).sum()
    }

    /// When the orbitals hold fewer electrons than the file says the
    /// molecule has (ORCA's orca_2aim writes only the natural orbitals
    /// occupied by more than one electron): (held, stated).
    pub fn missing_electrons(&self) -> Option<(f64, f64)> {
        let stated = self.stated_electrons?;
        let held = self.held_electrons();
        (stated - held > 1e-3).then_some((held, stated))
    }

    pub fn positions_angstrom(&self) -> Vec<Vec3> {
        self.coordinates_bohr.iter().map(|p| angstrom_from_bohr(p.to_array())).collect()
    }
}

/// Which spin an orbital of the file belongs to.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Spin {
    Both,
    Alpha,
    Beta,
}

struct RawOrbital {
    occupation: f64,
    energy: f64,
    spin: Spin,
    coefficients: Vec<f64>,
}

/// The primitives of a file: 1-based centers, AIMPAC types, exponents.
struct Primitives {
    centers: Vec<usize>,
    types: Vec<usize>,
    exponents: Vec<f64>,
}

/// The normalization of the Cartesian primitive x^a y^b z^c exp(-alpha r^2).
fn normalization(alpha: f64, (a, b, c): (u32, u32, u32)) -> f64 {
    let double_factorial = |k: u32| (1..=k).map(|i| (2 * i - 1) as f64).product::<f64>();
    let l = (a + b + c) as f64;
    (2.0 * alpha / std::f64::consts::PI).powf(0.75) * (4.0 * alpha).powf(l / 2.0) / (double_factorial(a) * double_factorial(b) * double_factorial(c)).sqrt()
}

/// The primitives as one-primitive Cartesian shells, and the orbitals as
/// coefficients of those (normalized) shells' functions, split by spin.
fn build(coordinates: &[DVec3], primitives: &Primitives, orbitals: Vec<RawOrbital>) -> io::Result<Wavefunction> {
    let n = primitives.exponents.len();
    if primitives.centers.len() != n || primitives.types.len() != n {
        return Err(invalid_data("the numbers of primitive centers, types and exponents differ"));
    }
    // Each primitive's shell and its function within the shell.
    let mut shells: Vec<Shell> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    let mut count = 0;
    let mut shell_of: HashMap<(usize, u32, u64), usize> = HashMap::new();
    let mut place = Vec::with_capacity(n);
    for i in 0..n {
        let center = primitives.centers[i];
        let kind = primitives.types[i];
        if kind == 0 || kind > TYPES.len() {
            return Err(invalid_data(format!("primitive {} has type {kind}: only s to g functions (types 1 to 35) are read", i + 1)));
        }
        let powers = TYPES[kind - 1];
        let l = powers.0 + powers.1 + powers.2;
        let position = *coordinates.get(center.wrapping_sub(1)).ok_or_else(|| invalid_data(format!("primitive {} is on center {center}, which the file doesn't have", i + 1)))?;
        let alpha = primitives.exponents[i];
        let key = (center, l, alpha.to_bits());
        let shell = *shell_of.entry(key).or_insert_with(|| {
            shells.push(Shell { angular_momentum: l, is_pure: false, center: position, primitive_exponents: vec![alpha], contraction_coefficients: vec![1.0] });
            offsets.push(count);
            count += crate::gto::cartesian_components(l).len();
            shells.len() - 1
        });
        let k = crate::gto::cartesian_components(l).iter().position(|&p| p == powers).expect("every power is in its shell's list");
        place.push((offsets[shell] + k, normalization(alpha, powers)));
    }
    let to_basis = |raw: &RawOrbital| -> io::Result<Vec<f64>> {
        if raw.coefficients.len() != n {
            return Err(invalid_data(format!("an orbital has {} coefficients for {n} primitives", raw.coefficients.len())));
        }
        let mut out = vec![0.0; count];
        for (c, &(index, norm)) in raw.coefficients.iter().zip(&place) {
            out[index] += c / norm;
        }
        Ok(out)
    };
    let set = |chosen: Vec<(&RawOrbital, f64)>| -> io::Result<MolecularOrbitals> {
        let mut coefficients = Vec::with_capacity(chosen.len() * count);
        for (raw, _) in &chosen {
            coefficients.extend(to_basis(raw)?);
        }
        Ok(MolecularOrbitals {
            num_basis_functions: count,
            orbital_energies: chosen.iter().map(|(raw, _)| raw.energy).collect(),
            coefficients,
            // As for Molden files: occupied means more than half an
            // electron (for natural orbitals, the HOMO is the last of those).
            num_occupied: chosen.iter().filter(|&&(_, occupation)| occupation > 0.5).count(),
            occupations: chosen.iter().map(|&(_, occupation)| occupation).collect(),
        })
    };
    let has = |spin: Spin| orbitals.iter().any(|o| o.spin == spin);
    let (alpha, beta) = if has(Spin::Beta) {
        // Unrestricted: orbitals of both spins (if any) count half in each.
        let alpha = set(orbitals.iter().filter(|o| o.spin != Spin::Beta).map(|o| (o, if o.spin == Spin::Both { o.occupation / 2.0 } else { o.occupation })).collect())?;
        let beta = set(orbitals.iter().filter(|o| o.spin != Spin::Alpha).map(|o| (o, if o.spin == Spin::Both { o.occupation / 2.0 } else { o.occupation })).collect())?;
        (alpha, Some(beta))
    } else {
        // Restricted (closed or open shell) or natural orbitals: one set,
        // with the file's occupations.
        (set(orbitals.iter().map(|o| (o, o.occupation)).collect())?, None)
    };
    Ok(Wavefunction { basis: BasisSet { shells }, alpha, beta })
}

/// Reads a `.wfx` file.
pub fn parse_wfx(path: &Path) -> io::Result<AimFile> {
    parse_wfx_text(&std::fs::read_to_string(path)?)
}

/// The `.wfx` file as a list of (tag, text after it up to the next tag).
/// Tags are matched by name, so an opening tag without its closing one (as
/// some writers leave) does no harm.
fn wfx_sections(text: &str) -> Vec<(String, &str)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else { break };
        let tag = rest[open + 1..open + close].trim().to_string();
        let after = &rest[open + close + 1..];
        let end = after.find('<').unwrap_or(after.len());
        out.push((tag, &after[..end]));
        rest = &after[end..];
    }
    out
}

fn numbers<T: std::str::FromStr>(text: &str, what: &str) -> io::Result<Vec<T>> {
    text.split_whitespace().map(|t| crate::parse_fortran::<T>(t).ok_or_else(|| invalid_data(format!("malformed {what} value '{t}'")))).collect()
}

fn parse_wfx_text(text: &str) -> io::Result<AimFile> {
    let sections = wfx_sections(text);
    let section = |name: &str| sections.iter().find(|(tag, _)| tag.eq_ignore_ascii_case(name)).map(|(_, body)| *body);
    let required = |name: &str| section(name).ok_or_else(|| invalid_data(format!("the .wfx file has no <{name}> section")));
    let atomic_numbers: Vec<u32> = numbers(required("Atomic Numbers")?, "atomic number")?;
    let charges: Vec<f64> = numbers(required("Nuclear Charges")?, "nuclear charge")?;
    let xyz: Vec<f64> = numbers(required("Nuclear Cartesian Coordinates")?, "coordinate")?;
    if xyz.len() != 3 * atomic_numbers.len() || charges.len() != atomic_numbers.len() {
        return Err(invalid_data("the .wfx file's nuclei don't match their coordinates or charges"));
    }
    let coordinates: Vec<DVec3> = xyz.chunks(3).map(|c| DVec3::new(c[0], c[1], c[2])).collect();
    let primitives = Primitives {
        centers: numbers(required("Primitive Centers")?, "primitive center")?,
        types: numbers(required("Primitive Types")?, "primitive type")?,
        exponents: numbers(required("Primitive Exponents")?, "primitive exponent")?,
    };
    let occupations: Vec<f64> = numbers(required("Molecular Orbital Occupation Numbers")?, "occupation")?;
    let energies: Vec<f64> = numbers(required("Molecular Orbital Energies")?, "orbital energy")?;
    // Spin types: one per orbital, "Alpha and Beta", "Alpha" or "Beta".
    let spins: Vec<Spin> = match section("Molecular Orbital Spin Types") {
        Some(body) => body
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| match l.to_ascii_lowercase().as_str() {
                "alpha and beta" => Ok(Spin::Both),
                "alpha" => Ok(Spin::Alpha),
                "beta" => Ok(Spin::Beta),
                other => Err(invalid_data(format!("unknown orbital spin type '{other}'"))),
            })
            .collect::<io::Result<_>>()?,
        None => vec![Spin::Both; occupations.len()],
    };
    // The coefficients: the text after each </MO Number>.
    let mut coefficient_sets: Vec<Vec<f64>> = Vec::new();
    let mut inside = false;
    for (tag, body) in &sections {
        match tag.to_ascii_lowercase().as_str() {
            "molecular orbital primitive coefficients" => inside = true,
            "/molecular orbital primitive coefficients" => inside = false,
            "/mo number" if inside => coefficient_sets.push(numbers(body, "orbital coefficient")?),
            _ => {}
        }
    }
    if coefficient_sets.len() != occupations.len() || energies.len() != occupations.len() || spins.len() != occupations.len() {
        return Err(invalid_data(format!(
            "the .wfx file lists {} occupations, {} energies, {} spin types and {} orbitals",
            occupations.len(),
            energies.len(),
            spins.len(),
            coefficient_sets.len()
        )));
    }
    let orbitals = coefficient_sets
        .into_iter()
        .zip(occupations.iter().zip(&energies).zip(&spins))
        .map(|(coefficients, ((&occupation, &energy), &spin))| RawOrbital { occupation, energy, spin, coefficients })
        .collect();
    let wavefunction = build(&coordinates, &primitives, orbitals)?;
    let core_electrons = section("Number of Core Electrons").and_then(|b| b.trim().parse().ok()).unwrap_or(0);
    let stated_electrons = section("Number of Electrons").and_then(|b| b.trim().parse().ok());
    Ok(AimFile { atomic_numbers, coordinates_bohr: coordinates, nuclear_charges: charges, wavefunction, core_electrons, stated_electrons })
}

/// Reads a `.wfn` file.
pub fn parse_wfn(path: &Path) -> io::Result<AimFile> {
    parse_wfn_text(&std::fs::read_to_string(path)?)
}

/// The integers of a fixed-format line after its label, in fields of
/// `width` characters (so numbers that run together are read right).
fn fixed_integers(line: &str, label: usize, width: usize) -> io::Result<Vec<usize>> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = label;
    while i < chars.len() {
        let field: String = chars[i..(i + width).min(chars.len())].iter().collect();
        if !field.trim().is_empty() {
            out.push(field.trim().parse().map_err(|_| invalid_data(format!("malformed integer '{}' in '{line}'", field.trim())))?);
        }
        i += width;
    }
    Ok(out)
}

fn parse_wfn_text(text: &str) -> io::Result<AimFile> {
    let lines: Vec<&str> = text.lines().collect();
    // Line 2: "GAUSSIAN   10 MOL ORBITALS   86 PRIMITIVES    3 NUCLEI".
    let header = lines.get(1).ok_or_else(|| invalid_data("the .wfn file is too short"))?;
    let count_before = |word: &str| -> io::Result<usize> {
        let at = header.find(word).ok_or_else(|| invalid_data(format!("the .wfn header has no '{word}'")))?;
        header[..at].split_whitespace().last().and_then(|t| t.parse().ok()).ok_or_else(|| invalid_data(format!("no count before '{word}' in the .wfn header")))
    };
    let (n_orbitals, n_primitives, n_nuclei) = (count_before("MOL ORBITALS")?, count_before("PRIMITIVES")?, count_before("NUCLEI")?);
    // Nuclei: "  O    1    (CENTRE  1)  -0.0000  0.0000  0.2252  CHARGE =  8.0".
    let mut atomic_numbers = Vec::new();
    let mut coordinates = Vec::new();
    let mut charges = Vec::new();
    for line in lines.iter().skip(2).take(n_nuclei) {
        let symbol: String = line.trim_start().chars().take_while(|c| c.is_ascii_alphabetic()).collect();
        let z = crate::element::atomic_number_from_symbol(&symbol).ok_or_else(|| invalid_data(format!("unknown element '{symbol}' in '{line}'")))?;
        let after = line.find(')').ok_or_else(|| invalid_data(format!("malformed nucleus line '{line}'")))?;
        let charge_at = line.find("CHARGE").ok_or_else(|| invalid_data(format!("no charge in '{line}'")))?;
        // Fixed-width numbers may run together: read them by their decimal
        // points ("-10.12345678-3.12345678").
        let xyz = split_reals(&line[after + 1..charge_at]);
        if xyz.len() != 3 {
            return Err(invalid_data(format!("malformed coordinates in '{line}'")));
        }
        atomic_numbers.push(z);
        coordinates.push(DVec3::new(xyz[0], xyz[1], xyz[2]));
        let charge = line[charge_at..].split('=').nth(1).and_then(|t| t.trim().parse().ok()).unwrap_or(z as f64);
        charges.push(charge);
    }
    let mut centers = Vec::new();
    let mut types = Vec::new();
    let mut exponents: Vec<f64> = Vec::new();
    let mut orbitals: Vec<RawOrbital> = Vec::new();
    let mut i = 2 + n_nuclei;
    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("CENTRE ASSIGNMENTS") {
            centers.extend(fixed_integers(line, 20, 3)?);
        } else if line.starts_with("TYPE ASSIGNMENTS") {
            types.extend(fixed_integers(line, 20, 3)?);
        } else if let Some(values) = line.strip_prefix("EXPONENTS") {
            exponents.extend(numbers::<f64>(values, "exponent")?);
        } else if line.trim_start().starts_with("MO") && line.contains("OCC NO") {
            // "MO    1     MO 0.0        OCC NO =    2.0000  ORB. ENERGY = -20.55"
            let value_after = |word: &str| line.find(word).and_then(|at| line[at + word.len()..].split('=').nth(1)).and_then(|t| t.split_whitespace().next()).and_then(crate::parse_fortran::<f64>);
            let occupation = value_after("OCC NO").ok_or_else(|| invalid_data(format!("no occupation in '{line}'")))?;
            let energy = value_after("ORB. ENERGY").unwrap_or(0.0);
            let mut coefficients = Vec::with_capacity(n_primitives);
            i += 1;
            while coefficients.len() < n_primitives && i < lines.len() {
                coefficients.extend(numbers::<f64>(lines[i], "orbital coefficient")?);
                i += 1;
            }
            orbitals.push(RawOrbital { occupation, energy, spin: Spin::Both, coefficients });
            continue;
        } else if line.starts_with("END DATA") {
            break;
        }
        i += 1;
    }
    // With a pseudopotential, Gaussian follows the orbitals' primitives
    // with a second block of centers, types and exponents for the core
    // density (no orbital uses them): only the announced primitives count.
    if exponents.len() > n_primitives && centers.len() > n_primitives && types.len() > n_primitives {
        exponents.truncate(n_primitives);
        centers.truncate(n_primitives);
        types.truncate(n_primitives);
    }
    if orbitals.len() != n_orbitals || exponents.len() != n_primitives {
        return Err(invalid_data(format!("the .wfn file announces {n_orbitals} orbitals and {n_primitives} primitives, and has {} and {}", orbitals.len(), exponents.len())));
    }
    assign_wfn_spins(&mut orbitals);
    let primitives = Primitives { centers, types, exponents };
    let wavefunction = build(&coordinates, &primitives, orbitals)?;
    Ok(AimFile { atomic_numbers, coordinates_bohr: coordinates, nuclear_charges: charges, wavefunction, core_electrons: 0, stated_electrons: None })
}

/// Real numbers of a fixed-format field that may run together, read by
/// their decimal points.
fn split_reals(text: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut seen_point = false;
    for c in text.chars() {
        let starts_number = (c == '-' || c == '+') && !current.is_empty() && seen_point;
        if c.is_whitespace() || starts_number {
            if let Ok(v) = current.parse() {
                out.push(v);
            }
            current.clear();
            seen_point = false;
            if c.is_whitespace() {
                continue;
            }
        }
        if c == '.' {
            if seen_point {
                // A second point: the previous number ended one digit
                // group earlier; can't happen in F12.8 fields, so give up.
                return Vec::new();
            }
            seen_point = true;
        }
        current.push(c);
    }
    if let Ok(v) = current.parse() {
        out.push(v);
    }
    out
}

/// A `.wfn` file doesn't say which orbitals are alpha and which beta. With
/// every occupation at most 1, and the energies restarting from low values
/// once partway (Gaussian and ORCA write all alpha orbitals, then all beta
/// ones, each by increasing energy), the orbitals from the restart on are
/// beta; otherwise every orbital counts for both spins.
fn assign_wfn_spins(orbitals: &mut [RawOrbital]) {
    if orbitals.iter().any(|o| o.occupation > 1.0 + 1e-6) {
        return;
    }
    let drops: Vec<usize> = (1..orbitals.len()).filter(|&k| orbitals[k].energy < orbitals[k - 1].energy - 1e-8).collect();
    if let [split] = drops[..]
        && split >= orbitals.len() - split
    {
        for (k, orbital) in orbitals.iter_mut().enumerate() {
            orbital.spin = if k < split { Spin::Alpha } else { Spin::Beta };
        }
    }
}

/// The molecule of a `.wfx` file (atomic numbers, positions in angstrom).
pub fn parse_wfx_geometry(path: &Path) -> io::Result<(Vec<u32>, Vec<Vec3>)> {
    let file = parse_wfx(path)?;
    Ok((file.atomic_numbers.clone(), file.positions_angstrom()))
}

/// The molecule of a `.wfn` file.
pub fn parse_wfn_geometry(path: &Path) -> io::Result<(Vec<u32>, Vec<Vec3>)> {
    let file = parse_wfn(path)?;
    Ok((file.atomic_numbers.clone(), file.positions_angstrom()))
}

/// The wavefunction of a `.wfx` or `.wfn` file, by its extension.
pub fn parse_aim_wavefunction(path: &Path) -> io::Result<Wavefunction> {
    Ok(parse_aim(path)?.wavefunction)
}

/// A `.wfx` or `.wfn` file, by its extension.
pub fn parse_aim(path: &Path) -> io::Result<AimFile> {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("wfn") => parse_wfn(path),
        _ => parse_wfx(path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reals_that_run_together_are_split() {
        assert_eq!(split_reals("  -0.00000000  1.43493897 -0.90108642"), vec![-0.0, 1.43493897, -0.90108642]);
        assert_eq!(split_reals("-10.12345678-3.12345678 12.50000000"), vec![-10.12345678, -3.12345678, 12.5]);
    }

    #[test]
    fn fixed_width_integers_that_run_together_are_split() {
        let line = "CENTRE ASSIGNMENTS   99100101  1";
        assert_eq!(fixed_integers(line, 20, 3).unwrap(), vec![99, 100, 101, 1]);
    }

    #[test]
    fn every_type_has_its_place_in_its_shell() {
        for powers in TYPES {
            let l = powers.0 + powers.1 + powers.2;
            assert!(crate::gto::cartesian_components(l).contains(&powers), "{powers:?}");
        }
        // Each shell's components are each listed once.
        for l in 0..=4 {
            let n = TYPES.iter().filter(|p| p.0 + p.1 + p.2 == l).count();
            assert_eq!(n, crate::gto::cartesian_components(l).len());
        }
    }

    #[test]
    fn wfn_spins_split_where_the_energies_restart() {
        let orbital = |occupation: f64, energy: f64| RawOrbital { occupation, energy, spin: Spin::Both, coefficients: vec![] };
        let mut open = vec![orbital(1.0, -19.3), orbital(1.0, -1.2), orbital(1.0, -0.1), orbital(1.0, -19.2), orbital(1.0, -1.1)];
        assign_wfn_spins(&mut open);
        assert_eq!(open.iter().map(|o| o.spin).collect::<Vec<_>>(), [Spin::Alpha, Spin::Alpha, Spin::Alpha, Spin::Beta, Spin::Beta]);
        let mut closed = vec![orbital(2.0, -19.3), orbital(2.0, -1.2)];
        assign_wfn_spins(&mut closed);
        assert!(closed.iter().all(|o| o.spin == Spin::Both));
        // Natural orbitals (energies all zero): spin-summed.
        let mut natural = vec![orbital(0.99, 0.0), orbital(0.01, 0.0)];
        assign_wfn_spins(&mut natural);
        assert!(natural.iter().all(|o| o.spin == Spin::Both));
    }
}
