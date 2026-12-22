//! The change between two calculations of the same molecule (Martí,
//! 2026-12-22): every fragment, atom and pair value of the structure shown
//! minus the same value of another open structure ("Change from:" in the
//! APOST-3D window), and the change in density between two calculations at
//! the same geometry, as a surface.
//!
//! The changes are a set of results of their own (`apost3dview_core::
//! change_between`), in this structure's order of atoms and fragments, so
//! they are drawn, listed, chosen and exported by the same code as a run's
//! values (`ApostAttachment::shown_results`).
//!
//! Area: APOST-3D (see `areas.rs`).

use std::path::Path;

use apost3dview_core::{change_between, generate_density_change_grid, read_fchk_facts, superpose, ApostResults, MolecularOrbitals, ResultsChange, Wavefunction};
use glam::Vec3;

use crate::alignment::motion;
use crate::app::App;
use crate::isosurfaces::{change_settings, OrbitalColors, Surface, SurfaceSource};
use crate::natural::{Densities, NaturalOrbitals};
use crate::results_view::Shown;
use crate::state::LoadedStructure;

/// Atoms of the two structures this close (angstrom, as they are seen,
/// aligned or not) are the same atom, whatever their numbers.
const SAME_PLACE: f32 = 0.3;
/// The same when the numbers can't be used (another order of elements):
/// the geometries may differ more.
const SAME_ATOM: f32 = 1.0;
/// Two geometries further apart than this (RMSD, angstrom) get a note to
/// check the numbering.
const LARGE_RMSD: f64 = 1.0;

/// A structure's change from another calculation, computed once and kept
/// while both stay the same.
pub(crate) struct ChangeState {
    /// What it was computed from.
    key: String,
    /// `Err`: why the two can't be compared.
    pub(crate) result: Result<Box<ResultsChange>, String>,
    /// The other structure's name.
    pub(crate) reference_label: String,
    /// "7 of 7 fragments and 13 of 13 atoms match (RMSD 0.02 Å)".
    pub(crate) summary: String,
    /// What makes part of the change come from the calculations, not the
    /// molecule (another functional, basis set, atomic definition).
    pub(crate) warnings: Vec<String>,
}

/// The atoms in the shared frame (aligned structures lie on each other).
fn seen_positions(structure: &LoadedStructure) -> Vec<Vec3> {
    let (rotation, translation) = motion(structure.placement.as_ref());
    structure.molecule.positions.iter().map(|&p| rotation * p + translation).collect()
}

fn same_composition(a: &LoadedStructure, b: &LoadedStructure) -> bool {
    let sorted = |s: &LoadedStructure| {
        let mut z = s.molecule.atomic_numbers.clone();
        z.sort_unstable();
        z
    };
    a.molecule.atomic_numbers.len() == b.molecule.atomic_numbers.len() && sorted(a) == sorted(b)
}

/// For each atom of `this`, the atom of `reference` (0-based) that is the
/// same one: by place when the two lie on each other, else by number.
fn match_atoms(this: &LoadedStructure, reference: &LoadedStructure) -> Result<Vec<usize>, String> {
    let (z, w) = (&this.molecule.atomic_numbers, &reference.molecule.atomic_numbers);
    let (here, there) = (seen_positions(this), seen_positions(reference));
    let by_place = |within: f32| -> Option<Vec<usize>> {
        let mut taken = vec![false; w.len()];
        here.iter()
            .enumerate()
            .map(|(i, p)| {
                let (k, d) = there.iter().enumerate().filter(|(k, _)| w[*k] == z[i]).map(|(k, q)| (k, p.distance(*q))).min_by(|a, b| a.1.total_cmp(&b.1))?;
                (d <= within && !std::mem::replace(&mut taken[k], true)).then_some(k)
            })
            .collect()
    };
    if let Some(map) = by_place(SAME_PLACE) {
        return Ok(map);
    }
    if z == w {
        return Ok((0..z.len()).collect());
    }
    by_place(SAME_ATOM).ok_or_else(|| {
        "The two files list the atoms in another order. Align one onto the other first (Molecule window, Align onto), so the atoms can be matched by their places.".to_string()
    })
}

