//! APOST-3D results file (`<job>.apost.json`): data model, loading,
//! discovery next to a `.fchk`, and the consistency check against it.
//!
//! The schema is defined in the APOST-3D repository
//! (`docs/source/developer/json-output.md`), which is the source of truth.
//! Reading rules from it that shape this module:
//! - `schema_version` is "major.minor". Any minor version of a known major
//!   is accepted and unknown keys are ignored (serde's default); an unknown
//!   major is refused with a message, before deserializing anything else.
//! - A run that stopped on an error still writes a complete file, but may
//!   lack every block after the point where it stopped, so every block is
//!   optional here.
//! - `null` means "not available": every scalar is an `Option`.
//! - Atom and fragment numbers are 1-based in the file. They are kept that
//!   way in `Fragment::atoms`; helpers that return atom indices for the
//!   viewer (`fragment_of_atom`, `FragmentCoverage`) return 0-based ones.
//! - Values are reached through the `index` (since 0.3): one entry per
//!   quantity that can be shown on atoms, atom pairs, fragments or
//!   fragment pairs, with a JSON Pointer to it. The viewer offers what the
//!   index lists, without code per analysis; `analyses` itself stays raw
//!   JSON. Fragment values are read from the file, never summed from
//!   atoms (several later quantities are not sums).

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::atomic_weights::{AtomCells, AtomicWeights};
use crate::fchk::FchkSummary;
use crate::molecule::Molecule;

mod change;
pub use change::{change_between, ResultsChange};

pub const RESULTS_SCHEMA: &str = "apost3d-results";
/// The schema major versions this viewer understands: 0 (the development
/// versions, last 0.17) and 1, which APOST-3D writes from its release on:
/// the 0.17 format frozen (APOST-3D 5.0). A later major is refused.
pub const SUPPORTED_SCHEMA_MAJORS: std::ops::RangeInclusive<u32> = 0..=1;
/// File name suffix of an APOST-3D results file.
pub const RESULTS_SUFFIX: &str = ".apost.json";

/// Coordinates in the results file and the `.fchk` must agree within this
/// distance. Both hold the same double-precision numbers, so any real
/// difference means a different geometry.
const COORDINATE_TOLERANCE_BOHR: f64 = 1e-4;
/// `energy_au` against the `.fchk`'s "SCF Energy". Different methods on the
/// same geometry and basis set differ by far more than this.
const ENERGY_TOLERANCE_AU: f64 = 1e-6;

#[derive(Debug, Clone, Deserialize)]
pub struct ApostResults {
    pub schema_version: String,
    pub program: Option<ProgramInfo>,
    pub wavefunction: Option<WavefunctionSummary>,
    pub input: Option<InputInfo>,
    pub molecule: Option<MoleculeBlock>,
    pub fragments: Option<Vec<Fragment>>,
    pub analyses: Option<serde_json::Map<String, Value>>,
    /// Every quantity that can be shown (since 0.3), in file order. Only
    /// entries whose values were found with the expected shape are kept;
    /// the others are described in `index_problems`.
    #[serde(default)]
    pub index: Vec<IndexEntry>,
    pub run: Option<RunInfo>,
    #[serde(skip)]
    pub index_problems: Vec<String>,
    /// The whole file, for following the index's JSON Pointers.
    #[serde(skip)]
    raw: Value,
}

/// What an index entry holds, and over what.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantityKind {
    /// A single number (0.4).
    Scalar,
    AtomVector,
    AtomMatrix,
    FragmentVector,
    FragmentMatrix,
    /// Several quantities per fragment or per orbital (0.5).
    Table,
    /// A kind this viewer doesn't know yet.
    #[serde(other)]
    Other,
}

impl QuantityKind {
    pub fn is_matrix(self) -> bool {
        matches!(self, QuantityKind::AtomMatrix | QuantityKind::FragmentMatrix)
    }

    pub fn on_fragments(self) -> bool {
        matches!(self, QuantityKind::FragmentVector | QuantityKind::FragmentMatrix)
    }

    /// Values drawn on the molecule: per atom or fragment, or pairs of them.
    pub fn on_molecule(self) -> bool {
        matches!(self, QuantityKind::AtomVector | QuantityKind::AtomMatrix | QuantityKind::FragmentVector | QuantityKind::FragmentMatrix)
    }
}

/// One displayable quantity (`index` entry).
#[derive(Debug, Clone, Deserialize)]
pub struct IndexEntry {
    /// Stable name ("populations.atoms.charges"), to remember a choice
    /// across files and sessions.
    pub id: String,
    pub analysis: Option<String>,
    /// "alpha", "beta", "total", or `None` when not given per spin.
    pub spin: Option<String>,
    /// JSON Pointer to the values (to the matrix object for a matrix).
    pub path: String,
    pub kind: QuantityKind,
    /// For a menu, with the atomic definition: "Atomic charges (TFVC)".
    pub title: String,
    pub unit: Option<String>,
    /// Decimals the text output prints: a default for display (`None` for
    /// a table, whose columns give their own).
    pub decimals: Option<usize>,
    /// "comparison" for values printed only to compare with the run's own
    /// atomic definition (0.4).
    #[serde(default)]
    pub role: Option<String>,
    /// True when the values can be negative by nature (charges, spin,
    /// oxidation states, ...): a diverging scale centered on zero (0.4).
    #[serde(default)]
    pub signed: Option<bool>,
    /// The change of the quantity between two runs (`change_between`), not
    /// its value in one; never in a file.
    #[serde(skip)]
    pub change: bool,
}

impl IndexEntry {
    /// Values APOST-3D prints for comparison with another atomic
    /// definition than the run's own (the Mulliken populations of a TFVC
    /// run), marked `role: "comparison"`.
    pub fn is_comparison(&self) -> bool {
        self.role.as_deref() == Some("comparison")
    }
}

/// A table: several quantities per fragment or per orbital, one column
/// each (0.5).
#[derive(Debug, Clone, Deserialize)]
pub struct TableObject {
    /// "fragment" (row i is fragment i) or "orbital".
    pub rows: String,
    pub n_rows: usize,
    pub columns: Vec<TableColumn>,
    /// One list per column, under its key; a cell is a number, a list of
    /// numbers (OSLO's fragments and shares), or null.
    pub data: serde_json::Map<String, Value>,
    /// For a table of orbitals written to a `.fchk` file (since 0.8):
    /// "alpha" or "beta", the block its `fchk_column` values refer to.
    #[serde(default)]
    pub fchk_orbitals: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct TableColumn {
    pub key: String,
    pub title: String,
    pub unit: Option<String>,
    pub decimals: Option<usize>,
    #[serde(default)]
    pub signed: bool,
}

/// A table cell, see [`TableObject::cell_value`].
#[derive(Debug, Clone, PartialEq)]
pub enum TableCell {
    Number(f64),
    List(Vec<f64>),
    Empty,
}

impl TableObject {
    fn cell(&self, key: &str, row: usize) -> Option<&Value> {
        self.data.get(key)?.as_array()?.get(row)
    }

    /// The number in column `key`, row `row`.
    pub fn number(&self, key: &str, row: usize) -> Option<f64> {
        self.cell(key, row)?.as_f64()
    }

    /// The numbers of a list cell (or a one-number list from a plain cell).
    pub fn numbers(&self, key: &str, row: usize) -> Option<Vec<f64>> {
        match self.cell(key, row)? {
            Value::Array(items) => Some(items.iter().filter_map(Value::as_f64).collect()),
            Value::Number(n) => n.as_f64().map(|v| vec![v]),
            _ => None,
        }
    }

    /// One cell: a number, a list of numbers, or nothing (null or absent).
    pub fn cell_value(&self, key: &str, row: usize) -> TableCell {
        match self.cell(key, row) {
            Some(Value::Number(n)) => n.as_f64().map(TableCell::Number).unwrap_or(TableCell::Empty),
            Some(Value::Array(items)) => TableCell::List(items.iter().filter_map(Value::as_f64).collect()),
            _ => TableCell::Empty,
        }
    }

