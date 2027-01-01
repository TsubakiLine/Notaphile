use super::canvas::render_obsidian_canvas_overlay;
use super::*;
use core_model::StickyRuling;

pub(super) fn render_pane_overlays(
    ctx: &egui::Context,
    controller: &mut CanvasController,
    pane_rect_px: Rect,
    pane_tag: &str,
    ui_state: &mut UiState,
) {
    let density = controller.viewport.density.max(0.5);
    let is_compact = ctx.content_rect().width() < 600.0;
    let compact_top_y = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::unique("top_toolbar_bottom_y")))
        .unwrap_or(104.0)
        + 6.0;
    let pane_offset_dp = egui::vec2(pane_rect_px.min_x / density, pane_rect_px.min_y / density);
    let pane_clip_dp = egui::Rect::from_min_size(
        egui::pos2(pane_offset_dp.x, pane_offset_dp.y),
        egui::vec2(pane_rect_px.width() / density, pane_rect_px.height() / density),
    );
    let visible_world = controller.viewport.visible_world_rect();
    let visible_pages = controller
        .document
        .visible_pages_for_mode(visible_world, controller.scroll_mode);

    let mut pending_text_updates: Vec<(usize, core_model::TextBoxItem, core_model::TextBoxItem)> =
        Vec::new();
    let mut pending_sticky_updates: Vec<(usize, core_model::StickyNoteItem, core_model::StickyNoteItem)> =
        Vec::new();
    let mut pending_image_updates: Vec<(usize, ImageItem, ImageItem)> = Vec::new();
    let mut pending_delete_text: Option<(usize, usize)> = None;
    let mut pending_delete_sticky: Option<(usize, usize)> = None;
    let mut pending_delete_image: Option<(usize, usize)> = None;

    for (page_idx, page_world) in visible_pages {
        let Some(page) = controller.document.pages.get(page_idx) else {
            continue;
        };

        // 1. Images (pixels rendered in wgpu beneath ink strokes; only show interactive
        // overlay/border/handles when the image is selected so unselected images stay static
        // and ink draws cleanly above them).
        if controller.selected_image.is_none() {
            ui_state.crop_mode_image_id = None;
        }
        for (idx, img) in page.images.iter().enumerate() {
            let is_sel = controller.selected_image == Some((page_idx, img.id));
            if !is_sel {
                continue;
            }
            let (origin_x, origin_y) = if controller.document.infinite_canvas {
                (0.0, 0.0)
            } else {
                (page_world.min_x, page_world.min_y)
            };
            let wx = origin_x + img.rect.min_x;
            let wy = origin_y + img.rect.min_y;
            let (sx, sy) = controller.viewport.world_to_screen(wx, wy);
            let scale = controller.viewport.scale_px_per_pt();
            let pos_dp = egui::pos2(sx / density, sy / density) + pane_offset_dp;
            let size_dp = egui::vec2(
                (img.rect.width() * scale / density).max(1.0),
                (img.rect.height() * scale / density).max(1.0),
            );
            let area_rect = egui::Rect::from_min_size(pos_dp, size_dp);
            if !pane_clip_dp.intersects(area_rect) {
                continue;
            }
            let mut edited = img.clone();
            let in_crop = ui_state.crop_mode_image_id == Some(img.id.0);

            egui::Area::new(egui::Id::unique(("img", pane_tag, img.id.0)))
                .fixed_pos(pos_dp)
                .constrain(false)
                .order(egui::Order::Background)
                .show(ctx, |ui| {
                    ui.set_clip_rect(pane_clip_dp);
                    let border_col = if in_crop {
                        egui::Color32::from_rgb(230, 138, 24)
                    } else {
                        egui::Color32::from_rgb(35, 120, 245)
                    };
                    let (rect, resp) =
                        ui.allocate_exact_size(size_dp, egui::Sense::click_and_drag());
                    ui.painter().rect_stroke(
                        rect,
                        egui::CornerRadius::ZERO,
                        egui::Stroke::new(2.0, border_col),
                        egui::StrokeKind::Outside,
                    );
                    if resp.dragged() {
                        let d = resp.drag_delta() * density / scale;
                        edited.rect.min_x += d.x;
                        edited.rect.max_x += d.x;
                        edited.rect.min_y += d.y;
                        edited.rect.max_y += d.y;
                    }
                });

            {
                let img_screen_rect = egui::Rect::from_min_size(pos_dp, size_dp);
                let handle_col = if in_crop {
                    egui::Color32::from_rgb(230, 138, 24)
                } else {
                    egui::Color32::from_rgb(35, 120, 245)
                };

                // Top-right corner inside the image: Lock aspect + Crop icon + Delete X button
                let img_actions_pos = if is_compact {
                    let x = (img_screen_rect.max.x - 130.0)
                        .max(img_screen_rect.min.x + 4.0)
                        .clamp(
                            pane_clip_dp.min.x + 4.0,
                            (pane_clip_dp.max.x - 134.0).max(pane_clip_dp.min.x + 4.0),
                        );
                    let min_y = pane_clip_dp.min.y.max(compact_top_y);
                    let y = (img_screen_rect.min.y + 6.0)
                        .clamp(min_y, (pane_clip_dp.max.y - 36.0).max(min_y));
                    egui::pos2(x, y)
                } else {
                    egui::pos2(
                        (img_screen_rect.max.x - 130.0).max(img_screen_rect.min.x + 4.0),
                        img_screen_rect.min.y + 6.0,
                    )
                };
                egui::Area::new(egui::Id::unique(("img_actions", pane_tag, img.id.0)))
                    .fixed_pos(img_actions_pos)
                    .constrain(is_compact)
                    .order(egui::Order::Middle)
                    .show(ctx, |ui| {
                        ui.set_clip_rect(pane_clip_dp);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let lock_btn = egui::Button::new(
                                egui::RichText::new(if ui_state.image_aspect_locked {
                                    "Lock"
                                } else {
                                    "Free"
                                })
                                .size(11.0)
                                .color(egui::Color32::WHITE),
                            )
                            .fill(if ui_state.image_aspect_locked {
                                egui::Color32::from_rgb(35, 120, 245)
                            } else {
                                egui::Color32::from_rgba_unmultiplied(24, 28, 36, 200)
                            })
                            .corner_radius(egui::CornerRadius::same(6));
                            if ui.add(lock_btn).clicked() {
                                ui_state.image_aspect_locked = !ui_state.image_aspect_locked;
                            }
                            let crop_btn = egui::Button::new(
                                egui::RichText::new(if in_crop { "Done" } else { "Crop" })
                                    .size(11.0)
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(if in_crop {
                                egui::Color32::from_rgb(230, 138, 24)
                            } else {
                                egui::Color32::from_rgba_unmultiplied(24, 28, 36, 200)
                            })
                            .corner_radius(egui::CornerRadius::same(6));
                            if ui.add(crop_btn).clicked() {
                                if in_crop {
                                    ui_state.crop_mode_image_id = None;
                                } else {
                                    ui_state.crop_mode_image_id = Some(img.id.0);
                                }
                            }
                            if crate::icons::close_icon_btn_sized(
                                ui,
                                egui::vec2(36.0, 36.0),
                                true,
                                "Delete image",
                            )
                            .clicked()
                            {
                                pending_delete_image = Some((page_idx, idx));
                                ui_state.crop_mode_image_id = None;
                            }
                        });
                    });

                // 8 resize / crop handles on the 4 corners and 4 edge midpoints
                let cx = img_screen_rect.center().x;
                let cy = img_screen_rect.center().y;
                let handles: [(usize, egui::Pos2, f32, f32, f32, f32); 8] = [
                    // (id, pos, min_x_mul, min_y_mul, max_x_mul, max_y_mul)
                    (0, img_screen_rect.left_top(), 1.0, 1.0, 0.0, 0.0),
                    (1, egui::pos2(cx, img_screen_rect.min.y), 0.0, 1.0, 0.0, 0.0),
                    (2, img_screen_rect.right_top(), 0.0, 1.0, 1.0, 0.0),
                    (3, egui::pos2(img_screen_rect.max.x, cy), 0.0, 0.0, 1.0, 0.0),
                    (4, img_screen_rect.right_bottom(), 0.0, 0.0, 1.0, 1.0),
                    (5, egui::pos2(cx, img_screen_rect.max.y), 0.0, 0.0, 0.0, 1.0),
                    (6, img_screen_rect.left_bottom(), 1.0, 0.0, 0.0, 1.0),
                    (7, egui::pos2(img_screen_rect.min.x, cy), 1.0, 0.0, 0.0, 0.0),
                ];

                for (hid, hpos, lx_m, ty_m, rx_m, by_m) in handles {
                    let hit_size = 24.0_f32;
                    egui::Area::new(egui::Id::unique(("img_h", pane_tag, img.id.0, hid)))
                        .fixed_pos(hpos - egui::vec2(hit_size * 0.5, hit_size * 0.5))
                        .constrain(false)
                        .order(egui::Order::Middle)
                        .show(ctx, |ui| {
                            ui.set_clip_rect(pane_clip_dp);
                            let (hr, hresp) = ui.allocate_exact_size(
                                egui::vec2(hit_size, hit_size),
                                egui::Sense::drag(),
                            );
                            let hp = ui.painter();
                            hp.circle_filled(hr.center(), 6.0, handle_col);
                            hp.circle_stroke(
                                hr.center(),
                                6.0,
                                egui::Stroke::new(1.5, egui::Color32::WHITE),
                            );
                            if hresp.dragged() {
                                let d = hresp.drag_delta() * density / scale;
                                if in_crop {
                                    let w = img.rect.width().max(24.0);
                                    let h = img.rect.height().max(24.0);
                                    let uv_w = (edited.crop.max_x - edited.crop.min_x).max(0.08);
                                    let uv_h = (edited.crop.max_y - edited.crop.min_y).max(0.08);
                                    let du = (d.x / w) * uv_w;
                                    let dv = (d.y / h) * uv_h;
                                    let min_u = (edited.crop.min_x + du * lx_m)
                                        .clamp(0.0, edited.crop.max_x - 0.08);
                                    let max_u = (edited.crop.max_x + du * rx_m)
                                        .clamp(min_u + 0.08, 1.0);
                                    let min_v = (edited.crop.min_y + dv * ty_m)
                                        .clamp(0.0, edited.crop.max_y - 0.08);
                                    let max_v = (edited.crop.max_y + dv * by_m)
                                        .clamp(min_v + 0.08, 1.0);
                                    let old_min_u = edited.crop.min_x;
                                    let old_max_u = edited.crop.max_x;
                                    let old_min_v = edited.crop.min_y;
                                    let old_max_v = edited.crop.max_y;
                                    edited.crop.min_x = min_u;
                                    edited.crop.max_x = max_u;
                                    edited.crop.min_y = min_v;
                                    edited.crop.max_y = max_v;
                                    let pt_per_u = w / uv_w;
                                    let pt_per_v = h / uv_h;
                                    edited.rect.min_x += (min_u - old_min_u) * pt_per_u;
                                    edited.rect.max_x += (max_u - old_max_u) * pt_per_u;
                                    edited.rect.min_y += (min_v - old_min_v) * pt_per_v;
                                    edited.rect.max_y += (max_v - old_max_v) * pt_per_v;
                                } else if ui_state.image_aspect_locked {
                                    let aspect = (img.rect.width() / img.rect.height().max(1.0))
                                        .clamp(0.05, 20.0);
                                    let has_x = lx_m > 0.0 || rx_m > 0.0;
                                    let has_y = ty_m > 0.0 || by_m > 0.0;
                                    if has_x && has_y {
                                        let dw = if rx_m > 0.0 { d.x } else { -d.x };
                                        let dh = if by_m > 0.0 { d.y } else { -d.y };
                                        let target_w = if dw.abs() >= dh.abs() * aspect {
                                            (edited.rect.width() + dw).max(36.0)
                                        } else {
                                            ((edited.rect.height() + dh).max(28.0)) * aspect
                                        };
                                        let target_h = (target_w / aspect).max(28.0);
                                        if lx_m > 0.0 {
                                            edited.rect.min_x = edited.rect.max_x - target_w;
                                        } else {
                                            edited.rect.max_x = edited.rect.min_x + target_w;
                                        }
                                        if ty_m > 0.0 {
                                            edited.rect.min_y = edited.rect.max_y - target_h;
                                        } else {
                                            edited.rect.max_y = edited.rect.min_y + target_h;
                                        }
                                    } else if has_x {
                                        let dw = if rx_m > 0.0 { d.x } else { -d.x };
                                        let target_w = (edited.rect.width() + dw).max(36.0);
                                        let target_h = (target_w / aspect).max(28.0);
                                        let mid_y = 0.5 * (edited.rect.min_y + edited.rect.max_y);
                                        if lx_m > 0.0 {
                                            edited.rect.min_x = edited.rect.max_x - target_w;
                                        } else {
                                            edited.rect.max_x = edited.rect.min_x + target_w;
                                        }
                                        edited.rect.min_y = mid_y - target_h * 0.5;
                                        edited.rect.max_y = mid_y + target_h * 0.5;
                                    } else {
                                        let dh = if by_m > 0.0 { d.y } else { -d.y };
                                        let target_h = (edited.rect.height() + dh).max(28.0);
                                        let target_w = (target_h * aspect).max(36.0);
                                        let mid_x = 0.5 * (edited.rect.min_x + edited.rect.max_x);
                                        if ty_m > 0.0 {
                                            edited.rect.min_y = edited.rect.max_y - target_h;
                                        } else {
                                            edited.rect.max_y = edited.rect.min_y + target_h;
                                        }
                                        edited.rect.min_x = mid_x - target_w * 0.5;
                                        edited.rect.max_x = mid_x + target_w * 0.5;
                                    }
                                } else {
                                    let new_min_x = (edited.rect.min_x + d.x * lx_m)
                                        .min(edited.rect.max_x - 36.0);
                                    let new_max_x = (edited.rect.max_x + d.x * rx_m)
                                        .max(new_min_x + 36.0);
                                    let new_min_y = (edited.rect.min_y + d.y * ty_m)
                                        .min(edited.rect.max_y - 28.0);
                                    let new_max_y = (edited.rect.max_y + d.y * by_m)
                                        .max(new_min_y + 28.0);
                                    edited.rect.min_x = new_min_x;
                                    edited.rect.max_x = new_max_x;
                                    edited.rect.min_y = new_min_y;
                                    edited.rect.max_y = new_max_y;
                                }
                            }
                        });
                }
            }

            if &edited != img {
                pending_image_updates.push((page_idx, img.clone(), edited));
            }
        }

        // Compute page clip rect so page elements stay clipped to the page and below toolbars.
        let (psx0, psy0) = controller
            .viewport
            .world_to_screen(page_world.min_x, page_world.min_y);
        let (psx1, psy1) = controller
            .viewport
            .world_to_screen(page_world.max_x, page_world.max_y);
        let page_clip_dp = if controller.document.infinite_canvas {
            pane_clip_dp
        } else {
            pane_clip_dp.intersect(egui::Rect::from_min_max(
                egui::pos2(psx0 / density, psy0 / density) + pane_offset_dp,
                egui::pos2(psx1 / density, psy1 / density) + pane_offset_dp,
            ))
        };
        if controller.selected_text_box.is_none() {
            ui_state.last_auto_focused_text_id = None;
        }

        // 2. Sticky Notes (may be placed outside the page and drawn on directly).
        // Unselected sticky notes draw static zoom-locked text on the background layer
        // (background card is rendered in wgpu beneath all ink strokes) so stylus touches
        // pass straight through to ink and text never shifts while zooming.
        for (idx, sticky) in page.sticky_notes.iter().enumerate() {
            let wx = page_world.min_x + sticky.rect.min_x;
            let wy = page_world.min_y + sticky.rect.min_y;
            let (sx, sy) = controller.viewport.world_to_screen(wx, wy);
            let scale = controller.viewport.scale_px_per_pt();
            let z = scale / density;
            let pos_dp = egui::pos2(sx / density, sy / density) + pane_offset_dp;
            let size_dp = egui::vec2(
                (sticky.rect.width() * z).max(1.0),
                (sticky.rect.height() * z).max(1.0),
            );
            let sticky_rect_dp = egui::Rect::from_min_size(pos_dp, size_dp);
            if !pane_clip_dp.intersects(sticky_rect_dp) {
                continue;
            }
            let is_sel = controller.selected_sticky == Some((page_idx, sticky.id));
            let pad_dp = 8.0 * z;
            let top_pad_dp = 22.0 * z;
            let font_size = (12.0 * z).max(1.0);
            let text_col = egui::Color32::from_rgb(35, 38, 44);

            if !is_sel {
                let bg_painter = ctx
                    .layer_painter(egui::LayerId::background())
                    .with_clip_rect(pane_clip_dp.intersect(sticky_rect_dp));
                if !sticky.text.is_empty() {
                    let text_pos = egui::pos2(pos_dp.x + pad_dp, pos_dp.y + top_pad_dp);
                    let wrap_w = (size_dp.x - pad_dp * 2.0).max(1.0);
                    let galley = bg_painter.layout(
                        sticky.text.clone(),
                        egui::FontId::proportional(font_size),
                        text_col,
                        wrap_w,
                    );
                    bg_painter.galley(text_pos, galley, text_col);
                }
                continue;
            }

            let mut edited = sticky.clone();
            egui::Area::new(egui::Id::unique(("sticky", pane_tag, sticky.id.0)))
                .fixed_pos(pos_dp)
                .constrain(false)
                .order(egui::Order::Background)
                .show(ctx, |ui| {
                    ui.set_clip_rect(pane_clip_dp);
                    let (area_rect, _) = ui.allocate_exact_size(size_dp, egui::Sense::hover());
                    let p = ui.painter();
                    // Background card is already rendered in wgpu beneath all ink strokes, so
                    // draw only the selection outline here so drawn lines stay visible while dragging.
                    p.rect_stroke(
                        area_rect,
                        egui::CornerRadius::same((6.0 * z).clamp(0.0, 24.0) as u8),
                        egui::Stroke::new(2.0, egui::Color32::from_rgb(35, 120, 245)),
                        egui::StrokeKind::Inside,
                    );

                    // Top controls inside the selected sticky note — entire top strip is draggable
                    let bar_rect = egui::Rect::from_min_size(
                        area_rect.min,
                        egui::vec2(size_dp.x.max(1.0), top_pad_dp.max(22.0)),
                    );
                    let drag_bar_resp = ui.interact(
                        bar_rect,
                        egui::Id::unique(("sticky_drag_bar", pane_tag, sticky.id.0)),
                        egui::Sense::drag(),
                    );
                    if drag_bar_resp.dragged() {
                        let d = drag_bar_resp.drag_delta() * density / scale;
                        edited.rect.min_x += d.x;
                        edited.rect.max_x += d.x;
                        edited.rect.min_y += d.y;
                        edited.rect.max_y += d.y;
                    }
                    let btn_rect = egui::Rect::from_min_size(
                        area_rect.min + egui::vec2(pad_dp, 2.0 * z),
                        egui::vec2((size_dp.x - pad_dp * 2.0).max(1.0), top_pad_dp.max(20.0)),
                    );
                    let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(btn_rect));
                    bar_ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Move")
                                .strong()
                                .size(11.0)
                                .color(egui::Color32::DARK_GRAY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let btn_h = top_pad_dp.clamp(18.0, 32.0);
                            if crate::icons::close_icon_btn_sized(
                                ui,
                                egui::vec2(btn_h, btn_h),
                                false,
                                "Delete sticky note",
                            )
                            .clicked()
                            {
                                pending_delete_sticky = Some((page_idx, idx));
                            }
                            if ui.small_button(edited.ruling.label()).clicked() {
                                edited.ruling = match edited.ruling {
                                    StickyRuling::Blank => StickyRuling::Lined,
                                    StickyRuling::Lined => StickyRuling::Grid,
                                    StickyRuling::Grid => StickyRuling::Blank,
                                };
                            }
                        });
                    });

                    // Editable text placed at the exact same zoom-locked origin as unselected text
                    let text_rect = egui::Rect::from_min_max(
                        egui::pos2(area_rect.min.x + pad_dp, area_rect.min.y + top_pad_dp),
                        egui::pos2(
                            (area_rect.max.x - pad_dp).max(area_rect.min.x + pad_dp + 1.0),
                            (area_rect.max.y - pad_dp).max(area_rect.min.y + top_pad_dp + 1.0),
                        ),
                    );
                    let mut text_ui = ui.new_child(egui::UiBuilder::new().max_rect(text_rect));
                    text_ui.add(
                        egui::TextEdit::multiline(&mut edited.text)
                            .font(egui::FontId::proportional(font_size))
                            .frame(egui::Frame::NONE)
                            .text_color(text_col)
                            .desired_width(text_rect.width()),
                    );
                });

            if &edited != sticky {
                pending_sticky_updates.push((page_idx, sticky.clone(), edited));
            }
        }

        // 3. Rich Text Boxes
        for (idx, tb) in page.text_boxes.iter().enumerate() {
            let wx = page_world.min_x + tb.rect.min_x;
            let wy = page_world.min_y + tb.rect.min_y;
            let (sx, sy) = controller.viewport.world_to_screen(wx, wy);
            let scale = controller.viewport.scale_px_per_pt();
            let pos_dp = egui::pos2(sx / density, sy / density) + pane_offset_dp;
            let size_dp = egui::vec2(
                (tb.rect.width() * scale / density).max(1.0),
                (tb.rect.height() * scale / density).max(1.0),
            );
            if !page_clip_dp.intersects(egui::Rect::from_min_size(pos_dp, size_dp)) {
                continue;
            }
            let mut edited = tb.clone();
            let is_sel = controller.selected_text_box == Some((page_idx, tb.id));

            egui::Area::new(egui::Id::unique(("tb", pane_tag, tb.id.0)))
                .fixed_pos(pos_dp)
                .constrain(false)
                .order(egui::Order::Background)
                .show(ctx, |ui| {
                    ui.set_clip_rect(page_clip_dp);
                    egui::Frame::NONE
                        .fill(if is_sel {
                            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 195)
                        } else {
                            egui::Color32::TRANSPARENT
                        })
                        .stroke(if is_sel {
                            egui::Stroke::new(1.5, egui::Color32::from_rgb(40, 118, 244))
                        } else {
                            egui::Stroke::NONE
                        })
                        .corner_radius(egui::CornerRadius::same(6))
                        .inner_margin(egui::Margin::same(4))
                        .show(ui, |ui| {
                            ui.set_max_size(size_dp);
                            if is_sel {
                                let (bar_rect, drag_bar_resp) = ui.allocate_exact_size(
                                    egui::vec2((size_dp.x - 8.0).max(1.0), 22.0),
                                    egui::Sense::drag(),
                                );
                                if drag_bar_resp.dragged() {
                                    let d = drag_bar_resp.drag_delta() * density / scale;
                                    edited.rect.min_x += d.x;
                                    edited.rect.max_x += d.x;
                                    edited.rect.min_y += d.y;
                                    edited.rect.max_y += d.y;
                                }
                                let mut bar_ui =
                                    ui.new_child(egui::UiBuilder::new().max_rect(bar_rect));
                                bar_ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("Move")
                                            .size(11.0)
                                            .color(egui::Color32::from_gray(80)),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            if crate::icons::close_icon_btn_sized(
                                                ui,
                                                egui::vec2(22.0, 22.0),
                                                false,
                                                "Delete text box",
                                            )
                                            .clicked()
                                            {
                                                pending_delete_text = Some((page_idx, idx));
                                            }
                                        },
                                    );
                                });
                            }

                            let family =
                                super::rich_font_family(edited.font_family, edited.bold);
                            let font = egui::FontId::new(
                                (edited.font_size_pt * scale / density).clamp(4.0, 128.0),
                                family,
                            );
                            let text_color = to_color32(edited.color);
                            let halign = match edited.align {
                                TextAlign::Left => egui::Align::Min,
                                TextAlign::Center => egui::Align::Center,
                                TextAlign::Right => egui::Align::Max,
                            };

                            if edited.list_style == ListStyle::Checklist && !is_sel {
                                let lines: Vec<String> =
                                    edited.text.split('\n').map(|s| s.to_string()).collect();
                                edited.sync_checklist_len();
                                let check_accent = egui::Color32::from_rgb(52, 138, 248);
                                let cb_sz = (font.size * 0.92).clamp(10.0, 24.0);
                                if let Some(hl) = edited.highlight {
                                    let r = ui.available_rect_before_wrap();
                                    ui.painter().rect_filled(
                                        r,
                                        egui::CornerRadius::same(3),
                                        to_color32(hl),
                                    );
                                }
                                for (li, line) in lines.iter().enumerate() {
                                    let checked =
                                        *edited.checklist_states.get(li).unwrap_or(&false);
                                    let col = if checked {
                                        super::muted_checked_color(text_color)
                                    } else {
                                        text_color
                                    };
                                    ui.horizontal(|ui| {
                                        let (cb_rect, cb_resp) = ui.allocate_exact_size(
                                            egui::vec2(cb_sz, cb_sz),
                                            egui::Sense::click(),
                                        );
                                        super::paint_obsidian_checkbox(
                                            ui.painter(),
                                            cb_rect,
                                            checked,
                                            text_color,
                                            check_accent,
                                        );
                                        if cb_resp.clicked() {
                                            edited.toggle_checklist_line(li);
                                        }
                                        let mut rt = egui::RichText::new(line)
                                            .font(font.clone())
                                            .color(col);
                                        if edited.italic {
                                            rt = rt.italics();
                                        }
                                        if edited.underline {
                                            rt = rt.underline();
                                        }
                                        if checked {
                                            rt = rt.strikethrough();
                                        }
                                        let lbl_resp = ui.add(
                                            egui::Label::new(rt).sense(egui::Sense::click()),
                                        );
                                        if lbl_resp.clicked() {
                                            controller.selected_text_box = Some((page_idx, tb.id));
                                        }
                                    });
                                }
                            } else if !is_sel && edited.list_style != ListStyle::None {
                                let formatted = edited
                                    .text
                                    .split('\n')
                                    .enumerate()
                                    .map(|(li, line)| match edited.list_style {
                                        ListStyle::None => line.to_string(),
                                        ListStyle::Bulleted => format!("• {line}"),
                                        ListStyle::Numbered => format!("{}. {line}", li + 1),
                                        ListStyle::Checklist => {
                                            let checked = *edited
                                                .checklist_states
                                                .get(li)
                                                .unwrap_or(&false);
                                            if checked {
                                                format!("☑ {line}")
                                            } else {
                                                format!("☐ {line}")
                                            }
                                        }
                                    })
                                    .collect::<Vec<_>>()
                                    .join("\n");
                                let mut job = egui::text::LayoutJob::default();
                                job.halign = halign;
                                job.wrap.max_width = (size_dp.x - 8.0).max(1.0);
                                let fmt = egui::TextFormat {
                                    font_id: font,
                                    color: text_color,
                                    italics: edited.italic,
                                    underline: if edited.underline {
                                        egui::Stroke::new(1.0, text_color)
                                    } else {
                                        egui::Stroke::NONE
                                    },
                                    background: edited
                                        .highlight
                                        .map(to_color32)
                                        .unwrap_or(egui::Color32::TRANSPARENT),
                                    ..Default::default()
                                };
                                job.append(&formatted, 0.0, fmt);
                                let galley = ui.painter().layout_job(job);
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2((size_dp.x - 8.0).max(1.0), galley.size().y.max(16.0)),
                                    egui::Sense::click(),
                                );
                                let gx = match edited.align {
                                    TextAlign::Left => rect.min.x,
                                    TextAlign::Center => rect.center().x,
                                    TextAlign::Right => rect.max.x,
                                };
                                ui.painter().galley(egui::pos2(gx, rect.min.y), galley, text_color);
                                if resp.clicked() {
                                    controller.selected_text_box = Some((page_idx, tb.id));
                                }
                            } else {
                                let italic = edited.italic;
                                let underline = edited.underline;
                                let highlight = edited.highlight.map(to_color32);
                                let font_for_markers = font.clone();
                                let is_checklist = edited.list_style == ListStyle::Checklist;
                                let checks_clone = edited.checklist_states.clone();
                                let mut layouter =
                                    move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                        let mut job = egui::text::LayoutJob::default();
                                        job.halign = halign;
                                        job.wrap.max_width = wrap_width;
                                        let raw = buf.as_str();
                                        if !is_checklist {
                                            let fmt = egui::TextFormat {
                                                font_id: font.clone(),
                                                color: text_color,
                                                italics: italic,
                                                underline: if underline {
                                                    egui::Stroke::new(1.0, text_color)
                                                } else {
                                                    egui::Stroke::NONE
                                                },
                                                background: highlight
                                                    .unwrap_or(egui::Color32::TRANSPARENT),
                                                ..Default::default()
                                            };
                                            job.append(raw, 0.0, fmt);
                                        } else {
                                            let total_lines = raw.split('\n').count();
                                            for (li, line) in raw.split('\n').enumerate() {
                                                let checked = checks_clone
                                                    .get(li)
                                                    .copied()
                                                    .unwrap_or(false);
                                                let col = if checked {
                                                    super::muted_checked_color(text_color)
                                                } else {
                                                    text_color
                                                };
                                                let fmt = egui::TextFormat {
                                                    font_id: font.clone(),
                                                    color: col,
                                                    italics: italic,
                                                    underline: if underline {
                                                        egui::Stroke::new(1.0, col)
                                                    } else {
                                                        egui::Stroke::NONE
                                                    },
                                                    strikethrough: if checked {
                                                        egui::Stroke::new(1.2, col)
                                                    } else {
                                                        egui::Stroke::NONE
                                                    },
                                                    background: highlight
                                                        .unwrap_or(egui::Color32::TRANSPARENT),
                                                    ..Default::default()
                                                };
                                                job.append(line, 0.0, fmt.clone());
                                                if li + 1 < total_lines {
                                                    job.append("\n", 0.0, fmt);
                                                }
                                            }
                                        }
                                        ui.fonts_mut(|f| f.layout_job(job))
                                    };
                                let left_gutter = if edited.list_style != ListStyle::None
                                    && edited.align == TextAlign::Left
                                {
                                    (font_for_markers.size * 1.45).clamp(16.0, 40.0)
                                } else {
                                    0.0
                                };
                                let out = ui
                                    .horizontal(|ui| {
                                        if left_gutter > 0.0 {
                                            ui.add_space(left_gutter);
                                        }
                                        egui::TextEdit::multiline(&mut edited.text)
                                            .layouter(&mut layouter)
                                            .frame(egui::Frame::NONE)
                                            .align(match edited.align {
                                                TextAlign::Left => egui::Align2::LEFT_TOP,
                                                TextAlign::Center => egui::Align2::CENTER_TOP,
                                                TextAlign::Right => egui::Align2::RIGHT_TOP,
                                            })
                                            .text_color(text_color)
                                            .desired_width((size_dp.x - 8.0 - left_gutter).max(1.0))
                                            .show(ui)
                                    })
                                    .inner;
                                if edited.list_style != ListStyle::None {
                                    let check_accent = egui::Color32::from_rgb(52, 138, 248);
                                    let cb_sz = (font_for_markers.size * 0.92).clamp(10.0, 24.0);
                                    let marker_gap = 5.0;
                                    let draw_origin =
                                        out.galley_pos - egui::vec2(out.galley.rect.left(), 0.0);
                                    let mut line_idx = 0usize;
                                    let mut new_logical_line = true;
                                    let mut toggle_li: Option<usize> = None;
                                    for row in &out.galley.rows {
                                        if new_logical_line {
                                            let row_r = row.rect();
                                            let anchor_x =
                                                draw_origin.x + row_r.min.x - marker_gap;
                                            let anchor_y = draw_origin.y + row_r.center().y;
                                            if edited.list_style == ListStyle::Checklist {
                                                let checked = edited
                                                    .checklist_states
                                                    .get(line_idx)
                                                    .copied()
                                                    .unwrap_or(false);
                                                let cb_rect = egui::Rect::from_center_size(
                                                    egui::pos2(anchor_x - cb_sz * 0.5, anchor_y),
                                                    egui::vec2(cb_sz, cb_sz),
                                                );
                                                super::paint_obsidian_checkbox(
                                                    ui.painter(),
                                                    cb_rect,
                                                    checked,
                                                    text_color,
                                                    check_accent,
                                                );
                                                let cb_resp = ui.interact(
                                                    cb_rect.expand(4.0),
                                                    egui::Id::unique((
                                                        "tb_cb_edit",
                                                        pane_tag,
                                                        tb.id.0,
                                                        line_idx,
                                                    )),
                                                    egui::Sense::click(),
                                                );
                                                if cb_resp.clicked() {
                                                    toggle_li = Some(line_idx);
                                                }
                                            } else {
                                                let marker = match edited.list_style {
                                                    ListStyle::Bulleted => "•".to_owned(),
                                                    ListStyle::Numbered => {
                                                        format!("{}.", line_idx + 1)
                                                    }
                                                    _ => String::new(),
                                                };
                                                ui.painter().text(
                                                    egui::pos2(anchor_x, anchor_y),
                                                    egui::Align2::RIGHT_CENTER,
                                                    marker,
                                                    font_for_markers.clone(),
                                                    text_color,
                                                );
                                            }
                                            line_idx += 1;
                                        }
                                        new_logical_line = row.ends_with_newline;
                                    }
                                    if let Some(li) = toggle_li {
                                        edited.toggle_checklist_line(li);
                                    }
                                }
                                let resp = out.response;
                                if is_sel && ui_state.last_auto_focused_text_id != Some(tb.id.0) {
                                    resp.request_focus();
                                    ui_state.last_auto_focused_text_id = Some(tb.id.0);
                                }
                                if resp.clicked() || resp.gained_focus() {
                                    controller.selected_text_box = Some((page_idx, tb.id));
                                }
                                if edited.list_style == ListStyle::Checklist {
                                    edited.sync_checklist_len();
                                }
                            }
                        });
                });

            if &edited != tb {
                pending_text_updates.push((page_idx, tb.clone(), edited));
            }
        }
    }

    for (page_idx, before, after) in pending_text_updates {
        controller.undo_stack.execute(
            EditCommand::UpdateTextBox {
                page_idx,
                before,
                after,
            },
            &mut controller.document,
        );
    }
    for (page_idx, before, after) in pending_sticky_updates {
        let dx = after.rect.min_x - before.rect.min_x;
        let dy = after.rect.min_y - before.rect.min_y;
        let sid = after.id;
        controller.undo_stack.execute(
            EditCommand::UpdateStickyNote {
                page_idx,
                before,
                after,
            },
            &mut controller.document,
        );
        if dx.abs() > 1e-4 || dy.abs() > 1e-4 {
            if let Some(page) = controller.document.pages.get_mut(page_idx) {
                for stroke in &mut page.strokes {
                    if stroke.sticky_id == Some(sid) {
                        for pt in &mut stroke.points {
                            pt.x += dx;
                            pt.y += dy;
                        }
                        stroke.recompute_bounds();
                    }
                }
            }
        }
        controller.dirty_strokes = true;
    }
    for (page_idx, before, after) in pending_image_updates {
        controller.undo_stack.execute(
            EditCommand::UpdateImage {
                page_idx,
                before,
                after,
            },
            &mut controller.document,
        );
    }
    if let Some((page_idx, idx)) = pending_delete_text {
        if let Some(page) = controller.document.pages.get(page_idx) {
            if let Some(item) = page.text_boxes.get(idx).cloned() {
                controller.undo_stack.execute(
                    EditCommand::DeleteElements {
                        page_idx,
                        strokes: vec![],
                        text_boxes: vec![(idx, item)],
                        images: vec![],
                        sticky_notes: vec![],
                    },
                    &mut controller.document,
                );
                controller.dirty_strokes = true;
            }
        }
    }
    if let Some((page_idx, idx)) = pending_delete_sticky {
        if let Some(page) = controller.document.pages.get(page_idx) {
            if let Some(item) = page.sticky_notes.get(idx).cloned() {
                let attached_strokes: Vec<(usize, core_model::Stroke)> = page
                    .strokes
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.sticky_id == Some(item.id))
                    .map(|(si, s)| (si, s.clone()))
                    .collect();
                controller.undo_stack.execute(
                    EditCommand::DeleteElements {
                        page_idx,
                        strokes: attached_strokes,
                        text_boxes: vec![],
                        images: vec![],
                        sticky_notes: vec![(idx, item)],
                    },
                    &mut controller.document,
                );
                controller.dirty_strokes = true;
            }
        }
    }
    if let Some((page_idx, idx)) = pending_delete_image {
        if let Some(page) = controller.document.pages.get(page_idx) {
            if let Some(item) = page.images.get(idx).cloned() {
                controller.undo_stack.execute(
                    EditCommand::DeleteElements {
                        page_idx,
                        strokes: vec![],
                        text_boxes: vec![],
                        images: vec![(idx, item)],
                        sticky_notes: vec![],
                    },
                    &mut controller.document,
                );
                controller.dirty_strokes = true;
            }
        }
    }

    if controller.document.obsidian_canvas {
        render_obsidian_canvas_overlay(ctx, controller, pane_rect_px, pane_tag, ui_state);
    }
}