/// "RB3LYP" and "UB3LYP" -> "B3LYP": the method without the formalism.
fn method_name(method: &str) -> String {
    let upper = method.to_ascii_uppercase();
    upper.strip_prefix("RO").or_else(|| upper.strip_prefix('R')).or_else(|| upper.strip_prefix('U')).unwrap_or(&upper).to_string()
}

/// The method on the `.fchk`'s second line; without it, what APOST-3D
/// printed ("KS-DFT").
fn method_of(structure: &LoadedStructure, results: &ApostResults) -> Option<String> {
    let fchk = structure.source_path.as_ref().filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("fchk")));
    fchk.and_then(|p| read_fchk_facts(p).ok()).map(|f| method_name(&f.method)).filter(|m| !m.is_empty()).or_else(|| results.wavefunction.as_ref()?.method.clone())
}

fn compute(this: &LoadedStructure, reference: &LoadedStructure, key: String) -> ChangeState {
    let failed = |reason: String, key: String| ChangeState { key, result: Err(reason), reference_label: reference.label.clone(), summary: String::new(), warnings: Vec::new() };
    let results = |s: &LoadedStructure| s.apost.results.as_ref().and_then(|a| a.results.as_ref().ok()).cloned();
    let (Some(ours), Some(theirs)) = (results(this), results(reference)) else { return failed("One of the two has no APOST-3D results.".to_string(), key) };
    let map = match match_atoms(this, reference) {
        Ok(map) => map,
        Err(reason) => return failed(reason, key),
    };
    let change = match change_between(&ours, &theirs, &map) {
        Ok(change) => change,
        Err(reason) => return failed(format!("They can't be compared: {reason}."), key),
    };

    let n = map.len();
    let moved: Vec<Vec3> = map.iter().map(|&k| reference.molecule.positions[k]).collect();
    let rmsd = superpose(&this.molecule.positions, &moved).map(|s| s.rmsd);
    let fragments = ours.fragments().len();
    let mut summary = format!("{n} of {n} atoms");
    if fragments > 0 {
        summary = format!("{} of {fragments} fragments and {summary}", change.fragments_matched);
    }
    summary += " match";
    if let Some(rmsd) = rmsd {
        summary += &format!(" (RMSD {rmsd:.2} \u{c5})");
    }

    let mut warnings = Vec::new();
    if let (Some(a), Some(b)) = (method_of(this, &ours), method_of(reference, &theirs))
        && a != b
    {
        warnings.push(format!("Different methods: {a} here, {b} there."));
    }
    let basis = |r: &ApostResults| r.wavefunction.as_ref().and_then(|w| w.n_basis_functions);
    if let (Some(a), Some(b)) = (basis(&ours), basis(&theirs))
        && a != b
    {
        warnings.push(format!("Different basis sets: {a} basis functions here, {b} there."));
    }
    let scheme = |r: &ApostResults| r.input.as_ref().and_then(|i| i.atomic_definition.as_ref()).and_then(|d| d.short_name.clone().or_else(|| d.keyword.clone()));
    if let (Some(a), Some(b)) = (scheme(&ours), scheme(&theirs))
        && a != b
    {
        warnings.push(format!("Different atomic definitions: {a} here, {b} there."));
    }
    if !warnings.is_empty() {
        warnings.push("Part of the change comes from that, not from the molecule.".to_string());
    }
    if fragments > 0 && !change.fragments_match {
        warnings.push("The fragments are not the same in both, so only the values on atoms are compared.".to_string());
    }
    if rmsd.is_some_and(|r| r > LARGE_RMSD) {
        warnings.push("The geometries differ a lot: check that both files number the atoms alike.".to_string());
    }
    ChangeState { key, result: Ok(Box::new(change)), reference_label: reference.label.clone(), summary, warnings }
}

