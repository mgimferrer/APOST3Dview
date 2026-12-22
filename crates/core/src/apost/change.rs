//! The change between two calculations of the same molecule: every value of
//! one APOST-3D run minus the same value of another (ferrocenium minus
//! ferrocene, an excited state minus the ground state).
//!
//! The result is itself an `ApostResults`, with the atoms and fragments of
//! the first run and an index of its own, so whatever shows a run's values
//! shows their changes the same way. The other run's values come along in
//! the same order, for a table with both.

use serde_json::{json, Map, Value};

use super::{ApostResults, IndexEntry, MatrixObject, Quantity, QuantityKind, ENPART_TERMS};

/// What `change_between` gives.
#[derive(Debug, Clone)]
pub struct ResultsChange {
    /// This run's values minus the reference's.
    pub change: ApostResults,
    /// The reference's own values, in this run's order of atoms and
    /// fragments, under the same index entries.
    pub reference: ApostResults,
    /// How many of this run's fragments the reference has too (the same
    /// atoms). Fragment values are left out unless every fragment does.
    pub fragments_matched: usize,
    /// Whether the fragment values could be compared.
    pub fragments_match: bool,
}

/// "Atomic charges (TFVC)" as (name, scheme).
fn split_scheme(title: &str) -> (&str, &str) {
    match title.rfind(" (").filter(|_| title.ends_with(')')) {
        Some(i) => (&title[..i], &title[i + 2..title.len() - 1]),
        None => (title, ""),
    }
}

/// "Atomic charges (TFVC)" -> "Change in atomic charges (TFVC)"; words in
/// capitals stay ("Change in EOS oxidation states"); both atomic
/// definitions named when they differ.
fn change_title(title: &str, reference: &str) -> String {
    let (name, scheme) = split_scheme(title);
    let mut chars = name.chars();
    let name = match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if second.is_lowercase() => format!("{}{}", first.to_lowercase(), &name[first.len_utf8()..]),
        _ => name.to_string(),
    };
    let other = split_scheme(reference).1;
    match (scheme, other) {
        ("", _) => format!("Change in {name}"),
        (a, b) if a == b || b.is_empty() => format!("Change in {name} ({a})"),
        (a, b) => format!("Change in {name} ({a}, from {b})"),
    }
}

/// Spin populations: zero, by definition, in a closed-shell run, which
/// therefore doesn't write them.
fn is_spin_population(entry: &IndexEntry) -> bool {
    entry.id.starts_with("populations.") && entry.id.ends_with(".spin")
}

fn closed_shell(results: &ApostResults) -> bool {
    results.wavefunction.as_ref().is_some_and(|w| w.formalism.as_deref() == Some("restricted") && w.n_alpha.is_some() && w.n_alpha == w.n_beta)
}

/// `quantity` with element i taken from `order[i]`.
fn reordered(quantity: Quantity, order: &[usize]) -> Quantity {
    match quantity {
        Quantity::Vector(v) => Quantity::Vector(order.iter().map(|&k| v[k]).collect()),
        Quantity::Matrix(m) => Quantity::Matrix(MatrixObject { values: order.iter().map(|&i| order.iter().map(|&j| m.values[i][j]).collect()).collect(), ..m }),
        other => other,
    }
}

fn minus(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    Some(a? - b?)
}

fn difference(this: &Quantity, reference: &Quantity) -> Option<Quantity> {
    match (this, reference) {
        (Quantity::Vector(a), Quantity::Vector(b)) => Some(Quantity::Vector(a.iter().zip(b).map(|(x, y)| minus(*x, *y)).collect())),
        (Quantity::Matrix(a), Quantity::Matrix(b)) => Some(Quantity::Matrix(MatrixObject {
            values: a.values.iter().zip(&b.values).map(|(r, s)| r.iter().zip(s).map(|(x, y)| minus(*x, *y)).collect()).collect(),
            symmetric: a.symmetric && b.symmetric,
            diagonal: a.diagonal.clone(),
            off_diagonal: a.off_diagonal.clone(),
            total: minus(a.total, b.total).filter(|_| a.total_rule == b.total_rule),
            total_rule: a.total_rule.clone().filter(|_| a.total_rule == b.total_rule),
        })),
        _ => None,
    }
}

fn to_json(quantity: &Quantity) -> Value {
    match quantity {
        Quantity::Vector(v) => json!(v),
        Quantity::Matrix(m) => json!({
            "values": m.values, "symmetric": m.symmetric, "diagonal": m.diagonal, "off_diagonal": m.off_diagonal, "total": m.total, "total_rule": m.total_rule,
        }),
        _ => Value::Null,
    }
}

