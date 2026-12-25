//! The APOST-3D window's results sections: what to show on the molecule
//! (M3-M5) and the values themselves, as a table, or for a pair quantity
//! a heat map and the strongest pairs.
//!
//! Area: APOST-3D (see `areas.rs`).

use apost3dview_core::{ApostResults, IndexEntry, MatrixObject, Molecule, Quantity};
use apost3dview_render::{format_signed, ColorScale};
use egui::{Color32, RichText, Sense};

use crate::app::App;
use crate::names::{atom_name, fragment_name};
use super::apost_change::{change_table, change_text, ChangeRow};
use crate::util::rgb_to_color32;
use crate::results_view::{build_scene, display_unit, enpart_term, enpart_term_name, is_energy, scaled_quantity, reversed_colors, EnergyUnit, focus_target, pair_target, values_target, PairDisplay, PairStyle, ChosenPair, strongest_unchosen_pairs, choice_label, grouped_entries, is_secondary, matrix_meanings, range_key, shows_diagonal, shown_entry, ResultsView, Shown, FOCUS_COLOR};

/// A quantity's name in the Show menu: "Atomic charges (TFVC)" for a
/// change too, since "Change from:" is right above it and the legend says
/// it in full.
fn menu_label(label: &str) -> String {
    label.strip_prefix("Change in ").map_or_else(|| label.to_string(), crate::util::capitalize)
}

fn shown_label(results: &ApostResults, view: &ResultsView) -> String {
    match &view.shown {
        Shown::Nothing => "Nothing".to_string(),
        Shown::Fragments => "Fragments".to_string(),
        Shown::Quantity(id) => match results.entry(id) {
            Some(entry) => choice_label(results, entry, shows_diagonal(results, view)),
            None => id.clone(),
        },
    }
}

/// A matrix as tab-separated text, with names, for a spreadsheet.
fn matrix_text(matrix: &MatrixObject, names: &[String]) -> String {
    let mut text = format!("\t{}\n", names.join("\t"));
    for (i, row) in matrix.values.iter().enumerate() {
        let cells: Vec<String> = row.iter().map(|v| v.map(|x| format!("{x}")).unwrap_or_default()).collect();
        text.push_str(&format!("{}\t{}\n", names[i], cells.join("\t")));
    }
    text
}

