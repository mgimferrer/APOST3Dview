//! The library panel: the groups, rings, ligands and molecules of the
//! Build window's Add section as tiles with drawings, in a panel beside the
//! Build window, opened from a category (or by typing in Find) and closed by
//! a pick, Esc, or a press anywhere else. Not a window: nothing to move or
//! arrange. Recent picks come first; ligands and groups are in sections.
//! Pointing at a tile shows its card: the drawing large, its name, how it
//! binds.
//!
//! Area: Build (see `areas.rs`).

use apost3dview_build::{Depiction, LibraryEntry, Tab, GROUP_SECTIONS, LIGAND_SECTIONS, PI_SECTION};
use egui::{Align2, Color32, FontId, RichText, Sense, Stroke, StrokeKind, Vec2};

use crate::app::App;
use crate::build_add::Tool;
use crate::library_drawing::{paint, DrawingSize, CARD, TILE};
use crate::windows::build::BUILD_BLUE;
use crate::windows::build_add::tab_title;

/// A tile's size, and the smaller one of the Recent row.
const TILE_SIZE: Vec2 = Vec2::new(104.0, 92.0);
const SMALL_SIZE: Vec2 = Vec2::new(78.0, 70.0);
const SMALL: DrawingSize = DrawingSize { bond: 15.0, font: 9.0 };
/// The panel's width, when the view leaves room for it.
const PANEL_WIDTH: f32 = 716.0;
/// Section headings' color.
const HEADING: Color32 = Color32::from_rgb(143, 183, 214);

/// "neutral", "anionic, −1": a ligand's charge in its card.
fn charge_text(charge: i32) -> String {
    match charge {
        0 => "neutral".into(),
        -1 => "anionic, \u{2212}1".into(),
        -2 => "dianionic, \u{2212}2".into(),
        q if q < 0 => format!("anionic, \u{2212}{}", -q),
        q => format!("cationic, +{q}"),
    }
}

/// The label under a tile: a trailing minus as a superscript ("CN⁻").
fn shown_label(label: &str) -> String {
    match label.strip_suffix('-') {
        Some(stem) => format!("{stem}\u{207b}"),
        None => label.to_string(),
    }
}

/// What a click on a tile asks for.
enum TileClick {
    Pick(String),
    Delete(String),
}

