//! The 3D viewport.

use apost3dview_render::{pick_atom, pick_bond, ray_from_ndc, ViewportCallback};
use glam::Vec2;

use crate::app::App;
use crate::util::toggle_selected;

/// Arrow-key rotation speed, radians per second.
pub(crate) const ARROW_ROTATE_SPEED: f32 = 1.2;
/// Default auto-spin speed, radians per second (one turn in ~12.5 s), a
/// calm pace suited to presentations.
pub(crate) const DEFAULT_AUTO_SPIN_SPEED: f32 = 0.5;

impl App {
    /// Adds the visible atoms whose centers fall inside `drawn` (screen
    /// points, in the viewport `rect`) to the active structure's selection.
    pub(crate) fn box_select(&mut self, active: usize, drawn: egui::Rect, rect: egui::Rect, aspect_ratio: f32) {
        let camera = self.camera;
        let structure = &mut self.structures[active];
        for (atom, &position) in structure.molecule.positions.iter().enumerate() {
            if structure.hidden_atoms.contains(&atom) || structure.selected_atoms.contains(&atom) {
                continue;
            }
            if crate::util::project_to_screen(&camera, aspect_ratio, rect, position).is_some_and(|p| drawn.contains(p)) {
                structure.selected_atoms.push(atom);
            }
        }
        self.rebuild_highlights();
    }

    /// The 3D viewport (central panel): camera input, picking, labels, and
    /// the wgpu paint callback.
    /// The atom of the active structure under the point `at` of the view
    /// `rect`, if any.
    pub(crate) fn atom_under(&self, rect: egui::Rect, at: egui::Pos2) -> Option<usize> {
        let structure = self.structures.get(self.active_structure?)?;
        let aspect_ratio = if rect.height() > 0.0 { rect.width() / rect.height() } else { 1.0 };
        let ndc_x = ((at.x - rect.left()) / rect.width()) * 2.0 - 1.0;
        let ndc_y = 1.0 - ((at.y - rect.top()) / rect.height()) * 2.0;
        let (origin, direction) = ray_from_ndc(&self.camera, aspect_ratio, ndc_x, ndc_y);
        pick_atom(&structure.molecule, origin, direction, &self.drawn_sizes(structure), &structure.hidden_atoms)
    }

    pub(crate) fn show_viewport(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();

        let background = self.material.background;
        let bg_color = crate::util::rgb_to_color32(background);
        ui.painter().rect_filled(rect, 0.0, bg_color);

        // Recorded before anything else: what is placed over the view (the
        // library panel) needs it also with nothing open.
        self.last_viewport_rect = rect;
        if self.active_structure.is_none() {
            self.show_empty_state(ui, rect);
            return;
        }

        let response = ui.interact(
            rect,
            ui.id().with("viewport"),
            egui::Sense::click_and_drag(),
        );

        // Left- or right-drag rotates, shift+drag pans. A left
        // *click* without movement still selects (below): egui only
        // reports a drag once the pointer moves past its drag
        // threshold, so the two don't conflict. This makes the
        // viewport usable from a trackpad, where a right-button
        // drag is awkward or unavailable. Dragging a measurement
        // label still moves the label, since labels are registered
        // later, on top of the viewport.
        // Alt/Option+drag (either button, or the trackpad) draws a box
        // instead: the atoms inside it join the selection (`box_select`).
        if response.drag_started() && ui.input(|i| i.modifiers.alt) {
            self.box_select_start = ui.input(|i| i.pointer.press_origin()).or(response.interact_pointer_pos());
        }
        // Dragging atoms (Build mode with Drag atoms on): a drag that starts
        // on an atom moves atoms; one from empty space turns the view.
        let drag_atoms = self.building() && self.build.drag_atoms;
        if drag_atoms
            && self.box_select_start.is_none()
            && self.build.drag.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && let Some(atom) = self.atom_under(rect, origin)
        {
            let modifiers = ui.input(|i| i.modifiers);
            let kind = if modifiers.command {
                crate::build::DragKind::Turn
            } else if modifiers.shift {
                crate::build::DragKind::Depth
            } else {
                crate::build::DragKind::Move
            };
            self.start_atom_drag(atom, kind, origin);
        }
        if self.build.drag.is_some() {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.cancel_atom_drag();
            } else if let Some(now) = ui.input(|i| i.pointer.interact_pos()) {
                self.update_atom_drag(now, rect.height());
            }
            if response.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                self.finish_atom_drag();
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if drag_atoms && ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| rect.contains(p) && self.atom_under(rect, p).is_some()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        let Some(active) = self.active_structure else { return };
        let atom_dragging = self.build.drag.is_some() || response.drag_stopped() && drag_atoms;
        let camera_dragging = !atom_dragging
            && self.box_select_start.is_none()
            && (response.dragged_by(egui::PointerButton::Primary) || response.dragged_by(egui::PointerButton::Secondary));
        let drag_delta = response.drag_delta();
        if camera_dragging {
            if ui.input(|i| i.modifiers.shift) {
                self.camera.pan(-drag_delta.x * 0.01, drag_delta.y * 0.01);
            } else {
                // Settings > Mouse: some people expect the other way round.
                let sign = |inverted: bool| if inverted { -1.0 } else { 1.0 };
                self.camera.orbit(-drag_delta.x * 0.005 * sign(self.features.invert_horizontal), -drag_delta.y * 0.005 * sign(self.features.invert_vertical));
            }
        }
        // Scrolling and pinching zoom only with the pointer over the
        // molecule itself: a scroll over a window (a list, the report, a
        // dropdown) belongs to that window, also once its content has
        // reached the end and the window no longer uses it. Labels drawn
        // on the molecule are in the viewport's own layer, so they don't
        // stop the zoom.
        let pointer_on_view = ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| rect.contains(p) && ui.ctx().layer_id_at(p) == Some(ui.layer_id()));
        let scroll_delta = if pointer_on_view { ui.input(|i| i.smooth_scroll_delta.y) } else { 0.0 };
        if scroll_delta != 0.0 {
            self.camera.zoom(scroll_delta * 0.02);
        }
        // Trackpad pinch (and ctrl/cmd+scroll, which egui reports
        // the same way): a multiplicative zoom factor.
        let zoom_factor = if pointer_on_view { ui.input(|i| i.zoom_delta()) } else { 1.0 };
        if zoom_factor != 1.0 && zoom_factor > 0.0 {
            self.camera.zoom(self.camera.distance * (1.0 - 1.0 / zoom_factor));
        }

