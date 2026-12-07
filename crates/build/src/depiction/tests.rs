use super::*;
use crate::library::library;

fn entry(key: &str) -> &'static LibraryEntry {
    library().iter().find(|e| e.key == key).unwrap_or_else(|| panic!("no {key}"))
}

fn binding(key: &str) -> (String, String, i32) {
    let b = depiction(entry(key)).binding.unwrap_or_else(|| panic!("{key} binds"));
    (b.hapto, b.lx, b.charge)
}

#[test]
fn every_entry_is_drawn() {
    // A stored layout for every built-in entry, of exactly its atoms other
    // than hydrogen (run library/draw_layouts.py after make_library).
    for e in library() {
        assert!(has_layout(&e.key), "{}: no layout", e.key);
        let layout = &layouts()[&e.key];
        let heavy: Vec<usize> = (0..e.fragment.atomic_numbers.len()).filter(|&a| e.fragment.atomic_numbers[a] != 1).map(|a| a + 1).collect();
        assert_eq!(layout.atoms, heavy, "{}: the layout's atoms", e.key);
        let d = depiction(e);
        // Bonds about one unit long, no two atoms on top of each other.
        for &(a, b, _) in &d.bonds {
            let l = d.atoms[a].at.distance(d.atoms[b].at);
            assert!((0.5..1.6).contains(&l), "{}: a bond of {l:.2}", e.key);
        }
        for a in 0..d.atoms.len() {
            for b in a + 1..d.atoms.len() {
                assert!(d.atoms[a].at.distance(d.atoms[b].at) > 0.25, "{}: atoms {} and {} drawn on each other", e.key, a, b);
            }
        }
        // Ligands: a metal drawn, every donor the builder uses marked.
        if e.fragment.kind == FragmentKind::Ligand {
            assert!(d.metal.is_some(), "{}: no metal", e.key);
            let wanted: usize = e.fragment.coordination.as_ref().map_or(1, |c| c.donors.iter().map(Vec::len).sum());
            assert_eq!(d.donors.iter().map(Vec::len).sum::<usize>(), wanted, "{}: donors", e.key);
            assert!(d.binding.is_some());
        } else if e.tab != Tab::Molecules {
            assert!(d.open_bond.is_some(), "{}: no open bond", e.key);
        }
    }
}

