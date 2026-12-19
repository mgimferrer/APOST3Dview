//! The EOS (or GEOS) occupation diagram (Martí, 2026-12-18): each fragment
//! a row, each effective fragment orbital a dot placed by its occupation
//! along a horizontal axis, filled when its electron is assigned to the
//! fragment, the gap between the last occupied (LO) and the first
//! unoccupied (FU) EFO shaded, with R. Made to read as occupations, never
//! as energies: no vertical levels, no electron arrows, the axis named
//! "EFO occupation", and a note under it saying so.
//!
//! One list of shapes (`render::Drawing`) is drawn in the APOST-3D window
//! and saved as PNG and SVG.
//!
//! Area: APOST-3D (see `areas.rs`).

use apost3dview_core::{ApostResults, EfoChannel};
use apost3dview_render::{Align, Drawing, Shape};

use crate::names::fragment_name;
use crate::results::fragment_color;

/// A dot (or a group of dots at the same occupation) of the diagram.
pub(crate) struct DiagramDot {
    pub(crate) center: [f32; 2],
    pub(crate) radius: f32,
    /// What hovering it says.
    pub(crate) text: String,
    /// The EFO it is (channel's orbitals beta?, 0-based orbital in the
    /// orbital file), for a single dot: clicking draws it.
    pub(crate) orbital: Option<(bool, usize)>,
}

pub(crate) struct OccupationDiagram {
    pub(crate) drawing: Drawing,
    pub(crate) dots: Vec<DiagramDot>,
}

const WIDTH: f32 = 470.0;
const LABELS: f32 = 128.0;
const PLOT_END: f32 = WIDTH - 22.0;
const ROW: f32 = 22.0;
const DOT: f32 = 4.2;
const INK: [u8; 3] = [30, 30, 30];
const GUIDE: [u8; 3] = [215, 215, 215];
const FRONTIER: [u8; 3] = [110, 110, 110];
const GAP_FILL: [u8; 3] = [236, 186, 84];
/// Dots closer than this many radii (on the page) are drawn as one, with
/// a count.
const OVERLAP: f32 = 2.6;

/// The diagram of `analysis` ("eos" or "geos"), or None without its EFOs.
pub(crate) fn occupation_diagram(results: &ApostResults, analysis: &str, atomic_numbers: &[u32]) -> Option<OccupationDiagram> {
    let channels = results.efo_channels(analysis);
    if channels.is_empty() {
        return None;
    }
    let states = results.raw_numbers(&format!("/analyses/{analysis}/fragments/oxidation_states"));
    let mut shapes = Vec::new();
    let mut dots = Vec::new();
    let mut y = 4.0;
    for channel in &channels {
        y = draw_channel(&mut shapes, &mut dots, channel, analysis, results, atomic_numbers, &states, y);
        y += 14.0;
    }
    // What the diagram is, under it.
    for (k, line) in [
        "Each dot is an effective fragment orbital (EFO), placed by its occupation,",
        "not by its energy. Filled: its electron is assigned to that fragment.",
    ]
    .iter()
    .enumerate()
    {
        shapes.push(Shape::Text { at: [10.0, y + 10.0 + 12.0 * k as f32], text: line.to_string(), px: 9.0, bold: false, color: [90, 90, 90], align: Align::Left });
    }
    Some(OccupationDiagram { drawing: Drawing { width: WIDTH, height: y + 32.0, shapes }, dots })
}

