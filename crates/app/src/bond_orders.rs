//! Bond orders for a whole structure: read from the distances (as Clean
//! reads them), from APOST-3D's bond orders, or cleared. They decide how
//! bonds are drawn (double, triple, aromatic sticks) and what Clean and the
//! builder use. In a Build copy setting them is an edit (undone with
//! Cmd+Z); on an opened file it is a way of showing it, like dashed bonds,
//! kept in sessions, never written to the file.
//!
//! Area: Core (see `areas.rs`).

use apost3dview_core::{BondOrder, Molecule};

use crate::app::App;
use crate::build::Edited;
use crate::state::LoadedStructure;

/// APOST-3D's atomic bond orders rounded to a drawn order: from 2.5
/// triple; from 1.7 double; in a ring from 1.15 aromatic (ferrocene's Cp
/// C-C are 1.23, benzene's about 1.4, a saturated ring's about 1.0);
/// outside rings from 1.5 double; otherwise single.
pub(crate) fn order_from_value(value: f64, in_ring: bool) -> BondOrder {
    match value {
        v if v >= 2.5 => BondOrder::Triple,
        v if v >= 1.7 => BondOrder::Double,
        v if v >= 1.15 && in_ring => BondOrder::Aromatic,
        v if v >= 1.5 => BondOrder::Double,
        _ => BondOrder::Single,
    }
}

/// Whether bond a-b is in a ring of `molecule`'s bonds.
fn in_ring(molecule: &Molecule, a: usize, b: usize) -> bool {
    let n = molecule.atomic_numbers.len();
    let mut neighbors = vec![Vec::new(); n];
    for x in &molecule.bonds {
        if (x.atom_a, x.atom_b) != (a, b) && (x.atom_a, x.atom_b) != (b, a) {
            neighbors[x.atom_a].push(x.atom_b);
            neighbors[x.atom_b].push(x.atom_a);
        }
    }
    let mut seen = vec![false; n];
    let mut stack = vec![a];
    seen[a] = true;
    while let Some(i) = stack.pop() {
        for &j in &neighbors[i] {
            if j == b {
                return true;
            }
            if !seen[j] {
                seen[j] = true;
                stack.push(j);
            }
        }
    }
    false
}

/// "6 aromatic, 1 double" for a status line.
fn summary(orders: &[Option<BondOrder>]) -> String {
    let count = |o: BondOrder| orders.iter().filter(|x| **x == Some(o)).count();
    let parts: Vec<String> = [(BondOrder::Aromatic, "aromatic"), (BondOrder::Double, "double"), (BondOrder::Triple, "triple")]
        .into_iter()
        .filter(|(o, _)| count(*o) > 0)
        .map(|(o, name)| format!("{} {name}", count(o)))
        .collect();
    if parts.is_empty() { "all single".to_string() } else { parts.join(", ") }
}

impl App {
    /// Whether the active structure's APOST-3D results have atomic bond
    /// orders.
    pub(crate) fn has_apost_bond_orders(&self, active: usize) -> bool {
        let structure = &self.structures[active];
        structure.apost.results.as_ref().and_then(|a| a.results.as_ref().ok()).is_some_and(|r| r.entry("bond_orders.atoms.matrix").is_some())
    }

    /// Gives the active structure's bonds these orders (one per bond).
    fn set_all_bond_orders(&mut self, active: usize, orders: Vec<Option<BondOrder>>, what: &str) {
        let text = format!("Bond orders {what}: {}", summary(&orders));
        let apply = |s: &LoadedStructure| {
            let mut molecule = s.molecule.clone();
            for (bond, order) in molecule.bonds.iter_mut().zip(&orders) {
                bond.order = *order;
            }
            molecule
        };
        if self.structures[active].build.is_some() {
            let done = self.edit(|s| {
                let molecule = apply(s);
                Ok(Edited::Changed(apost3dview_build::Placement {
                    atom_map: (0..molecule.atomic_numbers.len()).map(Some).collect(),
                    bond_map: (0..molecule.bonds.len()).map(Some).collect(),
                    added: Vec::new(),
                    molecule,
                }))
            });
            if !done {
                return;
            }
        } else {
            let molecule = apply(&self.structures[active]);
            self.structures[active].molecule = molecule;
            self.rebuild_geometry();
        }
        self.show_status(text);
    }

    /// Orders read from the distances, as Clean reads them (bonds to metals
    /// and hidden bonds left as they are).
    pub(crate) fn bond_orders_from_distances(&mut self, active: usize) {
        let s = &self.structures[active];
        let hidden = s.drawn_hidden_bonds();
        let pairs: Vec<(usize, usize)> = s.molecule.bonds.iter().map(|b| (b.atom_a, b.atom_b)).collect();
        let guessed = apost3dview_build::guess_bond_orders(&s.molecule.atomic_numbers, &s.molecule.positions, &pairs);
        let orders = s.molecule.bonds.iter().zip(guessed).enumerate().map(|(k, (b, g))| if hidden.contains(&k) { b.order } else { g }).collect();
        self.set_all_bond_orders(active, orders, "from distances");
    }

    /// Orders from APOST-3D's atomic bond orders (`order_from_value`);
    /// bonds to metals left unknown.
    pub(crate) fn bond_orders_from_apost(&mut self, active: usize) {
        let s = &self.structures[active];
        let Some(results) = s.apost.results.as_ref().and_then(|a| a.results.as_ref().ok()) else { return };
        let Some(entry) = results.entry("bond_orders.atoms.matrix") else { return };
        let Ok(apost3dview_core::Quantity::Matrix(m)) = results.quantity(entry) else { return };
        let z = &s.molecule.atomic_numbers;
        let orders = s
            .molecule
            .bonds
            .iter()
            .map(|b| {
                if apost3dview_build::is_metal(z[b.atom_a]) || apost3dview_build::is_metal(z[b.atom_b]) {
                    return None;
                }
                m.get(b.atom_a, b.atom_b).map(|v| order_from_value(v, in_ring(&s.molecule, b.atom_a, b.atom_b)))
            })
            .collect();
        self.set_all_bond_orders(active, orders, "from APOST-3D");
    }

    pub(crate) fn clear_bond_orders(&mut self, active: usize) {
        let n = self.structures[active].molecule.bonds.len();
        self.set_all_bond_orders(active, vec![None; n], "cleared");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apost3d_bond_orders_round_to_drawn_orders() {
        assert_eq!(order_from_value(0.95, false), BondOrder::Single);
        assert_eq!(order_from_value(1.42, true), BondOrder::Aromatic);
        assert_eq!(order_from_value(1.23, true), BondOrder::Aromatic);
        assert_eq!(order_from_value(1.02, true), BondOrder::Single);
        assert_eq!(order_from_value(1.42, false), BondOrder::Single);
        assert_eq!(order_from_value(1.6, false), BondOrder::Double);
        assert_eq!(order_from_value(1.9, false), BondOrder::Double);
        assert_eq!(order_from_value(2.7, false), BondOrder::Triple);
    }
}