        // Arrow keys rotate continuously while held, at a speed
        // independent of frame rate, with no limit in any
        // direction (see `OrbitCamera`). Two arrows together turn
        // along the diagonal, at the same speed as a single arrow.
        // Ignored while a text field (or other widget) has
        // keyboard focus, so typing doesn't rotate the molecule.
        let keyboard_free = !ui.ctx().egui_wants_keyboard_input();
        let (key_direction, space_pressed, dt) = ui.input(|i| {
            let mut direction = Vec2::ZERO;
            if i.key_down(egui::Key::ArrowLeft) {
                direction.x -= 1.0;
            }
            if i.key_down(egui::Key::ArrowRight) {
                direction.x += 1.0;
            }
            if i.key_down(egui::Key::ArrowUp) {
                direction.y += 1.0;
            }
            if i.key_down(egui::Key::ArrowDown) {
                direction.y -= 1.0;
            }
            // Clamped so a stalled frame doesn't produce a jump.
            (direction, i.key_pressed(egui::Key::Space), i.stable_dt.min(0.1))
        });
        let key_direction = if keyboard_free { key_direction.normalize_or_zero() } else { Vec2::ZERO };
        let keyboard_rotating = key_direction != Vec2::ZERO;
        if keyboard_rotating {
            self.spin_direction = key_direction;
            self.camera.orbit(key_direction.x * ARROW_ROTATE_SPEED * dt, key_direction.y * ARROW_ROTATE_SPEED * dt);
        }
        if keyboard_free && space_pressed {
            self.auto_spin = !self.auto_spin;
        }
        if keyboard_free {
            let (back, forward) = ui.input(|i| (i.key_pressed(egui::Key::Comma), i.key_pressed(egui::Key::Period)));
            if back || forward {
                self.step_frame(if forward { 1 } else { -1 });
            }
        }
        // Kept views turn the frames while they play: Spin waits.
        let auto_spinning = self.auto_spin && !keyboard_rotating && !camera_dragging && !self.kept_views_turning();
        if auto_spinning {
            self.camera.orbit_along(self.spin_direction, self.auto_spin_speed * dt);
        }

        if ui.input(|i| i.key_pressed(egui::Key::Escape)) && !atom_dragging {
            // In the Build window, Esc first closes the Symmetrize list,
            // then puts back Select.
            if self.building() && self.library_open() {
                self.close_library();
            } else if self.build.symmetrize.is_some() {
                self.close_symmetrize();
            } else if self.building() && self.build.add.tool != crate::build_add::Tool::Select {
                self.pick_tool(crate::build_add::Tool::Select);
            } else {
                self.clear_selection();
            }
        }

        let aspect_ratio = if rect.height() > 0.0 { rect.width() / rect.height() } else { 1.0 };
        self.last_aspect_ratio = aspect_ratio;
        self.last_viewport_height = rect.height();

