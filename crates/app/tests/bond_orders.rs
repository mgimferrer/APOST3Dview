//! Bond orders: read for opened files (from distances, from APOST-3D),
//! kept in sessions; set in the Build window (keys 1 to 4 on a selected
//! bond, the Bond choice when adding), with hydrogens following; B and J;
//! the value slider as one undo step.

mod common;

use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use apost3dview::App;
use common::{app_with, example, scratch_dir};

type Ui = Harness<'static, App>;

fn click(harness: &mut Ui, label: &str) {
    harness.query_all_by_label(label).next().unwrap_or_else(|| panic!("no \"{label}\" to click")).click_accesskit();
    harness.run_steps(3);
}

fn open_build(harness: &mut Ui) {
    if !harness.state().window_expanded(&harness.ctx, "Build") {
        click(harness, "Build");
    }
}

fn press(harness: &mut Ui, at: Pos2) {
    harness.event(Event::PointerMoved(at));
    harness.run_steps(2);
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(3);
}

fn key(harness: &mut Ui, key: egui::Key) {
    harness.key_press(key);
    harness.run_steps(3);
}

fn count(orders: &[(usize, usize, String)], order: &str) -> usize {
    orders.iter().filter(|o| o.2 == order).count()
}

fn hydrogens(harness: &Ui) -> usize {
    harness.state().atomic_numbers().iter().filter(|&&z| z == 1).count()
}

#[test]
fn opened_files_get_orders_from_distances_and_sessions_keep_them() {
    let mut harness = app_with(vec![example("FeCO6-EOS").join("FeCO6-EOS.fchk")]);
    assert_eq!(count(&harness.state().bond_orders(), "?"), harness.state().bond_orders().len(), "none known when opened");
    let before = harness.state_mut().render_image(320, 240).unwrap();
    click(&mut harness, "From distances");
    let orders = harness.state().bond_orders();
    assert_eq!(count(&orders, "3"), 6, "six C≡O");
    let z = harness.state().atomic_numbers();
    assert!(orders.iter().filter(|o| z[o.0] == 26 || z[o.1] == 26).all(|o| o.2 == "?"), "Fe-C left out");
    let drawn = harness.state_mut().render_image(320, 240).unwrap();
    assert_ne!(drawn, before, "triple bonds drawn");
    // Not a copy: the opened structure itself shows them.
    assert_eq!(harness.state().structure_labels().len(), 1);
    // Shown off: as before, pixel for pixel.
    click(&mut harness, "Shown");
    assert_eq!(harness.state_mut().render_image(320, 240).unwrap(), before);
    click(&mut harness, "Shown");
    // A session keeps them.
    let session = scratch_dir("bond-orders").join("feco6.a3dview");
    harness.state().save_session_to(&session).unwrap();
    assert!(std::fs::read_to_string(&session).unwrap().contains("bond_orders"));
    let mut reopened = app_with(vec![session]);
    assert_eq!(reopened.state().bond_orders(), orders);
    assert_eq!(reopened.state_mut().render_image(320, 240).unwrap(), drawn);
    // Forget: all unknown again.
    click(&mut harness, "Forget");
    assert_eq!(count(&harness.state().bond_orders(), "?"), orders.len());
}

#[test]
fn ferrocene_rings_are_aromatic_and_apost3d_orders_round() {
    let mut harness = app_with(vec![example("FeCp2-EOS-OSLO").join("FeCp2-EOS-OSLO.apost.json")]);
    click(&mut harness, "From distances");
    let orders = harness.state().bond_orders();
    assert_eq!(count(&orders, "aromatic"), 10, "both Cp rings");
    click(&mut harness, "From APOST-3D");
    let orders = harness.state().bond_orders();
    let z = harness.state().atomic_numbers();
    assert!(orders.iter().filter(|o| z[o.0] == 6 && z[o.1] == 6).all(|o| o.2 == "aromatic"), "{orders:?}");
    assert!(orders.iter().filter(|o| z[o.0] == 1 || z[o.1] == 1).all(|o| o.2 == "1"));
}

/// Ethane with the Build window open, and where its C-C bond is drawn.
fn ethane_bond() -> (Ui, Pos2) {
    let mut harness = app_with(vec![example("C2H6-OSLO-2CH3").join("C2H6-OSLO-2CH3.fchk")]);
    open_build(&mut harness);
    let z = harness.state().atomic_numbers();
    let screen = harness.state().atom_window_positions();
    let c: Vec<usize> = (0..z.len()).filter(|&i| z[i] == 6).collect();
    let mid = Pos2::new((screen[c[0]][0] + screen[c[1]][0]) / 2.0, (screen[c[0]][1] + screen[c[1]][1]) / 2.0);
    (harness, mid)
}

