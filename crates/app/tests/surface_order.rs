//! The surface list sorted on request and kept sorted as surfaces are
//! added (Sorted), or ordered by hand with the arrows, which switches
//! Sorted off (Martí, 2026-12-17: MO 10, 13, 14 generated first, then 12
//! and 11, should be listable in order).

mod common;

use egui_kittest::kittest::{NodeT, Queryable};

use common::{app_with, repo_dir};

type Ui = egui_kittest::Harness<'static, apost3dview::App>;

fn generate(harness: &mut Ui, mos: &[usize]) {
    for &mo in mos {
        harness.get_by_label("Clear").click_accesskit();
        harness.run_steps(2);
        harness.query_all_by_label_contains(&format!("MO {mo}  ")).next().unwrap_or_else(|| panic!("no MO {mo} row")).click_accesskit();
        harness.run_steps(2);
        harness.get_by_label("Generate 1 orbital(s)").click_accesskit();
        harness.run_steps(3);
    }
}

fn names(harness: &Ui) -> Vec<String> {
    harness.state().surface_labels().into_iter().map(|(label, _)| label).collect()
}

#[test]
fn surfaces_are_sorted_on_request_and_by_hand() {
    // cc-pVTZ water: enough orbitals; MO 5 is the HOMO, 6 the LUMO.
    let mut harness = app_with(vec![repo_dir().join("validation/gaussian/H2O-ccpVTZ.fchk")]);
    harness.run_steps(3);
    harness.get_by_label("Orbitals...").click_accesskit();
    harness.run_steps(3);
    generate(&mut harness, &[10, 13, 14, 12, 11]);
    assert_eq!(names(&harness), ["MO 10", "MO 13", "MO 14", "MO 12", "MO 11"], "in the order generated");

    harness.get_by_label("Sorted").click_accesskit();
    harness.run_steps(3);
    assert_eq!(names(&harness), ["MO 10", "MO 11", "MO 12", "MO 13", "MO 14"]);
    // Kept sorted as more are added.
    generate(&mut harness, &[8]);
    assert_eq!(names(&harness)[0], "MO 8");

    // A move by hand: MO 8 down one, and Sorted is off.
    let first_down = harness.get_all_by_label("\u{2b07}").next().unwrap();
    first_down.click_accesskit();
    harness.run_steps(3);
    assert_eq!(&names(&harness)[..2], ["MO 10", "MO 8"]);
    let sorted = harness.get_by_label("Sorted");
    assert_eq!(sorted.accesskit_node().toggled(), Some(egui::accesskit::Toggled::False), "a hand-made order switches Sorted off");
}