impl App {
    /// "On the molecule": the one choice of what to draw, and how.
    pub(crate) fn show_results_controls(&mut self, ui: &mut egui::Ui) {
        let Some(active) = self.active_structure else { return };
        self.show_change_from_row(ui);
        let list_other = &mut self.apost.list_other_values;
        let structure = &mut self.structures[active];
        let molecule = structure.molecule.clone();
        let selected = structure.selected_atoms.clone();
        let Some(attachment) = structure.apost.results.as_mut() else { return };
        let Some((results, view, _)) = attachment.shown_parts() else { return };
        if results.molecule.is_none() {
            return;
        }

        ui.horizontal(|ui| {
            ui.label("Show");
            egui::ComboBox::from_id_salt("results_shown").width(250.0).selected_text(menu_label(&shown_label(results, view))).show_ui(ui, |ui| {
                ui.selectable_value(&mut view.shown, Shown::Nothing, "Nothing");
                if !results.fragments().is_empty() {
                    ui.selectable_value(&mut view.shown, Shown::Fragments, "Fragments");
                }
                for (group, choices) in grouped_entries(results, *list_other) {
                    ui.separator();
                    ui.label(RichText::new(group).small().weak());
                    for choice in choices {
                        let value = Shown::Quantity(choice.entry.id.clone());
                        let selected = view.shown == value && shows_diagonal(results, view) == choice.diagonal;
                        if ui.selectable_label(selected, menu_label(&choice.label)).clicked() {
                            view.shown = value;
                            view.diagonal = choice.diagonal;
                            view.focus = 0;
                        }
                    }
                }
                if results.index.iter().any(|e| e.is_comparison() || is_secondary(e)) {
                    ui.separator();
                    ui.checkbox(list_other, "Also list other values").on_hover_text(
                        "Mulliken values printed for comparison, electron populations and counts, valences, overlap populations",
                    );
                }
            });
            ui.checkbox(&mut view.visible, "").on_hover_text("Show or hide on the molecule, keeping the choice");
        });

        // IQA: the term shown, between the same atoms or fragments.
        if let Some((term, on_fragments)) = shown_entry(results, view).and_then(|e| enpart_term(&e.id)).map(|(t, f)| (t.to_string(), f)) {
            let level = if on_fragments { "fragments" } else { "atoms" };
            let terms: Vec<String> = results.enpart().map(|e| e.terms).unwrap_or_default().into_iter().filter(|t| results.entry(&format!("enpart.{t}.{level}")).is_some()).collect();
            ui.horizontal(|ui| {
                ui.label("Term");
                egui::ComboBox::from_id_salt("results_iqa_term").width(250.0).selected_text(enpart_term_name(&term)).show_ui(ui, |ui| {
                    for t in &terms {
                        if ui.selectable_label(*t == term, enpart_term_name(t)).clicked() {
                            view.shown = Shown::Quantity(format!("enpart.{t}.{level}"));
                        }
                    }
                });
            });
        }

        let entry = shown_entry(results, view).cloned();
        if let Some(entry) = &entry {
            if let Some(on_fragments) = pair_target(results, view) {
                ui.horizontal(|ui| {
                    ui.label("Pairs:");
                    ui.selectable_value(&mut view.pairs, PairDisplay::Focus, "Seen from one")
                        .on_hover_text("The values of one atom or fragment with all the others, on their halos or envelopes");
                    ui.selectable_value(&mut view.pairs, PairDisplay::Chosen, "Chosen pairs")
                        .on_hover_text("Only the pairs you choose, drawn between the two atoms or fragments, with their values beside them");
                });
                if view.pairs == PairDisplay::Chosen {
                    show_chosen_pairs(ui, results, &molecule, &selected, entry, view, on_fragments);
                }
            }
            if let Some(on_fragments) = values_target(results, view) {
                let what = if on_fragments { "fragments" } else { "atoms" };
                ui.horizontal(|ui| {
                    ui.label("Values on:");
                    ui.selectable_value(&mut view.values_on_chosen, false, format!("All {what}")).on_hover_text(format!("A value on every one of the {what}"));
                    ui.selectable_value(&mut view.values_on_chosen, true, format!("Chosen {what}")).on_hover_text(format!("Values only on the {what} you choose, colored on their own scale"));
                });
                if view.values_on_chosen {
                    show_chosen_items(ui, results, &molecule, &selected, view, on_fragments, false);
                }
            }
            if let Some(on_fragments) = focus_target(results, view) {
                let count = if on_fragments { results.fragments().len() } else { molecule.atomic_numbers.len() };
                let name = |i: usize| if on_fragments { fragment_name(&results.fragments()[i], &molecule.atomic_numbers) } else { atom_name(&molecule.atomic_numbers, i) };
                view.focus = view.focus.min(count.saturating_sub(1));
                ui.horizontal(|ui| {
                    ui.label("Seen from");
                    egui::ComboBox::from_id_salt("results_focus").selected_text(name(view.focus)).show_ui(ui, |ui| {
                        for i in 0..count {
                            ui.selectable_value(&mut view.focus, i, name(i));
                        }
                    });
                });
                let what = if on_fragments { "a fragment" } else { "an atom" };
                ui.label(RichText::new(format!("Click {what} in the view to see it from there.")).small().weak());
                let what = if on_fragments { "fragments" } else { "atoms" };
                ui.horizontal(|ui| {
                    ui.label("Numbers on:");
                    ui.selectable_value(&mut view.values_on_chosen, false, format!("All {what}")).on_hover_text(format!("A number on every one of the {what}"));
                    ui.selectable_value(&mut view.values_on_chosen, true, format!("Chosen {what}"))
                        .on_hover_text(format!("Numbers only on the {what} you choose (for example one of two rings alike by symmetry); the colors stay on all"));
                });
                if view.values_on_chosen {
                    show_chosen_items(ui, results, &molecule, &selected, view, on_fragments, true);
                }
            }

            if is_energy(entry) {
                energy_unit_selector(ui, &mut view.energy_unit);
            }

            // Color range: automatic, or fixed for this quantity everywhere
            // (kept in the file's unit, shown in the chosen one).
            let (factor, _) = display_unit(entry, view);
            let automatic = build_scene(results, &molecule, &ResultsView { ..view.clone() }, &Default::default()).legend.map(|l| l.scale);
            let key = range_key(entry, shows_diagonal(results, view));
            let mut fixed = self.apost.color_ranges.get(&key).map(|s| s.scaled(factor));
            ui.horizontal(|ui| {
                ui.label("Colors");
                if ui.selectable_label(fixed.is_none(), "Automatic").clicked() {
                    fixed = None;
                }
                if ui.selectable_label(fixed.is_some(), "Fixed").on_hover_text("Keep this range for this quantity in every structure, so figures compare").clicked() && fixed.is_none() {
                    fixed = automatic;
                }
                match &mut fixed {
                    Some(ColorScale::Diverging { max_abs, .. }) => {
                        ui.label("\u{b1}");
                        ui.add(egui::DragValue::new(max_abs).speed(0.005).range(1e-4..=1e4).max_decimals(4));
                    }
                    Some(ColorScale::Sequential { min, max }) => {
                        ui.add(egui::DragValue::new(min).speed(0.005).max_decimals(4));
                        ui.label("to");
                        ui.add(egui::DragValue::new(max).speed(0.005).max_decimals(4));
                    }
                    None => {}
                }
            });
            if matches!(automatic, Some(ColorScale::Diverging { .. })) {
                ui.horizontal(|ui| {
                    ui.checkbox(&mut view.log_scale, "Logarithmic colors")
                        .on_hover_text("Colors follow the order of magnitude, so small values (weak interactions) keep their sign's color next to large ones");
                    ui.checkbox(&mut view.reverse_colors, "Reverse colors").on_hover_text(
                        "Swap red and blue. By default energies are blue when attractive (negative) and red when repulsive, other signed values red when negative and blue when positive",
                    );
                });
            }
            for note in build_scene(results, &molecule, view, &self.apost.color_ranges).notes {
                ui.label(RichText::new(note).small().weak());
            }
            match fixed {
                Some(scale) => {
                    self.apost.color_ranges.insert(key, scale.scaled(1.0 / factor));
                }
                None => {
                    self.apost.color_ranges.remove(&key);
                }
            }

            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut view.labels, "Values on the molecule");
                if view.labels {
                    ui.checkbox(&mut view.names, "with names")
                        .on_hover_text("Each value's atom or fragment named above it; for atoms, as the Molecule window's Labels setting names them");
                    ui.checkbox(&mut view.values_beside, "beside them")
                        .on_hover_text("Each value next to its atom or fragment, clear of atoms, bonds, halos and envelopes, instead of on it, joined to it by a thin line. Drag a value to move it; its line follows");
                    if view.values_beside
                        && !view.moved_values.is_empty()
                        && ui.button("Put the values back").on_hover_text("The values you dragged go back to the places the program chose").clicked()
                    {
                        view.moved_values.clear();
                    }
                }
                if view.labels {
                    let mut auto = view.decimals.is_none();
                    ui.label("decimals");
                    if ui.selectable_label(auto, "auto").clicked() {
                        auto = !auto;
                        view.decimals = if auto { None } else { Some(2) };
                    }
                    if let Some(d) = &mut view.decimals {
                        ui.add(egui::DragValue::new(d).range(0..=6));
                    }
                }
            });
            if view.labels {
                ui.add(egui::Slider::new(&mut view.label_size, 12.0..=48.0).text("label size"));
            }
            ui.add(egui::Slider::new(&mut view.legend_size, 0.5..=3.0).text("legend size"))
                .on_hover_text("The legend in the view and in exported images; larger for a figure printed small");
        }

        if results.entry("bond_orders.atoms.matrix").is_some() {
            ui.checkbox(&mut view.bond_thickness, "Bond thickness from bond orders")
                .on_hover_text("Bonds drawn thicker for larger bond orders; off: all bonds equal, usually nicer for figures");
        }
    }

    /// The values of the shown quantity: a table, or for a pair quantity
    /// a heat map (small systems) and the strongest pairs.
    pub(crate) fn show_results_values(&mut self, ui: &mut egui::Ui) {
        let Some(active) = self.active_structure else { return };
        let structure = &mut self.structures[active];
        let molecule = structure.molecule.clone();
        let this_name = structure.label.clone();
        let Some(attachment) = structure.apost.results.as_mut() else { return };
        // Whether the quantity itself has a sign (its change always does).
        let own_values_signed = attachment.view.as_ref().and_then(|v| shown_entry(attachment.results.as_ref().ok()?, v)).is_none_or(|e| e.signed.unwrap_or(false));
        let Some((results, view, change)) = attachment.shown_parts() else { return };
        let Some(entry) = shown_entry(results, view).cloned() else { return };
        let Ok(quantity) = results.quantity(&entry) else { return };
        let (factor, unit) = display_unit(&entry, view);
        let quantity = scaled_quantity(quantity, factor);
        // For a change: the other calculation's values, and both names. A
        // signed quantity (a charge) keeps its signs in the table.
        let change = change.and_then(|(c, reference_name)| Some((scaled_quantity(c.reference.quantity(&entry).ok()?, factor), reference_name.to_string())));
        let own_signed = change.is_some() && own_values_signed;
        let on_fragments = entry.kind.on_fragments();
        let names: Vec<String> = if on_fragments {
            results.fragments().iter().map(|f| fragment_name(f, &molecule.atomic_numbers)).collect()
        } else {
            (0..molecule.atomic_numbers.len()).map(|a| atom_name(&molecule.atomic_numbers, a)).collect()
        };
        let decimals = if unit.is_some() { view.energy_unit.decimals() } else { entry.decimals.unwrap_or(6).min(6) };
        let scene = build_scene(results, &molecule, view, &self.apost.color_ranges);
        let scale = scene.legend.as_ref().map(|l| l.scale);

        egui::CollapsingHeader::new(RichText::new(&entry.title).strong()).id_salt("results_values").default_open(true).show(ui, |ui| match &quantity {
            Quantity::Scalar(_) | Quantity::Table(_) => {}
            Quantity::Vector(values) if change.is_some() => {
                let Some((Quantity::Vector(before), reference)) = &change else { return };
                let rows: Vec<ChangeRow> = names.iter().enumerate().map(|(i, name)| ChangeRow { name: name.clone(), reference: before[i], change: values[i] }).collect();
                if ui.button("Copy").on_hover_text("Both calculations' values and the change, as tab-separated text, for a spreadsheet").clicked() {
                    ui.ctx().copy_text(change_text(&rows, reference, &this_name));
                }
                change_table(ui, "results_change", &rows, [reference, &this_name], decimals, own_signed, |v| scale.map(|s| rgb_to_color32(s.color(v))));
            }
            Quantity::Vector(values) => {
                if ui.button("Copy").on_hover_text("As tab-separated text, for a spreadsheet").clicked() {
                    let text: String = names.iter().zip(values).map(|(n, v)| format!("{n}\t{}\n", v.map(|x| x.to_string()).unwrap_or_default())).collect();
                    ui.ctx().copy_text(text);
                }
                let signed = matches!(scale, Some(ColorScale::Diverging { .. }));
                let row_height = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
                egui::ScrollArea::vertical().id_salt("results_vector").max_height(220.0).show_rows(ui, row_height, values.len(), |ui, rows| {
                    for i in rows {
                        ui.horizontal(|ui| {
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
                            if let (Some(scale), Some(v)) = (scale, values[i]) {
                                ui.painter().rect_filled(rect, 2.0, rgb_to_color32(scale.color(v)));
                            }
                            ui.add_sized([110.0, row_height], egui::Label::new(&names[i]).truncate());
                            let text = values[i].map(|v| if signed { format_signed(v, decimals) } else { format!("{v:.decimals$}") }).unwrap_or_else(|| "n/a".into());
                            ui.label(RichText::new(text).monospace());
                        });
                    }
                });
            }
            Quantity::Matrix(matrix) => {
                let meanings = matrix_meanings(&entry, matrix);
                if let (Some(d), Some(o)) = &meanings {
                    ui.label(RichText::new(format!("Diagonal: {d}. Off-diagonal: {o}.")).small().weak());
                }
                if let (Some(total), Some(rule)) = (matrix.total, &matrix.total_rule) {
                    let unit = unit.map(|u| format!(" {u}")).unwrap_or_default();
                    ui.label(format!("Total {total:.decimals$}{unit} ({rule})"));
                }
                if ui.button("Copy matrix").on_hover_text("As tab-separated text, for a spreadsheet").clicked() {
                    ui.ctx().copy_text(matrix_text(matrix, &names));
                }
                let signed = matches!(scale, Some(ColorScale::Diverging { .. }));
                let diverging = signed.then(|| (view.log_scale, reversed_colors(&entry, view)));
                if let Some(focus) = heat_map(ui, matrix, &meanings, &names, view.focus, diverging) {
                    view.focus = focus;
                }
                if let Some((Quantity::Matrix(before), reference)) = &change {
                    // Every pair, the largest change first.
                    let n = names.len();
                    let mut pairs: Vec<(usize, usize)> = (0..n).flat_map(|i| ((i + 1)..n).map(move |j| (i, j))).filter(|&(i, j)| matrix.get(i, j).is_some()).collect();
                    pairs.sort_by(|&(a, b), &(c, d)| matrix.get(c, d).unwrap_or(0.0).abs().total_cmp(&matrix.get(a, b).unwrap_or(0.0).abs()));
                    let rows: Vec<ChangeRow> = pairs.iter().map(|&(i, j)| ChangeRow { name: format!("{} - {}", names[i], names[j]), reference: before.get(i, j), change: matrix.get(i, j) }).collect();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Largest changes").small().weak());
                        if ui.button("Copy pairs").on_hover_text("Both calculations' values and the change of every pair, as tab-separated text").clicked() {
                            ui.ctx().copy_text(change_text(&rows, reference, &this_name));
                        }
                    });
                    if let Some(row) = change_table(ui, "results_change_pairs", &rows, [reference, &this_name], decimals, own_signed, |v| scale.map(|s| rgb_to_color32(s.color(v)))) {
                        view.focus = pairs[row].0;
                    }
                } else if let Some(focus) = strongest_pairs(ui, matrix, &names, decimals) {
                    view.focus = focus;
                }
            }
        });
    }

    /// The values of every atom-pair quantity for the two selected atoms.
    pub(crate) fn show_selected_pair(&self, ui: &mut egui::Ui) {
        let Some(structure) = self.active_structure.and_then(|i| self.structures.get(i)) else { return };
        let [a, b] = structure.selected_atoms[..] else { return };
        let values = self.pair_values(a, b);
        if values.is_empty() {
            return;
        }
        let pair = format!("{} - {}", atom_name(&structure.molecule.atomic_numbers, a), atom_name(&structure.molecule.atomic_numbers, b));
        // The IQA terms of the pair apart, as a decomposition of its
        // interaction energy.
        let (mut iqa, other): (Vec<_>, Vec<_>) = values.into_iter().partition(|(entry, _)| enpart_term(&entry.id).is_some());
        // Total first, then its parts, as the term selector lists them.
        let order = |id: &str| enpart_term(id).and_then(|(t, _)| apost3dview_core::ENPART_TERMS.iter().position(|x| *x == t)).unwrap_or(usize::MAX);
        iqa.sort_by_key(|(entry, _)| order(&entry.id));
        let enpart = structure.apost.results.as_ref().and_then(|x| x.shown_results()).and_then(|r| r.enpart());
        let is_change = iqa.iter().chain(&other).any(|(e, _)| e.change);
        let energy_unit = structure.apost.results.as_ref().and_then(|x| x.view.as_ref()).map(|v| v.energy_unit).unwrap_or_default();
        let (factor, d) = (energy_unit.factor(), energy_unit.decimals());
        egui::CollapsingHeader::new(RichText::new(format!("Selected pair {pair}")).strong()).id_salt("results_pair").default_open(true).show(ui, |ui| {
            egui::Grid::new("results_pair_grid").num_columns(2).spacing([12.0, 3.0]).show(ui, |ui| {
                for (entry, value) in &other {
                    ui.label(&entry.title);
                    let d = entry.decimals.unwrap_or(6).min(6);
                    ui.label(RichText::new(if is_change { format_signed(*value, d) } else { format!("{value:.d$}") }).monospace());
                    ui.end_row();
                }
            });
            if !iqa.is_empty() {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("{} (IQA), {}", if is_change { "Change in inter-atomic interaction energy" } else { "Inter-atomic interaction energy" }, energy_unit.name())).small().weak());
                egui::Grid::new("results_pair_iqa").num_columns(2).spacing([12.0, 3.0]).striped(true).show(ui, |ui| {
                    for (entry, value) in &iqa {
                        let Some((term, _)) = enpart_term(&entry.id) else { continue };
                        if term == "kinetic" {
                            continue;
                        }
                        ui.label(enpart_term_name(term));
                        ui.label(RichText::new(format_signed(*value * factor, d)).monospace());
                        ui.end_row();
                    }
                });
                if enpart.is_some_and(|e| e.is_multipolar(a, b)) {
                    ui.label(RichText::new("This pair's exchange-correlation comes from the multipolar expansion (approximate).").small().weak());
                }
            }
        });
    }
}

