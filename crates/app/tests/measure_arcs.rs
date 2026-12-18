//! Arcs for angles and dihedrals (Martí, 2026-12-18): each angle and
//! dihedral is marked by an arc (an angle's between its bonds at its middle
//! atom, a dihedral's around its central bond), its value just outside;
//! on by default, a checkbox removes them, sessions keep the choice, and a
//! session saved before arcs existed reopens without them, as it was made.

mod common;

use egui_kittest::kittest::Queryable;

use common::{app_with, repo_dir, scratch_dir};

type Ui = egui_kittest::Harness<'static, apost3dview::App>;

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

fn add(h: &mut Ui, atoms: &[usize]) {
    h.state_mut().select_atoms(atoms);
    h.run_steps(3);
    let label = ["Add distance", "Add angle", "Add dihedral"][atoms.len() - 2];
    h.query_all_by_label(label).next().expect(label).click_accesskit();
    h.run_steps(3);
}

#[test]
fn angles_and_dihedrals_are_marked_by_arcs() {
    // 4-Nitroaniline: the two angles at the nitro N, and the amino H's
    // dihedral against the ring (0 degrees).
    let mut h = app_with(vec![repo_dir().join("examples/electrostatic-potential/nitroaniline.fchk")]);
    h.run_steps(3);
    add(&mut h, &[14, 13, 15]);
    add(&mut h, &[3, 13, 14]);
    add(&mut h, &[11, 10, 0, 1]);
    h.state_mut().select_atoms(&[]);
    h.run_steps(3);
    let with_arcs = h.state_mut().render_image(800, 600).unwrap();
    // A value that rounds to zero has no sign.
    let texts: Vec<String> = h.state().placed_labels(800.0, 600.0).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t == "0.00\u{b0}") && !texts.iter().any(|t| t.starts_with("-0.00")), "{texts:?}");

    // The checkbox takes them away.
    h.query_all_by_label("Arcs").next().expect("the Arcs box").click_accesskit();
    h.run_steps(3);
    let without = h.state_mut().render_image(800, 600).unwrap();
    assert!(differing(&with_arcs, &without) > 500, "the arcs are drawn");

    // Sessions keep the choice, both ways.
    let dir = scratch_dir("measure-arcs");
    let off = dir.join("off.a3dview");
    h.state().save_session_to(&off).unwrap();
    h.query_all_by_label("Arcs").next().unwrap().click_accesskit();
    h.run_steps(3);
    let on = dir.join("on.a3dview");
    h.state().save_session_to(&on).unwrap();
    assert!(std::fs::read_to_string(&on).unwrap().contains("measurement_arcs = true"));
    for (session, picture) in [(&on, &with_arcs), (&off, &without)] {
        let mut again = app_with(vec![session.clone()]);
        again.run_steps(4);
        assert_eq!(differing(picture, &again.state_mut().render_image(800, 600).unwrap()), 0, "{}", session.display());
    }

    // A session from before arcs (no such line) reopens without them.
    let text = std::fs::read_to_string(&on).unwrap().replace("measurement_arcs = true\n", "");
    let old = dir.join("old.a3dview");
    std::fs::write(&old, text).unwrap();
    let mut again = app_with(vec![old]);
    again.run_steps(4);
    assert_eq!(differing(&without, &again.state_mut().render_image(800, 600).unwrap()), 0, "an older session keeps its picture");
}

fn drag(h: &mut Ui, from: egui::Pos2, by: egui::Vec2) {
    use egui::{Event, Modifiers, PointerButton};
    h.event(Event::PointerMoved(from));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    for step in 1..=10 {
        h.event(Event::PointerMoved(from + by * step as f32 / 10.0));
        h.run_steps(1);
    }
    h.event(Event::PointerButton { pos: from + by, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

/// A measurement's value, dragged away, keeps a thin line to what it
/// measures (as values beside their atoms do); in its place it has none;
/// Put the labels back returns it.
#[test]
fn a_moved_measurement_value_keeps_a_line_to_what_it_measures() {
    let mut h = app_with(vec![repo_dir().join("examples/electrostatic-potential/nitroaniline.fchk")]);
    h.run_steps(3);
    add(&mut h, &[14, 13, 15]);
    h.state_mut().select_atoms(&[]);
    h.run_steps(3);
    let value = |h: &Ui| h.state().labels_in_view().into_iter().find(|(t, _)| t.ends_with('\u{b0}')).map(|(_, r)| r).expect("the angle's value");
    let before = value(&h);
    assert!(h.state().leaders_in_view().is_empty(), "no line in its own place: {:?}", h.state().leaders_in_view());
    assert!(h.query_by_label("Put the labels back").is_none());
    drag(&mut h, before.center(), egui::vec2(90.0, 70.0));
    let after = value(&h);
    assert!((after.center() - before.center()).length() > 60.0, "{before:?} -> {after:?}");
    let lines = h.state().leaders_in_view();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(after.expand(4.0).contains(lines[0].0), "the line leaves from the value");
    // It ends at the arc's middle, just beside where the value first sat.
    assert!(before.expand(16.0).contains(lines[0].1), "{lines:?} {before:?}");
    h.get_by_label("Put the labels back").click_accesskit();
    h.run_steps(3);
    assert!((value(&h).center() - before.center()).length() < 1.0);
    assert!(h.state().leaders_in_view().is_empty());
}