#[allow(clippy::too_many_arguments)]
fn draw_channel(shapes: &mut Vec<Shape>, dots: &mut Vec<DiagramDot>, channel: &EfoChannel, analysis: &str, results: &ApostResults, atomic_numbers: &[u32], states: &[Option<f64>], top: f32) -> f32 {
    let fragments = results.fragments();
    let geos = analysis == "geos";
    let title = match channel.name.as_str() {
        "alpha" if channel.same_for_beta => "\u{3b1} and \u{3b2} electrons (each spin the same)",
        "alpha" => "\u{3b1} electrons",
        "beta" => "\u{3b2} electrons",
        "paired" => "Paired electrons",
        _ => "Unpaired electrons",
    };
    shapes.push(Shape::Text { at: [10.0, top + 12.0], text: format!("{} {title}", if geos { "GEOS," } else { "EOS," }), px: 11.0, bold: true, color: INK, align: Align::Left });
    if let Some(r) = channel.reliability_percent {
        shapes.push(Shape::Text { at: [PLOT_END, top + 12.0], text: format!("R(%) = {r:.1}"), px: 11.0, bold: false, color: INK, align: Align::Right });
    }
    let rows_top = top + 30.0;
    let rows_bottom = rows_top + ROW * fragments.len() as f32;
    let lowest = channel.efos.iter().map(|e| e.occupation).fold(0.0f64, f64::min);
    let (lo, hi) = (if lowest < 0.0 { (lowest - 0.05).max(-channel.full) } else { 0.0 }, channel.full);
    let x = |o: f64| LABELS + ((o - lo) / (hi - lo)) as f32 * (PLOT_END - LABELS);

    // The gap between the last occupied and the first unoccupied EFO.
    let lowest_occupied = channel.frontier.as_ref().and_then(|f| f.last_occupied.iter().map(|e| e.occupation).reduce(f64::min));
    let highest_unoccupied = channel.frontier.as_ref().and_then(|f| f.first_unoccupied.iter().map(|e| e.occupation).reduce(f64::max));
    // The frontier lines' places, so counts stay off them.
    let frontier_lines: Vec<f32> = lowest_occupied.into_iter().chain(highest_unoccupied).map(x).collect();
    if let (Some(lo_occ), Some(fu)) = (lowest_occupied, highest_unoccupied) {
        let (a, b) = (x(fu.min(lo_occ)), x(fu.max(lo_occ)));
        shapes.push(Shape::Rect { min: [a, rows_top - 4.0], max: [b, rows_bottom], fill: GAP_FILL, alpha: 0.25 });
        shapes.push(Shape::Line { a: [x(lo_occ), rows_top - 4.0], b: [x(lo_occ), rows_bottom], width: 0.8, color: FRONTIER, dashed: false });
        shapes.push(Shape::Line { a: [x(fu), rows_top - 4.0], b: [x(fu), rows_bottom], width: 0.8, color: FRONTIER, dashed: true });
        shapes.push(Shape::Text { at: [x(lo_occ), rows_top - 7.0], text: format!("LO {lo_occ:.3}"), px: 8.0, bold: false, color: FRONTIER, align: Align::Left });
        shapes.push(Shape::Text { at: [x(fu) - 5.0, rows_top - 7.0], text: format!("FU {fu:.3}"), px: 8.0, bold: false, color: FRONTIER, align: Align::Right });
    }

    // A row per fragment: its name and oxidation state, a guide line, and
    // its EFOs.
    for (f, fragment) in fragments.iter().enumerate() {
        let row_y = rows_top + ROW * (f as f32 + 0.5);
        let color = fragment_color(f);
        shapes.push(Shape::Rect { min: [10.0, row_y - 4.5], max: [19.0, row_y + 4.5], fill: color, alpha: 1.0 });
        let state = states.get(f).copied().flatten().map(|s| format!("  {}", signed(s))).unwrap_or_default();
        shapes.push(Shape::Text { at: [24.0, row_y + 3.5], text: format!("{}{state}", fragment_name(fragment, atomic_numbers)), px: 10.0, bold: false, color: INK, align: Align::Left });
        shapes.push(Shape::Line { a: [LABELS, row_y], b: [PLOT_END, row_y], width: 0.5, color: GUIDE, dashed: false });
        // The fragment's EFOs, those at nearly the same occupation (and
        // assigned alike) as one dot with a count.
        let mut mine: Vec<(usize, &apost3dview_core::EfoPoint)> = channel.efos.iter().enumerate().filter(|(_, e)| e.fragments.first() == Some(&fragment.id)).collect();
        mine.sort_by(|a, b| b.1.occupation.total_cmp(&a.1.occupation));
        // Dots that would overlap on the page (assigned alike) are one dot.
        let mut groups: Vec<Vec<(usize, &apost3dview_core::EfoPoint)>> = Vec::new();
        for item in mine {
            let assigned = item.1.electrons >= 0.5;
            match groups.last_mut() {
                Some(group)
                    if (x(group.last().unwrap().1.occupation) - x(item.1.occupation)).abs() < OVERLAP * DOT
                        && (group[0].1.electrons >= 0.5) == assigned
                        && group[0].1.negative == item.1.negative =>
                {
                    group.push(item)
                }
                _ => groups.push(vec![item]),
            }
        }
        let dark = color.map(|c| (c as f32 * 0.6) as u8);
        for group in groups {
            let first = group[0].1;
            let occupation = group.iter().map(|(_, e)| e.occupation).sum::<f64>() / group.len() as f64;
            let center = [x(occupation), row_y];
            let assigned = first.electrons >= 0.5;
            let (fill, stroke) = if first.negative {
                (None, ([120, 120, 120], 1.0))
            } else if assigned {
                (Some(color), (dark, 1.0))
            } else {
                (Some([255, 255, 255]), (dark, 1.2))
            };
            shapes.push(Shape::Circle { center, radius: DOT, fill, stroke: Some(stroke) });
            if group.len() > 1 {
                // Above the dot, or beside it (upper right) when a frontier
                // line runs through it, so the line doesn't cross the count.
                let count = format!("\u{d7}{}", group.len());
                let on_line = frontier_lines.iter().any(|l| (l - center[0]).abs() < DOT);
                let (at, align) = if on_line { ([center[0] + DOT + 1.0, row_y - DOT + 1.0], Align::Left) } else { ([center[0], row_y - DOT - 2.5], Align::Center) };
                shapes.push(Shape::Text { at, text: count, px: 7.5, bold: false, color: INK, align });
            }
            let name = fragment_name(fragment, atomic_numbers);
            let spin = match channel.name.as_str() {
                "alpha" if channel.same_for_beta => "",
                "alpha" => " \u{3b1}",
                "beta" => " \u{3b2}",
                "paired" => " paired",
                _ => " unpaired",
            };
            let state = if first.negative { "negative, " } else if assigned { "assigned, " } else { "not assigned, " };
            let text = if let [(_, e)] = group.as_slice() {
                let fit = e.fit_percent.map(|f| format!(", fit {f:.0}%")).unwrap_or_default();
                let number = e.fchk_column.map(|c| format!("EFO {c}{spin}")).unwrap_or_else(|| format!("EFO{spin}"));
                format!("{number} of {name}: occupation {:.3} ({state}{} electron{}){fit}. Click to draw it.", e.occupation, e.electrons, if e.electrons == 1.0 { "" } else { "s" })
            } else {
                let (min, max) = group.iter().map(|(_, e)| e.occupation).fold((f64::MAX, f64::MIN), |(a, b), o| (a.min(o), b.max(o)));
                format!("{} EFOs{spin} of {name}: occupations {min:.3} to {max:.3} ({state}each)", group.len())
            };
            let orbital = match group.as_slice() {
                [(_, e)] => e.fchk_column.filter(|&c| c >= 1).map(|c| (channel.beta_orbitals, c - 1)),
                _ => None,
            };
            dots.push(DiagramDot { center, radius: DOT, text, orbital });
        }
    }

    // The axis: occupation, from 0 (or below, for negative EFOs) to full.
    let axis_y = rows_bottom + 6.0;
    shapes.push(Shape::Line { a: [LABELS, axis_y], b: [PLOT_END, axis_y], width: 0.8, color: INK, dashed: false });
    let step = if channel.full > 1.5 { 0.5 } else { 0.25 };
    let mut tick = (lo / step).ceil() * step;
    while tick <= hi + 1e-9 {
        let tx = x(tick);
        shapes.push(Shape::Line { a: [tx, axis_y], b: [tx, axis_y + 3.0], width: 0.8, color: INK, dashed: false });
        let label = if tick.abs() < 1e-9 { "0".to_string() } else { format!("{tick}") };
        shapes.push(Shape::Text { at: [tx, axis_y + 12.0], text: label, px: 8.5, bold: false, color: INK, align: Align::Center });
        tick += step;
    }
    shapes.push(Shape::Text {
        at: [(LABELS + PLOT_END) / 2.0, axis_y + 24.0],
        text: format!("EFO occupation (gross, electrons; at most {})", channel.full),
        px: 9.5,
        bold: false,
        color: INK,
        align: Align::Center,
    });
    axis_y + 28.0
}