/// A heat map of the matrix (up to 40 x 40): off-diagonal cells shaded by
/// magnitude, the diagonal (a different quantity) in gray, the focused row
/// outlined. Hovering shows the value; clicking a cell focuses on its row.
/// The matrix as colored cells, the focus's row outlined. A signed
/// quantity uses the diverging scale (`diverging`: log and reversed, as
/// on the molecule), others
/// the magnitude.
fn heat_map(
    ui: &mut egui::Ui,
    matrix: &MatrixObject,
    meanings: &(Option<String>, Option<String>),
    names: &[String],
    focus: usize,
    diverging: Option<(bool, bool)>,
) -> Option<usize> {
    let n = matrix.values.len();
    if n == 0 || n > 40 {
        return None;
    }
    let max = (0..n).flat_map(|i| (0..n).filter(move |j| *j != i).map(move |j| (i, j))).filter_map(|(i, j)| matrix.get(i, j)).fold(0.0f64, |m, v| m.max(v.abs()));
    let cell = (300.0 / n as f32).clamp(6.0, 26.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(cell * n as f32, cell * n as f32), Sense::click());
    let painter = ui.painter_at(rect);
    for i in 0..n {
        for j in 0..n {
            let r = egui::Rect::from_min_size(rect.min + egui::vec2(j as f32 * cell, i as f32 * cell), egui::vec2(cell, cell)).shrink(0.5);
            let color = if i == j {
                Color32::from_gray(150)
            } else {
                let v = matrix.get(i, j).unwrap_or(0.0);
                if let Some((log, reversed)) = diverging {
                    rgb_to_color32(ColorScale::Diverging { max_abs: if max > 0.0 { max } else { 1.0 }, log, half: Default::default(), reversed }.color(v))
                } else {
                    rgb_to_color32(apost3dview_render::colormap::sequential(if max > 0.0 { (v.abs() / max) as f32 } else { 0.0 }))
                }
            };
            painter.rect_filled(r, 1.0, color);
        }
    }
    let focus_row = egui::Rect::from_min_size(rect.min + egui::vec2(0.0, focus as f32 * cell), egui::vec2(cell * n as f32, cell));
    painter.rect_stroke(focus_row, 1.0, egui::Stroke::new(2.0, rgb_to_color32(FOCUS_COLOR)), egui::StrokeKind::Inside);

    let cell_at = |pos: egui::Pos2| {
        let local = pos - rect.min;
        let (i, j) = ((local.y / cell) as usize, (local.x / cell) as usize);
        (i < n && j < n).then_some((i, j))
    };
    if let Some((i, j)) = response.hover_pos().and_then(cell_at) {
        let value = matrix.get(i, j).map(|v| format!("{v:.4}")).unwrap_or_else(|| "n/a".into());
        let meaning = if i == j { meanings.0.clone() } else { meanings.1.clone() }.unwrap_or_default();
        let pair = if i == j { names[i].clone() } else { format!("{} - {}", names[i], names[j]) };
        response.clone().on_hover_text(format!("{pair}: {value}\n{meaning}"));
    }
    if response.clicked() {
        return response.interact_pointer_pos().and_then(cell_at).map(|(i, _)| i);
    }
    None
}

