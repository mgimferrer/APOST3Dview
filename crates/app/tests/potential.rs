//! A total density colored by the molecular electrostatic potential
//! (2026-12-17): the values at its vertices are the potential of the nuclei
//! and the density there (core `ChargeDistribution`, validated against
//! Gaussian's cubegen), the legend says what it is, and sessions bring it
//! back pixel for pixel, with a fixed range.

mod common;

use egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};

use common::{app_with, repo_dir, toasts};

fn differing(a: &[u8], b: &[u8]) -> usize {
    a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count()
}

#[test]
fn a_density_colored_by_the_electrostatic_potential() {
    let fchk = repo_dir().join("validation/esp/H2O-T-ccpVTZ.fchk");
    let mut harness = app_with(vec![fchk.clone()]);
    harness.run_steps(3);
    harness.get_by_label("Orbitals...").click_accesskit();
    harness.run_steps(3);
    harness.get_by_label("Clear").click_accesskit();
    harness.get_all(By::new().label("Total density").role(Role::CheckBox)).next().unwrap().click_accesskit();
    harness.run_steps(2);
    harness.get_by_label("Generate 1 surface(s)").click_accesskit();
    harness.run_steps(4);
    let plain = harness.state_mut().render_image(600, 450).unwrap();
    harness.get_by_label("Colored by the electrostatic potential").click_accesskit();
    harness.run_steps(6);
    assert!(toasts(&harness).iter().all(|t| !t.contains("could not")), "{:?}", toasts(&harness));
    assert_eq!(harness.state().legend_title().as_deref(), Some("Electrostatic potential on the density surface (0.05), au"));
    let (range, samples) = harness.state().surface_potential(50).expect("the potential on the surface");
    assert!(range > 0.0 && samples.len() > 10, "{range} {}", samples.len());

    // The values are the potential at those points, as the core computes it.
    let wfn = apost3dview_core::parse_fchk_wavefunction(&fchk).unwrap();
    let summary = apost3dview_core::parse_fchk_summary(&fchk).unwrap();
    let nuclei = summary.coordinates_bohr.iter().zip(summary.nuclear_charges.unwrap()).map(|(c, z)| (glam::DVec3::from_array(*c), z)).collect();
    let charge = apost3dview_core::ChargeDistribution::new(&wfn.basis, &wfn.total_density_weights(), nuclei).unwrap();
    for (point, value) in &samples {
        let exact = charge.potential_exact(glam::DVec3::from_array(*point));
        assert!((exact - *value as f64).abs() < 1e-6, "at {point:?}: {value} vs {exact}");
    }
    let colored = harness.state_mut().render_image(600, 450).unwrap();
    assert!(differing(&plain, &colored) > 1000, "the colors changed the picture");

    // A fixed range, kept by the session with the coloring.
    harness.get_by_label("Automatic").click_accesskit();
    harness.run_steps(4);
    let picture = harness.state_mut().render_image(600, 450).unwrap();
    let session = common::scratch_dir("potential").join("esp.a3dview");
    harness.state().save_session_to(&session).unwrap();
    let text = std::fs::read_to_string(&session).unwrap();
    assert!(text.contains("potential = true") && text.contains("potential_range"), "{text}");
    let mut again = app_with(vec![session]);
    again.run_steps(6);
    assert_eq!(differing(&picture, &again.state_mut().render_image(600, 450).unwrap()), 0, "session round trip");
}

/// A larger surface (nitroprusside, local fixture: skipped without it): the
/// potential is computed in the background, the view stays usable meanwhile,
/// and the colors arrive.
#[test]
fn a_large_surface_gets_its_potential_in_the_background() {
    let fchk = repo_dir().join("fixtures/esp/NP.fchk");
    if !fchk.exists() {
        println!("no fixtures/esp: skipped");
        return;
    }
    let mut harness = app_with(vec![fchk]);
    harness.run_steps(3);
    harness.get_by_label("Orbitals...").click_accesskit();
    harness.run_steps(3);
    harness.get_by_label("Clear").click_accesskit();
    harness.get_all(By::new().label("Total density").role(Role::CheckBox)).next().unwrap().click_accesskit();
    harness.run_steps(2);
    harness.get_by_label("Generate 1 surface(s)").click_accesskit();
    harness.run_steps(4);
    harness.get_by_label("Colored by the electrostatic potential").click_accesskit();
    harness.run_steps(2);
    harness.get_by_label("Computing the electrostatic potential...");
    let start = std::time::Instant::now();
    while harness.state().surface_potential(1).is_none() {
        assert!(start.elapsed().as_secs() < 120, "the potential never arrived");
        std::thread::sleep(std::time::Duration::from_millis(50));
        harness.run_steps(1);
    }
    let (range, samples) = harness.state().surface_potential(1).unwrap();
    println!("{} vertices in {:.1} s, range {range}", samples.len(), start.elapsed().as_secs_f64());
    let colored = harness.state_mut().render_image(600, 450).unwrap();
    // A session reopened and exported at once (its potential still being
    // computed in the background) waits for it: the same colors.
    let session = common::scratch_dir("potential").join("np.a3dview");
    harness.state().save_session_to(&session).unwrap();
    let mut again = app_with(vec![session]);
    again.run_steps(2);
    assert_eq!(differing(&colored, &again.state_mut().render_image(600, 450).unwrap()), 0, "export while computing");
    assert!(samples.len() > 4000);
    // A dianion: negative everywhere on this surface's far side.
    assert!(samples.iter().any(|(_, v)| *v < -0.1), "{range}");
}
