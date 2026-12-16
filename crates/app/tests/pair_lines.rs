//! Chosen pairs (Reviewer 2 of the Chemistry-Methods manuscript, then
//! Martí, 2026-12-16): a pair quantity shown only for the pairs the user
//! picks, from the selection as in Measure, drawn as lines or bridges in the
//! value's color, the value beside each and draggable. Off by default (the
//! focus view), so nothing changes until asked for.

mod common;

use egui_kittest::kittest::Queryable;

use common::{app_with, example};

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

#[test]
fn atom_pairs_are_chosen_from_the_selection() {
    let mut harness = app_with(vec![example("H2O-Dimer-B3LYP").join("H2O-Dimer-B3LYP.apost.json")]);
    harness.run_steps(2);
    assert!(harness.state_mut().show_on_molecule("enpart.total.atoms"));
    harness.run_steps(3);
    let focus = harness.state_mut().render_image(600, 450).unwrap();

    harness.get_by_label("Chosen pairs").click_accesskit();
    harness.run_steps(3);
    harness.get_by_label_contains("No pairs chosen yet");
    assert_eq!(harness.state().legend_title(), None, "no legend without pairs");
    assert!(harness.query_by_label("Seen from").is_none(), "no focus to choose");

    // One atom: its three strongest pairs (its two O-H bonds and O1-O4).
    harness.state_mut().select_atoms(&[0]);
    harness.run_steps(2);
    harness.get_by_label("Add the strongest pairs of O1").click_accesskit();
    harness.run_steps(3);
    harness.get_by_label("O1 - H2");
    harness.get_by_label("O1 - H3");
    harness.get_by_label("O1 - O4");
    // Two atoms: their pair, the hydrogen bond.
    harness.state_mut().select_atoms(&[0, 5]);
    harness.run_steps(2);
    harness.get_by_label("Add pair O1 - H6 (\u{2212}118.2)").click_accesskit();
    harness.run_steps(3);
    harness.get_by_label("O1 - H6");
    let title = harness.state().legend_title().unwrap();
    assert!(title.starts_with("Inter-atomic interaction energy"), "{title}");
    harness.state_mut().select_atoms(&[]);
    harness.run_steps(3);
    let lines = harness.state_mut().render_image(600, 450).unwrap();
    assert!(differing(&focus, &lines) > 500, "the pairs are drawn");
    let labels = harness.state().placed_labels(600.0, 450.0);
    for value in ["\u{2212}118.2", "+152.5"] {
        assert!(labels.iter().any(|(text, _)| text == value), "{value} in {labels:?}");
    }

    // Bridges instead of lines.
    harness.get_by_label("Bridges").click_accesskit();
    harness.run_steps(3);
    let bridges = harness.state_mut().render_image(600, 450).unwrap();
    assert!(differing(&lines, &bridges) > 500, "bridges are drawn");

    // The session keeps the pairs and the style: the same picture again.
    let session = common::scratch_dir("chosen-pairs").join("pairs.a3dview");
    harness.state().save_session_to(&session).unwrap();
    let text = std::fs::read_to_string(&session).unwrap();
    assert!(text.contains("pairs = \"chosen\"") && text.contains("pair_style = \"bridges\""), "{text}");
    let mut again = app_with(vec![session]);
    again.run_steps(3);
    assert_eq!(differing(&bridges, &again.state_mut().render_image(600, 450).unwrap()), 0, "session round trip");

    // A pair taken away, then back to the focus view: as before.
    {
        use egui_kittest::kittest::NodeT;
        let middle = |b: egui::accesskit::Rect| (b.y0 + b.y1) / 2.0;
        let row = middle(harness.get_by_label("O1 - H2").accesskit_node().bounding_box().unwrap());
        let cross = harness
            .get_all_by_label("\u{d7}")
            .find(|n| n.accesskit_node().bounding_box().is_some_and(|b| (middle(b) - row).abs() < 4.0))
            .expect("the pair's \u{d7}");
        cross.click_accesskit();
    }
    harness.run_steps(3);
    assert!(harness.query_by_label("O1 - H2").is_none());
    harness.get_by_label("Seen from one").click_accesskit();
    harness.run_steps(3);
    assert_eq!(differing(&focus, &harness.state_mut().render_image(600, 450).unwrap()), 0, "and back equal");
}