    pub fn has_column(&self, key: &str) -> bool {
        self.columns.iter().any(|c| c.key == key)
    }
}

/// An atom x atom or fragment x fragment matrix: full square values and
/// what they mean (the same layout means different things in different
/// analyses, so the descriptions are shown with it).
#[derive(Debug, Clone, Deserialize)]
pub struct MatrixObject {
    pub values: Vec<Vec<Option<f64>>>,
    #[serde(default)]
    pub symmetric: bool,
    /// "localization index", "atomic term <S^2>_A", ...
    pub diagonal: Option<String>,
    /// "bond order", "delocalization index", ...
    pub off_diagonal: Option<String>,
    pub total: Option<f64>,
    /// "diagonal and one triangle" or "all elements".
    pub total_rule: Option<String>,
}

impl MatrixObject {
    pub fn get(&self, i: usize, j: usize) -> Option<f64> {
        self.values.get(i)?.get(j).copied().flatten()
    }

    /// The total recomputed from the values following `total_rule`, to
    /// check the reading against the file's own `total`.
    pub fn total_by_rule(&self) -> Option<f64> {
        let n = self.values.len();
        let all = |i: usize, j: usize| self.get(i, j).unwrap_or(0.0);
        match self.total_rule.as_deref()? {
            "all elements" => Some((0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| all(i, j)).sum()),
            "diagonal and one triangle" => Some((0..n).flat_map(|i| (i..n).map(move |j| (i, j))).map(|(i, j)| all(i, j)).sum()),
            _ => None,
        }
    }
}

/// The values an index entry points to.
#[derive(Debug, Clone)]
pub enum Quantity {
    /// A single number (`None`: not available).
    Scalar(Option<f64>),
    Table(TableObject),
    /// One value per atom or per fragment (`None`: not available).
    Vector(Vec<Option<f64>>),
    Matrix(MatrixObject),
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProgramInfo {
    pub name: Option<String>,
    pub version: Option<String>,
    /// Release date of that version, ISO 8601 ("2026-09-22"). Since 0.2.
    pub version_date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WavefunctionSummary {
    /// "restricted" or "unrestricted".
    pub formalism: Option<String>,
    /// As APOST-3D prints it: "Hartree-Fock", "KS-DFT", "CASSCF", ...
    pub method: Option<String>,
    pub n_basis_functions: Option<usize>,
    pub n_electrons: Option<u32>,
    pub n_alpha: Option<u32>,
    pub n_beta: Option<u32>,
    pub energy_au: Option<f64>,
    /// The density APOST-3D analysed (since 0.17).
    pub density: Option<DensityAnalysed>,
}

/// Which density of the `.fchk` APOST-3D analysed (`wavefunction.density`,
/// since 0.17): the block's literal header ("Total SCF Density", "Total MP2
/// Density"), its position among the file's total-density blocks (`DENS n`),
/// and whether the 1-RDM of `# DM` replaced it ("dm1": the block named is
/// then the one its writer filled with the same density).
#[derive(Debug, Clone, Deserialize)]
pub struct DensityAnalysed {
    pub fchk_block: String,
    pub index: Option<u32>,
    pub source: Option<String>,
}

impl DensityAnalysed {
    /// The block's kind as the `.fchk` density scan names it: "SCF", "MP2".
    pub fn kind(&self) -> Option<&str> {
        self.fchk_block.strip_prefix("Total ")?.strip_suffix(" Density")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct InputInfo {
    /// The whole input file, as written by the user.
    pub text: Option<String>,
    pub atomic_definition: Option<AtomicDefinition>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AtomicDefinition {
    /// "TFVC", "MULLIKEN", ...
    pub keyword: Option<String>,
    /// Full name, e.g. "Topological fuzzy Voronoi cells".
    pub name: Option<String>,
    /// Display name, as in the index titles: "TFVC", "Lowdin", ... (0.4).
    pub short_name: Option<String>,
    /// "real" (real-space partition) or "hilbert" (Hilbert-space).
    pub space: Option<String>,
    /// True when the input gave no atomic definition and TFVC was used.
    pub default: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MoleculeBlock {
    pub n_atoms: usize,
    pub atomic_numbers: Vec<u32>,
    #[serde(default)]
    pub symbols: Vec<String>,
    /// Smaller than the atomic number for an atom with an ECP.
    #[serde(default)]
    pub nuclear_charges: Vec<Option<f64>>,
    pub coordinates_bohr: Vec<[f64; 3]>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Fragment {
    pub id: u32,
    /// 1-based atom numbers, as in the file.
    pub atoms: Vec<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RunInfo {
    /// `job_name`, `input_file` and `wavefunction_file` are bare file
    /// names (since 0.2); the input, wavefunction and results files are
    /// always in the same folder.
    pub job_name: Option<String>,
    pub input_file: Option<String>,
    pub wavefunction_file: Option<String>,
    /// When the run started, ISO 8601 with time zone
    /// ("2026-10-13T14:05:31+02:00"). Since 0.2.
    pub date: Option<String>,
    /// The run id, the start time and 4 hex digits (since 0.8); also on
    /// the first line of every orbital `.fchk` file of the run.
    pub id: Option<String>,
    pub threads: Option<u32>,
    /// "normal" or "stopped".
    pub status: Option<String>,
    pub stop_message: Option<String>,
}

impl ApostResults {
    /// True when APOST-3D stopped on an error. The file is still complete,
    /// but holds only the blocks written before the stop.
    pub fn stopped(&self) -> bool {
        self.run.as_ref().and_then(|r| r.status.as_deref()) == Some("stopped")
    }

    pub fn fragments(&self) -> &[Fragment] {
        self.fragments.as_deref().unwrap_or(&[])
    }

    /// The 0-based atoms of the fragments `ids` (fragment numbers as in
    /// the file), in fragment order.
    pub fn fragment_atoms(&self, ids: &[u32]) -> Vec<usize> {
        self.fragments().iter().filter(|f| ids.contains(&f.id)).flat_map(|f| f.atoms.iter().filter_map(|a| a.checked_sub(1))).collect()
    }

    /// The atoms' weight functions (`atomic_weights`, since 0.16) on the
    /// molecule's coordinates: `None` when the file has none (Hilbert-space
    /// atoms, Hirshfeld, a run stopped before its atoms, earlier files),
    /// `Err` when the block can't be used.
    pub fn atom_cells(&self) -> Option<Result<AtomCells, String>> {
        let value = self.raw.pointer("/atomic_weights").filter(|v| !v.is_null())?;
        let weights: AtomicWeights = match serde_json::from_value(value.clone()) {
            Ok(weights) => weights,
            Err(err) => return Some(Err(format!("atomic_weights could not be read: {err}"))),
        };
        let Some(molecule) = &self.molecule else { return Some(Err("atomic_weights without a molecule block".to_string())) };
        Some(AtomCells::new(&weights, &molecule.coordinates_bohr))
    }

    /// Names of the analyses that were performed, in file order.
    pub fn analysis_names(&self) -> Vec<&str> {
        self.analyses.as_ref().map(|a| a.keys().map(String::as_str).collect()).unwrap_or_default()
    }

    /// The values of an index entry, checked to have one entry per atom
    /// (or fragment), or to be a square matrix of that size.
    pub fn quantity(&self, entry: &IndexEntry) -> Result<Quantity, String> {
        let value = self.raw.pointer(&entry.path).ok_or_else(|| format!("{}: nothing at {}", entry.id, entry.path))?;
        match entry.kind {
            QuantityKind::Scalar => {
                return match value {
                    Value::Null => Ok(Quantity::Scalar(None)),
                    v => v.as_f64().map(|x| Quantity::Scalar(Some(x))).ok_or_else(|| format!("{}: not a number", entry.id)),
                };
            }
            QuantityKind::Table => {
                let table: TableObject = serde_json::from_value(value.clone()).map_err(|e| format!("{}: not a table ({e})", entry.id))?;
                if table.rows == "fragment" && table.n_rows != self.fragments().len() {
                    return Err(format!("{}: {} rows for {} fragments", entry.id, table.n_rows, self.fragments().len()));
                }
                for column in &table.columns {
                    let length = table.data.get(&column.key).and_then(Value::as_array).map(Vec::len);
                    if length != Some(table.n_rows) {
                        return Err(format!("{}: column {} does not hold {} rows", entry.id, column.key, table.n_rows));
                    }
                }
                return Ok(Quantity::Table(table));
            }
            _ => {}
        }
        let n = match entry.kind {
            QuantityKind::AtomVector | QuantityKind::AtomMatrix => self.molecule.as_ref().map(|m| m.n_atoms).ok_or("the file has no molecule")?,
            QuantityKind::FragmentVector | QuantityKind::FragmentMatrix => self.fragments().len(),
            _ => return Err(format!("{}: kind not supported by this APOST-3Dview", entry.id)),
        };
        if entry.kind.is_matrix() {
            let matrix: MatrixObject = serde_json::from_value(value.clone()).map_err(|e| format!("{}: not a matrix object ({e})", entry.id))?;
            if matrix.values.len() != n || matrix.values.iter().any(|row| row.len() != n) {
                return Err(format!("{}: expected a {n} x {n} matrix", entry.id));
            }
            Ok(Quantity::Matrix(matrix))
        } else {
            let values: Vec<Option<f64>> = serde_json::from_value(value.clone()).map_err(|e| format!("{}: not a list of numbers ({e})", entry.id))?;
            if values.len() != n {
                return Err(format!("{}: expected {n} values, found {}", entry.id, values.len()));
            }
            Ok(Quantity::Vector(values))
        }
    }

    /// Index entries of one kind, in file order.
    /// The index entry with this id.
    pub fn entry(&self, id: &str) -> Option<&IndexEntry> {
        self.index.iter().find(|e| e.id == id)
    }

    pub fn entries(&self, kind: QuantityKind) -> impl Iterator<Item = &IndexEntry> {
        self.index.iter().filter(move |e| e.kind == kind)
    }

    /// The molecule as the viewer's own `Molecule` (angstrom, perceived
    /// bonds), for when the results file is opened without its `.fchk`.
    pub fn molecule(&self) -> Option<Molecule> {
        let block = self.molecule.as_ref()?;
        let positions = block.coordinates_bohr.iter().map(|&c| crate::units::angstrom_from_bohr(c)).collect();
        Some(Molecule::from_atoms(block.atomic_numbers.clone(), positions))
    }

    /// Checks the internal consistency the rest of the viewer relies on:
    /// per-atom lists of `n_atoms` entries, fragment atoms within range.
    fn validate(&self) -> Result<(), String> {
        let n_atoms = match &self.molecule {
            Some(m) => {
                let lengths_ok = m.atomic_numbers.len() == m.n_atoms
                    && m.coordinates_bohr.len() == m.n_atoms
                    && (m.symbols.is_empty() || m.symbols.len() == m.n_atoms)
                    && (m.nuclear_charges.is_empty() || m.nuclear_charges.len() == m.n_atoms);
                if !lengths_ok {
                    return Err(format!("the molecule block does not hold {} entries per atom", m.n_atoms));
                }
                Some(m.n_atoms)
            }
            None => None,
        };
        for fragment in self.fragments() {
            if fragment.atoms.is_empty() {
                return Err(format!("fragment {} has no atoms", fragment.id));
            }
            if let Some(n_atoms) = n_atoms
                && let Some(&bad) = fragment.atoms.iter().find(|&&a| a == 0 || a > n_atoms)
            {
                return Err(format!("fragment {} lists atom {bad}, but the molecule has {n_atoms} atoms", fragment.id));
            }
        }
        Ok(())
    }
}

/// The orbitals one analysis wrote to its own `.fchk` file (EOS, GEOS,
/// OSLO): the file's name, and what each of its orbitals is.
#[derive(Debug, Clone)]
pub struct OrbitalSet {
    /// "eos", "geos" or "oslo".
    pub analysis: String,
    /// The OSLOs before orthogonalization (`orbital_file_preortho`, since
    /// 0.9): the orbitals the FOLI values were computed for, in the same
    /// order and with the same labels as the final OSLOs.
    pub preortho: bool,
    /// The `.fchk` file, a bare name in the results file's folder.
    pub file: String,
    /// The same EFOs before the multiplication by their fragment's weight
    /// (`orbital_file_unweighted`, since 0.17, real-space atoms only): each
    /// is an exact basis-set vector φ, and the EFO is w_F·φ, exactly what
    /// APOST-3D's cube file holds. `file` holds least-squares fits of w_F·φ.
    pub unweighted_file: Option<String>,
    /// The run id the file must carry on its first line (since 0.8).
    pub file_id: Option<String>,
    /// Per alpha orbital of the file (index = `.fchk` column - 1): its
    /// label, or `None` for an empty orbital (no row in the tables).
    pub alpha: Vec<Option<OrbitalLabel>>,
    pub beta: Vec<Option<OrbitalLabel>>,
    /// Why there are no beta orbitals, when the file says so: "same as
    /// alpha" (closed shell) or "no beta electrons".
    pub beta_note: Option<String>,
    /// The frontier EFOs, the last occupied (LO) and first unoccupied (FU)
    /// EFOs that set the reliability index R, as orbitals of the file
    /// (since 0.15, `frontier_efos` of each EOS/GEOS channel); `None` for
    /// OSLOs and for files written before.
    pub frontier: Option<Vec<FrontierOrbital>>,
}

/// One frontier EFO, as an orbital of the analysis' orbital file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrontierOrbital {
    /// In the file's beta block (EOS beta, GEOS unpaired).
    pub beta: bool,
    /// 0-based orbital of that block (`.fchk` column - 1).
    pub index: usize,
    pub kind: FrontierKind,
    pub occupation: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrontierKind {
    LastOccupied,
    FirstUnoccupied,
}

/// `frontier_efos` of one EOS/GEOS channel (since 0.15): the EFOs that set
/// R. `last_occupied` holds the fragments' last occupied EFOs within the
/// threshold of the smallest (λ_LO), `first_unoccupied` the other
/// fragments' first unoccupied ones within it of the largest (λ_FU), so
/// degenerate EFOs all appear; either list may be empty.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct FrontierEfos {
    #[serde(default)]
    pub last_occupied: Vec<FrontierEfo>,
    #[serde(default)]
    pub first_unoccupied: Vec<FrontierEfo>,
}

/// One channel of an EOS or GEOS analysis, for the occupation diagram.
#[derive(Debug, Clone)]
pub struct EfoChannel {
    /// "alpha", "beta", "paired" or "unpaired".
    pub name: String,
    /// Its orbitals are the beta block of the orbital file.
    pub beta_orbitals: bool,
    /// The largest occupation an EFO can have: 1 per spin, 2 when paired.
    pub full: f64,
    pub efos: Vec<EfoPoint>,
    pub reliability_percent: Option<f64>,
    pub frontier: Option<FrontierEfos>,
    /// EOS: beta is the same as alpha (a closed shell).
    pub same_for_beta: bool,
}

#[derive(Debug, Clone)]
pub struct EfoPoint {
    /// 1-based fragment numbers.
    pub fragments: Vec<u32>,
    /// The gross occupation.
    pub occupation: f64,
    /// Electrons assigned to it by the analysis.
    pub electrons: f64,
    /// 1-based column in the orbital file.
    pub fchk_column: Option<usize>,
    pub fit_percent: Option<f64>,
    /// A GEOS negative EFO.
    pub negative: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FrontierEfo {
    /// 1-based row of the channel's `efos` table.
    pub efo_row: usize,
    /// 1-based fragment number.
    pub fragment: u32,
    /// The gross occupation, as in the frontier table.
    pub occupation: f64,
}

/// What an analysis orbital is.
#[derive(Debug, Clone, PartialEq)]
pub struct OrbitalLabel {
    /// The fragment ids it belongs to: one, or several for a shared OSLO.
    pub fragments: Vec<u32>,
    /// Each fragment's share (1 for a single fragment).
    pub shares: Vec<f64>,
    pub detail: OrbitalDetail,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrbitalDetail {
    /// An effective fragment orbital (EOS, GEOS).
    Efo {
        net: Option<f64>,
        gross: Option<f64>,
        /// How closely the orbital in the `.fchk` reproduces the EFO, 100 x
        /// (1 - |fit residual| / |weighted EFO|), a ratio of amplitudes.
        /// For negative GEOS EFOs read from `recovered_percent` in files
        /// before schema 0.13 (same quantity, renamed there).
        fit_percent: Option<f64>,
        /// Electrons the assignment gave it: 1 or 0, 2 or 0 (paired GEOS),
        /// or a fraction when shared at the frontier.
        electrons: Option<f64>,
        /// A GEOS paired EFO with a clearly negative net occupation, left
        /// out of the assignment.
        negative: bool,
    },
    /// An OSLO.
    Oslo { iteration: Option<f64>, foli: Option<f64> },
}

impl OrbitalSet {
    /// A readable name: "EOS EFOs", "GEOS EFOs", "OSLOs", "OSLOs (before
    /// orthogonalization)".
    pub fn title(&self) -> &'static str {
        match (self.analysis.as_str(), self.preortho) {
            ("eos", _) => "EOS EFOs",
            ("geos", _) => "GEOS EFOs",
            ("oslo", false) => "OSLOs",
            ("oslo", true) => "OSLOs (before orthogonalization)",
            _ => "Analysis orbitals",
        }
    }

    /// What identifies the set in sessions: "eos", "geos", "oslo",
    /// "oslo-preortho".
    pub fn key(&self) -> String {
        if self.preortho { format!("{}-preortho", self.analysis) } else { self.analysis.clone() }
    }
}

/// The index entries of the GEOS occupation distance under every name it
/// has had: `rmsd` (schema 1.0), `rsd` and `delta_rsd` (1.1, APOST-3D
/// 5.0.1), `d_occ` and `delta_d_occ` (1.2, APOST-3D 5.0.2). A reader shows
/// [`ApostResults::geos_occupation_distance`] in their place.
pub const GEOS_DISTANCE_IDS: [&str; 5] = ["geos.rmsd", "geos.rsd", "geos.delta_rsd", "geos.d_occ", "geos.delta_d_occ"];

/// How far the GEOS electron assignment is from the occupations it was
/// made from: the occupation distance d_occ (the root of the summed squared
/// deviations, over both densities, all fragments and EFOs) and Delta
/// d_occ, how much farther the runner-up assignment is (`None` when no
/// move was tried, and in files older than 1.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeosDistance {
    pub d_occ: f64,
    pub delta_d_occ: Option<f64>,
    /// The key it was read from: "d_occ" (1.2), "rsd" (1.1) or "rmsd"
    /// (1.0, multiplied by the square root of the number of electrons).
    pub from: &'static str,
}

impl ApostResults {
    /// The GEOS occupation distance, whichever schema wrote it: `d_occ` and
    /// `delta_d_occ` (1.2), else `rsd` and `delta_rsd` (1.1), else `rmsd` x
    /// sqrt(N) with N the number of electrons (1.0, no Delta). `None` without
    /// a GEOS block or any of these numbers.
    pub fn geos_occupation_distance(&self) -> Option<GeosDistance> {
        let geos = self.raw.pointer("/analyses/geos")?;
        let number = |key: &str| geos.get(key).and_then(Value::as_f64);
        if let Some(d_occ) = number("d_occ") {
            return Some(GeosDistance { d_occ, delta_d_occ: number("delta_d_occ"), from: "d_occ" });
        }
        if let Some(d_occ) = number("rsd") {
            return Some(GeosDistance { d_occ, delta_d_occ: number("delta_rsd"), from: "rsd" });
        }
        let electrons = self.wavefunction.as_ref()?.n_electrons?;
        number("rmsd").map(|rmsd| GeosDistance { d_occ: rmsd * f64::from(electrons).sqrt(), delta_d_occ: None, from: "rmsd" })
    }

    /// The analysis orbital files this run wrote, with the label of each
    /// of their orbitals (brief 04's mapping): EOS alpha/beta EFOs, GEOS
    /// paired EFOs (then the negative ones) as alpha and unpaired as beta,
    /// OSLO total or alpha OSLOs as alpha and beta OSLOs as beta.
    /// `frontier_efos` of an EOS/GEOS channel ("alpha", "beta", "paired",
    /// "unpaired"), when the file has it (since 0.15).
    pub fn frontier_efos(&self, analysis: &str, channel: &str) -> Option<FrontierEfos> {
        let value = self.raw.pointer(&format!("/analyses/{analysis}/{channel}/frontier_efos"))?;
        serde_json::from_value(value.clone()).ok()
    }

    /// The EFOs of each channel of an EOS or GEOS analysis, with their
    /// occupations and the electrons assigned to them: what the occupation
    /// diagram draws. EOS: "alpha" and "beta" (beta marked when it is the
    /// same as alpha, and left out without electrons); GEOS: "paired" (with
    /// the negative EFOs, below zero) and "unpaired". Empty for an analysis
    /// not in the file.
    pub fn efo_channels(&self, analysis: &str) -> Vec<EfoChannel> {
        let Some(block) = self.raw.pointer(&format!("/analyses/{analysis}")) else { return Vec::new() };
        let names: &[&str] = if analysis == "geos" { &["paired", "unpaired"] } else { &["alpha", "beta"] };
        let column = |table: &Value, key: &str| -> Vec<Value> { table.pointer(&format!("/data/{key}")).and_then(|v| v.as_array()).cloned().unwrap_or_default() };
        let points = |table: &Value, negative: bool| -> Vec<EfoPoint> {
            // Gross occupations; where only the net ones are written
            // (Löwdin, NAO, IAO, QTAIM: atoms that don't overlap) they are
            // the gross ones.
            let gross = if table.pointer("/data/gross").is_some() { column(table, "gross") } else { column(table, "net") };
            let (fragments, electrons, fchk, fit) = (column(table, "fragments"), column(table, "electrons"), column(table, "fchk_column"), column(table, "fit_percent"));
            (0..gross.len())
                .filter_map(|i| {
                    Some(EfoPoint {
                        fragments: fragments.get(i).and_then(|f| f.as_array()).map(|f| f.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect()).unwrap_or_default(),
                        occupation: gross[i].as_f64()?,
                        electrons: electrons.get(i).and_then(|e| e.as_f64()).unwrap_or(0.0),
                        fchk_column: fchk.get(i).and_then(|c| c.as_u64()).map(|c| c as usize),
                        fit_percent: fit.get(i).and_then(|c| c.as_f64()),
                        negative,
                    })
                })
                .collect()
        };
        let mut channels = Vec::new();
        for &name in names {
            let Some(channel) = block.get(name) else { continue };
            let same_as_alpha = channel.get("same_as_alpha").and_then(|v| v.as_bool()).unwrap_or(false);
            if channel.get("no_electrons").and_then(|v| v.as_bool()).unwrap_or(false) {
                continue;
            }
            if same_as_alpha {
                if let Some(alpha) = channels.iter_mut().find(|c: &&mut EfoChannel| c.name == "alpha") {
                    alpha.same_for_beta = true;
                }
                continue;
            }
            let Some(table) = channel.get("efos") else { continue };
            let mut efos = points(table, false);
            if name == "paired"
                && let Some(negative) = block.get("negative_efos")
            {
                efos.extend(points(negative, true));
            }
            if efos.is_empty() {
                continue;
            }
            channels.push(EfoChannel {
                name: name.to_string(),
                beta_orbitals: table.get("fchk_orbitals").and_then(|v| v.as_str()) == Some("beta"),
                full: if name == "paired" { 2.0 } else { 1.0 },
                efos,
                reliability_percent: channel.get("reliability_percent").and_then(|v| v.as_f64()),
                frontier: self.frontier_efos(analysis, name),
                same_for_beta: false,
            });
        }
        channels
    }

    /// The numbers of the array at a JSON Pointer of the file (`null`s
    /// kept as None); empty if there is none.
    pub fn raw_numbers(&self, pointer: &str) -> Vec<Option<f64>> {
        self.raw.pointer(pointer).and_then(|v| v.as_array()).map(|a| a.iter().map(|x| x.as_f64()).collect()).unwrap_or_default()
    }

    pub fn orbital_sets(&self) -> Vec<OrbitalSet> {
        let mut sets = Vec::new();
        for analysis in ["eos", "geos", "oslo"] {
            let base = format!("/analyses/{analysis}");
            let Some(block) = self.raw.pointer(&base) else { continue };
            let Some(file) = block.get("orbital_file").and_then(Value::as_str) else { continue };
            let file_id = block.get("orbital_file_id").and_then(Value::as_str).map(str::to_string);
            let unweighted_file = block.get("orbital_file_unweighted").and_then(Value::as_str).map(str::to_string);
            let mut set = OrbitalSet { analysis: analysis.to_string(), preortho: false, file: file.to_string(), unweighted_file, file_id, alpha: Vec::new(), beta: Vec::new(), beta_note: None, frontier: None };
            let beta = block.get("beta");
            if beta.and_then(|b| b.get("same_as_alpha")).and_then(Value::as_bool) == Some(true) {
                set.beta_note = Some("The \u{3b2} orbitals are the same as the \u{3b1} ones.".to_string());
            } else if beta.and_then(|b| b.get("no_electrons")).and_then(Value::as_bool) == Some(true) {
                set.beta_note = Some("No \u{3b2} electrons.".to_string());
            }
            // Every table of orbitals in the block that says which block
            // of the orbital file it describes (`fchk_orbitals`).
            for (path, t) in orbital_tables(block, "") {
                let labels = match t.fchk_orbitals.as_deref() {
                    Some("alpha") => &mut set.alpha,
                    Some("beta") => &mut set.beta,
                    _ => continue,
                };
                let negative = path.ends_with("negative_efos");
                for row in 0..t.n_rows {
                    let Some(column) = t.number("fchk_column", row) else { continue };
                    let index = column as usize;
                    if index == 0 {
                        continue;
                    }
                    let fragments: Vec<u32> = t.numbers("fragments", row).unwrap_or_default().iter().map(|f| *f as u32).collect();
                    let shares = t.numbers("shares", row).unwrap_or_else(|| vec![1.0; fragments.len()]);
                    let detail = if analysis == "oslo" {
                        OrbitalDetail::Oslo { iteration: t.number("iteration", row), foli: t.number("foli", row) }
                    } else {
                        OrbitalDetail::Efo {
                            net: t.number("net", row),
                            gross: t.number("gross", row),
                            fit_percent: t.number("fit_percent", row).or_else(|| t.number("recovered_percent", row)),
                            electrons: t.number("electrons", row),
                            negative,
                        }
                    };
                    if labels.len() < index {
                        labels.resize(index, None);
                    }
                    labels[index - 1] = Some(OrbitalLabel { fragments, shares, detail });
                }
            }
            // The frontier EFOs of each channel, through the row of the
            // channel's EFO table they name.
            for channel in ["alpha", "beta", "paired", "unpaired"] {
                let Some(frontier) = self.frontier_efos(analysis, channel) else { continue };
                let Some(table) = block.pointer(&format!("/{channel}/efos")).and_then(|t| serde_json::from_value::<TableObject>(t.clone()).ok()) else { continue };
                let beta = table.fchk_orbitals.as_deref() == Some("beta");
                let orbitals = set.frontier.get_or_insert_with(Vec::new);
                let lists = [(FrontierKind::LastOccupied, &frontier.last_occupied), (FrontierKind::FirstUnoccupied, &frontier.first_unoccupied)];
                for (kind, list) in lists {
                    for efo in list {
                        let Some(column) = efo.efo_row.checked_sub(1).and_then(|row| table.number("fchk_column", row)) else { continue };
                        if column >= 1.0 {
                            orbitals.push(FrontierOrbital { beta, index: column as usize - 1, kind, occupation: efo.occupation });
                        }
                    }
                }
            }
            // The same OSLOs before orthogonalization, labeled alike.
            if let Some(preortho) = block.get("orbital_file_preortho").and_then(Value::as_str) {
                let before = OrbitalSet { preortho: true, file: preortho.to_string(), unweighted_file: None, ..set.clone() };
                sets.push(set);
                sets.push(before);
            } else {
                sets.push(set);
            }
        }
        sets
    }
}

/// The ENPART (IQA) energy partitioning (since 0.10; correlated
/// wavefunctions since 0.11): what describes the run, beside the term
/// matrices and atomic energies the index lists. Every field is optional:
/// a run stopped inside ENPART writes the block with `functional` only.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Enpart {
    /// "Hartree-Fock", "KS-DFT", "CASSCF" or "CISD".
    pub wavefunction: Option<String>,
    pub formalism: Option<String>,
    pub functional: Option<EnpartFunctional>,
    /// The bond order below which a pair's exchange-correlation comes from
    /// the multipolar expansion.
    pub pair_threshold: Option<f64>,
    /// Those pairs, 1-based `[A, B]`.
    #[serde(default)]
    pub multipolar_pairs: Vec<[usize; 2]>,
    pub total_energy: Option<f64>,
    /// The energy of the `.fchk`.
    pub reference_energy: Option<f64>,
    pub integration_error: Option<f64>,
    pub integration_error_kcal: Option<f64>,
    /// The interaction energy with an external static field (since 0.12;
    /// `None` without a field). Not an IQA term; the `.fchk` energy
    /// includes it: integration_error = total + field - reference.
    pub field_energy: Option<f64>,
    pub two_electron_integration: Option<TwoElectronIntegration>,
    /// Integration errors of the one-electron terms (with reference
    /// energies in the `.fchk`).
    #[serde(skip)]
    pub electron_nuclear_error_kcal: Option<f64>,
    #[serde(skip)]
    pub kinetic_error_kcal: Option<f64>,
    /// The terms written, in the file's order ("electron_nuclear", ...,
    /// "total", "exchange", "correlation", "classical_interaction").
    #[serde(skip)]
    pub terms: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct EnpartFunctional {
    /// The predefined keyword of `# ENPART`, or "LIBRARY".
    pub keyword: Option<String>,
    #[serde(default)]
    pub components: Vec<FunctionalComponent>,
    /// 0 for a pure functional.
    pub exact_exchange_fraction: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct FunctionalComponent {
    pub libxc_id: Option<u32>,
    pub name: Option<String>,
    /// "exchange", "correlation", "exchange-correlation".
    pub kind: Option<String>,
    /// "LDA", "GGA", "hybrid GGA", "meta-GGA", ...
    pub family: Option<String>,
}

/// The quality of the two-electron integration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct TwoElectronIntegration {
    /// The electron-electron energy and its error on the first grid.
    pub energy: Option<f64>,
    pub error_kcal: Option<f64>,
    pub tolerance_kcal: Option<f64>,
    /// "applied", "not needed" or "no reference energy".
    pub zero_error_correction: Option<String>,
    pub rotated_grid_error_kcal: Option<f64>,
    pub damping: Option<f64>,
    pub corrected_energy: Option<f64>,
    pub corrected_error_kcal: Option<f64>,
}

impl Enpart {
    /// Whether atoms `a` and `b` (0-based) are a pair whose
    /// exchange-correlation comes from the multipolar expansion.
    pub fn is_multipolar(&self, a: usize, b: usize) -> bool {
        self.multipolar_pairs.iter().any(|&[x, y]| (x == a + 1 && y == b + 1) || (x == b + 1 && y == a + 1))
    }

    /// Whether two fragments' interaction includes a multipolar atom pair
    /// (one atom in each).
    pub fn has_multipolar_pair(&self, a: &Fragment, b: &Fragment) -> bool {
        self.multipolar_pairs.iter().any(|&[x, y]| (a.atoms.contains(&x) && b.atoms.contains(&y)) || (a.atoms.contains(&y) && b.atoms.contains(&x)))
    }
}

/// The ENPART terms that are matrices, in the order a menu lists them.
pub const ENPART_TERMS: [&str; 11] = [
    "total",
    "classical_interaction",
    "xc",
    "exchange",
    "correlation",
    "coulomb",
    "exact_exchange_share",
    "xc_dft",
    "electron_nuclear",
    "nuclear_repulsion",
    "kinetic",
];

impl ApostResults {
    /// The ENPART block, if the run wrote one.
    pub fn enpart(&self) -> Option<Enpart> {
        let block = self.raw.pointer("/analyses/enpart")?;
        let mut enpart: Enpart = serde_json::from_value(block.clone()).ok()?;
        let error = |term: &str| block.get(term).and_then(|t| t.get("integration_error_kcal")).and_then(Value::as_f64);
        enpart.electron_nuclear_error_kcal = error("electron_nuclear");
        enpart.kinetic_error_kcal = error("kinetic");
        enpart.terms = ENPART_TERMS.iter().filter(|t| block.get(**t).and_then(|v| v.get("atoms")).is_some()).map(|t| t.to_string()).collect();
        Some(enpart)
    }
}

/// Parses the text of a results file. Checks `schema` and the major
/// version first, so a file from an incompatible APOST-3D gets a clear
/// message instead of an error about some key it doesn't recognize.
pub fn parse_apost_results(text: &str) -> Result<ApostResults, String> {
    let value: Value = serde_json::from_str(text).map_err(|err| format!("not valid JSON ({err})"))?;
    if value.get("schema").and_then(Value::as_str) != Some(RESULTS_SCHEMA) {
        return Err("not an APOST-3D results file".to_string());
    }
    let version = value.get("schema_version").and_then(Value::as_str).unwrap_or("");
    let major = version.split('.').next().and_then(|m| m.parse::<u32>().ok());
    match major {
        Some(m) if SUPPORTED_SCHEMA_MAJORS.contains(&m) => {}
        Some(_) => {
            return Err(format!(
                "written in results-file version {version}, which this APOST-3Dview does not know \
                 (it reads versions up to {}.x). Please update APOST-3Dview.",
                SUPPORTED_SCHEMA_MAJORS.end()
            ));
        }
        None => return Err(format!("unreadable schema_version \"{version}\"")),
    }
    let mut results: ApostResults = serde_json::from_value(value.clone()).map_err(|err| format!("unexpected content ({err})"))?;
    results.raw = value;
    results.validate()?;
    // Keep only the quantities that can actually be shown; a broken entry
    // is reported, not fatal for the rest of the file.
    let (mut kept, mut problems) = (Vec::new(), Vec::new());
    for entry in std::mem::take(&mut results.index) {
        match results.quantity(&entry) {
            Ok(_) => kept.push(entry),
            Err(err) => problems.push(err),
        }
    }
    results.index = kept;
    results.index_problems = problems;
    Ok(results)
}

pub fn load_apost_results(path: &Path) -> Result<ApostResults, String> {
    let text = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    parse_apost_results(&text)
}

/// Whether a file name ends in `.apost.json` (any letter case).
pub fn is_results_file(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_ascii_lowercase().ends_with(RESULTS_SUFFIX))
}

/// `/dir/X.fchk` -> `/dir/X.apost.json`. An APOST-3D job `X` always reads
/// `X.fchk`, and writes its results under the same name.
pub fn results_path_for(wavefunction_path: &Path) -> PathBuf {
    let stem = wavefunction_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    wavefunction_path.with_file_name(format!("{stem}{RESULTS_SUFFIX}"))
}

/// The results file for `/dir/X.fchk`, if one exists. A leftover
/// `X.apost.json.tmp` (a run that crashed) is never matched.
pub fn find_results_for(wavefunction_path: &Path) -> Option<PathBuf> {
    let path = results_path_for(wavefunction_path);
    path.is_file().then_some(path)
}

/// The job name a results file was written under: its file name without
/// `.apost.json`.
fn job_stem(results_path: &Path) -> Option<String> {
    let name = results_path.file_name()?.to_str()?;
    let cut = name.len().checked_sub(RESULTS_SUFFIX.len())?;
    name.is_char_boundary(cut).then(|| name[..cut].to_string())
}

/// The existing file `dir/name`, trying `name` as written, then its bare
/// file name. Since schema 0.2 names are always bare; the second try is a
/// fallback for files written by 0.1.
fn existing_beside(dir: &Path, name: &str) -> Option<PathBuf> {
    let as_written = dir.join(name);
    if as_written.is_file() {
        return Some(as_written);
    }
    let bare = dir.join(Path::new(name).file_name()?);
    bare.is_file().then_some(bare)
}

/// The `.fchk` a results file was computed from, if it exists next to it
/// (APOST-3D keeps them in the same folder): `run.wavefunction_file`, else
/// `<job>.fchk` (for a renamed results file).
pub fn wavefunction_path_for(results_path: &Path, results: &ApostResults) -> Option<PathBuf> {
    let dir = results_path.parent()?;
    let named = results.run.as_ref().and_then(|r| r.wavefunction_file.as_deref());
    named
        .and_then(|name| existing_beside(dir, name))
        .or_else(|| job_stem(results_path).and_then(|stem| existing_beside(dir, &format!("{stem}.fchk"))))
}

/// The text report `<job>.apost` next to a results file, if it exists.
/// APOST-3D writes the report to standard output, so its name is a
/// convention, not something the results file records.
pub fn report_path_for(results_path: &Path, results: &ApostResults) -> Option<PathBuf> {
    let dir = results_path.parent()?;
    let job = results.run.as_ref().and_then(|r| r.job_name.clone());
    [job, job_stem(results_path)].into_iter().flatten().find_map(|name| existing_beside(dir, &format!("{name}.apost")))
}

/// Whether a results file belongs to a `.fchk`: same atoms in the same
/// order and positions, same number of basis functions, same SCF energy.
/// Geometry alone is not enough, since several calculations often share
/// one geometry. `Err` gives the first difference found, as a sentence.
/// A results file without a molecule block (a run that stopped while
/// reading its input) has nothing atom-related to contradict and passes.
pub fn check_against_fchk(results: &ApostResults, fchk: &FchkSummary) -> Result<(), String> {
    if let Some(molecule) = &results.molecule {
        if molecule.n_atoms != fchk.atomic_numbers.len() {
            return Err(format!("the results have {} atoms, the .fchk has {}", molecule.n_atoms, fchk.atomic_numbers.len()));
        }
        for (index, (&a, &b)) in molecule.atomic_numbers.iter().zip(&fchk.atomic_numbers).enumerate() {
            if a != b {
                return Err(format!("atom {} has atomic number {a} in the results but {b} in the .fchk", index + 1));
            }
        }
        for (index, (a, b)) in molecule.coordinates_bohr.iter().zip(&fchk.coordinates_bohr).enumerate() {
            let distance = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            if distance > COORDINATE_TOLERANCE_BOHR {
                return Err(format!("atom {} is {distance:.4} bohr away from its position in the .fchk", index + 1));
            }
        }
    }
    let summary = results.wavefunction.as_ref();
    if let (Some(a), Some(b)) = (summary.and_then(|w| w.n_basis_functions), fchk.n_basis_functions)
        && a != b
    {
        return Err(format!("the results used {a} basis functions, the .fchk has {b}"));
    }
    if let (Some(a), Some(b)) = (summary.and_then(|w| w.energy_au), fchk.scf_energy)
        && (a - b).abs() > ENERGY_TOLERANCE_AU
    {
        return Err(format!("the results were computed from an energy of {a:.6} hartree, the .fchk has {b:.6}"));
    }
    Ok(())
}

/// Whether an analysis orbital file belongs to the main `.fchk`: the
/// same atoms at the same positions and the same number of basis
/// functions (it is a copy of it with other orbitals). `Err` gives the
/// first difference.
pub fn check_orbital_file(main: &FchkSummary, orbitals: &FchkSummary) -> Result<(), String> {
    if main.atomic_numbers != orbitals.atomic_numbers {
        return Err("its atoms differ from the open .fchk".to_string());
    }
    for (index, (a, b)) in main.coordinates_bohr.iter().zip(&orbitals.coordinates_bohr).enumerate() {
        let distance = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        if distance > COORDINATE_TOLERANCE_BOHR {
            return Err(format!("atom {} is not where it is in the open .fchk", index + 1));
        }
    }
    if main.n_basis_functions != orbitals.n_basis_functions {
        return Err(format!("it has {:?} basis functions, the open .fchk {:?}", orbitals.n_basis_functions, main.n_basis_functions));
    }
    Ok(())
}

/// The tables of orbitals under `value` with their path, in file order.
fn orbital_tables(value: &Value, path: &str) -> Vec<(String, TableObject)> {
    let Some(object) = value.as_object() else { return Vec::new() };
    if object.get("rows").and_then(Value::as_str) == Some("orbital") {
        return serde_json::from_value(value.clone()).map(|t| vec![(path.to_string(), t)]).unwrap_or_default();
    }
    object.iter().flat_map(|(key, child)| orbital_tables(child, &format!("{path}/{key}"))).collect()
}

/// The run id on the first line of an orbital `.fchk` file
/// ("APOST-3D OSLOs, run <id>").
pub fn orbital_file_run_id(path: &Path) -> std::io::Result<Option<String>> {
    use std::io::BufRead;
    let mut line = String::new();
    std::io::BufReader::new(std::fs::File::open(path)?).read_line(&mut line)?;
    Ok(line.trim_end().rsplit_once(", run ").map(|(_, id)| id.trim().to_string()))
}

/// Refuses an orbital file left from another run of the same molecule:
/// its first line must carry the run id the results expect.
pub fn check_orbital_file_id(expected: Option<&str>, found: Option<&str>) -> Result<(), String> {
    match (expected, found) {
        (None, _) => Ok(()),
        (Some(e), Some(f)) if e == f => Ok(()),
        (Some(e), Some(f)) => Err(format!("it was written by another APOST-3D run (run {f}, the results are from run {e})")),
        (Some(_), None) => Err("it carries no APOST-3D run id on its first line, so it can't be matched with these results".to_string()),
    }
}

/// Atoms (0-based) that belong to no fragment, or to more than one.
#[derive(Debug, Default, PartialEq)]
pub struct FragmentCoverage {
    pub unassigned: Vec<usize>,
    pub shared: Vec<usize>,
}

pub fn fragment_coverage(n_atoms: usize, fragments: &[Fragment]) -> FragmentCoverage {
    let mut count = vec![0usize; n_atoms];
    for fragment in fragments {
        for &atom in &fragment.atoms {
            if let Some(c) = atom.checked_sub(1).and_then(|i| count.get_mut(i)) {
                *c += 1;
            }
        }
    }
    let unassigned = (0..n_atoms).filter(|&i| count[i] == 0).collect();
    let shared = (0..n_atoms).filter(|&i| count[i] > 1).collect();
    FragmentCoverage { unassigned, shared }
}

/// For each atom (0-based), the position in `fragments` of the first
/// fragment that contains it.
pub fn fragment_of_atom(n_atoms: usize, fragments: &[Fragment]) -> Vec<Option<usize>> {
    let mut owner = vec![None; n_atoms];
    for (position, fragment) in fragments.iter().enumerate() {
        for &atom in &fragment.atoms {
            if let Some(slot) = atom.checked_sub(1).and_then(|i| owner.get_mut(i)) {
                slot.get_or_insert(position);
            }
        }
    }
    owner
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real `H2O-Dimer-RHF.apost.json` written by APOST-3D (schema 0.1),
    /// trimmed of its input text.
    const DIMER: &str = r##"{
      "schema": "apost3d-results",
      "schema_version": "0.1",
      "program": {"name": "APOST-3D", "version": "5.0"},
      "wavefunction": {"formalism": "restricted", "method": "Hartree-Fock", "n_basis_functions": 48,
        "n_electrons": 20, "n_alpha": 10, "n_beta": 10, "energy_au": -1.5206236833536570E+002},
      "input": {"text": "# METHOD\nTFVC\n", "atomic_definition": {"keyword": "TFVC",
        "name": "Topological fuzzy Voronoi cells", "space": "real", "default": false}},
      "molecule": {"n_atoms": 6, "atomic_numbers": [8, 1, 1, 8, 1, 1], "symbols": ["O", "H", "H", "O", "H", "H"],
        "nuclear_charges": [8.0, 1.0, 1.0, 8.0, 1.0, 1.0],
        "coordinates_bohr": [
          [-2.6201562900000002E+000, -9.3919388400000000E-004, 2.1352771400000001E-001],
          [-3.2523263700000000E+000, 1.4433388000000000E+000, -6.8377094199999999E-001],
          [-3.2552856900000000E+000, -1.4363260300000000E+000, -6.9585763000000000E-001],
          [2.8519142000000000E+000, 1.0110034799999999E-003, -2.2826379799999999E-001],
          [3.6013795800000001E+000, -6.3532592299999999E-003, 1.4196473000000001E+000],
          [1.0521787199999999E+000, -1.2321014300000000E-003, 7.7868054699999995E-002]]},
      "fragments": [{"id": 1, "atoms": [1, 2, 3]}, {"id": 2, "atoms": [4, 5, 6]}],
      "analyses": {},
      "run": {"job_name": "H2O-Dimer-RHF", "input_file": "H2O-Dimer-RHF.inp",
        "wavefunction_file": "H2O-Dimer-RHF.fchk", "threads": 8, "status": "normal", "stop_message": null}
    }"##;

    fn dimer() -> ApostResults {
        parse_apost_results(DIMER).unwrap()
    }

    fn edited(f: impl FnOnce(&mut Value)) -> String {
        let mut value: Value = serde_json::from_str(DIMER).unwrap();
        f(&mut value);
        value.to_string()
    }

    fn matching_fchk() -> FchkSummary {
        let r = dimer();
        let m = r.molecule.unwrap();
        FchkSummary {
            atomic_numbers: m.atomic_numbers,
            coordinates_bohr: m.coordinates_bohr,
            n_basis_functions: Some(48),
            scf_energy: Some(-152.0623683353657),
            nuclear_charges: None,
        }
    }

    #[test]
    fn reads_every_block() {
        let r = dimer();
        assert!(!r.stopped());
        assert_eq!(r.program.as_ref().unwrap().version.as_deref(), Some("5.0"));
        assert_eq!(r.wavefunction.as_ref().unwrap().n_basis_functions, Some(48));
        assert_eq!(r.input.as_ref().unwrap().atomic_definition.as_ref().unwrap().space.as_deref(), Some("real"));
        assert_eq!(r.fragments().len(), 2);
        assert_eq!(r.fragments()[1].atoms, vec![4, 5, 6]);
        assert!(r.analysis_names().is_empty());
        let molecule = r.molecule().unwrap();
        assert_eq!(molecule.atomic_numbers.len(), 6);
        assert!((molecule.positions[0].x as f64 - -2.62015629 * crate::units::ANGSTROM_PER_BOHR).abs() < 1e-5);
    }

    #[test]
    fn ignores_unknown_keys_and_accepts_newer_minor_versions() {
        let text = edited(|v| {
            v["schema_version"] = "0.7".into();
            v["something_new"] = serde_json::json!({"a": 1});
            v["run"]["host"] = "cluster".into();
            v["analyses"]["populations"] = serde_json::json!({"atoms": {}});
        });
        let r = parse_apost_results(&text).unwrap();
        assert_eq!(r.analysis_names(), vec!["populations"]);
    }

    /// The GEOS occupation distance of the 5.0.2 reference run
    /// NaBH3--B3LYP-GEOS (20 electrons, as the dimer here), as APOST-3D
    /// 5.0.2 (schema 1.2), 5.0.1 (1.1) and 5.0 (1.0) write it: every
    /// version gives the same d_occ, Delta only from 1.1 on.
    #[test]
    fn geos_occupation_distance_from_every_schema_version() {
        const RMSD: f64 = 0.2739273147983472;
        const D_OCC: f64 = 1.225040193566177;
        const DELTA: f64 = 0.199078602111745;
        let with_geos = |version: &str, geos: Value| {
            parse_apost_results(&edited(|v| {
                v["schema_version"] = version.into();
                v["analyses"]["geos"] = geos;
            }))
            .unwrap()
            .geos_occupation_distance()
        };
        let v12 = with_geos("1.2", serde_json::json!({"rmsd": RMSD, "d_occ": D_OCC, "delta_d_occ": DELTA})).unwrap();
        let v11 = with_geos("1.1", serde_json::json!({"rmsd": RMSD, "rsd": D_OCC, "delta_rsd": DELTA})).unwrap();
        let v10 = with_geos("1.0", serde_json::json!({"rmsd": RMSD})).unwrap();
        assert_eq!(v12, GeosDistance { d_occ: D_OCC, delta_d_occ: Some(DELTA), from: "d_occ" });
        assert_eq!(v11, GeosDistance { d_occ: D_OCC, delta_d_occ: Some(DELTA), from: "rsd" });
        assert_eq!(v10.from, "rmsd");
        assert_eq!(v10.delta_d_occ, None);
        assert!((v10.d_occ - D_OCC).abs() < 1e-12, "{} vs {D_OCC}", v10.d_occ);
        // No move tried: Delta is null.
        let no_move = with_geos("1.2", serde_json::json!({"rmsd": RMSD, "d_occ": D_OCC, "delta_d_occ": null})).unwrap();
        assert_eq!(no_move.delta_d_occ, None);
        // No GEOS, or no number at all.
        assert_eq!(dimer().geos_occupation_distance(), None);
        assert_eq!(with_geos("1.2", serde_json::json!({"rmsd": null, "d_occ": null})), None);
    }

    #[test]
    fn refuses_an_unknown_major_version_with_a_clear_message() {
        let err = parse_apost_results(&edited(|v| v["schema_version"] = "2.0".into())).unwrap_err();
        assert!(err.contains("version 2.0") && err.contains("up to 1.x") && err.contains("update APOST-3Dview"), "{err}");
    }

    /// The release format (1.x) is read like the last development one.
    #[test]
    fn reads_the_release_version() {
        for version in ["1.0", "1.3"] {
            parse_apost_results(&edited(|v| v["schema_version"] = version.into())).unwrap_or_else(|e| panic!("{version}: {e}"));
        }
    }

    #[test]
    fn refuses_other_json() {
        assert_eq!(parse_apost_results(r#"{"a": 1}"#).unwrap_err(), "not an APOST-3D results file");
        assert!(parse_apost_results("{").unwrap_err().starts_with("not valid JSON"));
    }

    #[test]
    fn reads_a_run_that_stopped_before_the_molecule() {
        let text = r#"{"schema": "apost3d-results", "schema_version": "0.1",
            "program": {"name": "APOST-3D", "version": "5.0"},
            "run": {"job_name": "x", "status": "stopped", "stop_message": "UNKNOWN KEYWORD"}}"#;
        let r = parse_apost_results(text).unwrap();
        assert!(r.stopped());
        assert!(r.molecule().is_none() && r.fragments().is_empty());
        assert!(check_against_fchk(&r, &matching_fchk()).is_ok());
    }

    #[test]
    fn rejects_inconsistent_content() {
        let err = parse_apost_results(&edited(|v| v["molecule"]["atomic_numbers"] = serde_json::json!([8, 1]))).unwrap_err();
        assert!(err.contains("per atom"), "{err}");
        let err = parse_apost_results(&edited(|v| v["fragments"][1]["atoms"] = serde_json::json!([4, 7]))).unwrap_err();
        assert!(err.contains("atom 7"), "{err}");
    }

    #[test]
    fn consistency_check_against_the_fchk() {
        let r = dimer();
        assert!(check_against_fchk(&r, &matching_fchk()).is_ok());

        let mut fchk = matching_fchk();
        fchk.coordinates_bohr[4][2] += 5e-5;
        assert!(check_against_fchk(&r, &fchk).is_ok(), "below tolerance");
        fchk.coordinates_bohr[4][2] += 2e-4;
        assert!(check_against_fchk(&r, &fchk).unwrap_err().starts_with("atom 5 "));

        let mut fchk = matching_fchk();
        fchk.atomic_numbers.swap(0, 1);
        assert!(check_against_fchk(&r, &fchk).unwrap_err().contains("atom 1 has atomic number 8"));

        let mut fchk = matching_fchk();
        fchk.atomic_numbers.pop();
        fchk.coordinates_bohr.pop();
        assert!(check_against_fchk(&r, &fchk).unwrap_err().contains("6 atoms"));

        let mut fchk = matching_fchk();
        fchk.n_basis_functions = Some(58);
        assert!(check_against_fchk(&r, &fchk).unwrap_err().contains("basis functions"));

        let mut fchk = matching_fchk();
        fchk.scf_energy = Some(-152.8537536222573);
        assert!(check_against_fchk(&r, &fchk).unwrap_err().contains("energy"));
        fchk.scf_energy = None;
        assert!(check_against_fchk(&r, &fchk).is_ok(), "no energy to compare (Q-Chem)");
    }

    #[test]
    fn fragment_coverage_and_ownership() {
        let fragments = vec![Fragment { id: 1, atoms: vec![1, 2] }, Fragment { id: 2, atoms: vec![2, 4] }];
        assert_eq!(fragment_coverage(5, &fragments), FragmentCoverage { unassigned: vec![2, 4], shared: vec![1] });
        assert_eq!(fragment_of_atom(5, &fragments), vec![Some(0), Some(0), None, Some(1), None]);
        assert_eq!(fragment_coverage(6, dimer().fragments()), FragmentCoverage::default());
    }

    #[test]
    fn index_entries_with_the_wrong_shape_are_set_aside() {
        let text = edited(|v| {
            v["schema_version"] = "0.3".into();
            v["analyses"]["populations"] = serde_json::json!({"atoms": {"charges": [0.1, 0.2, 0.3, 0.4, 0.5, 0.6], "short": [1.0]}});
            v["index"] = serde_json::json!([
                {"id": "populations.atoms.charges", "analysis": "populations", "spin": null, "path": "/analyses/populations/atoms/charges",
                 "kind": "atom_vector", "title": "Atomic charges (TFVC)", "unit": null, "decimals": 6},
                {"id": "populations.atoms.short", "analysis": "populations", "spin": null, "path": "/analyses/populations/atoms/short",
                 "kind": "atom_vector", "title": "Short", "unit": null, "decimals": 6},
                {"id": "x.y", "analysis": "x", "spin": null, "path": "/analyses/x/y", "kind": "table", "title": "A table", "unit": null, "decimals": 6}
            ]);
        });
        let r = parse_apost_results(&text).unwrap();
        assert_eq!(r.index.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["populations.atoms.charges"]);
        assert_eq!(r.index_problems.len(), 2);
        assert!(parse_apost_results(DIMER).unwrap().index.is_empty(), "0.1/0.2 files have no index");
    }

    #[test]
    fn comparison_values_are_marked_by_their_role() {
        let entry = |role: Option<&str>| IndexEntry {
            id: "populations.mulliken.atoms.charges".into(),
            analysis: None,
            spin: None,
            path: String::new(),
            kind: QuantityKind::AtomVector,
            title: String::new(),
            unit: None,
            decimals: None,
            role: role.map(Into::into),
            signed: Some(true),
            change: false,
        };
        assert!(entry(Some("comparison")).is_comparison());
        assert!(!entry(None).is_comparison(), "only the role decides (0.4)");
    }

    #[test]
    fn discovery_next_to_the_fchk() {
        let dir = std::env::temp_dir().join(format!("apost3dview-discovery-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fchk = dir.join("job.fchk");
        assert_eq!(results_path_for(&fchk), dir.join("job.apost.json"));
        assert!(is_results_file(Path::new("/a/Job.APOST.JSON")) && !is_results_file(Path::new("/a/job.json")));

        std::fs::write(dir.join("job.apost.json.tmp"), "{}").unwrap();
        assert_eq!(find_results_for(&fchk), None, "a crashed run's .tmp is never used");
        std::fs::write(dir.join("job.apost.json"), DIMER).unwrap();
        assert_eq!(find_results_for(&fchk), Some(dir.join("job.apost.json")));

        // The results name H2O-Dimer-RHF.fchk; only job.fchk exists, which is
        // found through the results file's own name.
        let json = dir.join("job.apost.json");
        let r = dimer();
        assert_eq!(wavefunction_path_for(&json, &r), None);
        std::fs::write(&fchk, "").unwrap();
        assert_eq!(wavefunction_path_for(&json, &r), Some(fchk.clone()));
        std::fs::write(dir.join("H2O-Dimer-RHF.fchk"), "").unwrap();
        assert_eq!(wavefunction_path_for(&json, &r), Some(dir.join("H2O-Dimer-RHF.fchk")));

        assert_eq!(report_path_for(&json, &r), None);
        std::fs::write(dir.join("H2O-Dimer-RHF.apost"), "").unwrap();
        assert_eq!(report_path_for(&json, &r), Some(dir.join("H2O-Dimer-RHF.apost")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
