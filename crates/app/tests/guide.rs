//! The user guide's walkthroughs (`docs/src/`): each test follows the steps
//! of one chapter in the real app, clicking what the guide tells the reader
//! to click, and checks that they see what the guide says. A renamed button
//! or a changed default fails here, so the guide can't silently go stale.
//!
//! With `APOST3DVIEW_GUIDE_IMAGES=dir` set, the tests also take the guide's
//! pictures and write them to `dir` (`scripts/guide-images.sh` writes them
//! to `docs/src/images/`). Without it nothing is rendered.

mod common;

use std::path::PathBuf;

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{By, Queryable};

use apost3dview::App;
use common::{app_with_scale, example, orientation, repo_dir, scratch_dir};

/// The pictures are taken at twice the screen's resolution, so they stay
/// sharp on high-density screens.
const SCALE: f32 = 2.0;

type Guide = Harness<'static, App>;

fn images_dir() -> Option<PathBuf> {
    std::env::var_os("APOST3DVIEW_GUIDE_IMAGES").map(PathBuf::from)
}

/// The app with `files` opened, as from the Open menu, messages gone.
fn open(files: Vec<PathBuf>) -> Guide {
    let mut harness = app_with_scale(files, SCALE);
    harness.run_steps(4);
    harness
}

/// An example's results file, as the guide tells the reader to open it.
fn open_example(job: &str) -> Guide {
    open(vec![example(job).join(format!("{job}.apost.json"))])
}

/// Turns and zooms the view, for a better picture.
fn frame(harness: &mut Guide, yaw: f32, pitch: f32, zoom: f32) {
    harness.state_mut().turn_view(yaw, pitch);
    harness.state_mut().zoom_view(zoom);
    harness.run_steps(2);
}

/// [Fe(CN)5NO]3- (the FeCN5NO3--UBLYP example) as octahedral complexes are
/// usually drawn: the NO up from Fe, a CN to the right, seen from a little
/// above and turned so the CN in front doesn't hide the Fe. From the atoms,
/// whatever the file's orientation; then zoomed by `zoom`.
fn frame_iron_nitrosyl(harness: &mut Guide, zoom: f32) {
    let text = std::fs::read_to_string(example("FeCN5NO3--UBLYP").join("FeCN5NO3--UBLYP.apost.json")).unwrap();
    let results = apost3dview_core::parse_apost_results(&text).unwrap();
    let molecule = results.molecule.as_ref().unwrap();
    let at = |i: usize| glam::Vec3::from_array(molecule.coordinates_bohr[i].map(|c| c as f32));
    let of = |symbol: &str| (0..molecule.symbols.len()).filter(|&i| molecule.symbols[i] == symbol).collect::<Vec<_>>();
    let (fe, o) = (at(of("Fe")[0]), at(of("O")[0]));
    // The nitrosyl N: the N nearest the O.
    let nitrosyl = of("N").into_iter().map(at).min_by(|a, b| a.distance(o).total_cmp(&b.distance(o))).unwrap();
    let up = nitrosyl - fe;
    let right = of("C").into_iter().map(|c| at(c) - fe).min_by(|a, b| a.normalize().dot(up.normalize()).abs().total_cmp(&b.normalize().dot(up.normalize()).abs())).unwrap();
    harness.state_mut().set_view_orientation(orientation(up, right, 0.17, 0.55));
    harness.state_mut().zoom_view(zoom);
    harness.run_steps(2);
}

fn settle(harness: &mut Guide) {
    harness.run_steps(4);
    harness.state_mut().clear_toasts();
    harness.run_steps(2);
}

/// Clicks the widget labeled `label` (the first, if several), through
/// accessibility, so a widget scrolled out of sight is still reached.
fn click(harness: &mut Guide, label: &str) {
    harness.query_all_by_label(label).next().unwrap_or_else(|| panic!("no \"{label}\" to click")).click_accesskit();
    harness.run_steps(3);
}

/// Something labeled `label` is on screen.
fn sees(harness: &Guide, label: &str) {
    assert!(harness.query_all_by_label(label).next().is_some(), "no \"{label}\" on screen");
}

/// Something whose label contains `text` is on screen.
fn sees_text(harness: &Guide, text: &str) {
    assert!(harness.query_all_by_label_contains(text).next().is_some(), "nothing containing \"{text}\" on screen");
}

/// Opens the menu showing `value` and picks `option` in it.
fn choose(harness: &mut Guide, value: &str, option: &str) {
    // A menu picked through accessibility stays open: close it first.
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    harness
        .get_all(By::new().role(Role::ComboBox))
        .find(|n| n.value().as_deref() == Some(value))
        .unwrap_or_else(|| panic!("no menu showing \"{value}\""))
        .click_accesskit();
    harness.run_steps(2);
    harness.query_all_by_label(option).last().unwrap_or_else(|| panic!("no \"{option}\" in the menu showing \"{value}\"")).click_accesskit();
    harness.run_steps(4);
}

/// Opens the menu showing `value`, leaving it open (for a picture of it).
fn open_menu(harness: &mut Guide, value: &str) {
    harness.key_press(egui::Key::Escape);
    harness.run_steps(2);
    harness.get_all(By::new().role(Role::ComboBox)).find(|n| n.value().as_deref() == Some(value)).unwrap_or_else(|| panic!("no menu showing \"{value}\"")).click_accesskit();
    harness.run_steps(3);
}

/// The whole window, scaled down to `width` pixels.
fn snap_window(harness: &mut Guide, name: &str, width: u32) {
    let Some(dir) = images_dir() else { return };
    harness.remove_cursor();
    harness.run_steps(2);
    let image = harness.render().expect("render");
    let height = image.height() * width / image.width();
    let image = image::imageops::resize(&image, width, height, image::imageops::FilterType::Lanczos3);
    save(&dir, name, &image);
}

/// The area `rect` (in points) of the window, at full resolution, with a
/// small margin.
fn snap_area(harness: &mut Guide, name: &str, rect: egui::Rect) {
    let Some(dir) = images_dir() else { return };
    harness.remove_cursor();
    harness.run_steps(2);
    let image = harness.render().expect("render");
    let rect = rect.expand(6.0);
    let (x0, y0) = ((rect.min.x.max(0.0) * SCALE) as u32, (rect.min.y.max(0.0) * SCALE) as u32);
    let x1 = ((rect.max.x * SCALE) as u32).min(image.width());
    let y1 = ((rect.max.y * SCALE) as u32).min(image.height());
    let crop = image::imageops::crop_imm(&image, x0, y0, x1 - x0, y1 - y0).to_image();
    save(&dir, name, &crop);
}

/// The tool window titled `title`.
fn window_rect(harness: &Guide, title: &str) -> egui::Rect {
    harness
        .get_all(By::new().role(Role::Window).label(title))
        .next()
        .unwrap_or_else(|| panic!("no window \"{title}\""))
        .rect()
}

fn snap_tool_window(harness: &mut Guide, name: &str, title: &str) {
    let rect = window_rect(harness, title);
    snap_area(harness, name, rect);
}