#[test]
fn keys_set_a_selected_bonds_order_and_hydrogens_follow() {
    let (mut harness, mid) = ethane_bond();
    press(&mut harness, mid);
    for label in ["Single (1)", "Double (2)", "Triple (3)", "Aromatic (4)"] {
        assert!(harness.query_all_by_label(label).next().is_some(), "no {label}");
    }
    key(&mut harness, egui::Key::Num2);
    assert_eq!(hydrogens(&harness), 4, "ethylene");
    assert_eq!(count(&harness.state().bond_orders(), "2"), 1);
    key(&mut harness, egui::Key::Num3);
    assert_eq!(hydrogens(&harness), 2, "acetylene");
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(hydrogens(&harness), 6, "ethane back");
}

#[test]
fn a_clicked_bond_is_deleted_with_the_delete_key() {
    let (mut harness, mid) = ethane_bond();
    let atoms = harness.state().atomic_numbers().len();
    let bonds = harness.state().drawn_bonds().len();
    press(&mut harness, mid);
    assert!(harness.query_all_by_label("Delete the bond").next().is_some(), "the button shows for a selected bond");
    key(&mut harness, egui::Key::Delete);
    // In the copy: the C-C bond gone, every atom kept where it was.
    assert_eq!(harness.state().structure_labels().len(), 2);
    assert_eq!(harness.state().atomic_numbers().len(), atoms);
    let drawn = harness.state().drawn_bonds();
    assert_eq!(drawn.len(), bonds - 1);
    let z = harness.state().atomic_numbers();
    assert!(!drawn.iter().any(|b| z[b[0] - 1] == 6 && z[b[1] - 1] == 6), "{drawn:?}");
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(harness.state().drawn_bonds().len(), bonds, "undo brings it back");
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(harness.state().drawn_bonds().len(), bonds - 1, "redo");
}

#[test]
fn adding_with_a_double_bond() {
    let mut harness = app_with(vec![example("C2H6-OSLO-2CH3").join("C2H6-OSLO-2CH3.fchk")]);
    open_build(&mut harness);
    harness.state_mut().build_pick("element:C");
    key(&mut harness, egui::Key::Num2);
    let z = harness.state().atomic_numbers();
    let screen = harness.state().atom_window_positions();
    let h = (0..z.len()).filter(|&i| z[i] == 1).find(|&i| harness.state().atom_at_window_point(screen[i][0], screen[i][1]) == Some(i)).unwrap();
    let at = Pos2::new(screen[h][0], screen[h][1]);
    harness.event(Event::PointerMoved(at));
    harness.run_steps(3);
    assert_eq!(harness.state().build_add_hint().unwrap(), format!("Click to replace H{} by =CH2 (its atom gives up 1 more H)", h + 1));
    press(&mut harness, at);
    assert_eq!((harness.state().atomic_numbers().len(), hydrogens(&harness)), (9, 6), "propene");
    assert_eq!(count(&harness.state().bond_orders(), "2"), 1);
    // O makes no triple bond: said, nothing done.
    harness.state_mut().build_pick("element:O");
    key(&mut harness, egui::Key::Num3);
    let z = harness.state().atomic_numbers();
    let screen = harness.state().atom_window_positions();
    let h = (0..z.len()).filter(|&i| z[i] == 1).find(|&i| harness.state().atom_at_window_point(screen[i][0], screen[i][1]) == Some(i)).unwrap();
    harness.event(Event::PointerMoved(Pos2::new(screen[h][0], screen[h][1])));
    harness.run_steps(3);
    assert!(harness.state().build_add_hint().unwrap().starts_with("O makes no triple bond"));
}