fn signed(value: f64) -> String {
    let rounded = value.round();
    let text = if (value - rounded).abs() < 1e-6 { format!("{}", rounded.abs()) } else { format!("{:.2}", value.abs()) };
    if value > 0.0 {
        format!("+{text}")
    } else if value < 0.0 {
        format!("\u{2212}{text}")
    } else {
        text
    }
}

impl crate::app::App {
    /// "EOS occupation diagram" (or GEOS) in the APOST-3D window, when the
    /// results have the analysis: the diagram, its dots' meanings on hover,
    /// a click on one draws that EFO, and saving it as PNG or SVG.
    pub(crate) fn show_occupation_diagram(&mut self, ui: &mut egui::Ui) {
        let Some(active) = self.active_structure else { return };
        let structure = &self.structures[active];
        let Some(Ok(results)) = structure.apost.results.as_ref().map(|a| a.results.as_ref()) else { return };
        let Some(analysis) = ["eos", "geos"].into_iter().find(|a| !results.efo_channels(a).is_empty()) else { return };
        let Some(diagram) = occupation_diagram(results, analysis, &structure.molecule.atomic_numbers) else { return };
        let job = results.run.as_ref().and_then(|r| r.job_name.clone()).unwrap_or_else(|| "results".to_string());
        let what = analysis.to_uppercase();
        let mut draw = None;
        egui::CollapsingHeader::new(format!("{what} occupation diagram")).id_salt("apost_occupation_diagram").show(ui, |ui| {
            let width = ui.available_width().min(560.0);
            let k = width / diagram.drawing.width;
            let (rect, response) = ui.allocate_exact_size(egui::vec2(width, diagram.drawing.height * k), egui::Sense::click());
            paint(ui.painter_at(rect), rect.min, k, &diagram.drawing);
            let hovered = response.hover_pos().and_then(|p| {
                diagram.dots.iter().filter(|d| (egui::pos2(rect.min.x + d.center[0] * k, rect.min.y + d.center[1] * k) - p).length() <= (d.radius + 3.0) * k).min_by(|a, b| {
                    let da = (egui::pos2(rect.min.x + a.center[0] * k, rect.min.y + a.center[1] * k) - p).length();
                    let db = (egui::pos2(rect.min.x + b.center[0] * k, rect.min.y + b.center[1] * k) - p).length();
                    da.total_cmp(&db)
                })
            });
            if let Some(dot) = hovered {
                response.clone().on_hover_text_at_pointer(&dot.text);
                if response.clicked() {
                    draw = dot.orbital;
                }
            }
            ui.horizontal(|ui| {
                if ui.button("Save as PNG...").on_hover_text("At 600 DPI, on white").clicked()
                    && let Some(path) = rfd::FileDialog::new().add_filter("PNG image", &["png"]).set_file_name(format!("{job}-{what}-occupations.png")).save_file()
                {
                    let (w, h, pixels) = diagram.drawing.rasterize(600.0 / 72.0, Some([255, 255, 255]));
                    match crate::app::App::write_png(&path, &pixels, w, h, Some(600), None) {
                        Ok(()) => self.show_status(format!("Saved {}", crate::util::file_display_name(&path))),
                        Err(err) => self.show_warning(format!("Could not save the diagram: {err}")),
                    }
                }
                if ui.button("Save as SVG...").on_hover_text("A vector drawing, to edit in Inkscape or Illustrator").clicked()
                    && let Some(path) = rfd::FileDialog::new().add_filter("SVG drawing", &["svg"]).set_file_name(format!("{job}-{what}-occupations.svg")).save_file()
                {
                    match std::fs::write(&path, diagram.drawing.to_svg()) {
                        Ok(()) => self.show_status(format!("Saved {}", crate::util::file_display_name(&path))),
                        Err(err) => self.show_warning(format!("Could not save the diagram: {err}")),
                    }
                }
            });
        });
        if let Some((beta, orbital)) = draw {
            self.draw_set_orbital(analysis, beta, orbital);
        }
    }

