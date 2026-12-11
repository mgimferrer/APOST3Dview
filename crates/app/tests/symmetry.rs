//! Point groups: shown in the Molecule window for everyone; in the Build
//! window the Symmetrize list (the groups a structure is close to, one
//! previewed in the view with its elements) and Apply as an edit.

mod common;

use std::path::PathBuf;

use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use apost3dview::App;
use common::{app_with, example, repo_dir, scratch_dir};

type Ui = Harness<'static, App>;

fn click(harness: &mut Ui, label: &str) {
    harness.query_all_by_label(label).next().unwrap_or_else(|| panic!("no \"{label}\" to click")).click_accesskit();
    harness.run_steps(3);
}

/// Opens the Build window's Symmetry section (folded at first; its title
/// says the group, and the one the structure is close to).
fn open_symmetry(harness: &mut Ui) -> String {
    let title = harness.query_all_by_label_contains("Symmetry: ").next().expect("the Symmetry section").accesskit_node().label().unwrap_or_default().to_string();
    harness.query_all_by_label_contains("Symmetry: ").next().unwrap().click_accesskit();
    harness.run_steps(3);
    title
}

/// Ammonia with its hydrogens pulled a little off C3v (up to ~0.02 Å).
fn distorted_ammonia() -> PathBuf {
    let path = scratch_dir("symmetry-ammonia").join("ammonia.xyz");
    let mut text = String::from("4\nammonia, a little off C3v\nN 0.0 0.0 0.10\n");
    for (k, (dr, dz)) in [(0.0, 0.0), (0.015, -0.01), (-0.01, 0.012)].iter().enumerate() {
        let a = (120.0 * k as f64).to_radians();
        text.push_str(&format!("H {:.6} {:.6} {:.6}\n", (0.94 + dr) * a.cos(), (0.94 + dr) * a.sin(), -0.27 + dz));
    }
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn the_point_group_shows_in_the_molecule_window() {
    let harness = app_with(vec![repo_dir().join("validation/gaussian/H2O-631G.fchk")]);
    harness.query_by_label("Point group:").expect("the line is there");
    harness.query_by_label("C2v").expect("water is C2v");
    let harness = app_with(vec![example("C2H6-OSLO-2CH3").join("C2H6-OSLO-2CH3.fchk")]);
    harness.query_by_label("D3d").expect("staggered ethane is D3d");
    // A structure close to a higher group says how close.
    let harness = app_with(vec![distorted_ammonia()]);
    harness.query_by_label_contains("C1 (C3v within").expect("C1, and the nearby group named");
}

#[test]
fn symmetrize_previews_a_group_and_applies_it_in_a_copy() {
    let mut harness = app_with(vec![distorted_ammonia()]);
    let before = harness.state().atom_positions();
    click(&mut harness, "Build");
    let title = open_symmetry(&mut harness);
    assert!(title.starts_with("Symmetry: C1, close to C3v ("), "{title}");
    let plain = view_pixels(&mut harness);
    // Symmetrize... lists the groups and previews the one the title names:
    // the view shows it, the structure doesn't move.
    click(&mut harness, "Symmetrize...");
    harness.query_by_label("Apply C3v").expect("C3v previewed");
    harness.query_by_label("Largest move").expect("the moves are listed");
    harness.query_by_label_contains("Preview of C3v: H").expect("the status bar names the atom moving most");
    let previewed = view_pixels(&mut harness);
    assert_ne!(previewed, plain, "the preview is drawn");
    assert_eq!(harness.state().atom_positions(), before, "nothing moved yet");
    assert_eq!(harness.state().structure_labels(), vec!["ammonia.xyz".to_string()], "no copy yet");
    // Esc cancels: the view as before.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(3);
    assert!(harness.query_by_label("Apply C3v").is_none(), "the list is closed");
    assert_eq!(view_pixels(&mut harness), plain, "the view as before");
    // Every group found, closest first; clicking one previews it.
    click(&mut harness, "Symmetrize...");
    click(&mut harness, "Show all groups");
    for group in ["C3v", "Cs", "C3"] {
        assert!(harness.query_all_by_label(group).next().is_some(), "{group} listed");
    }
    click(&mut harness, "Cs");
    harness.query_by_label("Apply Cs").expect("Cs previewed");
    click(&mut harness, "C3v");
    click(&mut harness, "Apply C3v");
    assert_eq!(harness.state().structure_labels(), vec!["ammonia.xyz".to_string(), "ammonia (edited)".to_string()]);
    assert!(harness.query_by_label("Apply C3v").is_none(), "the list closes");
    assert!(harness.query_by_label_contains("(C3v within").is_none(), "no longer close: exact");
    assert!(harness.query_by_label("Symmetry: C3v").is_some(), "the title says so");
    assert!(harness.query_by_label_contains("No higher symmetry").is_some(), "nothing higher to offer");
    // Atoms moved by about the distortion, not more.
    let after = harness.state().atom_positions();
    let moved = before.iter().zip(&after).map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()).fold(0.0, f32::max);
    assert!(moved > 0.001 && moved < 0.03, "moved {moved}");
    click(&mut harness, "Undo");
    assert_eq!(harness.state().atom_positions(), before);
}

/// The view itself, left of the window column (egui shades the title bar
/// of the window used last, which says nothing about the view).
fn view_pixels(harness: &mut Ui) -> Vec<u8> {
    harness.remove_cursor();
    harness.run_steps(2);
    let image = harness.render().expect("render");
    image::imageops::crop_imm(&image, 0, 30, 980, 840).to_image().into_raw()
}