impl App {
    /// The open structures `index` can be compared with: with APOST-3D
    /// results and the same atoms, as (uid, name).
    pub(crate) fn change_candidates(&self, index: usize) -> Vec<(u64, String)> {
        let this = &self.structures[index];
        self.structures
            .iter()
            .enumerate()
            .filter(|(i, s)| *i != index && s.apost.results.as_ref().is_some_and(|a| a.results.as_ref().is_ok_and(|r| r.molecule.is_some())) && same_composition(this, s))
            .map(|(_, s)| (s.uid, s.label.clone()))
            .collect()
    }

    /// Computes the change of every structure that shows one, when it isn't
    /// there yet or one of the two calculations is another one now. Each
    /// frame, before the results are drawn.
    pub(crate) fn update_changes(&mut self) {
        for index in 0..self.structures.len() {
            let this = &self.structures[index];
            let Some(attachment) = this.apost.results.as_ref() else { continue };
            let Some(from) = attachment.view.as_ref().and_then(|v| v.change_from) else { continue };
            let reference = self.structures.iter().find(|s| s.uid == from);
            let run = |s: &LoadedStructure| s.apost.results.as_ref().map(|a| (a.results_path.clone(), a.results.as_ref().ok().and_then(|r| r.run.as_ref()).and_then(|r| r.id.clone())));
            let key = format!("{from}|{:?}|{:?}|{:?}|{:?}", run(this), this.placement, reference.map(|r| (run(r), &r.label)), reference.map(|r| &r.placement));
            if attachment.change.as_ref().is_some_and(|c| c.key == key) {
                continue;
            }
            let state = match reference {
                Some(reference) => compute(this, reference, key),
                None => ChangeState { key, result: Err("The other calculation is not open.".to_string()), reference_label: String::new(), summary: String::new(), warnings: Vec::new() },
            };
            if let Some(attachment) = self.structures[index].apost.results.as_mut() {
                attachment.change = Some(state);
            }
            self.apost.results_signature.clear();
        }
    }

    /// Shows structure `index`'s values as their change from the structure
    /// `from` (its uid), or as they are (`None`). A quantity both have stays
    /// chosen; with nothing chosen yet, the charges are shown.
    pub(crate) fn set_change_from(&mut self, index: usize, from: Option<u64>) {
        let Some(view) = self.structures[index].apost.results.as_mut().and_then(|a| a.view.as_mut()) else { return };
        view.change_from = from;
        // Dragged values and the pairs' labels keep their places.
        self.update_changes();
        let Some(attachment) = self.structures[index].apost.results.as_mut() else { return };
        let Some((results, view, _)) = attachment.shown_parts() else { return };
        if from.is_none() {
            return;
        }
        let known = matches!(&view.shown, Shown::Quantity(id) if results.entry(id).is_some());
        if !known {
            let first = ["populations.fragments.charges", "populations.atoms.charges"].into_iter().find(|id| results.entry(id).is_some());
            view.shown = first.map_or(Shown::Nothing, |id| Shown::Quantity(id.to_string()));
            view.focus = 0;
        }
    }

    /// The same by position in the list of structures, for tests: `None`
    /// for the values themselves. False when they can't be compared.
    pub fn show_change_from(&mut self, reference: Option<usize>) -> bool {
        let Some(active) = self.active_structure else { return false };
        let from = reference.and_then(|r| self.structures.get(r)).map(|s| s.uid);
        self.set_change_from(active, from);
        let attachment = self.structures[active].apost.results.as_ref();
        reference.is_none() || attachment.and_then(|a| a.change.as_ref()).is_some_and(|c| c.result.is_ok())
    }

    /// What the window says about the change shown: how the two match, and
    /// the warnings (for tests).
    pub fn change_notes(&self) -> Vec<String> {
        let change = self.active_structure.and_then(|i| self.structures[i].apost.results.as_ref()).filter(|a| a.view.as_ref().is_some_and(|v| v.change_from.is_some())).and_then(|a| a.change.as_ref());
        change.map(|c| match &c.result {
            Ok(_) => std::iter::once(c.summary.clone()).chain(c.warnings.iter().cloned()).collect(),
            Err(reason) => vec![reason.clone()],
        })
        .unwrap_or_default()
    }