#[test]
fn bond_and_join_selected_atoms() {
    let mut harness = app_with(vec![example("C2H6-OSLO-2CH3").join("C2H6-OSLO-2CH3.fchk")]);
    open_build(&mut harness);
    let z = harness.state().atomic_numbers();
    let p = harness.state().atom_positions();
    let c = z.iter().position(|&x| x == 6).unwrap();
    let far_h = (0..z.len()).filter(|&i| z[i] == 1).max_by(|&a, &b| {
        let d = |i: usize| (0..3).map(|k| (p[i][k] - p[c][k]).powi(2)).sum::<f32>();
        d(a).total_cmp(&d(b))
    }).unwrap();
    // B: a bond between two atoms not bonded.
    let bonds = harness.state().bond_orders().len();
    harness.state_mut().select_atoms(&[c, far_h]);
    harness.run_steps(2);
    key(&mut harness, egui::Key::B);
    assert_eq!(harness.state().bond_orders().len(), bonds + 1);
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(3);
    // J on the two carbons of two ethanes: each gives up an H, butane.
    harness.state_mut().build_pick("molecule-ethylene");
    let at = Pos2::new(harness.state().atom_window_positions().iter().map(|q| q[0]).fold(f32::INFINITY, f32::min) - 150.0, 300.0);
    press(&mut harness, at);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    let z = harness.state().atomic_numbers();
    let carbons: Vec<usize> = (0..z.len()).filter(|&i| z[i] == 6).collect();
    assert_eq!(carbons.len(), 4);
    harness.state_mut().select_atoms(&[carbons[0], carbons[2]]);
    harness.run_steps(2);
    key(&mut harness, egui::Key::J);
    let z = harness.state().atomic_numbers();
    assert_eq!((z.len(), hydrogens(&harness)), (8 + 6 - 2, 6 + 4 - 2), "one piece: butene");
}

#[test]
fn a_joined_bond_is_selected_and_its_order_set_at_once() {
    // Ethane and a methane apart, their carbons joined: propane. Each
    // carbon gives up the hydrogen facing the other, so the new bond runs
    // across the view, and it is the selection: 2 and 3 make it double and
    // triple, the hydrogens following (Martí, 2026-12-07).
    let mut harness = app_with(vec![example("C2H6-OSLO-2CH3").join("C2H6-OSLO-2CH3.fchk")]);
    open_build(&mut harness);
    harness.state_mut().build_pick("molecule-methane");
    let at = Pos2::new(harness.state().atom_window_positions().iter().map(|q| q[0]).fold(f32::INFINITY, f32::min) - 150.0, 300.0);
    press(&mut harness, at);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    let z = harness.state().atomic_numbers();
    let c: Vec<usize> = (0..z.len()).filter(|&i| z[i] == 6).collect();
    let screen = harness.state().atom_window_positions();
    let apart = (screen[c[0]][0] - screen[c[2]][0]).hypot(screen[c[0]][1] - screen[c[2]][1]);
    harness.state_mut().select_atoms(&[c[0], c[2]]);
    harness.run_steps(2);
    key(&mut harness, egui::Key::J);
    assert_eq!((harness.state().atomic_numbers().len(), hydrogens(&harness)), (11, 8), "propane");
    assert!(harness.state().selected_atoms().is_empty(), "the new bond is the selection, not the atoms");
    assert!(harness.state().toast_texts().iter().any(|t| t == "Joined: 1, 2 or 3 sets the new bond's order"));
    let z = harness.state().atomic_numbers();
    let screen = harness.state().atom_window_positions();
    let orders = harness.state().bond_orders();
    let (a, b, _) = orders.iter().find(|o| z[o.0] == 6 && z[o.1] == 6 && o.2 == "1").cloned().expect("the joined C-C, single");
    let gap = (screen[a][0] - screen[b][0]).hypot(screen[a][1] - screen[b][1]);
    assert!(gap > apart * 0.25, "the new bond lies across the view: {gap} px (the carbons were {apart} px apart)");
    key(&mut harness, egui::Key::Num2);
    assert_eq!(hydrogens(&harness), 6, "propene");
    assert_eq!(count(&harness.state().bond_orders(), "2"), 1);
    key(&mut harness, egui::Key::Num3);
    assert_eq!(hydrogens(&harness), 4, "propyne");
    assert_eq!(count(&harness.state().bond_orders(), "3"), 1);
}

#[test]
fn a_slider_drag_is_one_undo_step() {
    let mut harness = app_with(vec![example("C2H6-OSLO-2CH3").join("C2H6-OSLO-2CH3.fchk")]);
    open_build(&mut harness);
    let z = harness.state().atomic_numbers();
    let c: Vec<usize> = (0..z.len()).filter(|&i| z[i] == 6).collect();
    harness.state_mut().select_atoms(&[c[0], c[1]]);
    harness.run_steps(3);
    let start = harness.state().atom_positions();
    harness.state_mut().build_slide(1.6, true);
    harness.state_mut().build_slide(1.8, false);
    harness.state_mut().build_slide(2.0, false);
    harness.run_steps(2);
    assert_eq!(harness.state().undo_steps(), 1);
    let p = harness.state().atom_positions();
    let d = (0..3).map(|k| (p[c[0]][k] - p[c[1]][k]).powi(2)).sum::<f32>().sqrt();
    assert!((d - 2.0).abs() < 1e-4, "{d}");
    harness.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
    harness.run_steps(3);
    assert_eq!(harness.state().atom_positions(), start);
}