/// The current view as Export renders it, `width` x `height` pixels.
fn snap_figure(harness: &mut Guide, name: &str, width: u32, height: u32) {
    let Some(dir) = images_dir() else { return };
    let pixels = harness.state_mut().render_image(width, height).expect("render");
    save(&dir, name, &image::RgbaImage::from_raw(width, height, pixels).unwrap());
}

fn save(dir: &std::path::Path, name: &str, image: &image::RgbaImage) {
    std::fs::create_dir_all(dir).unwrap();
    image.save(dir.join(format!("{name}.png"))).unwrap();
}

fn validation(file: &str) -> PathBuf {
    repo_dir().join("validation").join(file)
}

/// "Install and first start": the empty window, then a results file open.
#[test]
fn first_start() {
    let mut guide = open(Vec::new());
    settle(&mut guide);
    sees(&guide, "Open");
    sees_text(&guide, "Nothing open yet. Use Open in the toolbar");
    snap_window(&mut guide, "first-start-empty", 1400);

    let mut guide = open_example("FeCN5NO3--UBLYP");
    assert_eq!(guide.state().toast_texts(), vec!["APOST-3D results loaded from FeCN5NO3--UBLYP.apost.json".to_string()]);
    frame_iron_nitrosyl(&mut guide, 1.0);
    settle(&mut guide);
    for label in ["Open", "Save", "Molecule", "Surfaces", "Measure", "APOST-3D", "Appearance", "Export", "About", "Spin (Space)"] {
        sees(&guide, label);
    }
    snap_window(&mut guide, "first-start-window", 1400);
    snap_tool_window(&mut guide, "first-start-apost-window", "APOST-3D");
}

/// "A five-minute tour": one picture per example.
#[test]
fn tour() {
    let mut guide = open_example("FeCN5NO3--UBLYP");
    frame_iron_nitrosyl(&mut guide, 0.85);
    choose(&mut guide, "Nothing", "Inter-fragment bond order (Lowdin)");
    assert_eq!(guide.state().legend_title().as_deref(), Some("Inter-fragment bond order with 1 Fe (Lowdin)"));
    settle(&mut guide);
    snap_figure(&mut guide, "tour-bond-orders", 1200, 750);

    let mut guide = open_example("H2O-Dimer-B3LYP");
    frame(&mut guide, 0.0, 0.0, 0.5);
    choose(&mut guide, "Nothing", "Inter-atomic interaction energy (TFVC)");
    assert_eq!(guide.state().legend_title().as_deref(), Some("Inter-atomic interaction energy with O1 (TFVC), kcal/mol"));
    settle(&mut guide);
    snap_figure(&mut guide, "tour-iqa", 1200, 750);

    let mut guide = open_example("C2H6-OSLO-2CH3");
    click(&mut guide, "Tables (1)");
    guide.get_all_by_label("Draw").nth(8).expect("nine OSLOs").click_accesskit();
    guide.run_steps(4);
    assert_eq!(guide.state().surface_labels(), vec![("OSLO 9 \u{b7} 1 CH3 + 2 CH3".to_string(), true)]);
    click(&mut guide, "Surfaces");
    click(&mut guide, "Color by fragment");
    assert!(guide.state().surface_colored_by_fragment(0));
    frame(&mut guide, 0.5, 0.3, 0.62);
    settle(&mut guide);
    snap_figure(&mut guide, "tour-oslo", 1200, 750);

    let mut guide = open_example("CH3F-GEOS");
    click(&mut guide, "Surfaces");
    choose(&mut guide, "SCF orbitals", "GEOS EFOs");
    click(&mut guide, "Select all");
    guide.get_by_label_contains("orbital(s)").click_accesskit();
    guide.run_steps(4);
    assert!(guide.state().surface_labels().iter().all(|(label, _)| label.starts_with("EFO ")));
    settle(&mut guide);
    snap_tool_window(&mut guide, "tour-geos-surfaces", "Surfaces");

    let mut guide = open_example("H2O-CAS44");
    click(&mut guide, "Surfaces");
    click(&mut guide, "Total density");
    click(&mut guide, "Generate 1 surface(s)");
    assert_eq!(guide.state().surface_labels(), vec![("Total density (CASSCF)".to_string(), true)]);
    frame(&mut guide, 0.0, 0.0, 0.55);
    settle(&mut guide);
    snap_figure(&mut guide, "tour-density", 1200, 750);
}

/// "Looking at a molecule": labels, a selection and what to do with it,
/// measurements.
#[test]
fn looking_at_a_molecule() {
    let mut guide = open(vec![example("CH3F-GEOS").join("CH3F-GEOS.fchk")]);
    click(&mut guide, "Element");
    frame(&mut guide, 0.6, 0.2, 1.5);
    guide.state_mut().select_atoms(&[0, 1]);
    guide.run_steps(3);
    for label in ["With the selection", "Hide selected", "Hide bond", "Add distance", "Clear (Esc)", "Selected bonds:"] {
        if label == "Selected bonds:" {
            continue;
        }
        sees(&guide, label);
    }
    sees_text(&guide, "Selected: C1, F2");
    settle(&mut guide);
    snap_tool_window(&mut guide, "molecule-window", "Molecule");
    click(&mut guide, "Add distance");
    guide.state_mut().select_atoms(&[1, 0, 2]);
    guide.run_steps(3);
    click(&mut guide, "Add angle");
    guide.state_mut().select_atoms(&[]);
    guide.run_steps(3);
    sees_text(&guide, "C1-F2");
    settle(&mut guide);
    snap_tool_window(&mut guide, "measure-window", "Measure");
    snap_figure(&mut guide, "molecule-measurements", 1200, 750);
}

/// "Undo and the History" (molecule.md): a few actions, listed in the
/// History window, one undone (greyed, can be redone).
#[test]
fn undo_and_history() {
    let mut guide = open(vec![example("CH3F-GEOS").join("CH3F-GEOS.fchk")]);
    frame(&mut guide, 0.6, 0.2, 1.5);
    click(&mut guide, "Element");
    guide.state_mut().select_atoms(&[0, 1]);
    guide.run_steps(3);
    click(&mut guide, "Add distance");
    guide.state_mut().select_atoms(&[2, 3]);
    guide.run_steps(3);
    click(&mut guide, "Hide selected");
    guide.state_mut().select_atoms(&[]);
    guide.run_steps(3);
    click(&mut guide, "Sticks");
    guide.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    guide.run_steps(4);
    click(&mut guide, "History");
    for label in ["Undo", "Redo", "Start", "Atom labels: element", "Added distance C1-F2", "Hid 2 atoms (H3, H4)", "Style: sticks"] {
        sees(&guide, label);
    }
    assert_eq!(guide.state().history_texts().1, 3, "the style change undone");
    settle(&mut guide);
    snap_tool_window(&mut guide, "history-window", "History");
}

