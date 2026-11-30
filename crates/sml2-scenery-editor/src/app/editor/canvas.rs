//! Signed world-space canvas; gameplay zoom and camera never participate.

use super::Editor;
use super::state::{Cell, Gesture, Tool, span};
use crate::app::theme;
use eframe::egui::{self, Color32, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui};
use std::{collections::HashMap, sync::Arc};

/// The Select tool's outline, apart from the map border and the cursor.
const SELECTION: Color32 = Color32::from_rgb(120, 230, 160);

#[derive(Default)]
pub(super) struct CanvasCache {
    chunks: HashMap<Cell, (u64, Arc<egui::Mesh>)>,
    texture: Option<egui::TextureId>,
    #[cfg(test)]
    pub builds: usize,
}
impl CanvasCache {
    pub fn clear(&mut self) {
        self.chunks.clear();
    }
}

impl Editor {
    pub(super) fn canvas(&mut self, ui: &mut Ui) {
        let size = egui::vec2(ui.available_width(), ui.available_height().max(1.0));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        self.canvas_rect = Some(rect);
        let Some(work) = &mut self.work else {
            return;
        };
        let line_scroll = ui.ctx().options(|o| o.input_options.line_scroll_speed);
        let (pos, delta, space, scroll, modifiers, focused) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.delta(),
                i.key_down(egui::Key::Space),
                wheel_delta(i, line_scroll),
                i.modifiers,
                i.focused,
            )
        });
        let inside = pos.is_some_and(|p| rect.contains(p)) && response.contains_pointer();
        if !focused {
            work.cancel();
            self.gesture_button = None;
            self.pan_button = None;
        }
        if inside && self.gesture_button.is_none() {
            if self.pan_button.is_none() {
                self.pan_button = ui.input(|i| {
                    if i.pointer.button_pressed(PointerButton::Middle) {
                        Some(PointerButton::Middle)
                    } else if space && i.pointer.primary_pressed() {
                        Some(PointerButton::Primary)
                    } else {
                        None
                    }
                });
            }
            if scroll != egui::Vec2::ZERO && self.pan_button.is_none() {
                if modifiers.command || modifiers.ctrl {
                    let next = (i16::from(work.viewport.zoom) + if scroll.y > 0.0 { 1 } else { -1 })
                        .clamp(1, 8) as u8;
                    work.viewport.zoom_at(rect, pos.unwrap(), next);
                } else {
                    let delta = if modifiers.shift {
                        egui::vec2(scroll.x + scroll.y, 0.0)
                    } else {
                        scroll
                    };
                    work.viewport.pan(delta);
                }
            }
        }
        if let Some(button) = self.pan_button {
            work.viewport.pan(delta);
            if !ui.input(|i| i.pointer.button_down(button)) {
                self.pan_button = None;
            }
        }
        self.hover = if inside {
            pos.and_then(|p| work.viewport.cell(rect, p))
        } else {
            None
        };
        let button = if inside && self.pan_button.is_none() && !space {
            ui.input(|i| {
                if i.pointer.secondary_pressed() {
                    Some(PointerButton::Secondary)
                } else if i.pointer.primary_pressed() {
                    Some(PointerButton::Primary)
                } else {
                    None
                }
            })
        } else {
            None
        };
        // Pick what is actually shown, including DX's collision-compatible decoration.
        let picked = if work.tool == Tool::Eyedropper {
            let drawn = self.atlas.as_ref().map(|atlas| atlas.layout.as_slice());
            self.hover.and_then(|cell| work.shown(cell, drawn))
        } else {
            None
        };
        if let (Some(button), Some(cell)) = (button, self.hover) {
            if work.tool == Tool::Eyedropper && button == PointerButton::Primary && !work.pasting {
                if let Some(id) = picked.filter(|&id| usize::from(id) < work.count) {
                    work.metatile = id;
                }
            } else {
                work.begin(cell, button == PointerButton::Secondary);
                if work.gesture.is_some() {
                    self.gesture_button = Some(button);
                }
            }
        }
        if let Some(button) = self.gesture_button {
            work.extend(self.hover);
            if !ui.input(|i| i.pointer.button_down(button)) {
                work.finish();
                self.gesture_button = None;
            }
        }
        response.on_hover_cursor(if space || self.pan_button.is_some() {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::Crosshair
        });
        self.paint_canvas(ui, rect);
    }

    fn paint_canvas(&mut self, ui: &Ui, rect: Rect) {
        let Some(work) = &self.work else {
            return;
        };
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(42, 45, 56));
        let view = work.viewport;
        let cell_rect = |cell: Cell| {
            Rect::from_min_size(
                view.screen(
                    rect,
                    egui::pos2(f32::from(cell.0) * 16.0, f32::from(cell.1) * 16.0),
                ),
                egui::vec2(16.0, 16.0) * f32::from(view.zoom),
            )
        };
        let lo = view.world(rect, rect.min);
        let hi = view.world(rect, rect.max);
        let bounds = (
            ((lo.x / 16.0).floor() as i32).max(i16::MIN as i32),
            ((lo.y / 16.0).floor() as i32).max(i16::MIN as i32),
            ((hi.x / 16.0).floor() as i32).min(i16::MAX as i32),
            ((hi.y / 16.0).floor() as i32).min(i16::MAX as i32),
        );
        let draw_tile = |id, at, tint| {
            if let Some(atlas) = &self.atlas {
                if usize::from(id) < work.count {
                    painter.image(atlas.texture.id(), at, atlas.uv(id), tint);
                }
            }
        };
        if let Some(atlas) = &self.atlas {
            let cache = &mut self.canvas_cache;
            if cache.texture != Some(atlas.texture.id()) {
                cache.clear();
                cache.texture = Some(atlas.texture.id());
            }
            let (left, top, right, bottom) = (
                bounds.0.div_euclid(16),
                bounds.1.div_euclid(16),
                bounds.2.div_euclid(16),
                bounds.3.div_euclid(16),
            );
            cache.chunks.retain(|&(x, y), _| {
                (left - 1..=right + 1).contains(&(x as i32))
                    && (top - 1..=bottom + 1).contains(&(y as i32))
            });
            for cy in top..=bottom {
                for cx in left..=right {
                    let key = (cx as i16, cy as i16);
                    let version = work.chunk_versions.get(&key).copied().unwrap_or(0);
                    if !cache.chunks.get(&key).is_some_and(|(v, _)| *v == version) {
                        let mut mesh = egui::Mesh::with_texture(atlas.texture.id());
                        for dy in 0..16 {
                            for dx in 0..16 {
                                let (x, y) = (cx * 16 + dx, cy * 16 + dy);
                                let cell = (x as i16, y as i16);
                                let id = work.paint(cell).or_else(|| {
                                    if work.outside(cell) {
                                        None
                                    } else {
                                        atlas
                                            .layout
                                            .get(
                                                y as usize * work.layout.world.cells_wide()
                                                    + x as usize,
                                            )
                                            .copied()
                                    }
                                });
                                if let Some(id) = id.filter(|&id| (id as usize) < work.count) {
                                    mesh.add_rect_with_uv(
                                        Rect::from_min_size(
                                            egui::pos2(x as f32 * 16.0, y as f32 * 16.0),
                                            egui::vec2(16.0, 16.0),
                                        ),
                                        atlas.uv(id),
                                        Color32::WHITE,
                                    );
                                }
                            }
                        }
                        cache.chunks.insert(key, (version, Arc::new(mesh)));
                        #[cfg(test)]
                        {
                            cache.builds += 1;
                        }
                    }
                    let mut mesh = (*cache.chunks[&key].1).clone();
                    mesh.transform(egui::emath::TSTransform {
                        scaling: f32::from(view.zoom),
                        translation: rect.center().to_vec2()
                            - view.center.to_vec2() * f32::from(view.zoom),
                    });
                    painter.add(egui::Shape::mesh(mesh));
                }
            }
        }
        let (width, height) = work.dimensions();
        let level_rect = Rect::from_min_max(
            view.screen(rect, Pos2::ZERO),
            view.screen(rect, egui::pos2((width * 16) as f32, (height * 16) as f32)),
        );
        painter.rect_filled(
            level_rect,
            0.0,
            Color32::from_rgba_unmultiplied(42, 45, 138, 12),
        );
        if work.grid {
            let stroke = Stroke::new(1.0_f32, Color32::from_black_alpha(55));
            for x in bounds.0..=bounds.2 + 1 {
                let sx = view.screen(rect, egui::pos2(x as f32 * 16.0, 0.0)).x;
                painter.line_segment(
                    [egui::pos2(sx, rect.top()), egui::pos2(sx, rect.bottom())],
                    stroke,
                );
            }
            for y in bounds.1..=bounds.3 + 1 {
                let sy = view.screen(rect, egui::pos2(0.0, y as f32 * 16.0)).y;
                painter.line_segment(
                    [egui::pos2(rect.left(), sy), egui::pos2(rect.right(), sy)],
                    stroke,
                );
            }
        }
        painter.rect_stroke(
            level_rect,
            0.0,
            Stroke::new(2.0_f32, theme::ACCENT),
            StrokeKind::Inside,
        );
        if level_rect.left() > rect.left() + 140.0 {
            painter.text(
                rect.left_top() + egui::vec2(12.0, 12.0),
                egui::Align2::LEFT_TOP,
                if work.scene_border {
                    "SCENE · background + surroundings"
                } else {
                    "SCENERY · paint here"
                },
                egui::FontId::proportional(12.0),
                ui.visuals().text_color(),
            );
        }
        let outline = |(first, last): (Cell, Cell), color: Color32| {
            painter.rect_stroke(
                cell_rect(first).union(cell_rect(last)),
                0.0,
                Stroke::new(2.0_f32, color),
                StrokeKind::Inside,
            );
        };
        let selected = match &work.gesture {
            Some(Gesture::Select { start, end }) => Some(span(*start, *end)),
            _ => work.selection,
        };
        if let Some(area) = selected {
            outline(area, SELECTION);
        }
        if let (true, Some(clip), Some(at)) = (work.pasting, &work.clipboard, self.hover) {
            if self.pan_button.is_none() {
                let mut last = at;
                for ((dx, dy), id) in clip.tiles() {
                    let cell = (at.0.saturating_add(dx), at.1.saturating_add(dy));
                    last = (last.0.max(cell.0), last.1.max(cell.1));
                    draw_tile(id, cell_rect(cell), Color32::from_white_alpha(160));
                }
                outline((at, last), theme::HIGHLIGHT);
            }
        } else if let Some(Gesture::Rectangle { start, end, value }) = &work.gesture {
            for y in start.1.min(end.1)..=start.1.max(end.1) {
                for x in start.0.min(end.0)..=start.0.max(end.0) {
                    draw_tile(*value, cell_rect((x, y)), Color32::from_white_alpha(140));
                }
            }
            let outline = cell_rect((start.0.min(end.0), start.1.min(end.1)))
                .union(cell_rect((start.0.max(end.0), start.1.max(end.1))));
            painter.rect_stroke(
                outline,
                0.0,
                Stroke::new(2.0_f32, theme::HIGHLIGHT),
                StrokeKind::Inside,
            );
        } else if self.pan_button.is_none() {
            if let Some(cell) = self.hover {
                let at = cell_rect(cell);
                let erasing = work.tool == Tool::Eraser
                    || self.gesture_button == Some(PointerButton::Secondary);
                let color = if erasing {
                    Color32::LIGHT_RED
                } else {
                    theme::HIGHLIGHT
                };
                if !erasing && work.tool != Tool::Eyedropper && work.tool != Tool::Select {
                    draw_tile(work.metatile, at, Color32::from_white_alpha(140));
                }
                if erasing {
                    painter.rect_filled(at, 0.0, color.gamma_multiply(0.2));
                }
                painter.rect_stroke(at, 0.0, Stroke::new(2.0_f32, color), StrokeKind::Inside);
            }
        }
    }
}

/// This frame's unsmoothed wheel movement in points. egui only exposes a
/// smoothed delta, which spreads one zoom notch over several frames and is
/// zero while Ctrl turns the wheel into its own zoom gesture.
fn wheel_delta(input: &egui::InputState, line_scroll: f32) -> egui::Vec2 {
    let page = input.viewport_rect().height();
    input
        .events
        .iter()
        .filter_map(|event| match event {
            egui::Event::MouseWheel { unit, delta, .. } => Some(match unit {
                egui::MouseWheelUnit::Point => *delta,
                egui::MouseWheelUnit::Line => line_scroll * *delta,
                egui::MouseWheelUnit::Page => page * *delta,
            }),
            _ => None,
        })
        .fold(egui::Vec2::ZERO, |sum, delta| sum + delta)
}
