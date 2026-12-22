//! "Change from:" in the APOST-3D window: the values shown as their change
//! from another open calculation of the same molecule (`change.rs`), and
//! the table with both calculations' values.
//!
//! Area: APOST-3D (see `areas.rs`).

use apost3dview_render::format_signed;
use egui::{Color32, RichText, Sense};

use crate::app::App;

/// Notes that need attention, as the window's banners.
const NOTICE: Color32 = Color32::from_rgb(200, 130, 20);

impl App {
    /// The row to choose the other calculation, how the two match, and the
    /// change in density. Only when another open structure has APOST-3D
    /// results and the same atoms.
    pub(crate) fn show_change_from_row(&mut self, ui: &mut egui::Ui) {
        let Some(active) = self.active_structure else { return };
        let candidates = self.change_candidates(active);
        let Some(view) = self.structures[active].apost.results.as_ref().and_then(|a| a.view.as_ref()) else { return };
        let from = view.change_from;
        if candidates.is_empty() && from.is_none() {
            return;
        }
        let name = |uid: Option<u64>| match uid {
            None => "None".to_string(),
            Some(uid) => candidates.iter().find(|(u, _)| *u == uid).map_or_else(|| "(closed)".to_string(), |(_, n)| n.clone()),
        };
        let mut chosen = from;
        ui.horizontal(|ui| {
            ui.label("Change from:");
            egui::ComboBox::from_id_salt("results_change_from")
                .width(210.0)
                .selected_text(name(from))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, None, "None").on_hover_text("The values of this calculation");
                    for (uid, label) in &candidates {
                        ui.selectable_value(&mut chosen, Some(*uid), label);
                    }
                })
                .response
                .on_hover_text("Every value of this calculation minus the same value of another open one: an oxidized or reduced form, an excited state, another structure of the same molecule");
        });
        if chosen != from {
            self.set_change_from(active, chosen);
        }
        let Some(uid) = chosen else { return };
        let Some(change) = self.structures[active].apost.results.as_ref().and_then(|a| a.change.as_ref()) else { return };
        match &change.result {
            Err(reason) => {
                ui.label(RichText::new(reason).small().color(NOTICE));
                return;
            }
            Ok(_) => {
                ui.label(RichText::new(format!("{}. Values here minus those of {}.", change.summary, change.reference_label)).small().weak());
                for warning in &change.warnings {
                    ui.label(RichText::new(warning).small().color(NOTICE));
                }
            }
        }
        if self.density_change_candidates(active).iter().any(|(u, _)| *u == uid) {
            if ui.button("Draw the change in density").on_hover_text("This density minus the other, as a surface: electrons gained in the positive color, lost in the negative one. Its settings are in the Surfaces window").clicked() {
                self.draw_density_change(active, uid);
            }
        } else {
            ui.label(RichText::new("The change in density needs both calculations at the same geometry.").small().weak());
        }
    }
}

/// A number as the tables print it, "n/a" when the file has none.
fn number(value: Option<f64>, decimals: usize, signed: bool) -> String {
    value.map_or_else(|| "n/a".to_string(), |v| if signed { format_signed(v, decimals) } else { format!("{v:.decimals$}") })
}

/// One row of the table of a change: a name, the other calculation's value,
/// this one's, and the change.
pub(super) struct ChangeRow {
    pub(super) name: String,
    pub(super) reference: Option<f64>,
    pub(super) change: Option<f64>,
}

impl ChangeRow {
    fn this(&self) -> Option<f64> {
        Some(self.reference? + self.change?)
    }
}

/// The rows as tab-separated text with a header, for a spreadsheet.
pub(super) fn change_text(rows: &[ChangeRow], reference: &str, this: &str) -> String {
    let cell = |v: Option<f64>| v.map(|x| x.to_string()).unwrap_or_default();
    let mut text = format!("\t{reference}\t{this}\tChange\n");
    for row in rows {
        text += &format!("{}\t{}\t{}\t{}\n", row.name, cell(row.reference), cell(row.this()), cell(row.change));
    }
    text
}

/// The table: a header with both calculations' names, one row per atom,
/// fragment or pair, the change's color in front. Returns the row clicked.
pub(super) fn change_table(ui: &mut egui::Ui, id: &str, rows: &[ChangeRow], [reference, this]: [&str; 2], decimals: usize, signed: bool, color: impl Fn(f64) -> Option<Color32>) -> Option<usize> {
    const NAME: f32 = 96.0;
    const NUMBER: f32 = 74.0;
    let height = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
    let mut clicked = None;
    let cell = |ui: &mut egui::Ui, width: f32, text: RichText| {
        ui.allocate_ui_with_layout(egui::vec2(width, height), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.set_width(width);
            ui.add(egui::Label::new(text).truncate())
        })
        .inner
    };
    ui.horizontal(|ui| {
        ui.allocate_exact_size(egui::vec2(12.0, height), Sense::hover());
        ui.allocate_exact_size(egui::vec2(NAME, height), Sense::hover());
        cell(ui, NUMBER, RichText::new(reference).small().weak()).on_hover_text(reference);
        cell(ui, NUMBER, RichText::new(this).small().weak()).on_hover_text(this);
        cell(ui, NUMBER, RichText::new("Change").small().strong());
    });
    egui::ScrollArea::vertical().id_salt(id).max_height(220.0).show_rows(ui, height, rows.len(), |ui, range| {
        for i in range {
            let row = &rows[i];
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
                if let Some(color) = row.change.and_then(&color) {
                    ui.painter().rect_filled(rect, 2.0, color);
                }
                if ui.add_sized([NAME, height], egui::Label::new(&row.name).truncate().sense(Sense::click())).clicked() {
                    clicked = Some(i);
                }
                cell(ui, NUMBER, RichText::new(number(row.reference, decimals, signed)).monospace());
                cell(ui, NUMBER, RichText::new(number(row.this(), decimals, signed)).monospace());
                cell(ui, NUMBER, RichText::new(number(row.change, decimals, true)).monospace().strong());
            });
        }
    });
    clicked
}