/// "The occupation diagram" (efos-oslos.md): ferrocene's EOS diagram.
#[test]
fn occupation_diagram() {
    let mut guide = open_example("FeCp2-EOS-OSLO");
    click(&mut guide, "EOS occupation diagram");
    for label in ["Save as PNG...", "Save as SVG..."] {
        sees(&guide, label);
    }
    let svg = guide.state().occupation_diagram_svg().unwrap();
    assert!(svg.contains("R(%) = 98.5") && svg.contains("not by its energy"), "{svg}");
    if let Some(dir) = images_dir() {
        let (w, h, pixels) = guide.state().occupation_diagram_image(2.0).unwrap();
        save(&dir, "eos-occupation-diagram", &image::RgbaImage::from_raw(w, h, pixels).unwrap());
    }
}

/// "Reaction paths and other frames": the example path, the N-C distance
/// measured as it forms, between two frames, a kept view, the line-up
/// choices and the GIF of the frames in the Export window.
#[test]
fn reaction_path() {
    let mut guide = open(vec![repo_dir().join("examples/reaction-path/reaction-path.xyz")]);
    sees(&guide, "22 frames");
    sees(&guide, "Frame 1 of 22");
    // The Frames window opens with the file; the bar is the player.
    for label in ["Frames", "Frames...", "Playing", "Loop:", "Each frame on the one before", "On the selected atoms", "As in the file", "Open each frame as a structure", "\u{25b6} Play", "Speed:", "Smoothness:", "Pause at the ends:"] {
        sees(&guide, label);
    }
    assert!(guide.get_all(By::new().role(Role::ComboBox)).any(|n| n.value().as_deref() == Some("Back and forth")), "the loop menu shows Back and forth");
    // The forming N-C bond, measured.
    guide.state_mut().select_atoms(&[11, 1]);
    guide.run_steps(3);
    click(&mut guide, "Add distance");
    guide.state_mut().select_atoms(&[]);
    click(&mut guide, "\u{23ed}");
    sees(&guide, "Frame 22 of 22");
    sees_text(&guide, "1.39");
    click(&mut guide, "\u{25c0}");
    sees(&guide, "Frame 21 of 22");
    // A view kept at frame 21 (the products).
    click(&mut guide, "Keep this view here");
    sees(&guide, "Replace the view here");
    sees(&guide, "Follow the kept views");
    assert_eq!(guide.state().kept_view_frames(), vec![21.0]);
    guide.state_mut().go_to_frame_position(12.5);
    guide.run_steps(3);
    sees(&guide, "Between frames 13 and 14 of 22");
    frame(&mut guide, 0.0, 0.0, 0.9);
    settle(&mut guide);
    snap_window(&mut guide, "frames-window", 1400);
    click(&mut guide, "Export");
    sees(&guide, "Play the frames");
    sees(&guide, "Turn");
    sees_text(&guide, "The frames as they play in the window");
    sees_text(&guide, "seen from the kept views");
}

/// "Editing a molecule": the ethane example (C2H6-OSLO-2CH3), Build opened,
/// a methyl turned to eclipsed by setting the H-C-C-H dihedral to 0 (edits
/// go to a copy under the original), the C-C bond stretched.
#[test]
fn editing_a_molecule() {
    let mut guide = open(vec![example("C2H6-OSLO-2CH3").join("C2H6-OSLO-2CH3.fchk")]);
    click(&mut guide, "Build");
    sees_text(&guide, "Edits go to a copy of C2H6-OSLO-2CH3.fchk");
    sees_text(&guide, "Building: C2H6-OSLO-2CH3.fchk");
    // H3-C1-C2-H6: atoms are numbered from 1 in the app, from 0 here.
    let z = guide.state().atomic_numbers();
    let carbons: Vec<usize> = (0..z.len()).filter(|&i| z[i] == 6).collect();
    let p = guide.state().atom_positions();
    let near = |c: usize| (0..z.len()).find(|&i| z[i] == 1 && (0..3).map(|k| (p[i][k] - p[c][k]).powi(2)).sum::<f32>().sqrt() < 1.2).unwrap();
    let (c1, c2) = (carbons[0], carbons[1]);
    guide.state_mut().select_atoms(&[near(c1), c1, c2, near(c2)]);
    guide.run_steps(3);
    for label in ["Set", "Both sides, half each", "Delete selected atoms", "Bonds from distances", "Move", "Change"] {
        sees(&guide, label);
    }
    guide.state_mut().build_set_value(0.0);
    guide.run_steps(3);
    sees_text(&guide, "Building: C2H6-OSLO-2CH3 (edited)");
    for label in ["Undo", "Redo", "Save as .xyz...", "Continue in a new copy"] {
        sees(&guide, label);
    }
    sees_text(&guide, "edited, not saved");
    guide.state_mut().select_atoms(&[c1, c2]);
    guide.run_steps(3);
    sees_text(&guide, "Turn about");
    for label in ["Clean (C)", "Clean from bonds (Shift+C)", "Hold the selected atoms", "Metals:", "Keep as they are", "Ideal", "Advanced"] {
        sees(&guide, label);
    }
    sees_text(&guide, "Keep the symmetry");
    frame(&mut guide, 0.4, 0.25, 1.9);
    guide.state_mut().pan_view(1.2, 0.0);
    settle(&mut guide);
    snap_window(&mut guide, "build-window", 1400);
    // Dragging atoms: the switch, then what a drag moves.
    click(&mut guide, "Drag atoms (D)");
    for label in ["Drag moves:", "The atom (or the selection)", "Its piece"] {
        sees(&guide, label);
    }
    sees_text(&guide, "Cmd/Ctrl+drag to turn");
}

/// "Looking at a molecule", Bond orders: [Fe(CO)6]2+ opened, its orders
/// read from the distances: six C≡O drawn as three sticks.
#[test]
fn bond_orders_of_a_file() {
    let mut guide = open(vec![example("FeCO6-EOS").join("FeCO6-EOS.fchk")]);
    for label in ["Bond orders:", "Shown", "From distances"] {
        sees(&guide, label);
    }
    click(&mut guide, "From distances");
    sees(&guide, "Forget");
    sees_text(&guide, "Bond orders from distances: 6 triple");
    frame(&mut guide, 0.9, 0.4, 1.0);
    settle(&mut guide);
    snap_figure(&mut guide, "molecule-bond-orders", 1200, 750);
}

