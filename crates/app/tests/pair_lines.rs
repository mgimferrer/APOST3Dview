//! Pair quantities drawn as lines (Reviewer 2 of the Chemistry-Methods
//! manuscript, 2026-12-16): every pair above a threshold at once, between
//! atoms or fragment centers, colored and sized by its value. Off by
//! default (the focus view), so nothing changes until asked for.

mod common;

use egui_kittest::kittest::Queryable;

use common::{app_with, example};

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

#[test]
fn fragment_pairs_as_lines_and_back() {
    let mut harness = app_with(vec![example("FeCN5NO3--UBLYP").join("FeCN5NO3--UBLYP.apost.json")]);
    harness.run_steps(2);
    assert!(harness.state_mut().show_on_molecule("bond_orders.fragments.matrix"));
    harness.run_steps(3);
    assert!(harness.state().legend_title().unwrap().contains("with 1 Fe"), "the focus view first");
    let focus = harness.state_mut().render_image(600, 450).unwrap();

    harness.get_by_label("As lines").click_accesskit();
    harness.run_steps(3);
    let title = harness.state().legend_title().unwrap();
    assert!(title.starts_with("Inter-fragment bond order"), "{title}");
    assert!(!title.contains(" with "), "no focus in the legend: {title}");
    harness.get_by_label_contains("pairs drawn: those at least 10% of the largest");
    assert!(harness.query_by_label("Seen from").is_none(), "no focus to choose");
    let lines = harness.state_mut().render_image(600, 450).unwrap();
    assert!(differing(&focus, &lines) > 500, "the lines are drawn");

    // The session keeps the choice and gives the same picture back.
    let session = common::scratch_dir("pair-lines").join("lines.a3dview");
    harness.state().save_session_to(&session).unwrap();
    let text = std::fs::read_to_string(&session).unwrap();
    assert!(text.contains("pairs = \"lines\""), "{text}");
    let mut again = app_with(vec![session]);
    again.run_steps(3);
    assert_eq!(differing(&lines, &again.state_mut().render_image(600, 450).unwrap()), 0, "session round trip");

    // Back to the focus view: the same picture as before.
    harness.get_by_label("Seen from one").click_accesskit();
    harness.run_steps(3);
    assert_eq!(differing(&focus, &harness.state_mut().render_image(600, 450).unwrap()), 0, "and back equal");
}

#[test]
fn atom_pairs_as_lines_thin_the_bonds_and_label_the_pairs() {
    let mut harness = app_with(vec![example("FeCN5NO3--UBLYP").join("FeCN5NO3--UBLYP.apost.json")]);
    harness.run_steps(2);
    assert!(harness.state_mut().show_on_molecule("nothing"));
    harness.run_steps(3);
    let plain = harness.state_mut().render_image(600, 450).unwrap();
    assert!(harness.state_mut().show_on_molecule("bond_orders.atoms.matrix"));
    harness.run_steps(3);
    harness.get_by_label("As lines").click_accesskit();
    harness.run_steps(3);
    assert!(differing(&plain, &harness.state_mut().render_image(600, 450).unwrap()) > 500);
    // Values at the lines' middles, without atom names over them.
    let labels = harness.state().placed_labels(600.0, 450.0);
    assert!(!labels.is_empty(), "values on the lines");
    assert!(labels.iter().all(|(text, _)| text.parse::<f64>().is_ok() || text.chars().next().is_some_and(|c| c.is_ascii_digit())), "{labels:?}");

    // Nothing shown: the plain molecule, bonds at full size again.
    assert!(harness.state_mut().show_on_molecule("nothing"));
    harness.run_steps(3);
    assert_eq!(differing(&plain, &harness.state_mut().render_image(600, 450).unwrap()), 0);
}

#[test]
fn weak_interactions_appear_as_the_threshold_drops() {
    use egui::accesskit::{Action, ActionData, ActionRequest, Role};
    use egui_kittest::kittest::{By, NodeT};
    let mut harness = app_with(vec![example("FeCp2-IQA-ALLPAIRS").join("FeCp2-IQA-ALLPAIRS.apost.json")]);
    harness.run_steps(2);
    assert!(harness.state_mut().show_on_molecule("enpart.total.fragments"));
    harness.run_steps(3);
    harness.get_by_label("As lines").click_accesskit();
    harness.run_steps(3);
    // Cp-Cp (+10.5 kcal/mol) is under 10% of Fe-Cp (-381.5): left out.
    harness.get_by_label_contains("2 of 3 pairs drawn");
    let slider = harness
        .get_all(By::new().role(Role::Slider))
        .find(|n| n.accesskit_node().label().as_deref() == Some("smallest pair drawn, of the largest"))
        .expect("threshold slider");
    let (target_node, target_tree) = slider.accesskit_node().locate();
    harness.event(egui::Event::AccessKitActionRequest(ActionRequest { action: Action::SetValue, target_node, target_tree, data: Some(ActionData::NumericValue(1.0)) }));
    harness.run_steps(3);
    harness.get_by_label_contains("3 of 3 pairs drawn");
    // Its line bows around the Fe (the three centers are in a line), so
    // its value is placed.
    let labels = harness.state().placed_labels(600.0, 450.0);
    assert!(labels.iter().any(|(text, _)| text == "+10.5"), "{labels:?}");
}