    /// The occupation diagram of the active structure's results, as a PNG
    /// at `scale` pixels per point — for tests and the guide.
    pub fn occupation_diagram_image(&self, scale: f32) -> Option<(u32, u32, Vec<u8>)> {
        let structure = self.structures.get(self.active_structure?)?;
        let results = structure.apost.results.as_ref()?.results.as_ref().ok()?;
        let analysis = ["eos", "geos"].into_iter().find(|a| !results.efo_channels(a).is_empty())?;
        Some(occupation_diagram(results, analysis, &structure.molecule.atomic_numbers)?.drawing.rasterize(scale, Some([255, 255, 255])))
    }

    /// The diagram's SVG — for tests.
    pub fn occupation_diagram_svg(&self) -> Option<String> {
        let structure = self.structures.get(self.active_structure?)?;
        let results = structure.apost.results.as_ref()?.results.as_ref().ok()?;
        let analysis = ["eos", "geos"].into_iter().find(|a| !results.efo_channels(a).is_empty())?;
        Some(occupation_diagram(results, analysis, &structure.molecule.atomic_numbers)?.drawing.to_svg())
    }
}

/// Draws `drawing` with egui, its point (0, 0) at `origin`, `k` screen
/// points per drawing point, on a white card.
fn paint(painter: egui::Painter, origin: egui::Pos2, k: f32, drawing: &Drawing) {
    let at = |p: [f32; 2]| egui::pos2(origin.x + p[0] * k, origin.y + p[1] * k);
    let color = |c: [u8; 3]| egui::Color32::from_rgb(c[0], c[1], c[2]);
    painter.rect_filled(egui::Rect::from_min_size(origin, egui::vec2(drawing.width * k, drawing.height * k)), 4.0, egui::Color32::WHITE);
    for shape in &drawing.shapes {
        match shape {
            Shape::Line { a, b, width, color: c, dashed } => {
                let stroke = egui::Stroke::new(width * k, color(*c));
                if *dashed {
                    painter.extend(egui::Shape::dashed_line(&[at(*a), at(*b)], stroke, 3.0 * k, 3.0 * k));
                } else {
                    painter.line_segment([at(*a), at(*b)], stroke);
                }
            }
            Shape::Circle { center, radius, fill, stroke } => {
                if let Some(f) = fill {
                    painter.circle_filled(at(*center), radius * k, color(*f));
                }
                if let Some((c, w)) = stroke {
                    painter.circle_stroke(at(*center), radius * k, egui::Stroke::new(w * k, color(*c)));
                }
            }
            Shape::Rect { min, max, fill, alpha } => {
                painter.rect_filled(egui::Rect::from_min_max(at(*min), at(*max)), 0.0, egui::Color32::from_rgba_unmultiplied(fill[0], fill[1], fill[2], (alpha * 255.0) as u8));
            }
            Shape::Text { at: p, text, px, bold: _, color: c, align } => {
                let anchor = match align {
                    Align::Left => egui::Align2::LEFT_BOTTOM,
                    Align::Center => egui::Align2::CENTER_BOTTOM,
                    Align::Right => egui::Align2::RIGHT_BOTTOM,
                };
                // The baseline is a little above the text's bottom.
                let mut q = at(*p);
                q.y += 0.22 * px * k;
                painter.text(q, anchor, text, egui::FontId::proportional(px * k), color(*c));
            }
        }
    }
}