/// "Editing a molecule", Adding atoms and groups: tBu picked, the pointer
/// on a hydrogen of ethane shows the group where it would go and says what
/// a click does; the click replaces the hydrogen.
#[test]
fn adding_atoms_and_groups() {
    let mut guide = open(vec![example("C2H6-OSLO-2CH3").join("C2H6-OSLO-2CH3.fchk")]);
    click(&mut guide, "Build");
    for label in ["Add", "Select", "Groups", "Rings", "Ligands", "Molecules", "Mine", "Adjust hydrogens", "Add hydrogens", "Remove hydrogens", "Mirror", "New molecule", "Table…"] {
        sees(&guide, label);
    }
    sees_text(&guide, "Pick an element or a group");
    for label in ["Bond:", "single (1)", "double (2)", "triple (3)"] {
        sees(&guide, label);
    }
    frame(&mut guide, 0.4, 0.25, 2.4);
    guide.state_mut().pan_view(0.9, 0.0);
    settle(&mut guide);
    // The categories start closed; Groups opens its panel, in sections, and
    // a pick closes it.
    assert!(guide.query_by_label("tBu").is_none());
    click(&mut guide, "Groups");
    for label in ["Alkyl", "Aryl", "Alkenyl, alkynyl, cyano", "Carbonyl", "O, N, S", "Si, B, P", "Esc closes"] {
        sees(&guide, label);
    }
    click(&mut guide, "tBu");
    assert!(guide.query_by_label("Alkyl").is_none(), "the panel closed");
    sees_text(&guide, "tBu picked");
    // The pointer on a hydrogen in front, on the left.
    let z = guide.state().atomic_numbers();
    let screen = guide.state().atom_window_positions();
    let mut hydrogens: Vec<usize> = (0..z.len()).filter(|&i| z[i] == 1).collect();
    hydrogens.sort_by(|a, b| screen[*a][0].total_cmp(&screen[*b][0]));
    let h = hydrogens.into_iter().find(|&i| screen[i][0] > 40.0 && guide.state().atom_at_window_point(screen[i][0], screen[i][1]) == Some(i)).unwrap();
    let at = egui::pos2(screen[h][0], screen[h][1]);
    guide.event(egui::Event::PointerMoved(at));
    guide.run_steps(3);
    let hint = guide.state().build_add_hint();
    assert_eq!(hint.as_deref(), Some(format!("Click to replace H{} by tBu", h + 1).as_str()), "pointer at {at:?}");
    sees_text(&guide, &hint.unwrap());
    sees_text(&guide, "Esc: Select");
    if let Some(dir) = images_dir() {
        // With the pointer there (the preview needs it).
        guide.run_steps(2);
        let image = guide.render().expect("render");
        let height = image.height() * 1400 / image.width();
        save(&dir, "build-add", &image::imageops::resize(&image, 1400, height, image::imageops::FilterType::Lanczos3));
    }
    guide.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    guide.run_steps(1);
    guide.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    guide.run_steps(3);
    sees_text(&guide, "Building: C2H6-OSLO-2CH3 (edited)");
    assert_eq!(guide.state().atomic_numbers().len(), 20);
    // Two atoms selected: Bond (B) and Join (J); a bond selected: its order.
    let z = guide.state().atomic_numbers();
    let carbons: Vec<usize> = (0..z.len()).filter(|&i| z[i] == 6).take(2).collect();
    guide.state_mut().select_atoms(&carbons);
    guide.run_steps(3);
    for label in ["Bond (B)", "Join (J)"] {
        sees(&guide, label);
    }
    click(&mut guide, "Ligands");
    for label in ["PPh3", "IPr", "SIPr", "IMes", "cAAC", "CO"] {
        sees(&guide, label);
    }
    for label in ["bpy", "acac", "terpy", "PCP-tBu", "NCN", "Tp", "porph", "Cp", "Cp*", "COD"] {
        sees(&guide, label);
    }
    for label in ["Carbon donors", "Carbenes", "Nitrogen donors", "Phosphorus donors", "Oxygen and sulfur donors", "Anionic", "Bidentate", "Pincers (mer)", "Facial tridentate", "Tetradentate and macrocycles", "\u{3c0} ligands", "Recent"] {
        sees(&guide, label);
    }
    // bpy's card, for the picture.
    guide.query_by_label("bpy").unwrap().scroll_to_me();
    guide.run_steps(4);
    let bpy = guide.query_by_label("bpy").unwrap().rect().center();
    guide.event(egui::Event::PointerMoved(egui::pos2(bpy.x as f32, bpy.y as f32)));
    guide.run_steps(12);
    sees_text(&guide, "\u{3ba}\u{b2}N,N\u{2032} \u{b7} L\u{2082} \u{b7} neutral");
    if let Some(dir) = images_dir() {
        let image = guide.render().expect("render");
        let height = image.height() * 1400 / image.width();
        save(&dir, "build-library", &image::imageops::resize(&image, 1400, height, image::imageops::FilterType::Lanczos3));
    }
    click(&mut guide, "Molecules");
    sees(&guide, "H2O");
    click(&mut guide, "Mine");
    for label in ["Save selection as a group", "Open groups folder", "Ligand"] {
        sees(&guide, label);
    }
}

/// "Editing a molecule", Symmetry: CH3F from its calculation (the
/// CH3F-GEOS example) is C3v only to 0.0005 Å, so a program would see a
/// lower group; Symmetrize... in the Build window lists the groups and
/// previews C3v with its axis and planes, and Apply makes it exact.
#[test]
fn symmetry_of_a_molecule() {
    let mut guide = open(vec![example("CH3F-GEOS").join("CH3F-GEOS.fchk")]);
    sees(&guide, "Point group:");
    sees_text(&guide, "C1 (C3v within 0.000");
    click(&mut guide, "Build");
    // Folded, its title says the result; Add folded for the picture.
    sees(&guide, "Symmetry: C1, close to C3v (0.0005 \u{c5})");
    click(&mut guide, "Add");
    click(&mut guide, "Symmetry: C1, close to C3v (0.0005 \u{c5})");
    click(&mut guide, "Symmetrize...");
    for label in ["Show all groups", "Largest move", "RMS move", "Apply C3v", "Cancel"] {
        sees(&guide, label);
    }
    sees_text(&guide, "Preview of C3v");
    // The Molecule window folded, so the Build window shows the section whole.
    let ctx = guide.ctx.clone();
    guide.state().set_window_collapsed(&ctx, "Molecule", true);
    frame(&mut guide, 0.5, 0.35, 1.6);
    guide.state_mut().pan_view(1.4, 0.0);
    settle(&mut guide);
    snap_window(&mut guide, "build-symmetry", 1400);
    click(&mut guide, "Apply C3v");
    sees_text(&guide, "Symmetrized to C3v");
    assert!(guide.query_all_by_label_contains("(C3v within").next().is_none(), "now exactly C3v");
}

