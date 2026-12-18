use std::io;
use crate::units::angstrom_from_bohr;
use std::path::Path;

use glam::Vec3;

use crate::element::element_data;
use crate::fchk::parse_fchk_summary;

/// A bond's order, when it is known: set in the Build window, added with
/// it, or from a file or group that records it. Bonds found by distance
/// have none (`None`): their order isn't guessed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BondOrder {
    Single,
    Double,
    Triple,
    /// In an aromatic ring: 1.5.
    Aromatic,
}

impl BondOrder {
    /// The order as a number (aromatic 1.5).
    pub fn value(self) -> f64 {
        match self {
            BondOrder::Single => 1.0,
            BondOrder::Double => 2.0,
            BondOrder::Triple => 3.0,
            BondOrder::Aromatic => 1.5,
        }
    }

    /// The order of a number (1, 1.5, 2, 3), if it is one.
    pub fn from_value(value: f64) -> Option<Self> {
        [BondOrder::Single, BondOrder::Aromatic, BondOrder::Double, BondOrder::Triple].into_iter().find(|o| (o.value() - value).abs() < 1e-6)
    }

    /// How sessions write it: "1", "2", "3", "aromatic".
    pub fn name(self) -> &'static str {
        match self {
            BondOrder::Single => "1",
            BondOrder::Double => "2",
            BondOrder::Triple => "3",
            BondOrder::Aromatic => "aromatic",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [BondOrder::Single, BondOrder::Double, BondOrder::Triple, BondOrder::Aromatic].into_iter().find(|o| o.name() == name)
    }
}

#[derive(Clone, PartialEq)]
pub struct Bond {
    pub atom_a: usize,
    pub atom_b: usize,
    /// `None`: not known (found by distance).
    pub order: Option<BondOrder>,
}

impl Bond {
    /// A bond of unknown order.
    pub fn new(atom_a: usize, atom_b: usize) -> Self {
        Self { atom_a, atom_b, order: None }
    }
}

#[derive(Clone, PartialEq)]
pub struct Molecule {
    pub atomic_numbers: Vec<u32>,
    /// Angstrom.
    pub positions: Vec<Vec3>,
    pub bonds: Vec<Bond>,
}

/// Multiplier on the sum of covalent radii for bond perception. Standard
/// value used by most viewers (VMD, Chemcraft, ...) to tolerate slightly
/// stretched bonds without merging non-bonded contacts.
const BOND_TOLERANCE: f32 = 1.2;

/// The longest distance (angstrom) at which atoms of atomic numbers `a` and
/// `b` are taken as bonded.
pub fn bond_cutoff(a: u32, b: u32) -> f32 {
    (element_data(a).covalent_radius + element_data(b).covalent_radius) * BOND_TOLERANCE
}

/// The bonds of atoms at these positions, by distance: every pair closer
/// than `bond_cutoff` (and farther than 0.1 angstrom).
pub fn perceive_bonds(atomic_numbers: &[u32], positions: &[Vec3]) -> Vec<Bond> {
    let mut bonds = Vec::new();
    for i in 0..positions.len() {
        for j in (i + 1)..positions.len() {
            let cutoff = bond_cutoff(atomic_numbers[i], atomic_numbers[j]);
            let distance = positions[i].distance(positions[j]);
            if distance > 0.1 && distance < cutoff {
                bonds.push(Bond::new(i, j));
            }
        }
    }
    bonds
}

impl Molecule {
    pub fn from_atoms(atomic_numbers: Vec<u32>, positions: Vec<Vec3>) -> Self {
        let bonds = perceive_bonds(&atomic_numbers, &positions);
        Self { atomic_numbers, positions, bonds }
    }

    pub fn from_fchk(path: &Path) -> io::Result<Self> {
        let summary = parse_fchk_summary(path)?;
        Ok(Self::from_atoms(summary.atomic_numbers, summary.coordinates_bohr.into_iter().map(angstrom_from_bohr).collect()))
    }

    pub fn from_molden(path: &Path) -> io::Result<Self> {
        let (atomic_numbers, positions) = crate::molden::parse_molden_geometry(path)?;
        Ok(Self::from_atoms(atomic_numbers, positions))
    }

    /// The molecule of a `.wfx` or `.wfn` file.
    pub fn from_aim(path: &Path) -> io::Result<Self> {
        let file = crate::aim::parse_aim(path)?;
        Ok(Self::from_atoms(file.atomic_numbers.clone(), file.positions_angstrom()))
    }

    pub fn bounding_sphere(&self) -> (Vec3, f32) {
        if self.positions.is_empty() {
            return (Vec3::ZERO, 1.0);
        }
        let center = self.positions.iter().fold(Vec3::ZERO, |acc, &p| acc + p) / self.positions.len() as f32;
        let radius = self
            .positions
            .iter()
            .map(|&p| p.distance(center))
            .fold(0.0_f32, f32::max)
            .max(1.0);
        (center, radius)
    }
}
