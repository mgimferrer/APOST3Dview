//! The change between two calculations of the same molecule ("Change
//! from:" in the APOST-3D window): singlet and triplet water with the same
//! method, geometry and basis set; two methods; two atomic definitions; the
//! change in density; sessions, undo and closing the other calculation.

mod common;

use std::path::PathBuf;

use egui_kittest::kittest::{By, Queryable};

use common::{app_with, fixtures_dir, repo_dir, scratch_dir, screenshot, toasts};

fn choose(harness: &mut egui_kittest::Harness<'_, apost3dview::App>, current: &str, wanted: &str) {
    harness.get_all(By::new().role(egui::accesskit::Role::ComboBox)).find(|n| n.value().as_deref() == Some(current)).unwrap_or_else(|| panic!("no menu showing {current}")).click_accesskit();
    harness.run_steps(2);
    harness.get_all_by_label(wanted).last().unwrap().click_accesskit();
    harness.run_steps(2);
    // An accessibility click leaves the menu open.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(4);
}

fn water(dir: &std::path::Path) -> Vec<PathBuf> {
    // The first one opened is the one shown.
    vec![dir.join("H2O-T-M062X.apost.json"), dir.join("H2O-M062X.apost.json")]
}

/// The numbers of an index entry, straight from a results file.
fn values(file: &std::path::Path, pointer: &str) -> Vec<f64> {
    let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    json.pointer(pointer).unwrap().as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()
}

#[test]
fn the_triplet_as_its_change_from_the_singlet() {
    let Some(dir) = fixtures_dir() else { return };
    let files = water(&dir);
    let mut harness = app_with(files.clone());
    choose(&mut harness, "None", "H2O-M062X.fchk");
    harness.get_by_label("3 of 3 atoms match (RMSD 0.00 \u{c5}). Values here minus those of H2O-M062X.fchk.");
    assert_eq!(harness.state().change_notes().len(), 1, "no warnings: {:?}", harness.state().change_notes());
    // Nothing was shown yet: the charges are.
    assert_eq!(harness.state().legend_title().as_deref(), Some("Change in atomic charges (TFVC)"));
    let (before, after) = (values(&files[1], "/analyses/populations/atoms/charges"), values(&files[0], "/analyses/populations/atoms/charges"));
    let labels: Vec<String> = harness.state_mut().placed_labels(900.0, 700.0).into_iter().map(|(text, _)| text).collect();
    for (a, b) in after.iter().zip(&before) {
        let change = a - b;
        let text = format!("{}{:.2}", if change < 0.0 { '\u{2212}' } else { '+' }, change.abs());
        assert!(labels.iter().any(|l| l.contains(&text)), "{text} in {labels:?}");
    }
    // The menu says it without "Change in", which is right above it.
    let menus: Vec<String> = harness.get_all(By::new().role(egui::accesskit::Role::ComboBox)).filter_map(|n| n.value()).collect();
    assert!(menus.iter().any(|m| m == "Atomic charges (TFVC)"), "{menus:?}");
    // The table: both values and the change.
    harness.get_by_label("Change");
    let text = |v: f64| format!("{}{:.6}", if v < 0.0 { '\u{2212}' } else { '+' }, v.abs());
    let d = harness.query_all_by_label(&text(before[0])).count();
    assert!(d >= 1, "the singlet's charge of O, {}", text(before[0]));
    screenshot(&mut harness, "change-charges");

    // The closed shell writes no spin populations: the change is the
    // triplet's own.
    assert!(harness.state_mut().show_on_molecule("populations.atoms.spin"));
    harness.run_steps(3);
    assert_eq!(harness.state().legend_title().as_deref(), Some("Change in spin populations (TFVC)"));

    // Pairs, seen from O.
    assert!(harness.state_mut().show_on_molecule("bond_orders.atoms.matrix"));
    harness.run_steps(3);
    assert_eq!(harness.state().legend_title().as_deref(), Some("Change in inter-atomic bond order with O1 (TFVC)"));
    harness.get_by_label("Largest changes");
    harness.get_by_label("O1 - H2");
    screenshot(&mut harness, "change-bond-orders");

    // And back to the values themselves.
    choose(&mut harness, "H2O-M062X.fchk", "None");
    assert_eq!(harness.state().legend_title().as_deref(), Some("Inter-atomic bond order with O1 (TFVC)"));
}

#[test]
fn a_calculation_has_no_change_from_itself_and_none_without_a_partner() {
    let Some(dir) = fixtures_dir() else { return };
    let harness = app_with(vec![dir.join("H2O-M062X.apost.json")]);
    assert!(harness.query_by_label("Change from:").is_none(), "nothing to compare with");
    // Another molecule is no partner either.
    let harness = app_with(vec![dir.join("H2O-M062X.apost.json"), dir.join("CH3F.apost.json")]);
    assert!(harness.query_by_label("Change from:").is_none());
}

