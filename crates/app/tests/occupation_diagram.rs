//! The EOS/GEOS occupation diagram (Martí, 2026-12-18): read from the
//! results file as APOST-3D assigned the electrons (the dots filled add up,
//! per fragment and channel, to the fragment's electrons), drawn with the
//! frontier gap and R, saying it shows occupations, not energies; in the
//! APOST-3D window, as PNG and as SVG.

mod common;

use egui_kittest::kittest::Queryable;

use common::{app_with, example};

#[test]
fn filled_dots_add_up_to_each_fragment_s_electrons() {
    for job in ["FeCO6-EOS", "FeCN5NO3--UBLYP", "CH3F-GEOS", "FeCp2-EOS-OSLO"] {
        let text = std::fs::read_to_string(example(job).join(format!("{job}.apost.json"))).unwrap();
        let results = apost3dview_core::parse_apost_results(&text).unwrap();
        let analysis = if results.efo_channels("eos").is_empty() { "geos" } else { "eos" };
        let raw: serde_json::Value = serde_json::from_str(&text).unwrap();
        for channel in results.efo_channels(analysis) {
            let key = match channel.name.as_str() {
                "alpha" => "electrons_alpha",
                "beta" => "electrons_beta",
                "paired" => "electrons_paired",
                _ => "electrons_unpaired",
            };
            let expected: Vec<f64> = serde_json::from_value(raw["analyses"][analysis]["fragments"][key].clone()).unwrap();
            for (f, want) in expected.iter().enumerate() {
                let got: f64 = channel.efos.iter().filter(|e| e.fragments.first() == Some(&(f as u32 + 1))).map(|e| e.electrons).sum();
                assert!((got - want).abs() < 1e-6, "{job} {} fragment {}: {got} vs {want}", channel.name, f + 1);
            }
            assert!(channel.efos.iter().all(|e| e.occupation <= channel.full + 0.01), "{job}: occupations within the channel's range");
        }
    }
}

#[test]
fn the_diagram_says_occupations_and_is_saved_as_png_and_svg() {
    let mut h = app_with(vec![example("FeCO6-EOS").join("FeCO6-EOS.apost.json")]);
    h.run_steps(4);
    h.get_by_label("EOS occupation diagram").click_accesskit();
    h.run_steps(3);
    h.get_by_label("Save as PNG...");
    h.get_by_label("Save as SVG...");
    let svg = h.state().occupation_diagram_svg().unwrap();
    for text in ["EFO occupation (gross, electrons; at most 1)", "R(%) = 100.0", "LO 0.796", "FU 0.065", "\u{3b1} and \u{3b2} electrons"] {
        assert!(svg.contains(text), "the diagram says {text:?}");
    }
    // The explanation is in the window only: a figure's caption says it.
    h.get_by_label_contains("not by its energy");
    assert!(!svg.contains("Each dot is"), "no caption inside the drawing");
    assert!(!svg.to_lowercase().contains("energy (") && !svg.contains("Hartree"), "no energy axis");
    let (w, h_px, pixels) = h.state().occupation_diagram_image(2.0).unwrap();
    assert!(w > 800 && h_px > 300);
    assert!(pixels.chunks(4).filter(|p| p[0] < 128).count() > 2000, "something is drawn");
}
