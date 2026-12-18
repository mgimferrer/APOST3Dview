//! Sessions (`.a3dview`): a setup saved and opened in a fresh app gives the
//! same state and the same picture; a moved folder still opens; missing
//! or changed files are reported instead of applied.

mod common;

use std::path::{Path, PathBuf};

use apost3dview::App;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

use common::{app_with, fixtures_dir, repo_dir, scratch_dir, toasts};

fn copy_into(dir: &Path, source: &Path) -> PathBuf {
    let target = dir.join(source.file_name().unwrap());
    std::fs::copy(source, &target).unwrap();
    target
}

fn image(harness: &mut Harness<'_, App>) -> Vec<u8> {
    harness.state_mut().render_image(320, 240).expect("render")
}

/// Rotates the view with the arrow keys for a few frames.
fn rotate(harness: &mut Harness<'_, App>) {
    harness.key_down(egui::Key::ArrowRight);
    harness.key_down(egui::Key::ArrowUp);
    harness.run_steps(5);
    harness.key_up(egui::Key::ArrowRight);
    harness.key_up(egui::Key::ArrowUp);
    harness.run_steps(2);
}

#[test]
fn a_session_reopens_to_the_same_picture() {
    let dir = scratch_dir("session-round-trip");
    let fchk = copy_into(&dir, &repo_dir().join("validation/gaussian/H2O-631G.fchk"));
    let mut first = app_with(vec![fchk]);

    // Two generated orbitals, the first refined; element labels; no depth
    // of field; a turned camera.
    first.get_by_label("Surfaces").click_accesskit();
    first.run_steps(2);
    first.get_by_label("HOMO/LUMO").click_accesskit();
    first.run_steps(2);
    first.get_by_label("Generate 2 orbital(s)").click_accesskit();
    first.run_steps(2);
    first.get_by_label("2x").click_accesskit();
    first.get_by_label("Element").click_accesskit();
    first.get_by_label("Appearance").click_accesskit();
    first.run_steps(2);
    first.get_by_label("Depth of field").click_accesskit();
    rotate(&mut first);
    first.run_steps(3);

    let session = dir.join("figure.a3dview");
    first.state().save_session_to(&session).unwrap();
    let text = std::fs::read_to_string(&session).unwrap();
    assert!(text.contains("file = \"H2O-631G.fchk\""), "paths are relative to the session:\n{text}");
    assert!(text.contains("kind = \"orbital\""), "orbitals are stored as a recipe:\n{text}");

    let mut second = app_with(vec![session]);
    second.run_steps(3);
    assert_eq!(second.state().structure_labels(), first.state().structure_labels());
    assert_eq!(second.state().surface_labels(), first.state().surface_labels());
    assert!(toasts(&second).iter().any(|m| m == "Session figure.a3dview opened"), "{:?}", toasts(&second));
    let (a, b) = (image(&mut first), image(&mut second));
    if let Some(dir) = std::env::var_os("APOST3DVIEW_SCREENSHOT_DIR") {
        let dir = PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (name, pixels) in [("session-saved", &a), ("session-reopened", &b)] {
            image::RgbaImage::from_raw(320, 240, pixels.clone()).unwrap().save(dir.join(format!("{name}.png"))).unwrap();
        }
    }
    let differing = a.chunks(4).zip(b.chunks(4)).filter(|(p, q)| p != q).count();
    assert_eq!(differing, 0, "the reopened session must render the same picture");
}

#[test]
fn per_atom_settings_survive_and_a_moved_folder_still_opens() {
    let Some(fixtures) = fixtures_dir() else { return };
    let dir = scratch_dir("session-atoms");
    copy_into(&dir, &fixtures.join("CH3F.fchk"));
    let results = copy_into(&dir, &fixtures.join("CH3F.apost.json"));
    let mut first = app_with(vec![results]);

    // Select the CH3 fragment, measure it, then hide it; fragment colors off.
    first.get_by_label("2  CH3   C1, H3, H4, H5").click_accesskit();
    first.run_steps(2);
    first.query_all_by_label("Add dihedral").next().expect("Add dihedral").click_accesskit();
    first.run_steps(2);
    first.get_by_label("Hide selected").click_accesskit();
    first.run_steps(2);
    // Atomic charges on the molecule, with a fixed color range.
    assert!(first.state_mut().show_on_molecule("populations.atoms.charges"));
    first.run_steps(2);
    first.get_by_label("Fixed").click_accesskit();
    first.run_steps(3);
    first.state().save_session_to(&dir.join("ch3f.a3dview")).unwrap();
    let text = std::fs::read_to_string(dir.join("ch3f.a3dview")).unwrap();
    assert!(text.contains("results = \"CH3F.apost.json\""), "the session records the results file:\n{text}");
    let before = image(&mut first);

    // Move the whole folder: the relative paths still lead to the files.
    let moved = scratch_dir("session-atoms-moved");
    for entry in std::fs::read_dir(&dir).unwrap() {
        copy_into(&moved, &entry.unwrap().path());
    }
    std::fs::remove_dir_all(&dir).unwrap();
    // Shared with its files (a data deposit), a session needs only its
    // relative paths: the absolute ones, which name the author's folders,
    // can be left out.
    let session = moved.join("ch3f.a3dview");
    let shared: String = std::fs::read_to_string(&session).unwrap().lines().filter(|l| !l.contains("_absolute = ")).map(|l| format!("{l}\n")).collect();
    std::fs::write(&session, shared).unwrap();
    let mut second = app_with(vec![session]);
    second.run_steps(3);
    assert!(toasts(&second).iter().all(|m| !m.contains("but")), "{:?}", toasts(&second));
    second.get_by_label("Measure").click_accesskit();
    second.run_steps(2);
    second.get_by_label_contains("C1-H3-H4-H5: ");
    assert_eq!(second.state().legend_title().as_deref(), Some("Atomic charges (TFVC)"));
    assert!(before == image(&mut second), "hidden atoms, measurement, results view and color range restored");
}