#[test]
fn a_session_without_chosen_pairs_writes_nothing_new() {
    let mut harness = app_with(vec![example("H2O-Dimer-B3LYP").join("H2O-Dimer-B3LYP.apost.json")]);
    harness.run_steps(2);
    assert!(harness.state_mut().show_on_molecule("enpart.total.atoms"));
    harness.run_steps(3);
    let session = common::scratch_dir("chosen-pairs-none").join("focus.a3dview");
    harness.state().save_session_to(&session).unwrap();
    let text = std::fs::read_to_string(&session).unwrap();
    for key in ["pairs =", "pair_style", "chosen_atom_pairs", "chosen_fragment_pairs"] {
        assert!(!text.contains(key), "{key} written in a focus-view session");
    }
}

#[test]
fn fragment_pairs_bow_around_a_center_in_between() {
    let mut harness = app_with(vec![example("FeCp2-IQA-ALLPAIRS").join("FeCp2-IQA-ALLPAIRS.apost.json")]);
    harness.run_steps(2);
    assert!(harness.state_mut().show_on_molecule("enpart.total.fragments"));
    harness.run_steps(3);
    harness.get_by_label("Chosen pairs").click_accesskit();
    harness.run_steps(3);
    // An atom of each ring: the two Cp fragments, whose line passes the Fe.
    let (first_cp, second_cp) = (1, 11);
    harness.state_mut().select_atoms(&[first_cp, second_cp]);
    harness.run_steps(2);
    harness.get_by_label_contains("Add pair 2 C5H5 - 3 C5H5").click_accesskit();
    harness.run_steps(3);
    harness.state_mut().select_atoms(&[]);
    harness.run_steps(3);
    let labels = harness.state().placed_labels(600.0, 450.0);
    assert!(labels.iter().any(|(text, _)| text == "+10.5"), "{labels:?}");
}

/// A chosen pair's value is dragged like a measurement label: it moves with
/// the pointer, the view doesn't turn, and the session keeps the offset.
#[test]
fn a_pair_value_is_dragged_and_stays_there() {
    use egui::{Event, Modifiers, PointerButton};
    let mut harness = app_with(vec![example("H2O-Dimer-B3LYP").join("H2O-Dimer-B3LYP.apost.json")]);
    harness.run_steps(2);
    assert!(harness.state_mut().show_on_molecule("enpart.total.atoms"));
    harness.run_steps(3);
    harness.get_by_label("Chosen pairs").click_accesskit();
    harness.run_steps(3);
    harness.state_mut().select_atoms(&[0, 5]);
    harness.run_steps(3);
    harness.get_by_label("Add pair O1 - H6 (\u{2212}118.2)").click_accesskit();
    harness.run_steps(3);
    harness.state_mut().select_atoms(&[]);
    harness.run_steps(4);
    let find = |h: &egui_kittest::Harness<'static, apost3dview::App>| h.state().labels_in_view().into_iter().find(|(t, _)| t == "\u{2212}118.2").map(|(_, r)| r).unwrap_or_else(|| panic!("the value: {:?}", h.state().labels_in_view()));
    let before = find(&harness);
    let camera = harness.state().camera_state();
    let (from, to) = (before.center(), before.center() + egui::vec2(60.0, 25.0));
    harness.event(Event::PointerMoved(from));
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    for step in 1..=10 {
        harness.event(Event::PointerMoved(from + (to - from) * step as f32 / 10.0));
        harness.run_steps(1);
    }
    harness.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(3);
    let after = find(&harness);
    let moved = after.center() - before.center();
    assert!((moved.x - 60.0).abs() < 6.0 && (moved.y - 25.0).abs() < 6.0, "moved by {moved:?}");
    assert_eq!(harness.state().camera_state(), camera, "the view didn't turn");

    let session = common::scratch_dir("chosen-pairs-drag").join("dragged.a3dview");
    harness.state().save_session_to(&session).unwrap();
    assert!(std::fs::read_to_string(&session).unwrap().contains("label_offset"));
    let mut again = app_with(vec![session]);
    again.run_steps(4);
    let reopened = find(&again);
    assert!((reopened.center() - after.center()).length() < 1.0, "{reopened:?} vs {after:?}");
}