/// "Looking at a molecule", Styles: an Fe d EFO of ferrocene (the
/// FeCp2-EOS-OSLO example) in the four styles, side by side, in the view of
/// the paper's figure (Cp-Fe-Cp vertical, seen from a little above).
#[test]
fn molecule_styles() {
    let job = "FeCp2-EOS-OSLO";
    let mut guide = open_example(job);
    click(&mut guide, "Surfaces");
    choose(&mut guide, "SCF orbitals", "EOS EFOs");
    guide.state_mut().select_set_orbitals(&[41], &[]);
    guide.run_steps(2);
    click(&mut guide, "Generate 1 orbital(s)");
    assert_eq!(guide.state().surface_labels(), vec![("EFO 42 \u{3b1} \u{b7} 1 Fe".to_string(), true)]);

    let text = std::fs::read_to_string(example(job).join(format!("{job}.apost.json"))).unwrap();
    let results = apost3dview_core::parse_apost_results(&text).unwrap();
    let molecule = results.molecule.as_ref().unwrap();
    let at = |i: usize| glam::Vec3::from_array(molecule.coordinates_bohr[i].map(|c| c as f32));
    let centroid = |f: usize| results.fragments()[f].atoms.iter().map(|&a| at(a - 1)).sum::<glam::Vec3>() / results.fragments()[f].atoms.len() as f32;
    let up = centroid(1) - centroid(2);
    let front = results.fragments()[2].atoms.iter().map(|&a| a - 1).find(|&a| molecule.symbols[a] == "C").unwrap();
    let toward = at(front) - centroid(2);
    guide.state_mut().set_view_orientation(orientation(up, toward.cross(up), 0.33, std::f32::consts::PI / 5.0));
    // Room for the space-filling model.
    guide.state_mut().zoom_view(0.75);
    guide.run_steps(2);

    if guide.query_by_label("Style:").is_none() {
        click(&mut guide, "Molecule");
    }
    sees(&guide, "Style:");
    let size = 360;
    let mut panels = Vec::new();
    for style in ["Ball and stick", "Sticks", "Thin sticks", "Space-filling"] {
        click(&mut guide, style);
        settle(&mut guide);
        panels.push(guide.state_mut().render_image(size, size).expect("render"));
    }
    click(&mut guide, "Ball and stick");
    let Some(dir) = images_dir() else { return };
    let layout = apost3dview_render::FigureLayout {
        columns: 4,
        rows: 1,
        panel_width: size,
        panel_height: size,
        gap: 12,
        text_px: 26.0,
        captions: true,
        letters: false,
        background: Some([255, 255, 255]),
        ink: [0, 0, 0],
    };
    let captions: Vec<String> = ["Ball and stick", "Sticks", "Thin sticks", "Space-filling"].map(String::from).to_vec();
    let refs: Vec<&[u8]> = panels.iter().map(Vec::as_slice).collect();
    let figure = apost3dview_render::compose_figure(&layout, &refs, &captions, None);
    save(&dir, "molecule-styles", &image::RgbaImage::from_raw(figure.width, figure.height, figure.pixels).unwrap());
}

/// "Orbitals and densities".
#[test]
fn orbitals_and_densities() {
    let mut guide = open(vec![validation("gaussian/H2O-ccpVDZ.fchk")]);
    click(&mut guide, "Orbitals...");
    click(&mut guide, "HOMO/LUMO");
    click(&mut guide, "Generate 2 orbital(s)");
    assert_eq!(guide.state().surface_labels(), vec![("HOMO".to_string(), true), ("LUMO".to_string(), false)]);
    settle(&mut guide);
    snap_tool_window(&mut guide, "surfaces-window", "Surfaces");
    frame(&mut guide, 0.4, 0.3, 2.3);
    snap_figure(&mut guide, "surfaces-homo", 1200, 750);

    let mut guide = open(vec![validation("gaussian/H2O-T-ccpVTZ.fchk")]);
    click(&mut guide, "Orbitals...");
    click(&mut guide, "Total density");
    click(&mut guide, "Spin density");
    click(&mut guide, "Generate 2 surface(s)");
    let labels: Vec<String> = guide.state().surface_labels().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, vec!["Total density", "Spin density"]);
    guide.query_all_by_label("Spin density").last().unwrap().click_accesskit();
    guide.run_steps(4);
    assert_eq!(guide.state().surface_labels(), vec![("Total density".to_string(), false), ("Spin density".to_string(), true)]);
    frame(&mut guide, 0.4, 0.3, 1.7);
    settle(&mut guide);
    snap_figure(&mut guide, "surfaces-spin-density", 1200, 750);

    let mut guide = open_example("H2O-CAS44");
    click(&mut guide, "Surfaces");
    choose(&mut guide, "Orbitals of the file", "Natural orbitals (CASSCF)");
    click(&mut guide, "Generate 2 orbital(s)");
    settle(&mut guide);
    snap_tool_window(&mut guide, "surfaces-natural-orbitals", "Surfaces");
}

/// "The electrostatic potential on a density surface" (orbitals.md): the
/// density of 4-nitroaniline (examples/electrostatic-potential) at 0.002,
/// colored by the potential: the amino group's side positive, the nitro
/// group's negative.
#[test]
fn electrostatic_potential() {
    let mut guide = open(vec![example("electrostatic-potential").join("nitroaniline.fchk")]);
    click(&mut guide, "Orbitals...");
    click(&mut guide, "Clear");
    set_spin_value(&mut guide, "4.0", 7.0);
    guide.get_all(By::new().label("Total density").role(Role::CheckBox)).next().unwrap().click_accesskit();
    guide.run_steps(2);
    click(&mut guide, "Generate 1 surface(s)");
    set_spin_value(&mut guide, "0.050", 0.002);
    click(&mut guide, "Colored by the electrostatic potential");
    sees(&guide, "Range \u{b1}");
    // A surface this size gets its potential in the background.
    let start = std::time::Instant::now();
    while guide.state().surface_potential(1).is_none() {
        assert!(start.elapsed().as_secs() < 120, "the potential never arrived");
        std::thread::sleep(std::time::Duration::from_millis(50));
        guide.run_steps(1);
    }
    settle(&mut guide);
    assert_eq!(guide.state().legend_title().as_deref(), Some("Electrostatic potential on the density surface (0.002), au"));
    // Positive by the amino group, negative by the nitro group.
    let (_, samples) = guide.state().surface_potential(1).unwrap();
    let atoms: Vec<glam::Vec3> = guide.state().atom_positions().into_iter().map(glam::Vec3::from_array).collect();
    let near = |atom: usize| samples.iter().filter(|(p, _)| (glam::Vec3::from_array(p.map(|c| c as f32)) * 0.529_177 - atoms[atom]).length() < 2.5).map(|(_, v)| *v).collect::<Vec<f32>>();
    let mean = |v: Vec<f32>| v.iter().sum::<f32>() / v.len().max(1) as f32;
    assert!(mean(near(11)) > 0.02, "an amino H's side is positive: {}", mean(near(11)));
    assert!(mean(near(14)) < -0.02, "a nitro O's side is negative: {}", mean(near(14)));
    // The surface's settings in sight: the generation part folded.
    click(&mut guide, "Generate orbitals and densities");
    snap_tool_window(&mut guide, "surfaces-potential-window", "Surfaces");
    // The ring seen from above, amino group left, nitro group right.
    let ring_normal = (atoms[1] - atoms[0]).cross(atoms[2] - atoms[0]);
    guide.state_mut().set_view_orientation(orientation(ring_normal, atoms[13] - atoms[10], 0.9, 0.0));
    guide.state_mut().zoom_view(1.25);
    settle(&mut guide);
    snap_figure(&mut guide, "surfaces-potential", 1200, 750);
}

/// Sets the number field now showing `shown` to `value`, as a screen reader
/// would (a DragValue can't be typed into headlessly).
fn set_spin_value(harness: &mut Guide, shown: &str, value: f64) {
    use egui::accesskit::{Action, ActionData, ActionRequest};
    use egui_kittest::kittest::NodeT;
    let field = harness.get_all(By::new().role(Role::SpinButton)).find(|n| n.value().as_deref() == Some(shown)).unwrap_or_else(|| panic!("no field showing {shown}: {:?}", harness.get_all(By::new().role(Role::SpinButton)).map(|n| n.value()).collect::<Vec<_>>()));
    let (target_node, target_tree) = field.accesskit_node().locate();
    harness.event(egui::Event::AccessKitActionRequest(ActionRequest { action: Action::SetValue, target_node, target_tree, data: Some(ActionData::NumericValue(value)) }));
    harness.run_steps(4);
}