#[test]
fn symmetry_elements_are_drawn_only_in_build_mode() {
    let mut harness = app_with(vec![distorted_ammonia()]);
    let closed = view_pixels(&mut harness);
    click(&mut harness, "Build");
    open_symmetry(&mut harness);
    click(&mut harness, "Symmetrize...");
    assert_ne!(view_pixels(&mut harness), closed, "the preview and the elements are drawn while Build is open");
    click(&mut harness, "Build");
    assert_eq!(view_pixels(&mut harness), closed, "Build closed: the list closes, the view as before");
    assert_eq!(harness.state().structure_labels(), vec!["ammonia.xyz".to_string()]);
}

#[test]
fn standard_orientation_moves_the_coordinates_not_the_picture() {
    let mut harness = app_with(vec![example("CH3F-GEOS").join("CH3F-GEOS.fchk")]);
    let picture = harness.state_mut().render_image(320, 240).unwrap();
    click(&mut harness, "Build");
    open_symmetry(&mut harness);
    let screen = harness.state().atom_screen_positions(320.0, 240.0);
    click(&mut harness, "Standard orientation");
    // Every atom where it was on screen.
    let moved = screen.iter().zip(harness.state().atom_screen_positions(320.0, 240.0)).map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1])).fold(0.0, f32::max);
    assert!(moved < 0.01, "atoms moved {moved} px on screen");
    // A copy, with the C-F axis along z and the center of charge at the origin.
    assert_eq!(harness.state().active_structure_label().as_deref(), Some("CH3F-GEOS (edited)"));
    let z = harness.state().atomic_numbers();
    let p = harness.state().atom_positions();
    let (c, f) = ((0..z.len()).find(|&i| z[i] == 6).unwrap(), (0..z.len()).find(|&i| z[i] == 9).unwrap());
    assert!(p[c][0].abs() < 1e-4 && p[c][1].abs() < 1e-4 && p[f][0].abs() < 1e-4 && p[f][1].abs() < 1e-4, "{:?} {:?}", p[c], p[f]);
    let charge: f32 = z.iter().map(|&k| k as f32).sum();
    let center: Vec<f32> = (0..3).map(|k| p.iter().zip(&z).map(|(v, &q)| v[k] * q as f32).sum::<f32>() / charge).collect();
    assert!(center.iter().all(|v| v.abs() < 1e-4), "{center:?}");
    // The picture is the same (to rounding).
    let after = harness.state_mut().render_image(320, 240).unwrap();
    let differing = picture.chunks(4).zip(after.chunks(4)).filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 8)).count();
    assert!(differing < 200, "{differing} pixels changed");
}

/// Fe(CO)5(SBr) drawn by hand: an octahedron of five carbonyls and a bent
/// S-Br (Cs), every atom off by up to 0.6 Å (a fixed pseudo-random walk).
fn rough_complex() -> PathBuf {
    let mut atoms: Vec<(&str, [f64; 3])> = vec![("Fe", [0.0; 3])];
    for d in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]] {
        atoms.push(("C", d.map(|v| v * 1.83)));
        atoms.push(("O", d.map(|v| v * 2.98)));
    }
    atoms.push(("S", [0.0, 0.0, -2.30]));
    let a = 105f64.to_radians();
    atoms.push(("Br", [2.2 * a.sin(), 0.0, -2.30 + 2.2 * a.cos()]));
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % 2_000_001) as f64 / 1_000_000.0 - 1.0
    };
    let mut text = format!("{}\nFe(CO)5(SBr), drawn roughly\n", atoms.len());
    for (symbol, p) in atoms {
        let s = 0.6 / 3f64.sqrt();
        text.push_str(&format!("{symbol} {:.6} {:.6} {:.6}\n", p[0] + s * next(), p[1] + s * next(), p[2] + s * next()));
    }
    let path = scratch_dir("symmetry-rough").join("complex.xyz");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn a_rough_drawing_is_searched_further_and_cleaned_after_symmetrizing() {
    let mut harness = app_with(vec![rough_complex()]);
    click(&mut harness, "Build");
    let title = open_symmetry(&mut harness);
    assert_eq!(title, "Symmetry: C1");
    harness.query_by_label_contains("Symmetrize... searches further").expect("the hint");
    // The metal's own shape, near enough to octahedral to say so.
    harness.query_by_label_contains("Fe1: octahedral, ").expect("Fe1's shape, some degrees off");
    // Symmetrize... searches further and previews the closest group.
    click(&mut harness, "Symmetrize...");
    harness.query_by_label_contains("Nothing within 0.3 \u{c5}: searched up to").expect("the note");
    harness.query_by_label("Apply Cs").expect("Cs previewed");
    click(&mut harness, "Apply Cs");
    assert_eq!(harness.state().structure_labels(), vec!["complex.xyz".to_string(), "complex (edited)".to_string()]);
    harness.query_by_label_contains("Symmetrized to Cs and cleaned (Cs kept)").expect("the status says both");
    // Cleaned, and still exactly Cs.
    harness.run_steps(3);
    let title = harness.query_all_by_label_contains("Symmetry: ").next().unwrap().accesskit_node().label().unwrap_or_default().to_string();
    assert!(title.starts_with("Symmetry: Cs"), "{title}");
    // One edit: one Undo gives the drawing back.
    click(&mut harness, "Undo");
    assert_eq!(harness.query_all_by_label_contains("Symmetry: ").next().unwrap().accesskit_node().label().unwrap_or_default(), "Symmetry: C1");
}