        let mut selection_box = None;
        if let Some(start) = self.box_select_start {
            let current = ui.input(|i| i.pointer.interact_pos()).unwrap_or(start);
            let drawn = egui::Rect::from_two_pos(start, current);
            if response.drag_stopped() || !ui.input(|i| i.pointer.any_down()) {
                self.box_select_start = None;
                self.box_select(active, drawn, rect, aspect_ratio);
            } else {
                selection_box = Some(drawn);
            }
        }

        // Left-click always does something useful: in Measure
        // mode it extends the pending pick, otherwise it selects
        // whatever's under the cursor — an atom if one's there,
        // a bond if not — for the Molecule window's selection actions.
        // No separate "Atoms/Bonds/Off" mode needed for that
        // anymore, since a click can only ever mean one thing at
        // a time regardless.
        // With something picked in the Build window's Add section, the
        // pointer shows what a click would add, and a click adds it.
        let adding = self.building() && self.build.add.tool != crate::build_add::Tool::Select && !atom_dragging;
        if adding {
            let hover = ui.input(|i| i.pointer.hover_pos()).filter(|p| rect.contains(*p) && !camera_dragging);
            // Over a free-site marker of the metal shown: still that metal,
            // its first donor on the marker's site.
            let marker = hover.and_then(|p| self.marker_under(rect, p));
            self.build.add.marker = marker.map(|(_, k)| k);
            let target = hover.map(|p| match (marker, self.atom_under(rect, p)) {
                (Some((metal, _)), _) => crate::build_add::Target::Atom(metal),
                (None, Some(atom)) => crate::build_add::Target::Atom(atom),
                (None, None) => crate::build_add::Target::Space(self.point_in_space(rect, p)),
            });
            self.update_add_plan(active, target);
            if hover.is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
        } else {
            self.build.add.plan = None;
        }
        // While the library panel is open a press in the view only closes it
        // (`show_library_panel`): nothing is added or selected.
        let panel_open = self.building() && self.build.add.panel_rect.is_some();
        if panel_open {
        } else if adding && response.clicked() {
            self.apply_add_plan();
        } else if response.clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let ndc_x = ((pos.x - rect.left()) / rect.width()) * 2.0 - 1.0;
            let ndc_y = 1.0 - ((pos.y - rect.top()) / rect.height()) * 2.0;
            let (origin, direction) = ray_from_ndc(&self.camera, aspect_ratio, ndc_x, ndc_y);

            let structure = &self.structures[active];
            let sizes = self.drawn_sizes(structure);
            let atom_hit = pick_atom(&structure.molecule, origin, direction, &sizes, &structure.hidden_atoms);
            let bond_hit = match sizes.bond_radius {
                Some(bond_radius) if atom_hit.is_none() => {
                    pick_bond(&structure.molecule, origin, direction, bond_radius, &structure.hidden_atoms, &structure.drawn_hidden_bonds())
                }
                _ => None,
            };