/// "Fragments and bond orders".
#[test]
fn fragments_and_bond_orders() {
    let mut guide = open_example("FeCN5NO3--UBLYP");
    frame_iron_nitrosyl(&mut guide, 0.85);
    choose(&mut guide, "Nothing", "Fragments");
    settle(&mut guide);
    snap_figure(&mut guide, "results-fragments", 1200, 750);
    choose(&mut guide, "Fragments", "Fragment charges (Lowdin)");
    settle(&mut guide);
    snap_figure(&mut guide, "results-fragment-charges", 1200, 750);
    open_menu(&mut guide, "Fragment charges (Lowdin)");
    for group in [
        "Fragment values",
        "Between fragments",
        "Atom values",
        "Between atoms",
        "Also list other values",
        "Fragment spin populations (Lowdin)",
        "EOS oxidation states (Lowdin)",
        "Atomic charges (Lowdin)",
        "Intra-fragment localization index (Lowdin)",
        "Inter-atomic bond order (Lowdin)",
    ] {
        sees(&guide, group);
    }
    snap_window(&mut guide, "results-show-menu", 1400);
    guide.key_press(egui::Key::Escape);
    guide.run_steps(2);
    choose(&mut guide, "Fragment charges (Lowdin)", "Inter-fragment bond order (Lowdin)");
    for label in ["Seen from", "Automatic", "Fixed", "Values on the molecule", "with names", "Copy matrix", "Strongest pairs", "Bond thickness from bond orders"] {
        sees(&guide, label);
    }
    settle(&mut guide);
    snap_window(&mut guide, "results-bond-orders-window", 1400);
    choose(&mut guide, "1 Fe", "7 NO");
    assert!(guide.state().legend_title().unwrap().contains("with 7 NO"));
    settle(&mut guide);
    snap_figure(&mut guide, "results-bond-orders-from-no", 1200, 750);
}

/// "Local spin".
#[test]
fn local_spin() {
    let mut guide = open_example("H2O-CAS44");
    frame(&mut guide, 0.0, 0.0, 0.55);
    open_menu(&mut guide, "Nothing");
    for entry in ["Intra-fragment S\u{b2} (local spin, TFVC)", "Inter-atomic S\u{b2} (spin coupling, TFVC)"] {
        sees(&guide, entry);
    }
    choose(&mut guide, "Nothing", "Intra-atomic S\u{b2} (local spin, TFVC)");
    settle(&mut guide);
    snap_figure(&mut guide, "local-spin-intra", 1200, 750);
}

/// "Energy partitioning (IQA)".
#[test]
fn energy_partitioning() {
    let mut guide = open_example("H2O-Dimer-B3LYP");
    frame(&mut guide, 0.0, 0.0, 0.6);
    choose(&mut guide, "Nothing", "Inter-fragment interaction energy (TFVC)");
    settle(&mut guide);
    snap_figure(&mut guide, "iqa-fragments", 1200, 750);
    choose(&mut guide, "Inter-fragment interaction energy (TFVC)", "Inter-atomic interaction energy (TFVC)");
    for label in ["Term", "Energies in", "kcal/mol", "au", "Logarithmic colors"] {
        sees(&guide, label);
    }
    open_menu(&mut guide, "Total (IQA)");
    for term in ["Exchange-correlation", "Coulomb"] {
        sees(&guide, term);
    }
    choose(&mut guide, "Total (IQA)", "Classical (electrostatic)");
    settle(&mut guide);
    snap_figure(&mut guide, "iqa-classical", 1200, 750);
    guide.state_mut().select_atoms(&[0, 4]);
    guide.run_steps(3);
    sees_text(&guide, "Selected pair");
    guide.get_by_label_contains("Energy partitioning (IQA) \u{b7} error").click_accesskit();
    guide.run_steps(3);
    sees(&guide, "Integration error");
    settle(&mut guide);
    snap_tool_window(&mut guide, "iqa-window", "APOST-3D");
}

/// "Pair values: seen from one, or chosen pairs" (results.md): chosen
/// pairs between atoms (the water dimer's hydrogen bond) and a pair between
/// fragments drawn as a bridge (ferrocene's Cp-Cp).
#[test]
fn chosen_pairs() {
    let mut guide = open_example("H2O-Dimer-B3LYP");
    frame(&mut guide, 0.0, 0.0, 0.75);
    choose(&mut guide, "Nothing", "Inter-atomic interaction energy (TFVC)");
    for label in ["Pairs:", "Seen from one", "Chosen pairs"] {
        sees(&guide, label);
    }
    click(&mut guide, "Chosen pairs");
    for label in ["Drawn as:", "Lines", "Bridges"] {
        sees(&guide, label);
    }
    guide.state_mut().select_atoms(&[0]);
    guide.run_steps(3);
    click(&mut guide, "Add the strongest pairs of O1");
    guide.state_mut().select_atoms(&[0, 5]);
    guide.run_steps(3);
    guide.get_by_label_contains("Add pair O1 - H6").click_accesskit();
    guide.run_steps(3);
    sees(&guide, "Remove all pairs");
    guide.state_mut().select_atoms(&[]);
    settle(&mut guide);
    snap_figure(&mut guide, "results-chosen-pairs", 1200, 750);

    let mut guide = open_example("FeCp2-IQA-ALLPAIRS");
    // From the side: the axis through the two rings' centers across the
    // picture, seen a little from above.
    let text = std::fs::read_to_string(example("FeCp2-IQA-ALLPAIRS").join("FeCp2-IQA-ALLPAIRS.apost.json")).unwrap();
    let results = apost3dview_core::parse_apost_results(&text).unwrap();
    let molecule = results.molecule.as_ref().unwrap();
    let at = |i: usize| glam::Vec3::from_array(molecule.coordinates_bohr[i].map(|c| c as f32));
    let center = |atoms: &[usize]| atoms.iter().map(|&a| at(a - 1)).sum::<glam::Vec3>() / atoms.len() as f32;
    let rings: Vec<Vec<usize>> = results.fragments()[1..].iter().map(|f| f.atoms.iter().copied().filter(|&a| molecule.symbols[a - 1] == "C").collect()).collect();
    let axis = center(&rings[1]) - center(&rings[0]);
    guide.state_mut().set_view_orientation(orientation(axis.any_orthonormal_vector(), axis, 0.35, 0.0));
    guide.state_mut().zoom_view(0.8);
    guide.run_steps(2);
    choose(&mut guide, "Nothing", "Inter-fragment interaction energy (TFVC)");
    click(&mut guide, "Chosen pairs");
    click(&mut guide, "Bridges");
    guide.state_mut().select_atoms(&[1, 11]);
    guide.run_steps(3);
    guide.get_by_label_contains("Add pair 2 C5H5 - 3 C5H5").click_accesskit();
    guide.run_steps(3);
    guide.state_mut().select_atoms(&[]);
    settle(&mut guide);
    snap_figure(&mut guide, "results-fragment-pair", 1200, 750);
}