/// The off-diagonal pairs, strongest first; clicking one focuses on it.
fn strongest_pairs(ui: &mut egui::Ui, matrix: &MatrixObject, names: &[String], decimals: usize) -> Option<usize> {
    let n = matrix.values.len();
    let mut pairs: Vec<(usize, usize, f64)> = (0..n).flat_map(|i| ((i + 1)..n).map(move |j| (i, j))).filter_map(|(i, j)| matrix.get(i, j).map(|v| (i, j, v))).collect();
    pairs.sort_by(|a, b| b.2.abs().total_cmp(&a.2.abs()));
    ui.label(RichText::new("Strongest pairs").small().weak());
    let mut clicked = None;
    let row_height = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
    egui::ScrollArea::vertical().id_salt("results_pairs").max_height(160.0).show_rows(ui, row_height, pairs.len(), |ui, rows| {
        for k in rows {
            let (i, j, v) = pairs[k];
            if ui.selectable_label(false, format!("{} - {}   {v:.decimals$}", names[i], names[j])).clicked() {
                clicked = Some(i);
            }
        }
    });
    clicked
}

/// au or kcal/mol, for the energies of the energy partitioning.
pub(crate) fn energy_unit_selector(ui: &mut egui::Ui, unit: &mut EnergyUnit) {
    ui.horizontal(|ui| {
        ui.label("Energies in");
        ui.selectable_value(unit, EnergyUnit::KcalPerMol, "kcal/mol");
        ui.selectable_value(unit, EnergyUnit::Hartree, "au");
    });
}