#[test]
fn ligands_bind_as_chemists_count_them() {
    let cases = [
        ("carbonyl", "κC", "L", 0),
        ("cyanido", "κC", "X", -1),
        ("nitrosyl", "κN", "L", 1),
        ("azido", "κN", "X", -1),
        ("triphenylphosphine", "κP", "L", 0),
        ("ipr", "κC", "L", 0),
        ("caac", "κC", "L", 0),
        ("bpy", "κ²N,N′", "L₂", 0),
        ("acac", "κ²O,O′", "LX", -1),
        ("oxalate", "κ²O,O′", "X₂", -2),
        ("dmg", "κ²N,N′", "LX", -1),
        ("dppe", "κ²P,P′", "L₂", 0),
        ("terpy", "κ³N,N′,N″", "L₃", 0),
        ("tp", "κ³N,N′,N″", "L₂X", -1),
        ("tacn", "κ³N,N′,N″", "L₃", 0),
        ("pcp-tbu", "κ³C,P,P′", "L₂X", -1),
        ("porphine", "κ⁴N,N′,N″,N‴", "L₂X₂", -2),
        ("salen", "κ⁴O,O′,N,N′", "L₂X₂", -2),
        ("cyclam", "κ⁴N,N′,N″,N‴", "L₄", 0),
        ("cp", "η⁵", "L₂X", -1),
        ("cp-star", "η⁵", "L₂X", -1),
        ("eta6-benzene", "η⁶", "L₃", 0),
        ("allyl", "η³", "LX", -1),
        ("cod", "η²:η²", "L₂", 0),
        ("eta2-ethylene", "η²", "L", 0),
        ("tropylium", "η⁷", "L₃", 1),
    ];
    let mut wrong = Vec::new();
    for (key, hapto, lx, charge) in cases {
        let got = binding(key);
        if got != (hapto.to_string(), lx.to_string(), charge) {
            wrong.push(format!("{key}: {got:?}, wanted ({hapto}, {lx}, {charge})"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn charges_are_drawn_where_they_are() {
    let charges = |key: &str| -> Vec<(u32, i32)> { depiction(entry(key)).atoms.iter().filter(|a| a.charge != 0).map(|a| (a.atomic_number, a.charge)).collect() };
    // Azide: M-N=N+=N-; the bound N's charge goes with its line.
    assert_eq!(charges("azido"), vec![(7, 1), (7, -1)]);
    assert!(charges("carbonyl").is_empty(), "C≡O drawn without its charges");
    assert!(charges("tert-butyl-isocyanide").is_empty());
    assert_eq!(charges("nitro"), vec![(7, 1), (8, -1)]);
    assert_eq!(charges("tp"), vec![(5, -1)], "the borate");
    assert!(charges("triflate").is_empty(), "hypervalent S");
    assert!(charges("tacn").is_empty(), "an amine, not an amide");
    assert_eq!(charges("dmg"), vec![(8, -1)], "dmgH-: the O without its H");
    let acac = depiction(entry("acac"));
    assert_eq!(acac.x_donors.len(), 1, "one O- (a line), one C=O (an arrow)");
    // Hydrogens on the labels.
    let en = depiction(entry("en"));
    assert!(en.atoms.iter().filter(|a| a.atomic_number == 7).all(|a| a.hydrogens == 2), "H2N");
}

#[test]
fn aromatic_rings_get_their_circle() {
    let rings = |key: &str| depiction(entry(key)).aromatic_rings.len();
    assert_eq!(rings("cp"), 1);
    assert_eq!(rings("bpy"), 2);
    assert_eq!(rings("phenyl"), 1);
    assert_eq!(rings("tp"), 0, "pyrazolyls drawn with their double bonds");
}

#[test]
fn entries_fall_in_their_sections() {
    let cases = [
        ("carbonyl", "Carbon donors"),
        ("tert-butyl-isocyanide", "Carbon donors"),
        ("ipr", "Carbenes"),
        ("caac", "Carbenes"),
        ("cnc-dipp", "Pincers (mer)"),
        ("pyridine", "Nitrogen donors"),
        ("acetonitrile", "Nitrogen donors"),
        ("triphenylphosphine", "Phosphorus donors"),
        ("aqua", "Oxygen and sulfur donors"),
        ("dimethyl-sulfide", "Oxygen and sulfur donors"),
        ("cyanido", "Anionic"),
        ("azido", "Anionic"),
        ("bpy", "Bidentate"),
        ("acac", "Bidentate"),
        ("terpy", "Pincers (mer)"),
        ("pnp-ipr", "Pincers (mer)"),
        ("tp", "Facial tridentate"),
        ("tacn", "Facial tridentate"),
        ("triphos", "Pincers (mer)"),
        ("porphine", "Tetradentate and macrocycles"),
        ("salen", "Tetradentate and macrocycles"),
        ("cp", PI_SECTION),
        ("cod", PI_SECTION),
        ("methyl", "Alkyl"),
        ("trifluoromethyl", "Alkyl"),
        ("benzyl", "Alkyl"),
        ("phenyl", "Aryl"),
        ("dipp", "Aryl"),
        ("vinyl", "Alkenyl, alkynyl, cyano"),
        ("cyano", "Alkenyl, alkynyl, cyano"),
        ("acetyl", "Carbonyl"),
        ("methoxycarbonyl", "Carbonyl"),
        ("methoxy", "O, N, S"),
        ("nitro", "O, N, S"),
        ("triflate", "O, N, S"),
        ("trimethylsilyl", "Si, B, P"),
        ("diphenylphosphino", "Si, B, P"),
        ("cyclohexyl", ""),
        ("molecule-water", ""),
    ];
    let mut wrong = Vec::new();
    for (key, wanted) in cases {
        let e = entry(key);
        let got = section(e, &depiction(e));
        if got != wanted {
            wrong.push(format!("{key}: {got}, wanted {wanted}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // Every entry of a tab with sections is in one of them.
    for e in library() {
        let s = section(e, &depiction(e));
        match e.tab {
            Tab::Ligands => assert!(LIGAND_SECTIONS.contains(&s) || s == PI_SECTION, "{}: {s}", e.key),
            Tab::Groups => assert!(GROUP_SECTIONS.contains(&s), "{}: {s}", e.key),
            _ => assert_eq!(s, "", "{}", e.key),
        }
    }
}

#[test]
fn own_groups_are_drawn_flat() {
    // A group with no stored layout: from its 3D shape, bonds about 1 long.
    let mut own = entry("tert-butyl").clone();
    own.key = "mine:tBu".into();
    let d = depiction(&own);
    assert_eq!(d.atoms.len(), 4);
    for &(a, b, _) in &d.bonds {
        let l = d.atoms[a].at.distance(d.atoms[b].at);
        assert!((0.5..1.2).contains(&l), "{l}");
    }
    assert!(d.open_bond.is_some());
}