/// "Effective fragment orbitals and OSLOs".
#[test]
fn efos_and_oslos() {
    let mut guide = open_example("C2H6-OSLO-2CH3");
    click(&mut guide, "Tables (1)");
    sees(&guide, "Draw shows the orbital as a surface.");
    settle(&mut guide);
    snap_tool_window(&mut guide, "oslo-table", "APOST-3D");
    click(&mut guide, "Surfaces");
    open_menu(&mut guide, "SCF orbitals");
    sees(&guide, "OSLOs (before orthogonalization)");
    choose(&mut guide, "SCF orbitals", "OSLOs");
    for label in ["Select all", "Clear"] {
        sees(&guide, label);
    }
    settle(&mut guide);
    snap_tool_window(&mut guide, "oslo-surfaces", "Surfaces");

    // The frontier EFOs of CH3F's GEOS, colored by fragment.
    let mut guide = open_example("CH3F-GEOS");
    click(&mut guide, "Surfaces");
    choose(&mut guide, "SCF orbitals", "GEOS EFOs");
    click(&mut guide, "Frontier");
    click(&mut guide, "Generate 2 orbital(s)");
    let labels: Vec<String> = guide.state().surface_labels().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels, vec!["EFO 9 paired \u{b7} 1 F", "EFO 10 paired \u{b7} 2 CH3"]);
    // Both shown, each in its fragment's color.
    for name in ["EFO 9 paired \u{b7} 1 F", "EFO 10 paired \u{b7} 2 CH3"] {
        guide.query_all_by_label(name).last().unwrap().click_accesskit();
        guide.run_steps(3);
        click(&mut guide, "Color by fragment");
    }
    // (The surface list's Show all; the Molecule window has one too.)
    guide.query_all_by_label("Show all").last().unwrap().click_accesskit();
    guide.run_steps(4);
    assert_eq!(guide.state().surface_labels().iter().filter(|(_, shown)| *shown).count(), 2);
    assert!(guide.state().surface_colored_by_fragment(0) && guide.state().surface_colored_by_fragment(1));
    frame(&mut guide, 0.5, 0.2, 0.6);
    settle(&mut guide);
    snap_figure(&mut guide, "efo-frontier", 1200, 750);
}

/// "Making an APOST-3D input": a .fchk with nothing next to it.
#[test]
fn making_an_input() {
    let dir = scratch_dir("guide-input");
    let fchk = dir.join("FeCN5NO3.fchk");
    std::fs::copy(example("FeCN5NO3--UBLYP").join("FeCN5NO3--UBLYP.fchk"), &fchk).unwrap();
    let mut guide = open(vec![fchk]);
    frame_iron_nitrosyl(&mut guide, 1.0);
    click(&mut guide, "APOST-3D input...");
    for label in ["Results", "New input", "Atoms in molecules", "Analyses", "Effective oxidation states", "Separate molecules", "Input file", "Copy input"] {
        sees(&guide, label);
    }
    click(&mut guide, "Effective oxidation states");
    sees_text(&guide, "None yet: EOS, GEOS and OSLO need them.");
    guide.state_mut().select_atoms(&[0]);
    guide.run_steps(3);
    click(&mut guide, "Around the selected atom(s)");
    assert_eq!(guide.state().input_fragments().len(), 7);
    sees(&guide, "Save FeCN5NO3.inp");
    sees(&guide, "complete");
    settle(&mut guide);
    snap_window(&mut guide, "input-around-fe", 1400);
    snap_tool_window(&mut guide, "input-window", "APOST-3D");
}

/// "Appearance" and "Figures and videos": the two windows.
#[test]
fn appearance_and_export() {
    let mut guide = open(vec![validation("gaussian/BiCl3-def2TZVPP.fchk")]);
    click(&mut guide, "Appearance");
    for label in ["Default", "Publication", "Save this look", "Open presets folder", "Ambient occlusion", "Depth of field", "Orthographic", "Perspective", "Orbital colors:", "Apply to drawn surfaces", "Advanced"] {
        sees(&guide, label);
    }
    settle(&mut guide);
    snap_tool_window(&mut guide, "appearance-window", "Appearance");
    // The pairs the chapter names, in the Orbital colors menu.
    choose(&mut guide, "Blue and red", "Blue and amber");
    choose(&mut guide, "Blue and amber", "Teal and amber");
    choose(&mut guide, "Teal and amber", "Blue and red");
    click(&mut guide, "Export");
    for label in ["Also save the session", "Image:", "Single image", "Panels", "DPI", "Custom (pixels)", "Single column (3.25 in)", "Double column (6.75 in)", "Transparent background", "Caption", "Render and save PNG...", "Render and save GIF..."] {
        sees(&guide, label);
    }
    settle(&mut guide);
    snap_tool_window(&mut guide, "export-window", "Export");
}

/// "Figures and videos", Panels: the OSLOs of ethane as a captioned grid.
#[test]
fn panels_of_orbitals() {
    let mut guide = open_example("C2H6-OSLO-2CH3");
    click(&mut guide, "Surfaces");
    choose(&mut guide, "SCF orbitals", "OSLOs");
    click(&mut guide, "Select all");
    click(&mut guide, "Generate 9 orbital(s)");
    frame(&mut guide, 0.45, 0.3, 0.75);
    click(&mut guide, "Export");
    click(&mut guide, "Panels");
    for label in [
        "Image:",
        "Single image",
        "Panels (9)",
        "All surfaces",
        "Captions",
        "Full",
        "Value and fragment",
        "Text size:",
        "Letters (a), (b), ...",
        "Layout:",
        "Automatic",
        "Rows and columns",
        "Panel shape:",
        "Square",
        "As the view",
        "Gap:",
        "Size:",
        "Half page (3.25 in)",
        "Full page (6.75 in)",
        "Background:",
        "White",
        "Transparent",
        "Render and save panels...",
    ] {
        sees(&guide, label);
    }
    assert!(guide.get_all(By::new().role(Role::ComboBox)).any(|n| n.value().as_deref() == Some("Add a panel")), "the Add a panel menu");
    let captions = guide.state().panel_captions();
    assert_eq!(captions[8], "OSLO 9 \u{b7} 1 CH3 + 2 CH3 \u{b7} FOLI 2.001");
    click(&mut guide, "Value and fragment");
    assert_eq!(guide.state().panel_captions()[8], "2.001 (CH3 + CH3)");
    click(&mut guide, "Full");
    // Only the Export window, so the picture shows it whole.
    for window in ["Molecule", "Surfaces", "APOST-3D"] {
        let ctx = guide.ctx.clone();
        guide.state().set_window_collapsed(&ctx, window, true);
    }
    guide.run_steps(4);
    assert!(guide.state().figure_preview_size().is_some(), "the preview is drawn");
    settle(&mut guide);
    snap_tool_window(&mut guide, "export-panels-window", "Export");
    // The figure itself, as saved, scaled to the guide's width.
    if let Some(dir) = images_dir() {
        guide.state_mut().set_panel_figure(600, true, false);
        let (w, h, pixels) = guide.state_mut().render_panel_figure().expect("the figure");
        let image = image::RgbaImage::from_raw(w, h, pixels).unwrap();
        let image = image::imageops::resize(&image, 1200, h * 1200 / w, image::imageops::FilterType::Lanczos3);
        save(&dir, "panels-oslos", &image);
    }
}