impl App {
    /// The panel, beside the Build window, while a category is open or
    /// Find has text.
    pub(crate) fn show_library_panel(&mut self, ctx: &egui::Context, active: Option<usize>) {
        if !self.building() || !self.library_open() {
            self.build.add.panel_rect = None;
            return;
        }
        let Some(window) = self.build.add.window_rect else { return };
        // The view's area (before it is first drawn: the window's).
        let view = Some(self.last_viewport_rect).filter(|r| r.is_finite() && r.is_positive()).unwrap_or_else(|| ctx.content_rect());
        let room = window.left() - view.left() - 16.0;
        let width = PANEL_WIDTH.min(room).max(320.0);
        let left = (window.left() - 8.0 - width).max(view.left() + 8.0);
        // The whole height of the view: the panel is left of the window
        // column, so it covers none of the windows.
        let top = view.top() + 8.0;
        let height = (view.bottom() - top - 8.0).max(240.0);
        let entries = self.add_entries();
        let query = self.build.add.find.trim().to_lowercase();
        let tab = self.build.add.tab;
        let (title, shown): (String, Vec<LibraryEntry>) = if !query.is_empty() {
            ("Found".into(), entries.into_iter().filter(|e| e.matches(&query)).collect())
        } else {
            let tab = tab.unwrap_or(Tab::Groups);
            (tab_title(tab).into(), entries.into_iter().filter(|e| if tab == Tab::Mine { e.key.starts_with("mine:") } else { e.tab == tab }).collect())
        };
        let recent: Vec<LibraryEntry> = if query.is_empty() {
            let all = self.add_entries();
            self.build.add.recent.iter().filter_map(|k| all.iter().find(|e| &e.key == k).cloned()).collect()
        } else {
            Vec::new()
        };
        let picked = self.build.add.tool.clone();
        let mut click = None;
        let area = egui::Area::new(egui::Id::new("build_library_panel"))
            .order(egui::Order::Foreground)
            .fixed_pos(egui::pos2(left, top))
            .show(ctx, |ui| {
                egui::Frame::window(ui.style()).show(ui, |ui| {
                    let inner = width - 20.0;
                    ui.set_width(inner);
                    ui.set_height(height - 20.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&title).heading());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new("Esc closes").small().weak());
                        });
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().id_salt("build_library_scroll").auto_shrink([false, false]).max_height(height - 70.0).show(ui, |ui| {
                        ui.set_width(inner - 12.0);
                        if !recent.is_empty() {
                            ui.label(RichText::new("Recent").small().strong().color(HEADING));
                            ui.horizontal_wrapped(|ui| {
                                for e in &recent {
                                    if let Some(c) = self.library_tile(ui, e, true, picked == Tool::Entry(e.key.clone()), false) {
                                        click = Some(c);
                                    }
                                }
                            });
                            ui.add_space(6.0);
                        }
                        if shown.is_empty() {
                            let none = if query.is_empty() { "No groups of your own yet: select a group bonded to the rest by one bond and save it." } else { "Nothing found." };
                            ui.label(RichText::new(none).weak());
                        }
                        let deletable = query.is_empty() && tab == Some(Tab::Mine);
                        if let Some(c) = self.show_sections(ui, &shown, if query.is_empty() { tab } else { None }, &picked, deletable, inner - 12.0) {
                            click = Some(c);
                        }
                        if query.is_empty() && tab == Some(Tab::Mine) {
                            ui.add_space(8.0);
                            self.show_own_groups(ui, active, false);
                        }
                    });
                });
            });
        let rect = area.response.rect;
        self.build.add.panel_rect = Some(rect);
        match click {
            Some(TileClick::Pick(key)) => self.pick_entry(&key),
            Some(TileClick::Delete(key)) => self.delete_own_group(&key),
            None => {
                // A press anywhere but the panel and the Build window closes
                // it (the view ignores that press: see `viewport.rs`).
                let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
                if let Some(p) = pressed
                    && !rect.contains(p)
                    && !window.contains(p)
                {
                    self.close_library();
                }
            }
        }
    }

    /// The tiles in their sections, the sections side by side when they
    /// fit (a category without sections: one block).
    fn show_sections(&mut self, ui: &mut egui::Ui, shown: &[LibraryEntry], tab: Option<Tab>, picked: &Tool, deletable: bool, width: f32) -> Option<TileClick> {
        let order: Vec<&str> = match tab {
            Some(Tab::Ligands) => LIGAND_SECTIONS.iter().copied().chain([PI_SECTION]).collect(),
            Some(Tab::Groups) => GROUP_SECTIONS.to_vec(),
            _ => vec![""],
        };
        let mut blocks: Vec<(&str, Vec<&LibraryEntry>)> = order.iter().map(|&s| (s, Vec::new())).collect();
        for e in shown {
            let section = if order.len() > 1 { self.drawing(e).1 } else { "" };
            match blocks.iter_mut().find(|b| b.0 == section) {
                Some(block) => block.1.push(e),
                None => blocks.push((section, vec![e])),
            }
        }
        let mut click = None;
        let step = TILE_SIZE.x + 6.0 + if deletable { 22.0 } else { 0.0 };
        let gap = 18.0;
        // Sections side by side while they fit: packed into rows here (a
        // wrapping layout would not move a whole section to the next row).
        let blocks: Vec<(&str, Vec<&LibraryEntry>, f32)> =
            blocks.into_iter().filter(|b| !b.1.is_empty()).map(|(t, l)| { let w = (l.len() as f32 * step).min(width); (t, l, w) }).collect();
        let mut rows: Vec<Vec<usize>> = Vec::new();
        let mut used = f32::MAX;
        for (k, block) in blocks.iter().enumerate() {
            if used + gap + block.2 > width {
                rows.push(Vec::new());
                used = -gap;
            }
            rows.last_mut().unwrap().push(k);
            used += gap + block.2;
        }
        for row in rows {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(gap, 0.0);
                for k in row {
                    let (title, list, block_width) = &blocks[k];
                    ui.vertical(|ui| {
                        ui.set_width(*block_width);
                        if !title.is_empty() {
                            ui.label(RichText::new(*title).small().strong().color(HEADING));
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
                            for e in list {
                                if let Some(c) = self.library_tile(ui, e, false, *picked == Tool::Entry(e.key.clone()), deletable) {
                                    click = Some(c);
                                }
                            }
                        });
                    });
                }
            });
            ui.add_space(8.0);
        }
        click
    }

    /// One tile: the drawing, the short name under it, how it binds in the
    /// corner (κ²N,N′, η⁵); its card on hover.
    fn library_tile(&mut self, ui: &mut egui::Ui, entry: &LibraryEntry, small: bool, picked: bool, deletable: bool) -> Option<TileClick> {
        let drawing = self.drawing(entry);
        let d: &Depiction = &drawing.0;
        let size = if small { SMALL_SIZE } else { TILE_SIZE };
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, picked, &entry.label));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter_at(rect);
            let hovered = response.hovered();
            let fill = if picked { Color32::from_rgb(22, 50, 74) } else if hovered { Color32::from_gray(46) } else { Color32::from_gray(38) };
            let edge = if picked || hovered { BUILD_BLUE } else { Color32::from_gray(54) };
            painter.rect(rect, 5.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
            let label_height = if small { 13.0 } else { 15.0 };
            let drawing_rect = egui::Rect::from_min_max(rect.min + egui::vec2(2.0, 2.0), egui::pos2(rect.right() - 2.0, rect.bottom() - label_height - 2.0));
            paint(&painter, drawing_rect, d, if small { SMALL } else { TILE });
            let text = ui.visuals().strong_text_color();
            painter.text(egui::pos2(rect.center().x, rect.bottom() - label_height / 2.0 - 2.0), Align2::CENTER_CENTER, shown_label(&entry.label), FontId::proportional(if small { 10.5 } else { 12.0 }), text);
            if !small && let Some(b) = &d.binding {
                painter.text(rect.right_top() + egui::vec2(-5.0, 3.0), Align2::RIGHT_TOP, &b.hapto, FontId::proportional(9.5), ui.visuals().weak_text_color());
            }
        }
        let response = response.on_hover_ui(|ui| card(ui, entry, d));
        let mut click = response.clicked().then(|| TileClick::Pick(entry.key.clone()));
        if deletable && ui.small_button("\u{d7}").on_hover_text(format!("Delete {}", entry.label)).clicked() {
            click = Some(TileClick::Delete(entry.key.clone()));
        }
        click
    }
}

/// A tile's card: the drawing large, the full name, how it binds and what
/// a click does.
fn card(ui: &mut egui::Ui, entry: &LibraryEntry, d: &Depiction) {
    ui.set_max_width(330.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(320.0, 220.0), Sense::hover());
    paint(ui.painter(), rect, d, CARD);
    ui.label(RichText::new(&entry.name).strong());
    let what = match &d.binding {
        Some(b) => {
            ui.label(format!("{} \u{b7} {} \u{b7} {}", b.hapto, b.lx, charge_text(b.charge)));
            "Blue: where it binds. Click to pick it, then point at a metal."
        }
        None if d.open_bond.is_some() => "Goes on through the wavy bond. Click to pick it, then click an H to replace it or an atom to bond to it.",
        None => "Click to pick it, then click in the view to add it.",
    };
    ui.label(RichText::new(what).small().weak());
    ui.label(RichText::new(&entry.source).small().weak());
}
