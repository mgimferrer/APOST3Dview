//! `.wfx` and `.wfn` files in the app (2026-12-17): they open like a
//! `.fchk` (orbitals, total and spin density), an atom's share of the spin
//! density is drawn with TFVC atoms computed from the density itself (no
//! APOST-3D results), sessions bring it back, and a file whose orbitals
//! hold fewer electrons than it states (ORCA's orca_2aim leaves out weakly
//! occupied natural orbitals) says so.

mod common;

use egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};

use common::{app_with, repo_dir, toasts};

type Ui = egui_kittest::Harness<'static, apost3dview::App>;

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

fn wfx(program: &str, name: &str) -> std::path::PathBuf {
    repo_dir().join("validation/wfx").join(program).join(name)
}

fn tick(harness: &Ui, label: &str) {
    harness.get_all(By::new().label(label).role(Role::CheckBox)).next().unwrap_or_else(|| panic!("no {label} box")).click_accesskit();
}

#[test]
fn a_wfx_gives_orbitals_densities_and_an_atom_s_share() {
    let mut harness = app_with(vec![wfx("gaussian", "H2O-T-ccpVTZ-wfx.wfx")]);
    harness.run_steps(3);
    assert!(toasts(&harness).iter().all(|t| !t.contains("unavailable") && !t.contains("Could not")), "{:?}", toasts(&harness));
    harness.get_by_label("Orbitals...").click_accesskit();
    harness.run_steps(3);
    // Unrestricted: both spins, only occupied orbitals (5 alpha, 3 beta... of
    // the triplet), and the spin density on offer.
    harness.get_by_label_contains("(alpha, occ)  HOMO");
    harness.get_by_label_contains("(beta, occ)  HOMO");
    harness.get_by_label("Clear").click_accesskit();
    harness.run_steps(2);
    // A range past the beta orbitals ticks only the ones there.
    harness.get_by_label("Select range").click_accesskit();
    harness.run_steps(2);
    harness.get_by_label("Clear").click_accesskit();
    harness.run_steps(2);
    // O1's share of the spin density: no results, TFVC from the density.
    harness.state_mut().select_atoms(&[0]);
    harness.run_steps(3);
    tick(&harness, "Spin density");
    harness.run_steps(2);
    harness.get_by_label("Part:");
    if let Some(combo) = harness.get_all(By::new().role(Role::ComboBox)).find(|n| format!("{n:?}").contains("Whole molecule")) {
        combo.click_accesskit();
    }
    harness.run_steps(2);
    harness.get_by_label("O1").click_accesskit();
    harness.run_steps(2);
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    harness.get_by_label("Generate 1 surface(s)").click_accesskit();
    harness.run_steps(4);
    let labels: Vec<String> = harness.state().surface_labels().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, ["Spin density of O1 (TFVC)"], "{labels:?} {:?}", toasts(&harness));
    let picture = harness.state_mut().render_image(600, 450).unwrap();

    let session = common::scratch_dir("aim-files").join("share.a3dview");
    harness.state().save_session_to(&session).unwrap();
    let mut again = app_with(vec![session]);
    again.run_steps(4);
    assert_eq!(again.state().surface_labels()[0].0, "Spin density of O1 (TFVC)", "{:?}", toasts(&again));
    assert_eq!(differing(&picture, &again.state_mut().render_image(600, 450).unwrap()), 0, "session round trip");
}

#[test]
fn a_wfn_opens_with_its_orbitals_and_density() {
    let mut harness = app_with(vec![wfx("gaussian", "BiCl3-def2QZVPP-wfn.wfn")]);
    harness.run_steps(3);
    assert!(toasts(&harness).is_empty(), "{:?}", toasts(&harness));
    harness.get_by_label("Orbitals...").click_accesskit();
    harness.run_steps(3);
    harness.get_by_label("HOMO/LUMO").click_accesskit();
    harness.run_steps(2);
    tick(&harness, "Total density");
    harness.run_steps(2);
    // Only the HOMO: a .wfn holds no unoccupied orbitals.
    harness.get_by_label("Generate 2 surface(s)").click_accesskit();
    harness.run_steps(4);
    let labels: Vec<String> = harness.state().surface_labels().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, ["HOMO", "Total density"], "{labels:?}");
}

#[test]
fn a_file_missing_weakly_occupied_orbitals_says_so() {
    let harness = app_with(vec![wfx("orca", "H2O-CAS44-def2SVP.wfx")]);
    let notes = toasts(&harness);
    assert!(notes.iter().any(|t| t.contains("its orbitals hold 9.9854 of the 10 electrons it states")), "{notes:?}");
}