/// The chosen pairs of the shown pair quantity: how they are drawn, the
/// buttons that add pairs from the selection (one atom or fragment: its
/// strongest pairs; two: their pair), and the list, each with an ×.
/// The chosen atoms (or fragments) whose values are shown: added from the
/// selection, each removable, in the order added.
fn show_chosen_items(ui: &mut egui::Ui, results: &ApostResults, molecule: &Molecule, selected: &[usize], view: &mut ResultsView, on_fragments: bool, clicks_focus: bool) {
    let name = |i: usize| if on_fragments { results.fragments().get(i).map(|f| fragment_name(f, &molecule.atomic_numbers)).unwrap_or_default() } else { atom_name(&molecule.atomic_numbers, i) };
    // The selection, as atoms or as the fragments they are in, not yet chosen.
    let mut picked: Vec<usize> = Vec::new();
    for &atom in selected {
        let item = if on_fragments { results.fragments().iter().position(|f| f.atoms.contains(&(atom + 1))) } else { Some(atom) };
        if let Some(item) = item
            && !picked.contains(&item)
            && !view.chosen_items(on_fragments).contains(&item)
        {
            picked.push(item);
        }
    }
    let what = if on_fragments { "fragment" } else { "atom" };
    if picked.is_empty() {
        // Seen from one, a click sets the focus: a box selects.
        let how = if clicks_focus { "Alt/Option-drag a box" } else { "click, or Alt/Option-drag a box" };
        ui.label(RichText::new(format!("Select {what}s in the view ({how}), then add them here.")).small().weak());
    } else {
        let label = if picked.len() == 1 { format!("Add {}", name(picked[0])) } else { format!("Add the {} selected {what}s", picked.len()) };
        if ui.button(label).clicked() {
            view.chosen_items_mut(on_fragments).extend(picked);
        }
    }
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        for (k, &item) in view.chosen_items(on_fragments).iter().enumerate() {
            ui.label(name(item));
            if ui.small_button("\u{d7}").on_hover_text("Take it out").clicked() {
                remove = Some(k);
            }
        }
    });
    if let Some(k) = remove {
        view.chosen_items_mut(on_fragments).remove(k);
    }
    if !view.chosen_items(on_fragments).is_empty() && ui.small_button("Clear the chosen").clicked() {
        view.chosen_items_mut(on_fragments).clear();
    }
}