#[test]
fn missing_and_changed_files_are_reported() {
    let Some(fixtures) = fixtures_dir() else { return };
    let dir = scratch_dir("session-problems");
    let fchk = copy_into(&dir, &fixtures.join("CH3F.fchk"));
    let cube = copy_into(&dir, &repo_dir().join("validation/gaussian/H2O-ccpVDZ-HOMO.cube"));
    let mut first = app_with(vec![fchk.clone(), cube.clone()]);
    first.get_by_label("Hide hydrogens").click_accesskit();
    first.run_steps(2);
    first.state().save_session_to(&dir.join("s.a3dview")).unwrap();

    // The cube disappears; the .fchk is replaced by another molecule.
    std::fs::remove_file(&cube).unwrap();
    std::fs::copy(repo_dir().join("validation/gaussian/H2O-631G.fchk"), &fchk).unwrap();
    let second = app_with(vec![dir.join("s.a3dview")]);
    let messages = toasts(&second).join("\n");
    assert!(messages.contains("H2O-ccpVDZ-HOMO.cube was not found"), "{messages}");
    assert!(messages.contains("CH3F.fchk has changed since the session was saved"), "{messages}");
    assert_eq!(second.state().structure_labels(), vec!["CH3F.fchk"]);
}

/// A file that changed but kept its atoms (a rerun, another functional) is
/// noticed by its fingerprint (size and SHA-256), and an unchanged one
/// isn't reported.
#[test]
fn a_changed_file_with_the_same_atoms_is_reported() {
    let dir = scratch_dir("session-fingerprint");
    let fchk = copy_into(&dir, &repo_dir().join("validation/gaussian/H2O-631G.fchk"));
    let first = app_with(vec![fchk.clone()]);
    let session = dir.join("s.a3dview");
    first.state().save_session_to(&session).unwrap();
    assert!(std::fs::read_to_string(&session).unwrap().contains("sha256 = "));

    let unchanged = app_with(vec![session.clone()]);
    assert_eq!(toasts(&unchanged), vec!["Session s.a3dview opened".to_string()]);

    // Same atoms, other contents: the 6-31G* file of the same water.
    std::fs::copy(repo_dir().join("validation/gaussian/H2O-631Gstar.fchk"), &fchk).unwrap();
    let changed = app_with(vec![session]);
    let messages = toasts(&changed).join("\n");
    assert!(messages.contains("H2O-631G.fchk is not the file this session was saved with"), "{messages}");
    assert!(!messages.contains("has changed since the session was saved"), "same atoms: {messages}");
}

#[test]
fn a_session_is_opened_from_the_open_menu_like_any_file() {
    let dir = scratch_dir("session-kind");
    let fchk = copy_into(&dir, &repo_dir().join("validation/gaussian/H2O-631G.fchk"));
    let first = app_with(vec![fchk]);
    first.state().save_session_to(&dir.join("x.a3dview")).unwrap();
    let mut harness = app_with(Vec::new());
    harness.get_by_label("Open").click_accesskit();
    harness.run_steps(1);
    harness.get_by_label("APOST-3Dview session (.a3dview)...");
    // Not a session at all: a clear message.
    std::fs::write(dir.join("bad.a3dview"), "format = \"something else\"\nversion = 1\n").unwrap();
    let bad = app_with(vec![dir.join("bad.a3dview")]);
    assert!(toasts(&bad).iter().any(|m| m.starts_with("Could not open the session bad.a3dview")), "{:?}", toasts(&bad));
}