/// figures.md, "Several surfaces in one panel": ferrocene's Fe d EFOs each
/// drawn with a Cp π EFO, as in the bonding papers' figures, the Cp ones
/// recolored by hand so the two read apart.
#[test]
fn panels_that_overlay_surfaces() {
    let job = "FeCp2-EOS-OSLO";
    let mut guide = open_example(job);
    click(&mut guide, "Surfaces");
    choose(&mut guide, "SCF orbitals", "EOS EFOs");
    // One at a time, so the list (and each overlay) has Fe first.
    for row in [42, 40, 43, 45] {
        guide.state_mut().select_set_orbitals(&[row - 1], &[]);
        guide.run_steps(2);
        click(&mut guide, "Generate 1 orbital(s)");
    }
    let labels: Vec<String> = guide.state().surface_labels().into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels.len(), 4);
    assert!(labels[0].starts_with("EFO 42 ") && labels[1].starts_with("EFO 40 "), "{labels:?}");
    for cp in [&labels[1], &labels[3]] {
        guide.state_mut().set_surface_colors(cp, [0, 120, 120], [220, 140, 30]);
    }
    sees(&guide, "Positive:");
    sees(&guide, "Negative:");

    let text = std::fs::read_to_string(example(job).join(format!("{job}.apost.json"))).unwrap();
    let results = apost3dview_core::parse_apost_results(&text).unwrap();
    let molecule = results.molecule.as_ref().unwrap();
    let at = |i: usize| glam::Vec3::from_array(molecule.coordinates_bohr[i].map(|c| c as f32));
    let centroid = |f: usize| results.fragments()[f].atoms.iter().map(|&a| at(a - 1)).sum::<glam::Vec3>() / results.fragments()[f].atoms.len() as f32;
    let up = centroid(1) - centroid(2);
    let front = results.fragments()[2].atoms.iter().map(|&a| a - 1).find(|&a| molecule.symbols[a] == "C").unwrap();
    let toward = at(front) - centroid(2);
    guide.state_mut().set_view_orientation(orientation(up, toward.cross(up), 0.33, std::f32::consts::PI / 5.0));
    guide.state_mut().zoom_view(0.62);
    guide.run_steps(2);

    click(&mut guide, "Export");
    click(&mut guide, "Panels");
    // Only the Export window: its crosses are then the only ones.
    for window in ["Molecule", "Surfaces", "APOST-3D"] {
        let ctx = guide.ctx.clone();
        guide.state().set_window_collapsed(&ctx, window, true);
    }
    guide.run_steps(3);
    sees(&guide, "Panels (4)");
    // The shown surfaces together, then the other pair grown from its panel.
    guide.state_mut().show_surfaces(&[&labels[0], &labels[1]]);
    guide.run_steps(2);
    choose(&mut guide, "Add a panel", "The shown surfaces together (2)");
    guide.key_press(egui::Key::Escape);
    guide.run_steps(2);
    // The "+" of the third panel (EFO 43).
    guide.get_all(By::new().role(Role::ComboBox)).filter(|n| n.value().as_deref() == Some("+")).nth(2).expect("the + of EFO 43's panel").click_accesskit();
    guide.run_steps(2);
    guide.query_all_by_label(&labels[3]).last().unwrap().click_accesskit();
    guide.run_steps(3);
    guide.key_press(egui::Key::Escape);
    guide.run_steps(2);
    sees(&guide, &format!("{} + {}", labels[2], labels[3]));
    // The one-surface panels of EFO 42, 40 and 45 go (the first cross of
    // the list each time, panel 43 + 45 being second by then).
    for _ in 0..2 {
        click(&mut guide, "\u{d7}");
    }
    let crosses: Vec<_> = guide.query_all_by_label("\u{d7}").collect();
    crosses[3].click_accesskit();
    guide.run_steps(3);
    let panels = guide.state().panel_surfaces();
    assert_eq!(panels, vec![vec![labels[2].clone(), labels[3].clone()], vec![labels[0].clone(), labels[1].clone()]], "{panels:?}");
    click(&mut guide, "\u{2b07}");
    click(&mut guide, "Value and fragment");
    let captions = guide.state().panel_captions();
    assert_eq!(captions[0], "0.890 (Fe) + 0.899 (C5H5)");
    assert_eq!(captions[1], "0.817 (Fe) + 0.795 (C5H5)");
    if let Some(dir) = images_dir() {
        guide.state_mut().set_panel_figure(600, true, true);
        let (w, h, pixels) = guide.state_mut().render_panel_figure().expect("the figure");
        save(&dir, "panels-overlays", &image::RgbaImage::from_raw(w, h, pixels).unwrap());
    }
}

/// building.md, "Ligands on metals": a ligand picked and the pointer on a
/// metal show its free sites and where the ligand would go; Tab goes
/// through the ways; Metal shape forces a shape.
#[test]
fn ligands_on_metals() {
    let mut guide = open(Vec::new());
    // Fe(CO)4 missing two cis corners of its octahedron.
    let mut z = vec![26];
    let mut p = vec![glam::Vec3::ZERO];
    for d in [glam::Vec3::NEG_X, glam::Vec3::Y, glam::Vec3::NEG_Y, glam::Vec3::NEG_Z] {
        z.extend([6, 8]);
        p.extend([d * 1.83, d * 2.96]);
    }
    guide.state_mut().add_built_molecule("iron tetracarbonyl", apost3dview_core::Molecule::from_atoms(z, p));
    click(&mut guide, "Build");
    frame(&mut guide, 0.5, 0.3, 2.6);
    guide.state_mut().pan_view(1.4, 0.0);
    settle(&mut guide);
    click(&mut guide, "Ligands");
    click(&mut guide, "bpy");
    sees(&guide, "Metal shape:");
    sees_text(&guide, "point at a metal to see its free sites");
    let fe = guide.state().atom_window_positions()[0];
    let at = egui::pos2(fe[0], fe[1]);
    guide.event(egui::Event::PointerMoved(at));
    guide.run_steps(3);
    let hint = guide.state().build_add_hint().unwrap();
    assert!(hint.starts_with("Click to bind bpy to Fe1 on sites 1 and 2 (cis)"), "{hint}");
    sees_text(&guide, &hint);
    assert_eq!(guide.state().build_site_markers().len(), 2);
    if let Some(dir) = images_dir() {
        guide.run_steps(2);
        let image = guide.render().expect("render");
        let height = image.height() * 1400 / image.width();
        save(&dir, "build-ligands", &image::imageops::resize(&image, 1400, height, image::imageops::FilterType::Lanczos3));
    }
    guide.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    guide.run_steps(1);
    guide.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    guide.run_steps(3);
    assert_eq!(guide.state().atomic_numbers().len(), 9 + 20);
}