            if let Some(index) = atom_hit {
                match self.atom_click(index) {
                    crate::areas::AtomClick::Focus(focus) => self.set_results_focus(focus),
                    crate::areas::AtomClick::Select => {
                        toggle_selected(&mut self.structures[active].selected_atoms, index);
                        self.rebuild_highlights();
                    }
                }
            } else if let Some(index) = bond_hit {
                toggle_selected(&mut self.structures[active].selected_bonds, index);
                self.rebuild_highlights();
            }
        }

        // Labels over the molecule (atom names, measurements, APOST-3D
        // values), placed so none overlaps: see `labels.rs`. A
        // measurement label can be dragged where it landed.
        let labels = self.scene_labels(active, &self.camera, rect);
        let (label_instances, measurement_hits, pair_hits, value_hits) = (labels.glyphs, labels.measurement_hits, labels.pair_hits, labels.value_hits);
        let mut label_updates: Vec<(usize, egui::Vec2)> = Vec::new();
        for (index, hit_rect) in measurement_hits {
            let label_response = ui.interact(hit_rect, ui.id().with(("measurement_label", active, index)), egui::Sense::drag());
            if label_response.dragged() {
                let offset = self.structures[active].measurements[index].label_offset;
                label_updates.push((index, offset + label_response.drag_delta()));
            }
        }
        // A chosen pair's value label can be dragged too.
        let mut pair_updates: Vec<((bool, usize), egui::Vec2)> = Vec::new();
        for ((on_fragments, index), hit_rect) in pair_hits {
            let response = ui.interact(hit_rect, ui.id().with(("pair_label", active, on_fragments, index)), egui::Sense::drag());
            if response.dragged() {
                pair_updates.push(((on_fragments, index), response.drag_delta()));
            }
        }
        // So can a value beside its atom or fragment: its line follows.
        let mut value_updates: Vec<(String, egui::Vec2)> = Vec::new();
        for ((on_fragment, index), hit_rect, offset) in value_hits {
            let response = ui.interact(hit_rect, ui.id().with(("value_label", active, on_fragment, index)), egui::Sense::drag());
            if response.dragged() {
                value_updates.push((crate::results_view::moved_value_key(on_fragment, index), offset + response.drag_delta()));
            }
        }
        let any_label_dragged = !label_updates.is_empty() || !pair_updates.is_empty() || !value_updates.is_empty();
        if let Some(view) = self.structures[active].apost.results.as_mut().and_then(|a| a.view.as_mut()) {
            for (key, offset) in value_updates {
                view.moved_values.insert(key, [offset.x, offset.y]);
            }
            for ((on_fragments, index), delta) in pair_updates {
                if let Some(pair) = view.chosen_mut(on_fragments).get_mut(index) {
                    pair.label_offset = [pair.label_offset[0] + delta.x, pair.label_offset[1] + delta.y];
                }
            }
        }
        for (index, offset) in label_updates {
            if let Some(measurement) = self.structures[active].measurements.get_mut(index) {
                measurement.label_offset = offset;
            }
        }

        // "Phase C" progressive AO quality: cheap every frame the
        // camera is actually moving (orbit/pan/zoom) *or* a slider
        // just changed, a one-time full-quality recompute the
        // instant both stop changing, then no recompute at all on
        // further idle frames — see the `ao_last_camera`/
        // `ao_last_settings`/`ao_settled` field docs. The extra
        // `request_repaint` on a just-changed frame is what
        // guarantees a follow-up frame actually happens to catch
        // "it settled" — egui doesn't keep repainting once input
        // stops, so without this the settle transition would only
        // ever fire by coincidence.
        let ao_recompute_samples = if !self.ao_enabled {
            None
        } else if self.ao_last_camera != Some(self.camera)
            || self.ao_last_settings != Some(self.ao_settings)
            || self.ao_geometry_seen != self.geometry_version.get()
        {
            self.ao_last_camera = Some(self.camera);
            self.ao_last_settings = Some(self.ao_settings);
            self.ao_geometry_seen = self.geometry_version.get();
            self.ao_settled = false;
            ui.ctx().request_repaint();
            Some(apost3dview_render::AO_LIVE_SAMPLE_COUNT)
        } else if !self.ao_settled {
            self.ao_settled = true;
            Some(apost3dview_render::AO_KERNEL_SIZE as u32)
        } else {
            None
        };

        let pixels_per_point = ui.ctx().pixels_per_point();
        let callback = ViewportCallback {
            camera: self.camera,
            material: self.render_material(),
            aspect_ratio,
            label_instances,
            ambient_occlusion: self.ao_enabled.then_some(self.ao_settings),
            viewport_size_px: [(rect.width() * pixels_per_point).round() as u32, (rect.height() * pixels_per_point).round() as u32],
            // `rect` is the 3D viewport's own position within the
            // full window (in egui's logical points) — the AO
            // shaders need it in physical pixels, matching what
            // `@builtin(position)` actually reports (see
            // `ViewportCallback::viewport_offset_px`).
            viewport_offset_px: [rect.min.x * pixels_per_point, rect.min.y * pixels_per_point],
            ao_recompute_samples,
            depth_of_field: self.dof_enabled.then_some(self.dof_settings),
            dof_focus_distance: self.camera.eye_distance(),
            background: self.material.background,
        };
        ui.painter()
            .add(egui_wgpu::Callback::new_paint_callback(rect, callback));
        self.paint_legend(ui.painter(), rect);
        self.paint_panel_frame(ui, rect);
        self.paint_build_frame(ui, rect);
        if self.building() {
            self.paint_add_preview(ui.painter(), rect);
        }
        if self.building()
            && let Some(analysis) = self.active_structure.and_then(|i| self.symmetry(i))
        {
            self.paint_symmetrize_preview(ui.painter(), rect);
            let previewed = self.build.symmetrize.as_ref().and_then(|l| l.previewed.as_ref());
            if let Some(candidate) = self.build.symmetry_hover.as_ref().or(previewed) {
                self.paint_symmetry_elements(ui.painter(), rect, analysis.center, candidate);
            }
        }
        if let Some(drawn) = selection_box {
            let accent = ui.visuals().selection.bg_fill;
            ui.painter().rect(drawn, 0.0, accent.gamma_multiply(0.15), egui::Stroke::new(1.0, accent), egui::StrokeKind::Inside);
            ui.ctx().request_repaint();
        }

        if camera_dragging || scroll_delta != 0.0 || zoom_factor != 1.0 || keyboard_rotating || auto_spinning || any_label_dragged {
            ui.ctx().request_repaint();
        }
    }
}