/// Extracting the same surface again gives the same picture to the bit,
/// which is what lets a reopened session reproduce a figure exactly.
#[test]
fn surfaces_are_extracted_identically_every_time() {
    let fchk = repo_dir().join("validation/gaussian/H2O-631G.fchk");
    let generated = || {
        let mut harness = app_with(vec![fchk.clone()]);
        harness.get_by_label("Surfaces").click_accesskit();
        harness.run_steps(2);
        harness.get_all(egui_kittest::kittest::By::new().role(egui::accesskit::Role::CheckBox).label_contains("Hartree")).find(|n| format!("{n:?}").contains("HOMO")).expect("the HOMO's row").click_accesskit();
        harness.run_steps(2);
        harness.get_by_label("Generate 1 orbital(s)").click_accesskit();
        harness.run_steps(5);
        harness
    };
    let (mut a, mut b) = (generated(), generated());
    let first = image(&mut a);
    assert!(first == image(&mut b), "two apps, same orbital");
    a.get_by_label("2x").click_accesskit();
    a.run_steps(3);
    a.get_by_label("1x").click_accesskit();
    a.run_steps(3);
    assert!(first == image(&mut a), "extracted again in the same app");
}

/// A session rendered without a window (`apost3dview --render`) gives the
/// picture the app exports, pixel for pixel.
#[test]
fn a_session_renders_from_the_command_line_as_in_the_app() {
    let dir = scratch_dir("session-render");
    let mut harness = app_with(vec![repo_dir().join("validation/gaussian/H2O-631G.fchk")]);
    rotate(&mut harness);
    let session = dir.join("water.a3dview");
    harness.state().save_session_to(&session).unwrap();
    let expected = harness.state_mut().render_image_supersampled(320, 240, 2).unwrap();
    let out = dir.join("water.png");
    let message = apost3dview::render_session(&session, &out, [320, 240]).unwrap();
    assert!(message.contains("image, 320x240"), "{message}");
    let written = image::open(&out).unwrap().to_rgba8();
    assert!(written.as_raw() == &expected, "the command line's picture differs from the app's");
}

/// A picture exported by APOST-3Dview carries its session (Martí,
/// 2026-12-18): opening (or dropping) the PNG gives back the scene, its
/// files found relative to the picture; the session inside names no file
/// by its full path; a PNG from elsewhere says it has none.
#[test]
fn a_picture_carries_its_session() {
    use egui::accesskit::{Action, ActionData, ActionRequest, Role};
    use egui_kittest::kittest::{By, NodeT};
    let mut first = app_with(vec![repo_dir().join("validation/gaussian/H2O-ccpVDZ.fchk")]);
    first.run_steps(3);
    first.get_by_label("Orbitals...").click_accesskit();
    first.run_steps(3);
    first.get_by_label("HOMO/LUMO").click_accesskit();
    first.run_steps(2);
    first.get_by_label("Generate 2 orbital(s)").click_accesskit();
    first.run_steps(4);
    let field = first.get_all(By::new().role(Role::SpinButton)).find(|n| n.value().as_deref() == Some("0.075")).unwrap();
    let (target_node, target_tree) = field.accesskit_node().locate();
    first.event(egui::Event::AccessKitActionRequest(ActionRequest { action: Action::SetValue, target_node, target_tree, data: Some(ActionData::NumericValue(0.04)) }));
    first.run_steps(4);
    first.state_mut().turn_view(0.5, 0.3);
    first.run_steps(2);
    // Saved within the project (here the repository's target folder), as a
    // figure usually is: its files are named relative to it.
    let folder = repo_dir().join("target/test-pictures");
    std::fs::create_dir_all(&folder).unwrap();
    let picture = folder.join("homo.png");
    first.state_mut().save_picture(&picture, 400, 300).unwrap();

    // Inside: the session, with no full paths.
    let bytes = std::fs::read(&picture).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("apost3dview-session") && text.contains("isovalue = 0.04"), "the session is in the picture");
    assert!(!text.contains(repo_dir().canonicalize().unwrap().to_str().unwrap()) && !text.contains("/Users/"), "no full path in the picture");
    assert!(text.contains("file = \"../../validation/gaussian/H2O-ccpVDZ.fchk\""), "named relative to the picture");
    // Saved far from its files (another disk branch): file names only.
    let far = scratch_dir("picture-session").join("far.png");
    first.state_mut().save_picture(&far, 64, 48).unwrap();
    let far_text = String::from_utf8_lossy(&std::fs::read(&far).unwrap()).into_owned();
    assert!(far_text.contains("file = \"H2O-ccpVDZ.fchk\"") && !far_text.contains("/Users/"), "only the file's name");

    // Opened: the same scene, pixel for pixel.
    let mut again = app_with(vec![picture.clone()]);
    again.run_steps(4);
    assert_eq!(again.state().surface_labels(), first.state().surface_labels());
    let expected = image::open(&picture).unwrap().to_rgba8().into_raw();
    assert_eq!(again.state_mut().render_image(400, 300).unwrap(), expected, "the picture's scene again");

    // A PNG without a session says so.
    let plain = scratch_dir("picture-session").join("plain.png");
    image::RgbaImage::new(8, 8).save(&plain).unwrap();
    let other = app_with(vec![plain]);
    assert!(toasts(&other).iter().any(|t| t.contains("has no APOST-3Dview session in it")), "{:?}", toasts(&other));
}