#[test]
fn different_methods_and_atomic_definitions_are_said() {
    let Some(dir) = fixtures_dir() else { return };
    let mut harness = app_with(vec![dir.join("H2O-Dimer-B3LYP.apost.json"), dir.join("H2O-Dimer-RHF.apost.json")]);
    assert!(harness.state_mut().show_change_from(Some(1)));
    harness.run_steps(3);
    harness.get_by_label("Different methods: B3LYP here, HF there.");
    let notes = harness.state().change_notes();
    assert!(notes[0].starts_with("2 of 2 fragments and 6 of 6 atoms match"), "{notes:?}");
    assert_eq!(harness.state().legend_title().as_deref(), Some("Change in fragment charges (TFVC)"));
    // The energy partitioning too, in kcal/mol, the approximate pairs of
    // either marked.
    assert!(harness.state_mut().show_on_molecule("enpart.total.fragments"));
    harness.run_steps(3);
    assert_eq!(harness.state().legend_title().as_deref(), Some("Change in inter-fragment interaction energy with 1 H2O (TFVC), kcal/mol"));
    harness.get_by_label_contains("Change in intra-fragment (self) energy of 1 H2O");
    screenshot(&mut harness, "change-iqa");

    let mut harness = app_with(vec![dir.join("CH3F.apost.json"), dir.join("CH3F-EOS-LOWDIN.apost.json")]);
    assert!(harness.state_mut().show_change_from(Some(1)));
    harness.run_steps(3);
    harness.get_by_label("Different atomic definitions: TFVC here, Lowdin there.");
    assert_eq!(harness.state().legend_title().as_deref(), Some("Change in fragment charges (TFVC, from Lowdin)"));
}

#[test]
fn sessions_undo_and_closing_the_other_calculation() {
    let Some(dir) = fixtures_dir() else { return };
    let scratch = scratch_dir("change-session");
    let session = scratch.join("triplet.a3dview");
    let mut harness = app_with(water(&dir));
    assert!(harness.state_mut().show_change_from(Some(1)));
    harness.run_steps(4);
    let expected = harness.state_mut().render_image(400, 300).unwrap();
    harness.state().save_session_to(&session).unwrap();
    let text = std::fs::read_to_string(&session).unwrap();
    assert!(text.contains("change_from = 2") && text.contains("version = 2"), "{text}");
    let mut again = app_with(vec![session]);
    again.run_steps(4);
    assert_eq!(again.state().legend_title().as_deref(), Some("Change in atomic charges (TFVC)"));
    assert_eq!(again.state_mut().render_image(400, 300).unwrap(), expected, "the same picture");

    // The choice is one action, undone and redone.
    assert_eq!(harness.state().history_texts().0.last().map(String::as_str), Some("Change from H2O-M062X.fchk"));
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(4);
    assert_eq!(harness.state().legend_title(), None);
    harness.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
    harness.run_steps(4);
    assert_eq!(harness.state().legend_title().as_deref(), Some("Change in atomic charges (TFVC)"));

    // Without the other calculation the values are its own again, and
    // undoing the close brings the change back.
    harness.get_all_by_label("\u{d7}").nth(1).unwrap().click_accesskit();
    harness.run_steps(4);
    assert_eq!(harness.state().legend_title().as_deref(), Some("Atomic charges (TFVC)"));
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(4);
    assert_eq!(harness.state().legend_title().as_deref(), Some("Change in atomic charges (TFVC)"));
}

#[test]
fn the_change_in_density() {
    let data = |name: &str| repo_dir().join("validation/gaussian").join(name);
    let scratch = scratch_dir("density-change-session");
    let session = scratch.join("s.a3dview");
    // Without any APOST-3D results: two .fchk files at one geometry.
    let mut harness = app_with(vec![data("H2O-T-ccpVTZ.fchk"), data("H2O-ccpVTZ.fchk")]);
    harness.get_by_label("Surfaces").click_accesskit();
    harness.run_steps(2);
    harness.get_by_label("Change in density from").click_accesskit();
    harness.run_steps(2);
    harness.get_by_label("Generate 1 surface(s)").click_accesskit();
    harness.run_steps(4);
    assert!(toasts(&harness).iter().any(|m| m == "The change in density generated"), "{:?}", toasts(&harness));
    let label = "Change in density from H2O-ccpVTZ".to_string();
    assert_eq!(harness.state().surface_labels(), vec![(label.clone(), true)]);
    screenshot(&mut harness, "change-density");
    let expected = harness.state_mut().render_image(400, 300).unwrap();
    harness.state().save_session_to(&session).unwrap();
    let mut again = app_with(vec![session]);
    again.run_steps(4);
    assert_eq!(again.state().surface_labels(), vec![(label, true)]);
    assert_eq!(again.state_mut().render_image(400, 300).unwrap(), expected, "the same picture");

    // Not offered for a molecule at another geometry.
    let mut harness = app_with(vec![data("H2O-T-ccpVTZ.fchk"), data("BiCl3-def2TZVPP.fchk")]);
    harness.get_by_label("Surfaces").click_accesskit();
    harness.run_steps(2);
    assert!(harness.query_by_label("Change in density from").is_none());
}

/// From the APOST-3D window, one click.
#[test]
fn the_change_in_density_from_the_results_window() {
    let Some(dir) = fixtures_dir() else { return };
    let mut harness = app_with(water(&dir));
    assert!(harness.state_mut().show_change_from(Some(1)));
    harness.run_steps(3);
    harness.get_by_label("Draw the change in density").click_accesskit();
    harness.run_steps(4);
    assert_eq!(harness.state().surface_labels(), vec![("Change in density from H2O-M062X".to_string(), true)]);
}
