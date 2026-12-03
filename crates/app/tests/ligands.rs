//! Ligands on metals through real pointer events: pointing at a metal with
//! a ligand picked shows its free sites and says where the ligand would go;
//! Tab goes through the ways it can go; pointing at a site marker puts its
//! first donor there; Metal shape forces a shape; a click binds it (one
//! edit).

mod common;

use apost3dview_core::Molecule;
use egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use glam::Vec3;

use apost3dview::App;
use common::app_with;

type Ui = Harness<'static, App>;

fn click(harness: &mut Ui, label: &str) {
    harness.query_all_by_label(label).next().unwrap_or_else(|| panic!("no \"{label}\" to click")).click_accesskit();
    harness.run_steps(3);
}

fn hover(harness: &mut Ui, at: Pos2) {
    harness.event(Event::PointerMoved(at));
    harness.run_steps(2);
}

fn press(harness: &mut Ui, at: Pos2) {
    hover(harness, at);
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(3);
}

fn hint(harness: &Ui) -> String {
    harness.state().build_add_hint().unwrap_or_default()
}

/// A structure of `atoms` (element, position) built from nothing, with the
/// Build window open, zoomed out so a metal's sites are in view.
fn built(atoms: &[(u32, [f32; 3])]) -> Ui {
    let mut harness = app_with(Vec::new());
    let molecule = Molecule::from_atoms(atoms.iter().map(|a| a.0).collect(), atoms.iter().map(|a| Vec3::from_array(a.1)).collect());
    harness.state_mut().add_built_molecule("complex", molecule);
    harness.state_mut().zoom_view(4.0);
    harness.run_steps(3);
    click(&mut harness, "Build");
    harness
}

/// Where atom `i` is drawn.
fn at(harness: &Ui, i: usize) -> Pos2 {
    let p = harness.state().atom_window_positions()[i];
    Pos2::new(p[0], p[1])
}

/// A point on atom `i`, 12 px from its centre away from the nearest other
/// atom on screen (which may be drawn in front of it).
fn clear_of_others(harness: &Ui, i: usize) -> Pos2 {
    let all = harness.state().atom_window_positions();
    let centre = Pos2::new(all[i][0], all[i][1]);
    let nearest = (0..all.len()).filter(|&k| k != i).map(|k| Pos2::new(all[k][0], all[k][1])).min_by(|a, b| a.distance(centre).total_cmp(&b.distance(centre))).unwrap();
    centre + (centre - nearest).normalized() * 12.0
}

#[test]
fn two_cyclopentadienyls_make_ferrocene() {
    let mut harness = built(&[(26, [0.0; 3])]);
    harness.state_mut().build_pick("cp");
    harness.run_steps(2);
    let fe = at(&harness, 0);
    hover(&mut harness, fe);
    let text = hint(&harness);
    assert!(text.starts_with("Click to bind Cp to Fe1 on sites"), "{text}");
    // A Cp takes a face of the octahedron: three of its six corners.
    assert_eq!(harness.state().build_site_markers().len(), 6);
    press(&mut harness, fe);
    assert_eq!(harness.state().atomic_numbers().len(), 11);
    // A ring H lies in front of Fe's centre in this view: point at Fe on
    // its side away from the nearest atom drawn over it.
    let fe = clear_of_others(&harness, 0);
    hover(&mut harness, fe);
    assert_eq!(harness.state().build_site_markers().len(), 3, "{}", hint(&harness));
    press(&mut harness, fe);
    assert_eq!(harness.state().atomic_numbers().len(), 21);
    assert_eq!(harness.state().undo_steps(), 2);
    // The rings face each other across Fe.
    let p = harness.state().atom_positions();
    let ring = |from: usize| (from..from + 5).map(|i| Vec3::from_array(p[i])).sum::<Vec3>() / 5.0;
    let (a, b) = (ring(1), ring(11));
    assert!(a.normalize().dot(b.normalize()) < -0.999, "{a:?} {b:?}");
}

#[test]
fn tab_and_the_markers_choose_where_a_ligand_goes() {
    // PdCl, square planar: three free sites, a CO can go on any.
    let mut harness = built(&[(46, [0.0; 3]), (17, [2.3, 0.0, 0.0])]);
    harness.state_mut().build_pick("carbonyl");
    harness.run_steps(2);
    harness.state_mut().build_set_metal_shape("square-planar");
    harness.run_steps(1);
    assert!(harness.query_by_label("Metal shape:").is_some());
    let pd = at(&harness, 0);
    hover(&mut harness, pd);
    let text = hint(&harness);
    assert!(text.contains("way 1 of 3. Tab: the next way"), "{text}");
    assert_eq!(harness.state().build_site_markers().len(), 3);
    harness.key_press(egui::Key::Tab);
    harness.run_steps(3);
    let text = hint(&harness);
    assert!(text.contains("way 2 of 3"), "{text}");
    harness.key_press_modifiers(Modifiers::SHIFT, egui::Key::Tab);
    harness.run_steps(3);
    assert!(hint(&harness).contains("way 1 of 3"), "{}", hint(&harness));
    // Pointing at the third marker: the CO goes there.
    let marker = harness.state().build_site_markers()[2];
    hover(&mut harness, marker);
    let text = hint(&harness);
    assert!(text.contains("on site 3"), "{text}");
    press(&mut harness, marker);
    assert_eq!(harness.state().atomic_numbers(), vec![46, 17, 6, 8]);
    // The carbonyl's C where the marker was (2 A out), at the Pd-CO length.
    let p = harness.state().atom_positions();
    let c = Vec3::from_array(p[2]);
    assert!((c.length() - 1.90).abs() < 0.05, "Pd-C {}", c.length());
}

#[test]
fn a_ligand_says_why_it_cannot_go() {
    let mut harness = built(&[(46, [0.0; 3]), (17, [2.3, 0.0, 0.0])]);
    harness.state_mut().build_pick("bpy");
    harness.run_steps(2);
    harness.state_mut().build_set_metal_shape("linear");
    harness.run_steps(1);
    let pd = at(&harness, 0);
    hover(&mut harness, pd);
    let text = hint(&harness);
    assert!(text.contains("free site") && text.contains("as linear"), "{text}");
    // On the chloride: a chelate binds to metals only.
    let cl = at(&harness, 1);
    hover(&mut harness, cl);
    assert!(hint(&harness).contains("point at a metal atom"), "{}", hint(&harness));
}