    /// A closed structure is no reference any more: the values themselves
    /// are shown again.
    pub(crate) fn forget_change_reference(&mut self, uid: u64) {
        for structure in &mut self.structures {
            if let Some(view) = structure.apost.results.as_mut().and_then(|a| a.view.as_mut())
                && view.change_from == Some(uid)
            {
                view.change_from = None;
            }
            if structure.surfaces.density_change_from == Some(uid) {
                structure.surfaces.density_change_from = None;
                structure.surfaces.selected_density_change = false;
            }
        }
    }

    /// The open structures whose density can be subtracted from structure
    /// `index`'s: with a wavefunction, at the same geometry, as (uid, name).
    pub(crate) fn density_change_candidates(&self, index: usize) -> Vec<(u64, String)> {
        let this = &self.structures[index];
        if this.surfaces.wavefunction.is_none() {
            return Vec::new();
        }
        self.structures
            .iter()
            .enumerate()
            .filter(|(i, s)| *i != index && s.surfaces.wavefunction.is_some() && s.source_path.is_some() && crate::util::molecules_share_geometry(&this.molecule, &s.molecule))
            .map(|(_, s)| (s.uid, s.label.clone()))
            .collect()
    }

    /// The change in density of structure `index` from the structure with
    /// this uid, on the Surfaces window's grid.
    pub(crate) fn density_change_from(&self, index: usize, uid: u64) -> Result<Surface, String> {
        let this = &self.structures[index];
        let reference = self.structures.iter().find(|s| s.uid == uid).ok_or("the other calculation is not open")?;
        let (Some(wfn), Some(other), Some(path)) = (&this.surfaces.wavefunction, &reference.surfaces.wavefunction, &reference.source_path) else { return Err("no wavefunction".to_string()) };
        let chosen = |s: &'_ LoadedStructure| s.surfaces.densities.as_ref().and_then(Densities::chosen).map(|n| n.kind.clone());
        let natural = |s, kind: Option<String>| kind.and_then(|k| natural_of(s, &k));
        density_change_surface(
            Density { wfn, natural: natural(this, chosen(this)) },
            Density { wfn: other, natural: natural(reference, chosen(reference)) },
            path,
            self.surfaces.generation.resolve_spacing_bohr(),
            self.surfaces.generation.padding_bohr,
            self.orbital_colors,
        )
    }

    /// The APOST-3D window's button: the change in density from the
    /// calculation the values are compared with, drawn at once.
    pub(crate) fn draw_density_change(&mut self, index: usize, uid: u64) {
        match self.density_change_from(index, uid) {
            Ok(surface) => {
                self.add_surfaces(index, vec![surface], true);
                self.show_status("The change in density generated");
            }
            Err(err) => self.show_warning(format!("The change in density could not be generated: {err}")),
        }
    }

    /// The change in density a session recorded: the reference's file as
    /// open in the program, else read again.
    pub(crate) fn restore_density_change(&self, index: usize, file: &Path, natural: Option<&str>, reference_natural: Option<&str>, spacing_bohr: f64, padding_bohr: f64) -> Result<Surface, String> {
        let this = &self.structures[index];
        let wfn = this.surfaces.wavefunction.as_ref().ok_or("no wavefunction")?;
        let (other, densities) = crate::files::read_wavefunction(file)?;
        let find = |densities: Option<&Densities>, kind: Option<&str>| -> Result<Option<usize>, String> {
            let Some(kind) = kind else { return Ok(None) };
            densities.and_then(|d| d.natural.iter().position(|n| n.kind == kind)).map(Some).ok_or_else(|| format!("no {kind} density matrix"))
        };
        let (ours, theirs) = (find(this.surfaces.densities.as_ref(), natural)?, find(densities.as_ref(), reference_natural)?);
        density_change_surface(
            Density { wfn, natural: ours.and_then(|i| this.surfaces.densities.as_ref()?.natural.get(i)) },
            Density { wfn: &other, natural: theirs.and_then(|i| densities.as_ref()?.natural.get(i)) },
            file,
            spacing_bohr,
            padding_bohr,
            self.orbital_colors,
        )
    }
}

