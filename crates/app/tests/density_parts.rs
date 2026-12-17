//! Atomic and fragment densities (Martí, 2026-12-17): the share of the
//! density on a fragment or on selected atoms, w(r) rho(r), with the TFVC
//! atoms of APOST-3D's results (or, without them, TFVC atoms computed from
//! the density itself), named after the part, kept in sessions.

mod common;

use egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};

use common::{app_with, example};

type Ui = egui_kittest::Harness<'static, apost3dview::App>;

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

fn choose_part(harness: &mut Ui, part: &str) {
    if let Some(combo) = harness.get_all(By::new().role(Role::ComboBox)).find(|n| format!("{n:?}").contains("Whole molecule")) {
        combo.click_accesskit();
    }
    harness.run_steps(2);
    harness.get_by_label(part).click_accesskit();
    harness.run_steps(2);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
}

#[test]
fn a_fragment_density_is_generated_and_kept_in_sessions() {
    let mut harness = app_with(vec![example("CH3F-GEOS").join("CH3F-GEOS.apost.json")]);
    harness.run_steps(3);
    harness.get_by_label("Surfaces").click_accesskit();
    harness.run_steps(3);
    harness.get_by_label("Clear").click_accesskit();
    harness.get_by_label("Total density").click_accesskit();
    harness.run_steps(2);
    harness.get_by_label("Part:");
    choose_part(&mut harness, "1 F");
    harness.get_by_label("Generate 1 surface(s)").click_accesskit();
    harness.run_steps(4);
    let labels: Vec<String> = harness.state().surface_labels().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, ["Total density of 1 F (TFVC)"], "{labels:?}");
    let picture = harness.state_mut().render_image(600, 450).unwrap();

    let session = common::scratch_dir("density-parts").join("part.a3dview");
    harness.state().save_session_to(&session).unwrap();
    let text = std::fs::read_to_string(&session).unwrap();
    assert!(text.contains("part_atoms = [2]") && text.contains("part_name = \"1 F\""), "{text}");
    let mut again = app_with(vec![session]);
    again.run_steps(4);
    assert_eq!(again.state().surface_labels()[0].0, "Total density of 1 F (TFVC)");
    assert_eq!(differing(&picture, &again.state_mut().render_image(600, 450).unwrap()), 0, "session round trip");
}

#[test]
fn a_wavefunction_alone_offers_parts_with_tfvc_atoms_from_its_density() {
    // No APOST-3D results (since 2026-12-17): the share of selected atoms,
    // with TFVC atoms computed from the density as APOST-3D does.
    let mut harness = app_with(vec![common::repo_dir().join("validation/gaussian/H2O-631G.fchk")]);
    harness.run_steps(3);
    harness.get_by_label("Orbitals...").click_accesskit();
    harness.run_steps(3);
    harness.state_mut().select_atoms(&[0]);
    harness.run_steps(3);
    harness.get_by_label("Clear").click_accesskit();
    harness.get_by_label("Total density").click_accesskit();
    harness.run_steps(2);
    harness.get_by_label("Part:");
    choose_part(&mut harness, "O1");
    harness.get_by_label("Generate 1 surface(s)").click_accesskit();
    harness.run_steps(4);
    let labels: Vec<String> = harness.state().surface_labels().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, ["Total density of O1 (TFVC)"], "{labels:?}");
}
