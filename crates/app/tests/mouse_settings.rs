//! Settings > Mouse (Martí, 2026-12-17): dragging can turn the view the
//! other way, left and right and up and down separately.

mod common;

use egui::{Event, Modifiers, PointerButton, Pos2};

use common::{app_with, repo_dir};

type Ui = egui_kittest::Harness<'static, apost3dview::App>;

fn dragged(horizontal: bool, vertical: bool, by: egui::Vec2) -> [f32; 4] {
    let mut harness: Ui = app_with(vec![repo_dir().join("validation/gaussian/H2O-631G.fchk")]);
    harness.run_steps(3);
    harness.state_mut().set_mouse_inverted(horizontal, vertical);
    // From the middle of the view (left of the windows), in small steps.
    let from = Pos2::new(250.0, 300.0);
    harness.event(Event::PointerMoved(from));
    harness.run_steps(1);
    harness.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
    harness.run_steps(1);
    for step in 1..=10 {
        harness.event(Event::PointerMoved(from + by * step as f32 / 10.0));
        harness.run_steps(1);
    }
    harness.event(Event::PointerButton { pos: from + by, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE });
    harness.run_steps(2);
    harness.state().camera_state().2
}

fn same(a: [f32; 4], b: [f32; 4]) -> bool {
    // q and -q are the same turn.
    let dot: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
    dot.abs() > 0.99999
}

#[test]
fn dragging_can_turn_the_view_the_other_way() {
    let right = egui::vec2(60.0, 0.0);
    let down = egui::vec2(0.0, 60.0);
    assert!(!same(dragged(false, false, right), dragged(false, false, -right)), "a drag turns the view");
    assert!(same(dragged(true, false, right), dragged(false, false, -right)), "inverted left and right");
    assert!(same(dragged(true, false, down), dragged(false, false, down)), "up and down untouched");
    assert!(same(dragged(false, true, down), dragged(false, false, -down)), "inverted up and down");
}