fn show_chosen_pairs(ui: &mut egui::Ui, results: &ApostResults, molecule: &Molecule, selected: &[usize], entry: &IndexEntry, view: &mut ResultsView, on_fragments: bool) {
    let Ok(Quantity::Matrix(m)) = results.quantity(entry) else { return };
    let (factor, _) = display_unit(entry, view);
    let m = crate::results_view::scaled_matrix(&m, factor);
    let decimals = if is_energy(entry) { view.energy_unit.decimals() } else { entry.decimals.unwrap_or(3).min(4) };
    let name = |i: usize| if on_fragments { results.fragments().get(i).map(|f| fragment_name(f, &molecule.atomic_numbers)).unwrap_or_default() } else { atom_name(&molecule.atomic_numbers, i) };
    let value_text = |v: f64| format_signed(v, decimals);
    ui.horizontal(|ui| {
        ui.label("Drawn as:");
        ui.selectable_value(&mut view.pair_style, PairStyle::Lines, "Lines")
            .on_hover_text("A bonded pair's bond in the pair's color, a thin line between the two otherwise");
        ui.selectable_value(&mut view.pair_style, PairStyle::Bridges, "Bridges").on_hover_text("A translucent bridge around both, in the pair's color");
    });
    // The selection, as atoms or as the fragments they are in.
    let mut picked: Vec<usize> = Vec::new();
    for &atom in selected {
        let item = if on_fragments { results.fragments().iter().position(|f| f.atoms.contains(&(atom + 1))) } else { Some(atom) };
        if let Some(item) = item
            && !picked.contains(&item)
        {
            picked.push(item);
        }
    }
    match picked.as_slice() {
        [one] => {
            let strongest = strongest_unchosen_pairs(&m, *one, view.chosen(on_fragments), 3);
            let button = ui.add_enabled(!strongest.is_empty(), egui::Button::new(format!("Add the strongest pairs of {}", name(*one))));
            if button.on_hover_text("Its three pairs of largest magnitude; add others by selecting two atoms").clicked() {
                view.chosen_mut(on_fragments).extend(strongest.iter().map(|&(j, _)| ChosenPair::new(*one, j)));
            }
        }
        [a, b] => {
            let already = view.chosen(on_fragments).iter().any(|p| p.is(*a, *b));
            let label = match m.get(*a, *b) {
                Some(v) => format!("Add pair {} - {} ({})", name(*a), name(*b), value_text(v)),
                None => format!("Add pair {} - {}", name(*a), name(*b)),
            };
            if ui.add_enabled(!already && m.get(*a, *b).is_some(), egui::Button::new(label)).clicked() {
                view.chosen_mut(on_fragments).push(ChosenPair::new(*a, *b));
            }
        }
        _ => {
            let what = if on_fragments { "an atom of a fragment" } else { "an atom" };
            ui.label(RichText::new(format!("Select {what} in the view to add its strongest pairs, or two to add their pair.")).small().weak());
        }
    }
    let mut remove = None;
    for (k, pair) in view.chosen(on_fragments).iter().enumerate() {
        ui.horizontal(|ui| {
            if ui.small_button("\u{d7}").on_hover_text("Take this pair away").clicked() {
                remove = Some(k);
            }
            let value = m.get(pair.a, pair.b).map(value_text).unwrap_or_default();
            ui.label(format!("{} - {}", name(pair.a), name(pair.b)));
            ui.label(RichText::new(value).monospace());
        });
    }
    if let Some(k) = remove {
        view.chosen_mut(on_fragments).remove(k);
    }
    if view.chosen(on_fragments).len() > 1 && ui.button("Remove all pairs").clicked() {
        view.chosen_mut(on_fragments).clear();
    }
    if !view.chosen(on_fragments).is_empty() {
        ui.label(RichText::new("Drag a value in the view to move it.").small().weak());
    }
}
