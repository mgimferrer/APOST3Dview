//! Values beside their atoms or fragments joined to them by a thin line,
//! and dragged anywhere with the line following (Martí, 2026-12-17: "which
//! number goes to which atom" at a glance).

mod common;

use egui::{Event, Modifiers, PointerButton, Pos2, Rect};
use egui_kittest::kittest::Queryable;

use common::{app_with, example};

type Ui = egui_kittest::Harness<'static, apost3dview::App>;

/// The fluorine's value and the line from it.
fn fluorine(h: &Ui) -> (Rect, (Pos2, Pos2)) {
    let rect = h.state().labels_in_view().into_iter().find(|(t, _)| t.starts_with("F2")).map(|(_, r)| r).unwrap_or_else(|| panic!("no F2 value: {:?}", h.state().labels_in_view()));
    let line = h
        .state()
        .leaders_in_view()
        .into_iter()
        .find(|(a, _)| rect.expand(4.0).contains(*a))
        .unwrap_or_else(|| panic!("no line from {rect:?}: {:?}", h.state().leaders_in_view()));
    (rect, line)
}

fn drag(h: &mut Ui, from: Pos2, by: egui::Vec2) {
    let to = from + by;
    h.event(Event::PointerMoved(from));
    h.run_steps(1);
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    for step in 1..=10 {
        h.event(Event::PointerMoved(from + by * step as f32 / 10.0));
        h.run_steps(1);
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

#[test]
fn values_beside_have_lines_that_follow_a_drag() {
    let mut harness = app_with(vec![example("CH3F-GEOS").join("CH3F-GEOS.apost.json")]);
    harness.run_steps(2);
    assert!(harness.state_mut().show_on_molecule("populations.atoms.charges"));
    harness.run_steps(4);
    let values = harness.state().labels_in_view().len();
    assert!(values >= 4, "{:?}", harness.state().labels_in_view());
    assert!(harness.state().leaders_in_view().len() >= 3, "lines: {:?}", harness.state().leaders_in_view());
    assert!(harness.query_by_label("Put the values back").is_none(), "nothing moved yet");

    let (before, (start, end)) = fluorine(&harness);
    let camera = harness.state().camera_state();
    drag(&mut harness, before.center(), egui::vec2(70.0, -45.0));
    let (after, (start_after, end_after)) = fluorine(&harness);
    let moved = after.center() - before.center();
    assert!((moved.x - 70.0).abs() < 6.0 && (moved.y + 45.0).abs() < 6.0, "moved by {moved:?}");
    assert_eq!(harness.state().camera_state(), camera, "the view didn't turn");
    assert!((start_after - start).length() > 30.0, "the line left from the moved value");
    assert!((end_after - end).length() < 20.0, "and still ends at the fluorine: {end:?} -> {end_after:?}");

    // Kept in the session.
    let session = common::scratch_dir("value-lines").join("moved.a3dview");
    harness.state().save_session_to(&session).unwrap();
    assert!(std::fs::read_to_string(&session).unwrap().contains("[structures.results_view.moved_values]"));
    let mut again = app_with(vec![session]);
    again.run_steps(4);
    let (reopened, _) = fluorine(&again);
    assert!((reopened.center() - after.center()).length() < 1.0, "{reopened:?} vs {after:?}");

    // Put back where the program placed it.
    harness.get_by_label("Put the values back").click_accesskit();
    harness.run_steps(3);
    let (back, _) = fluorine(&harness);
    assert!((back.center() - before.center()).length() < 1.0, "{back:?} vs {before:?}");
}