fn natural_of<'a>(structure: &'a LoadedStructure, kind: &str) -> Option<&'a NaturalOrbitals> {
    structure.surfaces.densities.as_ref()?.natural.iter().find(|n| n.kind == kind)
}

/// A calculation's density: from its occupied orbitals, or from the
/// natural orbitals of a correlated density matrix.
struct Density<'a> {
    wfn: &'a Wavefunction,
    natural: Option<&'a NaturalOrbitals>,
}

impl<'a> Density<'a> {
    fn terms(&self) -> Result<Vec<(&'a MolecularOrbitals, Vec<f64>)>, String> {
        match self.natural {
            Some(set) => set.density_weights(false).ok_or_else(|| format!("no {} density", set.name)),
            None => Ok(self.wfn.total_density_weights()),
        }
    }
}

/// rho(this) - rho(reference) as a surface: where electrons are gained in
/// the positive color, where they are lost in the negative one.
fn density_change_surface(this: Density, reference: Density, file: &Path, spacing_bohr: f64, padding_bohr: f64, colors: OrbitalColors) -> Result<Surface, String> {
    let grid = generate_density_change_grid((&this.wfn.basis, &this.terms()?), (&reference.wfn.basis, &reference.terms()?), spacing_bohr, padding_bohr)?;
    let name = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let kind = |d: &Density| d.natural.map_or("SCF".to_string(), |n| n.name.clone());
    let source = SurfaceSource::DensityChange {
        spacing_bohr,
        padding_bohr,
        reference: file.to_path_buf(),
        natural: this.natural.map(|n| n.kind.clone()),
        reference_natural: reference.natural.map(|n| n.kind.clone()),
    };
    let label = if this.natural.is_some() || reference.natural.is_some() { format!("Change in density from {name} ({} from {})", kind(&this), kind(&reference)) } else { format!("Change in density from {name}") };
    Ok(Surface::new(label, grid, change_settings(colors), source))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn structure(atoms: &[(u32, [f32; 3])]) -> LoadedStructure {
        let molecule = apost3dview_core::Molecule::from_atoms(atoms.iter().map(|a| a.0).collect(), atoms.iter().map(|a| Vec3::from_array(a.1)).collect());
        LoadedStructure::new("test".to_string(), molecule, None)
    }

    const WATER: [(u32, [f32; 3]); 3] = [(8, [0.0, 0.0, 0.0]), (1, [0.96, 0.0, 0.0]), (1, [-0.24, 0.93, 0.0])];

    #[test]
    fn atoms_are_matched_by_place_then_by_number() {
        let here = structure(&WATER);
        // The same geometry with the hydrogens swapped, and with O last.
        assert_eq!(match_atoms(&here, &structure(&[WATER[0], WATER[2], WATER[1]])), Ok(vec![0, 2, 1]));
        assert_eq!(match_atoms(&here, &structure(&[WATER[1], WATER[2], WATER[0]])), Ok(vec![2, 0, 1]));
        // Elsewhere in space: by number.
        let moved = WATER.map(|(z, p)| (z, [p[0] + 5.0, p[1], p[2]]));
        assert_eq!(match_atoms(&here, &structure(&moved)), Ok(vec![0, 1, 2]));
        // Elsewhere and in another order of elements: not known.
        assert!(match_atoms(&here, &structure(&[moved[1], moved[2], moved[0]])).is_err());
    }

    #[test]
    fn methods_without_their_formalism() {
        assert_eq!(method_name("RB3LYP"), method_name("UB3LYP"));
        assert_eq!(method_name("ROHF"), "HF");
        assert_eq!(method_name("PBE1PBE"), "PBE1PBE");
    }
}
