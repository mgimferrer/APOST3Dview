//! History (Martí, 2026-12-18): every action can be undone and redone
//! (Cmd/Ctrl+Z, Shift+Cmd/Ctrl+Z), the History window lists them, a click
//! goes back to one, closing a structure can be undone, the view and the
//! selection are not actions, and opening a session starts afresh.

mod common;

use egui::Modifiers;
use egui::accesskit::{Action, ActionData, ActionRequest, Role};
use egui_kittest::kittest::{By, NodeT, Queryable};

use common::{app_with, repo_dir, scratch_dir};

type Ui = egui_kittest::Harness<'static, apost3dview::App>;

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

fn texts(h: &Ui) -> Vec<String> {
    h.state().history_texts().0
}

fn undo(h: &mut Ui) {
    h.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(4);
}

fn redo(h: &mut Ui) {
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::Z);
    h.run_steps(4);
}

fn set_value(h: &mut Ui, shown: &str, value: f64) {
    let field = h.get_all(By::new().role(Role::SpinButton)).find(|n| n.value().as_deref() == Some(shown)).unwrap_or_else(|| panic!("no field showing {shown}"));
    let (target_node, target_tree) = field.accesskit_node().locate();
    h.event(egui::Event::AccessKitActionRequest(ActionRequest { action: Action::SetValue, target_node, target_tree, data: Some(ActionData::NumericValue(value)) }));
    h.run_steps(4);
}

#[test]
fn actions_are_undone_and_redone_and_listed() {
    let mut h = app_with(vec![repo_dir().join("validation/gaussian/H2O-ccpVDZ.fchk")]);
    h.run_steps(4);
    let start = h.state_mut().render_image(400, 300).unwrap();
    assert_eq!(texts(&h), ["Start"], "opening the first file is where the history starts");

    // Generate the HOMO, lower its isovalue, measure a distance, hide an H.
    h.get_by_label("Orbitals...").click_accesskit();
    h.run_steps(3);
    h.get_by_label("HOMO/LUMO").click_accesskit();
    h.run_steps(2);
    h.get_by_label("Generate 2 orbital(s)").click_accesskit();
    h.run_steps(4);
    let with_homo = h.state_mut().render_image(400, 300).unwrap();
    set_value(&mut h, "0.075", 0.03);
    let lower = h.state_mut().render_image(400, 300).unwrap();
    h.state_mut().select_atoms(&[0, 1]);
    h.run_steps(3);
    h.query_all_by_label("Add distance").next().unwrap().click_accesskit();
    h.run_steps(3);
    h.query_all_by_label("Hide selected").next().unwrap().click_accesskit();
    h.run_steps(3);
    let list = texts(&h);
    assert_eq!(list.len(), 5, "{list:?}");
    assert_eq!(list[1], "Generated 2 surfaces");
    assert_eq!(list[2], "Isovalue of HOMO: 0.075 \u{2192} 0.03");
    assert!(list[3].starts_with("Added distance"), "{list:?}");
    assert!(list[4].starts_with("Hid 2 atoms"), "{list:?}");

    // Undo twice: the lowered isovalue's picture again.
    undo(&mut h);
    undo(&mut h);
    assert_eq!(h.state().history_texts().1, 2);
    assert_eq!(differing(&lower, &h.state_mut().render_image(400, 300).unwrap()), 0, "back to the lowered isovalue");
    undo(&mut h);
    assert_eq!(differing(&with_homo, &h.state_mut().render_image(400, 300).unwrap()), 0, "back to the first isovalue");
    // Redo all the way, then back to the start from the History window.
    redo(&mut h);
    redo(&mut h);
    redo(&mut h);
    assert_eq!(h.state().history_texts().1, 4);
    h.get_by_label("History").click_accesskit();
    h.run_steps(3);
    h.get_all(By::new().label("Start")).next().unwrap().click_accesskit();
    h.run_steps(4);
    assert!(h.state().surface_labels().is_empty(), "no surfaces at the start");
    assert_eq!(differing(&start, &h.state_mut().render_image(400, 300).unwrap()), 0, "the start's picture");
    // ... and forward again to the isovalue: the surfaces come back from
    // memory, without being computed again.
    h.get_by_label("Isovalue of HOMO: 0.075 \u{2192} 0.03").click_accesskit();
    h.run_steps(4);
    assert_eq!(differing(&lower, &h.state_mut().render_image(400, 300).unwrap()), 0);
    // A new action drops the ones undone.
    h.state_mut().select_atoms(&[0]);
    h.run_steps(3);
    h.query_all_by_label("Hide selected").next().unwrap().click_accesskit();
    h.run_steps(4);
    let list = texts(&h);
    assert_eq!(list.len(), 4, "{list:?}");
    assert!(list[3].starts_with("Hid 1 atom"), "{list:?}");
    // Turning the view and selecting are not actions.
    h.state_mut().turn_view(0.3, 0.2);
    h.state_mut().select_atoms(&[2]);
    h.run_steps(4);
    assert_eq!(texts(&h), list);
}

#[test]
fn a_closed_structure_comes_back_with_its_surfaces() {
    let mut h = app_with(vec![repo_dir().join("validation/gaussian/H2O-631G.fchk"), repo_dir().join("validation/gaussian/H2O-ccpVDZ.fchk")]);
    h.run_steps(4);
    h.get_by_label("Orbitals...").click_accesskit();
    h.run_steps(3);
    h.get_by_label("HOMO/LUMO").click_accesskit();
    h.run_steps(2);
    h.get_by_label("Generate 2 orbital(s)").click_accesskit();
    h.run_steps(4);
    let before = h.state().structure_labels();
    let active = h.state().active_structure_label();
    let surfaces = h.state().surface_labels();
    h.get_all_by_label("\u{d7}").next().unwrap().click_accesskit();
    h.run_steps(4);
    assert_eq!(h.state().structure_labels().len(), 1);
    assert!(texts(&h).last().unwrap().starts_with("Closed"), "{:?}", texts(&h));
    undo(&mut h);
    assert_eq!(h.state().structure_labels(), before);
    // Shown again: the structure the undo brought back.
    let shown = h.state().active_structure_label();
    assert_eq!(shown.as_deref(), before.first().map(|s| s.as_str()), "{shown:?} {active:?}");
    if shown == active {
        assert_eq!(h.state().surface_labels(), surfaces);
    }
}

#[test]
fn opening_a_session_starts_a_fresh_history() {
    let mut h = app_with(vec![repo_dir().join("validation/gaussian/H2O-ccpVDZ.fchk")]);
    h.run_steps(4);
    h.state_mut().select_atoms(&[1]);
    h.run_steps(3);
    h.query_all_by_label("Hide selected").next().unwrap().click_accesskit();
    h.run_steps(4);
    assert_eq!(texts(&h).len(), 2);
    let session = scratch_dir("history").join("fresh.a3dview");
    h.state().save_session_to(&session).unwrap();
    h.state_mut().open_paths(vec![session]);
    h.run_steps(6);
    assert_eq!(texts(&h), ["Start"], "{:?}", texts(&h));
}
