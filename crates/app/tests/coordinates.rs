//! The Coordinates window offers Save as .xyz for every structure, not only
//! for a .fchk (Martí, 2026-12-17: a .molden file had no button), and the
//! file written reads back with the same atoms and coordinates.

mod common;

use egui_kittest::kittest::Queryable;

use common::{app_with, repo_dir, scratch_dir};

#[test]
fn every_structure_can_be_saved_as_xyz() {
    for (file, name) in [("validation/pyscf/h2o_631g.molden", "molden"), ("validation/gaussian/BiCl3-def2QZVPP-HOMO.cube", "cube")] {
        let mut harness = app_with(vec![repo_dir().join(file)]);
        harness.run_steps(3);
        harness.get_by_label("Coordinates...").click_accesskit();
        harness.run_steps(3);
        harness.get_by_label("Save as .xyz...");

        let target = scratch_dir("save-xyz").join(format!("{name}.xyz"));
        harness.state_mut().export_active_xyz(target.clone());
        let written = apost3dview_core::parse_xyz(&target).unwrap();
        let path = repo_dir().join(file);
        let shown = if name == "molden" { apost3dview_core::Molecule::from_molden(&path).unwrap() } else { apost3dview_core::parse_cube(&path).unwrap().molecule };
        assert_eq!(written.atomic_numbers, shown.atomic_numbers, "{file}");
        for (a, b) in written.positions.iter().zip(&shown.positions) {
            assert!(a.distance(*b) < 1e-5, "{file}: {a} vs {b}");
        }
    }
}