/// The energy partitioning's block for the change: which terms there are,
/// and the pairs from the multipolar expansion in either run (their change
/// is approximate as well).
fn enpart_block(this: &ApostResults, reference: &ApostResults, atoms: &[usize]) -> Option<Value> {
    let (ours, theirs) = (this.enpart()?, reference.enpart()?);
    let mut pairs = ours.multipolar_pairs.clone();
    let place = |k: usize| atoms.iter().position(|&r| r + 1 == k).map(|i| i + 1);
    for &[a, b] in &theirs.multipolar_pairs {
        if let (Some(a), Some(b)) = (place(a), place(b))
            && !ours.is_multipolar(a - 1, b - 1)
        {
            pairs.push([a, b]);
        }
    }
    let mut block: Map<String, Value> = this.raw.pointer("/analyses/enpart")?.as_object()?.iter().filter(|(k, _)| !ENPART_TERMS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    for term in ours.terms.iter().filter(|t| theirs.terms.contains(t)) {
        block.insert(term.clone(), json!({ "atoms": null }));
    }
    block.insert("multipolar_pairs".to_string(), json!(pairs));
    Some(Value::Object(block))
}

/// Every value per atom, per fragment and per pair that both runs have,
/// `this` minus `reference`. `atoms[i]` is the reference's atom (0-based)
/// that is this run's atom i. Fragments are matched by their atoms. Single
/// numbers and tables (R, the EFOs) are not subtracted: their rows need not
/// correspond.
pub fn change_between(this: &ApostResults, reference: &ApostResults, atoms: &[usize]) -> Result<ResultsChange, String> {
    let (Some(ours), Some(theirs)) = (&this.molecule, &reference.molecule) else { return Err("one of the two runs has no molecule".to_string()) };
    let mut seen = vec![false; theirs.n_atoms];
    if ours.n_atoms != theirs.n_atoms || atoms.len() != ours.n_atoms || atoms.iter().any(|&a| a >= theirs.n_atoms || std::mem::replace(&mut seen[a], true)) {
        return Err(format!("the two runs don't have the same atoms ({} and {})", ours.n_atoms, theirs.n_atoms));
    }
    if atoms.iter().enumerate().any(|(i, &a)| ours.atomic_numbers[i] != theirs.atomic_numbers[a]) {
        return Err("the two runs don't have the same elements".to_string());
    }

    // The reference's fragment with the same atoms as each of this run's.
    let sorted = |mut v: Vec<usize>| {
        v.sort_unstable();
        v
    };
    let theirs_in_our_numbers: Vec<Vec<usize>> =
        reference.fragments().iter().map(|f| sorted(f.atoms.iter().filter_map(|&a| atoms.iter().position(|&r| r + 1 == a).map(|i| i + 1)).collect())).collect();
    let fragments: Vec<Option<usize>> = this.fragments().iter().map(|f| theirs_in_our_numbers.iter().position(|t| *t == sorted(f.atoms.clone()))).collect();
    let fragments_matched = fragments.iter().flatten().count();
    let fragments_match = !fragments.is_empty() && fragments_matched == fragments.len() && fragments.len() == reference.fragments().len();
    let fragment_order: Vec<usize> = fragments.iter().flatten().copied().collect();

    let order_for = |kind: QuantityKind| -> Option<&[usize]> {
        match kind {
            QuantityKind::AtomVector | QuantityKind::AtomMatrix => Some(atoms),
            QuantityKind::FragmentVector | QuantityKind::FragmentMatrix if fragments_match => Some(&fragment_order),
            _ => None,
        }
    };
    // This run's entries, then spin populations only the reference has.
    let mut entries: Vec<&IndexEntry> = this.index.iter().collect();
    entries.extend(reference.index.iter().filter(|e| is_spin_population(e) && this.entry(&e.id).is_none()));

    let (mut index, mut changes, mut references) = (Vec::new(), Vec::new(), Vec::new());
    for entry in entries {
        let Some(order) = order_for(entry.kind) else { continue };
        let zeros = || Quantity::Vector(vec![Some(0.0); order.len()]);
        // A run's values, or zero for the spin of a closed shell.
        let values = |run: &ApostResults| match run.entry(&entry.id) {
            Some(e) if e.kind == entry.kind => run.quantity(e).ok(),
            None if is_spin_population(entry) && closed_shell(run) => Some(zeros()),
            _ => None,
        };
        let (Some(ours), Some(theirs)) = (values(this), values(reference)) else { continue };
        let theirs = reordered(theirs, order);
        let Some(change) = difference(&ours, &theirs) else { continue };
        let other_title = reference.entry(&entry.id).map_or(entry.title.as_str(), |e| e.title.as_str());
        index.push(IndexEntry { path: format!("/values/{}", index.len()), title: change_title(&entry.title, other_title), signed: Some(true), change: true, ..entry.clone() });
        changes.push(to_json(&change));
        references.push(to_json(&theirs));
    }
    if index.is_empty() {
        return Err("the two runs have no values in common".to_string());
    }

    let mut analyses = Map::new();
    if let Some(block) = enpart_block(this, reference, atoms) {
        analyses.insert("enpart".to_string(), block);
    }
    let build = |values: Vec<Value>| ApostResults {
        schema_version: this.schema_version.clone(),
        program: this.program.clone(),
        wavefunction: this.wavefunction.clone(),
        input: this.input.clone(),
        molecule: this.molecule.clone(),
        fragments: this.fragments.clone(),
        analyses: None,
        index: index.clone(),
        run: this.run.clone(),
        index_problems: Vec::new(),
        raw: json!({ "values": values, "analyses": analyses.clone() }),
    };
    Ok(ResultsChange { change: build(changes), reference: build(references), fragments_matched, fragments_match })
}

#[cfg(test)]
mod tests {
    use super::super::parse_apost_results;
    use super::*;

    /// A run of a three-atom molecule in two fragments.
    fn run(order: [usize; 3], fragments: &str, charges: [f64; 3], spin: Option<[f64; 3]>, bonds: [[f64; 3]; 3], scheme: &str) -> ApostResults {
        let z = [8, 1, 1];
        let numbers: Vec<u32> = order.iter().map(|&k| z[k]).collect();
        let (formalism, beta) = if spin.is_some() { ("unrestricted", 4) } else { ("restricted", 5) };
        let mut index = format!(
            r#"{{"id":"populations.atoms.charges","path":"/analyses/q","kind":"atom_vector","title":"Atomic charges ({scheme})","signed":true}},
               {{"id":"populations.fragments.charges","path":"/analyses/qf","kind":"fragment_vector","title":"Fragment charges ({scheme})","signed":true}},
               {{"id":"bond_orders.atoms.matrix","path":"/analyses/bo","kind":"atom_matrix","title":"Bond orders ({scheme})","signed":false}},
               {{"id":"eos.reliability_percent","path":"/analyses/r","kind":"scalar","title":"Reliability index R ({scheme})"}}"#
        );
        if spin.is_some() {
            index += &format!(r#",{{"id":"populations.atoms.spin","path":"/analyses/s","kind":"atom_vector","title":"Spin populations ({scheme})","signed":true}}"#);
        }
        let text = format!(
            r#"{{"schema":"apost3d-results","schema_version":"1.2",
                "wavefunction":{{"formalism":"{formalism}","n_alpha":5,"n_beta":{beta}}},
                "molecule":{{"n_atoms":3,"atomic_numbers":{numbers:?},"coordinates_bohr":[[0,0,0],[0,0,1.8],[0,1.7,0]]}},
                "fragments":{fragments},"index":[{index}],
                "analyses":{{"q":{charges:?},"qf":[{},{}],"r":90.0,"s":{:?},
                  "bo":{{"values":{bonds:?},"symmetric":true,"diagonal":"localization index","off_diagonal":"bond order","total":10.0,"total_rule":"all elements"}}}}}}"#,
            charges[0], charges[1] + charges[2], spin.unwrap_or_default()
        );
        parse_apost_results(&text).unwrap()
    }

    const PLAIN: &str = r#"[{"id":1,"atoms":[1]},{"id":2,"atoms":[2,3]}]"#;
    const BONDS: [[f64; 3]; 3] = [[8.0, 0.9, 0.8], [0.9, 0.1, 0.0], [0.8, 0.0, 0.2]];

    fn vector(results: &ApostResults, id: &str) -> Vec<f64> {
        match results.quantity(results.entry(id).unwrap()).unwrap() {
            Quantity::Vector(v) => v.into_iter().map(|x| x.unwrap()).collect(),
            _ => panic!("{id} is not a vector"),
        }
    }

    fn close(a: &[f64], b: &[f64]) {
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12), "{a:?} against {b:?}");
    }

    #[test]
    fn values_are_subtracted_and_named_as_changes() {
        let neutral = run([0, 1, 2], PLAIN, [-0.8, 0.4, 0.4], None, BONDS, "TFVC");
        let cation = run([0, 1, 2], PLAIN, [-0.1, 0.5, 0.6], Some([0.9, 0.05, 0.05]), [[7.0, 0.7, 0.8], [0.7, 0.1, 0.0], [0.8, 0.0, 0.2]], "TFVC");
        let c = change_between(&cation, &neutral, &[0, 1, 2]).unwrap();
        close(&vector(&c.change, "populations.atoms.charges"), &[0.7, 0.1, 0.2]);
        close(&vector(&c.reference, "populations.atoms.charges"), &[-0.8, 0.4, 0.4]);
        close(&vector(&c.change, "populations.fragments.charges"), &[0.7, 0.3]);
        // The closed shell writes no spin populations: they are zero.
        close(&vector(&c.change, "populations.atoms.spin"), &[0.9, 0.05, 0.05]);
        close(&vector(&c.reference, "populations.atoms.spin"), &[0.0; 3]);
        let entry = c.change.entry("bond_orders.atoms.matrix").unwrap();
        assert_eq!(entry.title, "Change in bond orders (TFVC)");
        assert!(entry.signed == Some(true) && entry.change);
        let Ok(Quantity::Matrix(m)) = c.change.quantity(entry) else { panic!() };
        close(&[m.get(0, 1).unwrap(), m.get(0, 2).unwrap(), m.total.unwrap()], &[-0.2, 0.0, 0.0]);
        // R is not a value to subtract.
        assert!(c.change.entry("eos.reliability_percent").is_none());
        // And the other way round: the spin is lost.
        let back = change_between(&neutral, &cation, &[0, 1, 2]).unwrap();
        close(&vector(&back.change, "populations.atoms.spin"), &[-0.9, -0.05, -0.05]);
    }

    #[test]
    fn a_run_minus_itself_is_zero() {
        let one = run([0, 1, 2], PLAIN, [-0.8, 0.4, 0.4], None, BONDS, "TFVC");
        let c = change_between(&one, &one, &[0, 1, 2]).unwrap();
        for entry in &c.change.index {
            match c.change.quantity(entry).unwrap() {
                Quantity::Vector(v) => assert!(v.iter().all(|x| *x == Some(0.0))),
                Quantity::Matrix(m) => assert!(m.values.iter().flatten().all(|x| *x == Some(0.0))),
                _ => panic!("{}", entry.id),
            }
        }
    }

    #[test]
    fn atoms_and_fragments_in_another_order() {
        let here = run([0, 1, 2], PLAIN, [-0.1, 0.5, 0.6], None, BONDS, "TFVC");
        // The same molecule with the second H first and O last.
        let there = run([1, 2, 0], r#"[{"id":1,"atoms":[1,2]},{"id":2,"atoms":[3]}]"#, [0.4, 0.3, -0.7], None, [[0.2, 0.0, 0.8], [0.0, 0.1, 0.9], [0.8, 0.9, 8.0]], "TFVC");
        let c = change_between(&here, &there, &[2, 1, 0]).unwrap();
        assert!(c.fragments_match && c.fragments_matched == 2);
        close(&vector(&c.reference, "populations.atoms.charges"), &[-0.7, 0.3, 0.4]);
        let Ok(Quantity::Matrix(m)) = c.change.quantity(c.change.entry("bond_orders.atoms.matrix").unwrap()) else { panic!() };
        assert!(m.values.iter().flatten().all(|x| x.unwrap().abs() < 1e-12));
        // A map that puts O on H is refused, and so is one atom used twice.
        assert!(change_between(&here, &there, &[0, 1, 2]).is_err());
        assert!(change_between(&here, &there, &[2, 1, 1]).is_err());
    }

    #[test]
    fn other_fragments_leave_the_atom_values() {
        let here = run([0, 1, 2], PLAIN, [-0.1, 0.5, 0.6], None, BONDS, "TFVC");
        let there = run([0, 1, 2], r#"[{"id":1,"atoms":[1,2]},{"id":2,"atoms":[3]}]"#, [-0.8, 0.4, 0.4], None, BONDS, "Lowdin");
        let c = change_between(&here, &there, &[0, 1, 2]).unwrap();
        assert!(!c.fragments_match && c.fragments_matched == 0);
        assert!(c.change.entry("populations.fragments.charges").is_none());
        assert_eq!(c.change.entry("populations.atoms.charges").unwrap().title, "Change in atomic charges (TFVC, from Lowdin)");
    }

    #[test]
    fn titles() {
        assert_eq!(change_title("EOS oxidation states (TFVC)", "EOS oxidation states (TFVC)"), "Change in EOS oxidation states (TFVC)");
        assert_eq!(change_title("Spin populations", "Spin populations"), "Change in spin populations");
    }
}
