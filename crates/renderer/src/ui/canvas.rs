use super::*;

/// Evaluates a cubic Bezier point at `t` in `0.0..=1.0`.
#[inline]
fn cubic_bezier_pt(
    p0: egui::Pos2,
    p1: egui::Pos2,
    p2: egui::Pos2,
    p3: egui::Pos2,
    t: f32,
) -> egui::Pos2 {
    let u = 1.0 - t;
    let tt = t * t;
    let uu = u * u;
    let uuu = uu * u;
    let ttt = tt * t;
    egui::pos2(
        uuu * p0.x + 3.0 * uu * t * p1.x + 3.0 * u * tt * p2.x + ttt * p3.x,
        uuu * p0.y + 3.0 * uu * t * p1.y + 3.0 * u * tt * p2.y + ttt * p3.y,
    )
}

fn draw_canvas_bezier_edge(
    painter: &egui::Painter,
    p0: egui::Pos2,
    n0: (f32, f32),
    p3: egui::Pos2,
    n3: (f32, f32),
    z: f32,
    color: egui::Color32,
    width: f32,
    arrow_end: bool,
) -> egui::Pos2 {
    let dist = p0.distance(p3);
    let ctrl_dist = (dist * 0.42).clamp(32.0 * z, 180.0 * z);
    let p1 = egui::pos2(p0.x + n0.0 * ctrl_dist, p0.y + n0.1 * ctrl_dist);
    let p2 = egui::pos2(p3.x + n3.0 * ctrl_dist, p3.y + n3.1 * ctrl_dist);
    let steps = 20usize;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        pts.push(cubic_bezier_pt(p0, p1, p2, p3, i as f32 / steps as f32));
    }
    painter.add(egui::Shape::line(pts, egui::Stroke::new(width, color)));
    if arrow_end {
        let dir = egui::vec2(-n3.0, -n3.1);
        let len = dir.length().max(1e-4);
        let ux = dir.x / len;
        let uy = dir.y / len;
        let px = -uy;
        let py = ux;
        let head_len = (10.0 * z).clamp(7.0, 18.0);
        let head_w = (5.5 * z).clamp(4.0, 10.0);
        let tip = p3;
        let left = egui::pos2(
            tip.x - ux * head_len + px * head_w,
            tip.y - uy * head_len + py * head_w,
        );
        let right = egui::pos2(
            tip.x - ux * head_len - px * head_w,
            tip.y - uy * head_len - py * head_w,
        );
        painter.add(egui::Shape::convex_polygon(
            vec![tip, left, right],
            color,
            egui::Stroke::NONE,
        ));
    }
    cubic_bezier_pt(p0, p1, p2, p3, 0.5)
}

pub(super) fn render_obsidian_canvas_overlay(
    ctx: &egui::Context,
    controller: &mut CanvasController,
    pane_rect_px: Rect,
    pane_tag: &str,
    ui_state: &mut UiState,
) {
    let density = controller.viewport.density.max(0.5);
    let scale = controller.viewport.scale_px_per_pt();
    let z = scale / density;
    let grid_step = controller.document.default_template.spacing_pt().max(1.0);
    let pane_offset_dp = egui::vec2(pane_rect_px.min_x / density, pane_rect_px.min_y / density);
    let pane_clip_dp = egui::Rect::from_min_size(
        egui::pos2(pane_offset_dp.x, pane_offset_dp.y),
        egui::vec2(pane_rect_px.width() / density, pane_rect_px.height() / density),
    );
    let world_to_dp = |wx: f32, wy: f32| -> egui::Pos2 {
        let (sx, sy) = controller.viewport.world_to_screen(wx, wy);
        egui::pos2(sx / density, sy / density) + pane_offset_dp
    };
    let dp_to_world = |p: egui::Pos2| -> (f32, f32) {
        let sx = (p.x - pane_offset_dp.x) * density;
        let sy = (p.y - pane_offset_dp.y) * density;
        controller.viewport.screen_to_world(sx, sy)
    };
    let dark = controller.document.effective_background(0) == PaperBackground::Dark
        || ui_state.dark_mode;
    let is_laser = controller.effective_tool() == ActiveTool::Laser;
    let card_surface = if dark {
        egui::Color32::from_rgba_unmultiplied(34, 38, 46, 240)
    } else {
        egui::Color32::from_rgba_unmultiplied(252, 252, 254, 246)
    };
    let text_primary = if dark {
        egui::Color32::from_rgb(236, 240, 246)
    } else {
        egui::Color32::from_rgb(28, 32, 40)
    };
    let text_muted = if dark {
        egui::Color32::from_rgb(156, 166, 184)
    } else {
        egui::Color32::from_rgb(100, 110, 126)
    };

    // Pass A: Render connecting Bezier edges on the background painter
    let bg_painter = ctx
        .layer_painter(egui::LayerId::background())
        .with_clip_rect(pane_clip_dp);
    let edges_snapshot = controller.document.canvas_board.edges.clone();
    let nodes_snapshot = controller.document.canvas_board.nodes.clone();
    let mut edge_midpoints = Vec::with_capacity(edges_snapshot.len());
    for edge in &edges_snapshot {
        let (Some(from_n), Some(to_n)) = (
            nodes_snapshot.iter().find(|n| n.id == edge.from_node),
            nodes_snapshot.iter().find(|n| n.id == edge.to_node),
        ) else {
            continue;
        };
        let (x0, y0) = edge.from_side.anchor_point(from_n.rect);
        let (x1, y1) = edge.to_side.anchor_point(to_n.rect);
        let p0 = world_to_dp(x0, y0);
        let p3 = world_to_dp(x1, y1);
        let is_sel = controller.selected_canvas_edge == Some(edge.id);
        let col = if is_sel {
            egui::Color32::from_rgb(52, 148, 252)
        } else {
            to_color32(edge.color.accent_color())
        };
        let width = if is_sel {
            (3.2 * z).clamp(2.0, 6.0)
        } else {
            (2.0 * z).clamp(1.2, 4.0)
        };
        let mid = draw_canvas_bezier_edge(
            &bg_painter,
            p0,
            edge.from_side.outward_normal(),
            p3,
            edge.to_side.outward_normal(),
            z,
            col,
            width,
            edge.arrow_end,
        );
        edge_midpoints.push((edge.clone(), mid, is_sel));
    }

    // Interactive midpoint badges for selecting/labeling edges
    for (edge, mid, is_sel) in edge_midpoints {
        if !pane_clip_dp.contains(mid) {
            continue;
        }
        let lbl_text = if edge.label.is_empty() {
            if is_sel { "Edge".to_string() } else { "·".to_string() }
        } else {
            edge.label.clone()
        };
        egui::Area::new(egui::Id::unique(("cedge", pane_tag, edge.id.0)))
            .interactable(!is_laser)
            .pivot(egui::Align2::CENTER_CENTER)
            .fixed_pos(mid)
            .constrain(false)
            .order(egui::Order::Background)
            .show(ctx, |ui| {
                ui.set_clip_rect(pane_clip_dp);
                ui.spacing_mut().interact_size = egui::vec2(20.0, 20.0);
                ui.spacing_mut().button_padding = egui::vec2(8.0, 3.0);
                let btn = egui::Button::new(
                    egui::RichText::new(lbl_text)
                        .size(11.0)
                        .color(if is_sel {
                            egui::Color32::WHITE
                        } else {
                            text_primary
                        }),
                )
                .wrap_mode(egui::TextWrapMode::Extend)
                .fill(if is_sel {
                    egui::Color32::from_rgb(38, 128, 248)
                } else if dark {
                    egui::Color32::from_rgba_unmultiplied(36, 42, 52, 225)
                } else {
                    egui::Color32::from_rgba_unmultiplied(245, 247, 250, 235)
                })
                .corner_radius(egui::CornerRadius::same(8))
                .min_size(egui::vec2(20.0, 20.0));
                if ui.add(btn).clicked() {
                    controller.selected_canvas_edge = Some(edge.id);
                    controller.selected_canvas_node = None;
                }
            });
    }

    // Live preview curve while dragging from a connection port
    let pointer_pos = ctx.input(|i| i.pointer.interact_pos().or_else(|| i.pointer.latest_pos()));
    let any_down = ctx.input(|i| i.pointer.any_down());
    if let Some((src_id, src_side)) = ui_state.canvas_connecting_from {
        if let Some(src_node) = nodes_snapshot.iter().find(|n| n.id == src_id) {
            let (sx0, sy0) = src_side.anchor_point(src_node.rect);
            let p0 = world_to_dp(sx0, sy0);
            if let Some(cur) = pointer_pos {
                let p3_w = dp_to_world(cur);
                let n3 = (
                    (sx0 - p3_w.0).signum() * 0.5,
                    (sy0 - p3_w.1).signum() * 0.5,
                );
                draw_canvas_bezier_edge(
                    &bg_painter,
                    p0,
                    src_side.outward_normal(),
                    cur,
                    n3,
                    z,
                    egui::Color32::from_rgb(56, 162, 255),
                    2.5,
                    true,
                );
            }
        }
        if !any_down {
            if let Some(release_pos) = pointer_pos {
                let (wx, wy) = dp_to_world(release_pos);
                let target_opt = nodes_snapshot.iter().rev().find(|n| {
                    if n.id == src_id || n.is_group() {
                        return false;
                    }
                    let tl = world_to_dp(n.rect.min_x, n.rect.min_y);
                    let br = world_to_dp(n.rect.max_x, n.rect.max_y);
                    egui::Rect::from_min_max(tl, br)
                        .expand(18.0)
                        .contains(release_pos)
                });
                if let Some(target) = target_opt {
                    let to_side = CanvasBoard::nearest_side(target.rect, wx, wy);
                    let before = controller.document.canvas_board.clone();
                    let mut after = before.clone();
                    let eid = controller.id_gen.next_canvas_edge_id();
                    after.edges.push(CanvasEdge {
                        id: eid,
                        from_node: src_id,
                        from_side: src_side,
                        to_node: target.id,
                        to_side,
                        label: String::new(),
                        color: CanvasColor::Cyan,
                        arrow_end: true,
                    });
                    controller
                        .undo_stack
                        .execute(EditCommand::UpdateCanvas { before, after }, &mut controller.document);
                    controller.selected_canvas_edge = Some(eid);
                    controller.selected_canvas_node = None;
                    controller.dirty_strokes = true;
                }
            }
            ui_state.canvas_connecting_from = None;
        }
    }

    // Track mutations to commit once per interaction
    let mut commit_board: Option<(CanvasBoard, CanvasBoard)> = None;
    let mut open_linked_note: Option<(NoteId, NoteId)> = None;
    let mut delete_node_id: Option<CanvasNodeId> = None;

    // Pass B (Groups first) then Pass C (Cards & NoteLinks)
    let ordered_indices: Vec<usize> = nodes_snapshot
        .iter()
        .enumerate()
        .filter(|(_, n)| n.is_group())
        .map(|(i, _)| i)
        .chain(
            nodes_snapshot
                .iter()
                .enumerate()
                .filter(|(_, n)| !n.is_group())
                .map(|(i, _)| i),
        )
        .collect();

    for n_idx in ordered_indices {
        let node = nodes_snapshot[n_idx].clone();
        let tl = world_to_dp(node.rect.min_x, node.rect.min_y);
        let size_dp = egui::vec2(
            (node.rect.width() * z).max(16.0),
            (node.rect.height() * z).max(16.0),
        );
        let node_rect_dp = egui::Rect::from_min_size(tl, size_dp);
        if !pane_clip_dp.intersects(node_rect_dp.expand(24.0)) {
            continue;
        }
        let is_sel = controller.selected_canvas_node == Some(node.id);
        let accent = to_color32(node.color.accent_color());
        let corner = egui::CornerRadius::same((8.0 * z).clamp(2.0, 14.0) as u8);

        if node.is_group() {
            let group_label = match &node.kind {
                CanvasNodeKind::Group { label } => label.clone(),
                _ => String::new(),
            };
            let fill = egui::Color32::from_rgba_unmultiplied(
                accent.r(),
                accent.g(),
                accent.b(),
                if is_sel { 44 } else { 26 },
            );
            egui::Area::new(egui::Id::unique(("cgroup", pane_tag, node.id.0)))
                .interactable(!is_laser)
                .fixed_pos(tl)
                .constrain(false)
                .order(egui::Order::Background)
                .show(ctx, |ui| {
                    ui.set_clip_rect(pane_clip_dp);
                    let (area_rect, _) = ui.allocate_exact_size(size_dp, egui::Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(area_rect, corner, fill);
                    p.rect_stroke(
                        area_rect,
                        corner,
                        egui::Stroke::new(if is_sel { 2.4 } else { 1.4 }, accent),
                        egui::StrokeKind::Inside,
                    );
                    let header_h = (26.0 * z).max(4.0);
                    let bar_rect = egui::Rect::from_min_size(
                        area_rect.min,
                        egui::vec2(area_rect.width(), header_h),
                    );
                    let drag_resp = ui.interact(
                        bar_rect,
                        egui::Id::unique(("cgroup_drag", pane_tag, node.id.0)),
                        if is_laser {
                            egui::Sense::hover()
                        } else {
                            egui::Sense::drag()
                        },
                    );
                    if drag_resp.is_pointer_button_down_on() {
                        controller.selected_canvas_node = Some(node.id);
                        controller.selected_canvas_edge = None;
                    }
                    if drag_resp.drag_started() {
                        controller.selected_canvas_node = Some(node.id);
                        controller.selected_canvas_edge = None;
                        ui_state.canvas_drag_snapshot =
                            Some(controller.document.canvas_board.clone());
                        let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                        ctx.data_mut(|d| {
                            d.insert_temp(snap_key, (node.rect.min_x, node.rect.min_y, 0.0_f32, 0.0_f32));
                        });
                    }
                    if drag_resp.dragged() {
                        let d = drag_resp.drag_delta() * density / scale;
                        let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                        let state = ctx.data_mut(|data| {
                            let mut st = data
                                .get_temp::<(f32, f32, f32, f32)>(snap_key)
                                .unwrap_or((node.rect.min_x, node.rect.min_y, 0.0, 0.0));
                            st.2 += d.x;
                            st.3 += d.y;
                            data.insert_temp(snap_key, st);
                            st
                        });
                        if let Some(cur) = controller.document.canvas_board.node(node.id) {
                            let target_x = core_model::snap_to_grid(state.0 + state.2, grid_step);
                            let target_y = core_model::snap_to_grid(state.1 + state.3, grid_step);
                            let sdx = target_x - cur.rect.min_x;
                            let sdy = target_y - cur.rect.min_y;
                            if sdx.abs() > 0.0 || sdy.abs() > 0.0 {
                                controller
                                    .document
                                    .canvas_board
                                    .translate_node(node.id, sdx, sdy);
                            }
                        }
                        controller.dirty_strokes = true;
                    }
                    if drag_resp.drag_stopped() {
                        let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                        ctx.data_mut(|data| data.remove::<(f32, f32, f32, f32)>(snap_key));
                        controller
                            .document
                            .canvas_board
                            .snap_node_position(node.id, grid_step);
                        if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                            commit_board =
                                Some((before, controller.document.canvas_board.clone()));
                        }
                    }

                    p.rect_filled(
                        bar_rect.shrink2(egui::vec2(1.0, 1.0)),
                        egui::CornerRadius {
                            nw: corner.nw,
                            ne: corner.ne,
                            sw: 0,
                            se: 0,
                        },
                        egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 38),
                    );

                    let mut lbl_ui = ui.new_child(egui::UiBuilder::new().max_rect(
                        bar_rect.shrink2(egui::vec2(8.0 * z, 2.0 * z)),
                    ));
                    lbl_ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(if is_sel { "Move" } else { group_label.as_str() })
                                .strong()
                                .size((12.0 * z).max(1.0))
                                .color(accent),
                        );
                        if is_sel {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn_h = (header_h - 4.0).clamp(18.0, 32.0);
                                if crate::icons::close_icon_btn_sized(
                                    ui,
                                    egui::vec2(btn_h, btn_h),
                                    dark,
                                    "Delete group",
                                )
                                .clicked()
                                {
                                    delete_node_id = Some(node.id);
                                }
                            });
                        }
                    });

                    if is_sel {
                        let title_h = (22.0 * z).max(4.0);
                        let title_rect = egui::Rect::from_min_size(
                            egui::pos2(area_rect.min.x + 8.0 * z, area_rect.min.y + header_h + 4.0),
                            egui::vec2((area_rect.width() - 16.0 * z).max(40.0), title_h),
                        );
                        let mut edit_lbl = group_label.clone();
                        let mut t_ui = ui.new_child(egui::UiBuilder::new().max_rect(title_rect));
                        let resp = t_ui.add(
                            egui::TextEdit::singleline(&mut edit_lbl)
                                .frame(egui::Frame::NONE)
                                .text_color(accent)
                                .hint_text("Group label")
                                .desired_width(title_rect.width()),
                        );
                        if resp.changed() {
                            if let Some(slot) =
                                controller.document.canvas_board.node_mut(node.id)
                            {
                                if let CanvasNodeKind::Group { label } = &mut slot.kind {
                                    *label = edit_lbl;
                                }
                            }
                        }
                    }

                    if is_sel {
                        let rh = 20.0;
                        let r_rect = egui::Rect::from_min_size(
                            area_rect.max - egui::vec2(rh, rh),
                            egui::vec2(rh, rh),
                        );
                        let r_resp = ui.interact(
                            r_rect,
                            egui::Id::unique(("cgroup_res", pane_tag, node.id.0)),
                            egui::Sense::drag(),
                        );
                        ui.painter().circle_filled(r_rect.center(), 5.5, accent);
                        if r_resp.drag_started() {
                            ui_state.canvas_drag_snapshot =
                                Some(controller.document.canvas_board.clone());
                            let snap_key = egui::Id::unique(("cnode_snap_resize", pane_tag, node.id.0));
                            ctx.data_mut(|data| {
                                data.insert_temp(snap_key, (node.rect.width(), node.rect.height(), 0.0_f32, 0.0_f32));
                            });
                        }
                        if r_resp.dragged() {
                            let d = r_resp.drag_delta() * density / scale;
                            let snap_key = egui::Id::unique(("cnode_snap_resize", pane_tag, node.id.0));
                            let state = ctx.data_mut(|data| {
                                let mut st = data
                                    .get_temp::<(f32, f32, f32, f32)>(snap_key)
                                    .unwrap_or((node.rect.width(), node.rect.height(), 0.0, 0.0));
                                st.2 += d.x;
                                st.3 += d.y;
                                data.insert_temp(snap_key, st);
                                st
                            });
                            if let Some(slot) =
                                controller.document.canvas_board.node_mut(node.id)
                            {
                                let nw = core_model::snap_to_grid(state.0 + state.2, grid_step).max(160.0);
                                let nh = core_model::snap_to_grid(state.1 + state.3, grid_step).max(120.0);
                                slot.rect.max_x = slot.rect.min_x + nw;
                                slot.rect.max_y = slot.rect.min_y + nh;
                            }
                        }
                        if r_resp.drag_stopped() {
                            let snap_key = egui::Id::unique(("cnode_snap_resize", pane_tag, node.id.0));
                            ctx.data_mut(|data| data.remove::<(f32, f32, f32, f32)>(snap_key));
                            controller
                                .document
                                .canvas_board
                                .snap_node_size(node.id, grid_step, 160.0, 120.0);
                            if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                                commit_board =
                                    Some((before, controller.document.canvas_board.clone()));
                            }
                        }
                    }
                });
            continue;
        }

        // Card or NoteLink node
        egui::Area::new(egui::Id::unique(("cnode", pane_tag, node.id.0)))
            .interactable(!is_laser)
            .fixed_pos(tl)
            .constrain(false)
            .order(egui::Order::Background)
            .show(ctx, |ui| {
                ui.set_clip_rect(pane_clip_dp);
                let (area_rect, _) = ui.allocate_exact_size(size_dp, egui::Sense::hover());
                let p = ui.painter();
                p.rect_filled(area_rect, corner, card_surface);
                p.rect_stroke(
                    area_rect,
                    corner,
                    egui::Stroke::new(
                        if is_sel { 2.0 } else { 1.0 },
                        if is_sel {
                            egui::Color32::from_rgb(56, 148, 255)
                        } else {
                            accent
                        },
                    ),
                    egui::StrokeKind::Inside,
                );

                let pad = (8.0 * z).max(1.0);
                let header_h = (26.0 * z).max(4.0);
                let bar_rect = egui::Rect::from_min_size(
                    area_rect.min,
                    egui::vec2(area_rect.width(), header_h),
                );
                let drag_resp = ui.interact(
                    bar_rect,
                    egui::Id::unique(("cnode_drag", pane_tag, node.id.0)),
                    if is_laser {
                        egui::Sense::hover()
                    } else {
                        egui::Sense::drag()
                    },
                );
                if drag_resp.is_pointer_button_down_on() {
                    controller.selected_canvas_node = Some(node.id);
                    controller.selected_canvas_edge = None;
                }
                if drag_resp.drag_started() {
                    controller.selected_canvas_node = Some(node.id);
                    controller.selected_canvas_edge = None;
                    ui_state.canvas_drag_snapshot =
                        Some(controller.document.canvas_board.clone());
                    let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                    ctx.data_mut(|data| {
                        data.insert_temp(snap_key, (node.rect.min_x, node.rect.min_y, 0.0_f32, 0.0_f32));
                    });
                }
                if drag_resp.dragged() {
                    let d = drag_resp.drag_delta() * density / scale;
                    let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                    let state = ctx.data_mut(|data| {
                        let mut st = data
                            .get_temp::<(f32, f32, f32, f32)>(snap_key)
                            .unwrap_or((node.rect.min_x, node.rect.min_y, 0.0, 0.0));
                        st.2 += d.x;
                        st.3 += d.y;
                        data.insert_temp(snap_key, st);
                        st
                    });
                    if let Some(cur) = controller.document.canvas_board.node(node.id) {
                        let target_x = core_model::snap_to_grid(state.0 + state.2, grid_step);
                        let target_y = core_model::snap_to_grid(state.1 + state.3, grid_step);
                        let sdx = target_x - cur.rect.min_x;
                        let sdy = target_y - cur.rect.min_y;
                        if sdx.abs() > 0.0 || sdy.abs() > 0.0 {
                            controller
                                .document
                                .canvas_board
                                .translate_node(node.id, sdx, sdy);
                        }
                    }
                    controller.dirty_strokes = true;
                }
                if drag_resp.drag_stopped() {
                    let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                    ctx.data_mut(|data| data.remove::<(f32, f32, f32, f32)>(snap_key));
                    controller
                        .document
                        .canvas_board
                        .snap_node_position(node.id, grid_step);
                    if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                        commit_board = Some((before, controller.document.canvas_board.clone()));
                    }
                }

                let content_rect = egui::Rect::from_min_max(
                    egui::pos2(area_rect.min.x + pad, area_rect.min.y + header_h + pad * 0.5),
                    egui::pos2(
                        (area_rect.max.x - pad).max(area_rect.min.x + pad + 1.0),
                        (area_rect.max.y - pad).max(area_rect.min.y + header_h + pad),
                    ),
                );

                match &node.kind {
                    CanvasNodeKind::Card { title, body, style } => {
                        let card_text_col = style.color.map(to_color32).unwrap_or(text_primary);
                        let card_hl_col = style.highlight.map(to_color32);
                        let card_family = super::rich_font_family(style.font_family, style.bold);
                        let card_halign = match style.align {
                            TextAlign::Left => egui::Align::Min,
                            TextAlign::Center => egui::Align::Center,
                            TextAlign::Right => egui::Align::Max,
                        };
                        let card_font_sz = (style.font_size_pt * z).clamp(1.0, 128.0);
                        let card_font = egui::FontId::new(card_font_sz, card_family.clone());
                        let title_font = egui::FontId::new((card_font_sz * 1.08).max(1.0), card_family);
                        let style_italic = style.italic;
                        let style_underline = style.underline;

                        if is_sel {
                            let mut hdr_ui = ui.new_child(egui::UiBuilder::new().max_rect(
                                bar_rect.shrink2(egui::vec2(pad, (2.0 * z).max(0.5))),
                            ));
                            hdr_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn_h = (header_h - 4.0).clamp(18.0, 32.0);
                                if crate::icons::close_icon_btn_sized(
                                    ui,
                                    egui::vec2(btn_h, btn_h),
                                    dark,
                                    "Delete node",
                                )
                                .clicked()
                                {
                                    delete_node_id = Some(node.id);
                                }
                            });
                        }

                        let body_drag_id = egui::Id::unique(("cnode_body_drag", pane_tag, node.id.0));
                        let dragging_body = ctx.is_being_dragged(body_drag_id);
                        let show_editors = is_sel && !dragging_body;

                        let inner_rect = area_rect.shrink(pad);
                        let combined_text = if !title.trim().is_empty() && !body.trim().is_empty() {
                            format!("{title}\n{body}")
                        } else if !title.trim().is_empty() {
                            title.clone()
                        } else {
                            body.clone()
                        };
                        let _ = title_font;

                        let check_accent = egui::Color32::from_rgb(52, 138, 248);
                        let cb_size = (card_font_sz * 0.92).clamp(10.0, 24.0);
                        let mut toggle_check_line: Option<usize> = None;

                        if show_editors {
                            let mut b_edit = combined_text;
                            let left_gutter = if style.list_style != ListStyle::None
                                && style.align == TextAlign::Left
                            {
                                (card_font_sz * 1.45).clamp(16.0, 40.0)
                            } else {
                                0.0
                            };
                            let edit_rect = egui::Rect::from_min_max(
                                egui::pos2(
                                    (inner_rect.min.x + left_gutter).min(inner_rect.max.x - 4.0),
                                    inner_rect.min.y,
                                ),
                                inner_rect.max,
                            );
                            let mut b_ui = ui.new_child(egui::UiBuilder::new().max_rect(edit_rect));
                            let bf = card_font.clone();
                            let is_checklist = style.list_style == ListStyle::Checklist;
                            let checks_clone = style.checklist_states.clone();
                            let strike_w = (1.2 * z).clamp(1.0, 2.5);
                            let mut b_layouter =
                                move |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
                                    let mut job = egui::text::LayoutJob::default();
                                    job.halign = card_halign;
                                    job.wrap.max_width = wrap_width;
                                    let raw = buf.as_str();
                                    if !is_checklist {
                                        let fmt = egui::TextFormat {
                                            font_id: bf.clone(),
                                            color: card_text_col,
                                            italics: style_italic,
                                            underline: if style_underline {
                                                egui::Stroke::new(1.0, card_text_col)
                                            } else {
                                                egui::Stroke::NONE
                                            },
                                            background: card_hl_col
                                                .unwrap_or(egui::Color32::TRANSPARENT),
                                            ..Default::default()
                                        };
                                        job.append(raw, 0.0, fmt);
                                    } else {
                                        let total_lines = raw.split('\n').count();
                                        for (li, line) in raw.split('\n').enumerate() {
                                            let checked =
                                                checks_clone.get(li).copied().unwrap_or(false);
                                            let col = if checked {
                                                super::muted_checked_color(card_text_col)
                                            } else {
                                                card_text_col
                                            };
                                            let fmt = egui::TextFormat {
                                                font_id: bf.clone(),
                                                color: col,
                                                italics: style_italic,
                                                underline: if style_underline {
                                                    egui::Stroke::new(1.0, col)
                                                } else {
                                                    egui::Stroke::NONE
                                                },
                                                strikethrough: if checked {
                                                    egui::Stroke::new(strike_w, col)
                                                } else {
                                                    egui::Stroke::NONE
                                                },
                                                background: card_hl_col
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
                            let b_out = egui::TextEdit::multiline(&mut b_edit)
                                .layouter(&mut b_layouter)
                                .frame(egui::Frame::NONE)
                                .margin(egui::Margin::ZERO)
                                .align(match style.align {
                                    TextAlign::Left => egui::Align2::LEFT_CENTER,
                                    TextAlign::Center => egui::Align2::CENTER_CENTER,
                                    TextAlign::Right => egui::Align2::RIGHT_CENTER,
                                })
                                .text_color(card_text_col)
                                .hint_text("Type text...")
                                .desired_width(edit_rect.width())
                                .min_size(edit_rect.size())
                                .show(&mut b_ui);
                            if style.list_style != ListStyle::None {
                                let clip = ui
                                    .painter()
                                    .with_clip_rect(pane_clip_dp.intersect(inner_rect));
                                let marker_gap = (6.0 * z).max(4.0);
                                let draw_origin =
                                    b_out.galley_pos - egui::vec2(b_out.galley.rect.left(), 0.0);
                                let mut line_idx = 0usize;
                                let mut new_logical_line = true;
                                for row in &b_out.galley.rows {
                                    if new_logical_line {
                                        let row_r = row.rect();
                                        let anchor_x = if style.align == TextAlign::Left {
                                            edit_rect.min.x - marker_gap
                                        } else {
                                            draw_origin.x + row_r.min.x - marker_gap
                                        };
                                        let anchor_y = draw_origin.y + row_r.center().y;
                                        if style.list_style == ListStyle::Checklist {
                                            let checked = style
                                                .checklist_states
                                                .get(line_idx)
                                                .copied()
                                                .unwrap_or(false);
                                            let cb_rect = egui::Rect::from_center_size(
                                                egui::pos2(anchor_x - cb_size * 0.5, anchor_y),
                                                egui::vec2(cb_size, cb_size),
                                            );
                                            super::paint_obsidian_checkbox(
                                                &clip,
                                                cb_rect,
                                                checked,
                                                card_text_col,
                                                check_accent,
                                            );
                                            let cb_resp = ui.interact(
                                                cb_rect.expand(4.0),
                                                egui::Id::unique((
                                                    "cnode_cb_edit",
                                                    pane_tag,
                                                    node.id.0,
                                                    line_idx,
                                                )),
                                                egui::Sense::click(),
                                            );
                                            if cb_resp.clicked() {
                                                toggle_check_line = Some(line_idx);
                                            }
                                        } else {
                                            let marker = match style.list_style {
                                                ListStyle::Bulleted => "•".to_owned(),
                                                ListStyle::Numbered => {
                                                    format!("{}.", line_idx + 1)
                                                }
                                                _ => String::new(),
                                            };
                                            clip.text(
                                                egui::pos2(anchor_x, anchor_y),
                                                egui::Align2::RIGHT_CENTER,
                                                marker,
                                                card_font.clone(),
                                                card_text_col,
                                            );
                                        }
                                        line_idx += 1;
                                    }
                                    new_logical_line = row.ends_with_newline;
                                }
                            }
                            let b_resp = b_out.response;
                            if b_resp.changed() {
                                if let Some(slot) =
                                    controller.document.canvas_board.node_mut(node.id)
                                {
                                    if let CanvasNodeKind::Card { title, body, .. } = &mut slot.kind {
                                        title.clear();
                                        *body = b_edit;
                                    }
                                }
                            }
                        } else {
                            let b_raw = combined_text.trim();
                            let is_checklist = style.list_style == ListStyle::Checklist;
                            let left_gutter = if is_checklist && style.align == TextAlign::Left {
                                (card_font_sz * 1.45).clamp(16.0, 40.0)
                            } else {
                                0.0
                            };
                            let text_rect = egui::Rect::from_min_max(
                                egui::pos2(
                                    (inner_rect.min.x + left_gutter).min(inner_rect.max.x - 4.0),
                                    inner_rect.min.y,
                                ),
                                inner_rect.max,
                            );
                            let wrap_w = text_rect.width().max(4.0);
                            let mut job = egui::text::LayoutJob::default();
                            job.halign = card_halign;
                            job.wrap.max_width = wrap_w;
                            let strike_w = (1.2 * z).clamp(1.0, 2.5);
                            if is_checklist {
                                let total_lines = b_raw.split('\n').count();
                                for (li, line) in b_raw.split('\n').enumerate() {
                                    let checked =
                                        style.checklist_states.get(li).copied().unwrap_or(false);
                                    let col = if checked {
                                        super::muted_checked_color(card_text_col)
                                    } else {
                                        card_text_col
                                    };
                                    let fmt = egui::TextFormat {
                                        font_id: card_font.clone(),
                                        color: col,
                                        italics: style_italic,
                                        underline: if style_underline {
                                            egui::Stroke::new(1.0, col)
                                        } else {
                                            egui::Stroke::NONE
                                        },
                                        strikethrough: if checked {
                                            egui::Stroke::new(strike_w, col)
                                        } else {
                                            egui::Stroke::NONE
                                        },
                                        background: card_hl_col
                                            .unwrap_or(egui::Color32::TRANSPARENT),
                                        ..Default::default()
                                    };
                                    job.append(line, 0.0, fmt.clone());
                                    if li + 1 < total_lines {
                                        job.append("\n", 0.0, fmt);
                                    }
                                }
                            } else {
                                let b_text = if b_raw.is_empty()
                                    || style.list_style == ListStyle::None
                                {
                                    b_raw.to_string()
                                } else {
                                    b_raw
                                        .split('\n')
                                        .enumerate()
                                        .map(|(li, line)| match style.list_style {
                                            ListStyle::None => line.to_string(),
                                            ListStyle::Bulleted => format!("• {line}"),
                                            ListStyle::Numbered => format!("{}. {line}", li + 1),
                                            ListStyle::Checklist => line.to_string(),
                                        })
                                        .collect::<Vec<_>>()
                                        .join("\n")
                                };
                                let fmt = egui::TextFormat {
                                    font_id: card_font,
                                    color: card_text_col,
                                    italics: style_italic,
                                    underline: if style_underline {
                                        egui::Stroke::new(1.0, card_text_col)
                                    } else {
                                        egui::Stroke::NONE
                                    },
                                    background: card_hl_col.unwrap_or(egui::Color32::TRANSPARENT),
                                    ..Default::default()
                                };
                                job.append(&b_text, 0.0, fmt);
                            }

                            let galley_opt = if !b_raw.is_empty() {
                                Some(ui.painter().layout_job(job))
                            } else {
                                None
                            };
                            let mut cb_hit_rects: Vec<(usize, egui::Rect, bool)> = Vec::new();
                            if let Some(ref g) = galley_opt {
                                let gx = match style.align {
                                    TextAlign::Left => text_rect.min.x,
                                    TextAlign::Center => text_rect.center().x,
                                    TextAlign::Right => text_rect.max.x,
                                };
                                let gy = text_rect.center().y - g.size().y * 0.5;
                                if is_checklist {
                                    let marker_gap = (6.0 * z).max(4.0);
                                    let mut line_idx = 0usize;
                                    let mut new_logical_line = true;
                                    for row in &g.rows {
                                        if new_logical_line {
                                            let row_r = row.rect();
                                            let checked = style
                                                .checklist_states
                                                .get(line_idx)
                                                .copied()
                                                .unwrap_or(false);
                                            let anchor_x = if style.align == TextAlign::Left {
                                                text_rect.min.x - marker_gap
                                            } else {
                                                gx + row_r.min.x - marker_gap
                                            };
                                            let anchor_y = gy + row_r.center().y;
                                            let cb_rect = egui::Rect::from_center_size(
                                                egui::pos2(anchor_x - cb_size * 0.5, anchor_y),
                                                egui::vec2(cb_size, cb_size),
                                            );
                                            cb_hit_rects.push((line_idx, cb_rect, checked));
                                            line_idx += 1;
                                        }
                                        new_logical_line = row.ends_with_newline;
                                    }
                                }
                                if !is_laser {
                                    for &(li, cb_rect, _) in &cb_hit_rects {
                                        let cb_resp = ui.interact(
                                            cb_rect.expand(4.0),
                                            egui::Id::unique((
                                                "cnode_cb_view",
                                                pane_tag,
                                                node.id.0,
                                                li,
                                            )),
                                            egui::Sense::click(),
                                        );
                                        if cb_resp.clicked() {
                                            toggle_check_line = Some(li);
                                        }
                                    }
                                }
                            }

                            let b_drag = ui.interact(
                                inner_rect,
                                body_drag_id,
                                if is_laser {
                                    egui::Sense::hover()
                                } else {
                                    egui::Sense::click_and_drag()
                                },
                            );
                            if b_drag.clicked() && toggle_check_line.is_none() {
                                controller.selected_canvas_node = Some(node.id);
                                controller.selected_canvas_edge = None;
                            }
                            if b_drag.drag_started() {
                                controller.selected_canvas_node = Some(node.id);
                                controller.selected_canvas_edge = None;
                                ui_state.canvas_drag_snapshot =
                                    Some(controller.document.canvas_board.clone());
                                let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                                ctx.data_mut(|data| {
                                    data.insert_temp(snap_key, (node.rect.min_x, node.rect.min_y, 0.0_f32, 0.0_f32));
                                });
                            }
                            if b_drag.dragged() {
                                let d = b_drag.drag_delta() * density / scale;
                                let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                                let state = ctx.data_mut(|data| {
                                    let mut st = data
                                        .get_temp::<(f32, f32, f32, f32)>(snap_key)
                                        .unwrap_or((node.rect.min_x, node.rect.min_y, 0.0, 0.0));
                                    st.2 += d.x;
                                    st.3 += d.y;
                                    data.insert_temp(snap_key, st);
                                    st
                                });
                                if let Some(cur) = controller.document.canvas_board.node(node.id) {
                                    let target_x = core_model::snap_to_grid(state.0 + state.2, grid_step);
                                    let target_y = core_model::snap_to_grid(state.1 + state.3, grid_step);
                                    let sdx = target_x - cur.rect.min_x;
                                    let sdy = target_y - cur.rect.min_y;
                                    if sdx.abs() > 0.0 || sdy.abs() > 0.0 {
                                        controller
                                            .document
                                            .canvas_board
                                            .translate_node(node.id, sdx, sdy);
                                    }
                                }
                                controller.dirty_strokes = true;
                            }
                            if b_drag.drag_stopped() {
                                let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                                ctx.data_mut(|data| data.remove::<(f32, f32, f32, f32)>(snap_key));
                                controller
                                    .document
                                    .canvas_board
                                    .snap_node_position(node.id, grid_step);
                                if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                                    commit_board =
                                        Some((before, controller.document.canvas_board.clone()));
                                }
                            }

                            if let Some(g) = galley_opt {
                                let gx = match style.align {
                                    TextAlign::Left => text_rect.min.x,
                                    TextAlign::Center => text_rect.center().x,
                                    TextAlign::Right => text_rect.max.x,
                                };
                                let gy = text_rect.center().y - g.size().y * 0.5;
                                let clip = ui
                                    .painter()
                                    .with_clip_rect(pane_clip_dp.intersect(inner_rect));
                                clip.galley(egui::pos2(gx, gy), g, card_text_col);
                                for &(_, cb_rect, checked) in &cb_hit_rects {
                                    super::paint_obsidian_checkbox(
                                        &clip,
                                        cb_rect,
                                        checked,
                                        card_text_col,
                                        check_accent,
                                    );
                                }
                            }
                        }

                        if let Some(li) = toggle_check_line {
                            if let Some(slot) =
                                controller.document.canvas_board.node_mut(node.id)
                            {
                                if let CanvasNodeKind::Card { style, .. } = &mut slot.kind {
                                    style.toggle_checklist_line(li);
                                    controller.dirty_strokes = true;
                                }
                            }
                        }
                    }
                    CanvasNodeKind::NoteLink {
                        note_id,
                        title_cache,
                    } => {
                        let meta_opt = ui_state
                            .cached_all_notes
                            .iter()
                            .find(|n| n.note_id == *note_id)
                            .cloned();
                        let display_title = meta_opt
                            .as_ref()
                            .map(|m| m.title.as_str())
                            .unwrap_or(title_cache.as_str());
                        let hdr_clip = pane_clip_dp.intersect(bar_rect);
                        let title_galley = ui.painter().layout_no_wrap(
                            format!("[Note] {display_title}"),
                            egui::FontId::proportional((12.0 * z).max(1.0)),
                            text_primary,
                        );
                        let title_pos = egui::pos2(
                            bar_rect.min.x + pad,
                            bar_rect.center().y - title_galley.size().y * 0.5,
                        );
                        ui.painter()
                            .with_clip_rect(hdr_clip)
                            .galley(title_pos, title_galley, text_primary);
                        if is_sel {
                            let mut hdr_ui = ui.new_child(egui::UiBuilder::new().max_rect(
                                bar_rect.shrink2(egui::vec2(pad, (2.0 * z).max(0.5))),
                            ));
                            hdr_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn_h = (header_h - 4.0).clamp(18.0, 32.0);
                                if crate::icons::close_icon_btn_sized(
                                    ui,
                                    egui::vec2(btn_h, btn_h),
                                    dark,
                                    "Delete node",
                                )
                                .clicked()
                                {
                                    delete_node_id = Some(node.id);
                                }
                            });
                        }

                        let mut b_ui = ui.new_child(egui::UiBuilder::new().max_rect(content_rect));
                        let footer_h = (22.0 * z).max(1.0);
                        let thumb_h = (content_rect.height() - footer_h).max(1.0);
                        let thumb_corner = (4.0 * z).max(0.0);
                        let (thumb_rect, thumb_resp) = b_ui.allocate_exact_size(
                            egui::vec2(content_rect.width(), thumb_h),
                            if is_laser {
                                egui::Sense::hover()
                            } else {
                                egui::Sense::click_and_drag()
                            },
                        );
                        let tp = b_ui.painter_at(thumb_rect);
                        if let Some(thumb) = ui_state.cached_thumbs.get(note_id).cloned() {
                            paint_thumb_summary(
                                &tp,
                                thumb_rect,
                                thumb_corner,
                                (1.1 * z).max(0.5),
                                &thumb,
                                ui_state,
                            );
                        } else {
                            tp.rect_filled(
                                thumb_rect,
                                thumb_corner,
                                if dark {
                                    egui::Color32::from_rgb(48, 54, 64)
                                } else {
                                    egui::Color32::from_gray(236)
                                },
                            );
                        }
                        tp.rect_stroke(
                            thumb_rect,
                            thumb_corner,
                            egui::Stroke::new((1.0 * z).max(0.5), egui::Color32::from_gray(140)),
                            egui::StrokeKind::Inside,
                        );
                        if thumb_resp.clicked() {
                            controller.selected_canvas_node = Some(node.id);
                            controller.selected_canvas_edge = None;
                        }
                        if thumb_resp.drag_started() {
                            controller.selected_canvas_node = Some(node.id);
                            controller.selected_canvas_edge = None;
                            ui_state.canvas_drag_snapshot =
                                Some(controller.document.canvas_board.clone());
                            let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                            ctx.data_mut(|data| {
                                data.insert_temp(snap_key, (node.rect.min_x, node.rect.min_y, 0.0_f32, 0.0_f32));
                            });
                        }
                        if thumb_resp.dragged() {
                            let d = thumb_resp.drag_delta() * density / scale;
                            let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                            let state = ctx.data_mut(|data| {
                                let mut st = data
                                    .get_temp::<(f32, f32, f32, f32)>(snap_key)
                                    .unwrap_or((node.rect.min_x, node.rect.min_y, 0.0, 0.0));
                                st.2 += d.x;
                                st.3 += d.y;
                                data.insert_temp(snap_key, st);
                                st
                            });
                            if let Some(cur) = controller.document.canvas_board.node(node.id) {
                                let target_x = core_model::snap_to_grid(state.0 + state.2, grid_step);
                                let target_y = core_model::snap_to_grid(state.1 + state.3, grid_step);
                                let sdx = target_x - cur.rect.min_x;
                                let sdy = target_y - cur.rect.min_y;
                                if sdx.abs() > 0.0 || sdy.abs() > 0.0 {
                                    controller
                                        .document
                                        .canvas_board
                                        .translate_node(node.id, sdx, sdy);
                                }
                            }
                            controller.dirty_strokes = true;
                        }
                        if thumb_resp.drag_stopped() {
                            let snap_key = egui::Id::unique(("cnode_snap_move", pane_tag, node.id.0));
                            ctx.data_mut(|data| data.remove::<(f32, f32, f32, f32)>(snap_key));
                            controller
                                .document
                                .canvas_board
                                .snap_node_position(node.id, grid_step);
                            if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                                commit_board =
                                    Some((before, controller.document.canvas_board.clone()));
                            }
                        }

                        let footer_rect = egui::Rect::from_min_max(
                            egui::pos2(content_rect.min.x, (thumb_rect.max.y + (2.0 * z).max(0.5)).min(content_rect.max.y)),
                            content_rect.max,
                        );
                        let footer_clip = pane_clip_dp.intersect(footer_rect);
                        let fp = ui.painter().with_clip_rect(footer_clip);
                        if let Some(m) = meta_opt {
                            let date_galley = fp.layout_no_wrap(
                                format!("{} | {} pg", format_date_from_ms(m.modified_at_ms), m.page_count),
                                egui::FontId::proportional((10.0 * z).max(1.0)),
                                text_muted,
                            );
                            let date_pos = egui::pos2(
                                footer_rect.min.x,
                                footer_rect.center().y - date_galley.size().y * 0.5,
                            );
                            fp.galley(date_pos, date_galley, text_muted);
                        }
                        let open_galley = fp.layout_no_wrap(
                            "Open".to_string(),
                            egui::FontId::proportional((10.5 * z).max(1.0)),
                            accent,
                        );
                        let open_size = open_galley.size();
                        let open_pos = egui::pos2(
                            footer_rect.max.x - open_size.x,
                            footer_rect.center().y - open_size.y * 0.5,
                        );
                        fp.galley(open_pos, open_galley, accent);
                        let open_rect = egui::Rect::from_min_size(open_pos, open_size).expand(4.0 * z);
                        if !is_laser
                            && ui
                                .interact(
                                    open_rect,
                                    egui::Id::unique(("cnode_open", pane_tag, node.id.0)),
                                    egui::Sense::click(),
                                )
                                .clicked()
                        {
                            open_linked_note = Some((*note_id, controller.document.id));
                        }
                    }
                    CanvasNodeKind::Group { .. } => {}
                }

                // Bottom-right resize handle when selected
                if is_sel && !is_laser {
                    let rh = 18.0;
                    let r_rect = egui::Rect::from_min_size(
                        area_rect.max - egui::vec2(rh, rh),
                        egui::vec2(rh, rh),
                    );
                    let r_resp = ui.interact(
                        r_rect,
                        egui::Id::unique(("cnode_res", pane_tag, node.id.0)),
                        egui::Sense::drag(),
                    );
                    ui.painter().circle_filled(
                        r_rect.center(),
                        5.0,
                        egui::Color32::from_rgb(56, 148, 255),
                    );
                    if r_resp.drag_started() {
                        ui_state.canvas_drag_snapshot =
                            Some(controller.document.canvas_board.clone());
                        let snap_key = egui::Id::unique(("cnode_snap_resize", pane_tag, node.id.0));
                        ctx.data_mut(|data| {
                            data.insert_temp(snap_key, (node.rect.width(), node.rect.height(), 0.0_f32, 0.0_f32));
                        });
                    }
                    if r_resp.dragged() {
                        let d = r_resp.drag_delta() * density / scale;
                        let snap_key = egui::Id::unique(("cnode_snap_resize", pane_tag, node.id.0));
                        let state = ctx.data_mut(|data| {
                            let mut st = data
                                .get_temp::<(f32, f32, f32, f32)>(snap_key)
                                .unwrap_or((node.rect.width(), node.rect.height(), 0.0, 0.0));
                            st.2 += d.x;
                            st.3 += d.y;
                            data.insert_temp(snap_key, st);
                            st
                        });
                        let (min_w, min_h) = match node.kind {
                            CanvasNodeKind::Card { .. } => (120.0, 60.0),
                            CanvasNodeKind::NoteLink { .. } | CanvasNodeKind::Group { .. } => {
                                (160.0, 120.0)
                            }
                        };
                        if let Some(slot) = controller.document.canvas_board.node_mut(node.id) {
                            let nw = core_model::snap_to_grid(state.0 + state.2, grid_step).max(min_w);
                            let nh = core_model::snap_to_grid(state.1 + state.3, grid_step).max(min_h);
                            slot.rect.max_x = slot.rect.min_x + nw;
                            slot.rect.max_y = slot.rect.min_y + nh;
                        }
                    }
                    if r_resp.drag_stopped() {
                        let snap_key = egui::Id::unique(("cnode_snap_resize", pane_tag, node.id.0));
                        ctx.data_mut(|data| data.remove::<(f32, f32, f32, f32)>(snap_key));
                        let (min_w, min_h) = match node.kind {
                            CanvasNodeKind::Card { .. } => (120.0, 60.0),
                            CanvasNodeKind::NoteLink { .. } | CanvasNodeKind::Group { .. } => {
                                (160.0, 120.0)
                            }
                        };
                        controller
                            .document
                            .canvas_board
                            .snap_node_size(node.id, grid_step, min_w, min_h);
                        if let Some(before) = ui_state.canvas_drag_snapshot.take() {
                            commit_board =
                                Some((before, controller.document.canvas_board.clone()));
                        }
                    }
                }
            });

        // 4 Connection port dots around the card when selected or actively connecting
        if !is_laser && (is_sel || ui_state.canvas_connecting_from.is_some()) {
            for side in CanvasSide::ALL {
                let (ax, ay) = side.anchor_point(node.rect);
                let port_pos = world_to_dp(ax, ay);
                let ps = 20.0;
                egui::Area::new(egui::Id::unique(("cport", pane_tag, node.id.0, side as u8)))
                    .fixed_pos(port_pos - egui::vec2(ps * 0.5, ps * 0.5))
                    .constrain(false)
                    .order(egui::Order::Middle)
                    .show(ctx, |ui| {
                        ui.set_clip_rect(pane_clip_dp);
                        let (pr, presp) =
                            ui.allocate_exact_size(egui::vec2(ps, ps), egui::Sense::drag());
                        ui.painter().circle_filled(
                            pr.center(),
                            6.0,
                            egui::Color32::from_rgb(56, 148, 255),
                        );
                        ui.painter().circle_stroke(
                            pr.center(),
                            6.0,
                            egui::Stroke::new(1.5, egui::Color32::WHITE),
                        );
                        if presp.drag_started() {
                            ui_state.canvas_connecting_from = Some((node.id, side));
                        }
                    });
            }
        }
    }

    if let Some(del_id) = delete_node_id {
        let before = controller.document.canvas_board.clone();
        let mut after = before.clone();
        after.remove_node(del_id);
        controller
            .undo_stack
            .execute(EditCommand::UpdateCanvas { before, after }, &mut controller.document);
        controller.selected_canvas_node = None;
        controller.dirty_strokes = true;
    }
    if let Some((before, after)) = commit_board {
        if before != after {
            controller
                .undo_stack
                .push_applied(EditCommand::UpdateCanvas { before, after });
            controller.dirty_strokes = true;
        }
    }
    if let Some(req) = open_linked_note {
        ui_state.pending_open_linked_note = Some(req);
    }

    // Draw laser pointer trail and dot ABOVE all canvas cards/groups/images
    if controller.laser.current_pos.is_some() || !controller.laser.trail.is_empty() {
        let fg_painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique(("canvas_laser", pane_tag)),
            ))
            .with_clip_rect(pane_clip_dp);
        let [r, g, b] = controller.laser.rgb();
        let base_r = (r.clamp(0.0, 1.0) * 255.0) as u8;
        let base_g = (g.clamp(0.0, 1.0) * 255.0) as u8;
        let base_b = (b.clamp(0.0, 1.0) * 255.0) as u8;
        if controller.laser.trail.len() >= 2 {
            for w in controller.laser.trail.windows(2) {
                let a0 = controller.laser.point_alpha(&w[0]);
                let a1 = controller.laser.point_alpha(&w[1]);
                let a = ((a0 + a1) * 0.5).clamp(0.0, 1.0);
                if a > 0.02 {
                    let p0 = world_to_dp(w[0].world_x, w[0].world_y);
                    let p1 = world_to_dp(w[1].world_x, w[1].world_y);
                    fg_painter.line_segment(
                        [p0, p1],
                        egui::Stroke::new(
                            7.0 * a + 1.5,
                            egui::Color32::from_rgba_unmultiplied(
                                base_r,
                                base_g,
                                base_b,
                                (a * 75.0) as u8,
                            ),
                        ),
                    );
                    fg_painter.line_segment(
                        [p0, p1],
                        egui::Stroke::new(
                            3.0 * a + 0.8,
                            egui::Color32::from_rgba_unmultiplied(
                                base_r,
                                base_g,
                                base_b,
                                (a * 235.0) as u8,
                            ),
                        ),
                    );
                }
            }
        }
        if let Some((wx, wy)) = controller.laser.current_pos {
            let p = world_to_dp(wx, wy);
            fg_painter.circle_filled(
                p,
                11.0,
                egui::Color32::from_rgba_unmultiplied(base_r, base_g, base_b, 65),
            );
            fg_painter.circle_filled(
                p,
                5.0,
                egui::Color32::from_rgba_unmultiplied(base_r, base_g, base_b, 245),
            );
            fg_painter.circle_filled(p, 2.2, egui::Color32::WHITE);
        }
    }

    // Selected Node / Edge floating inspector bar (top-anchored clear of Android taskbar)
    let is_compact = ctx.content_rect().width() < 600.0;
    let compact_top_y = ctx
        .data(|d| d.get_temp::<f32>(egui::Id::unique("top_toolbar_bottom_y")))
        .unwrap_or(104.0)
        + 6.0;
    let inspector_frame = toolbar_frame(ui_state.dark_mode);
    if let Some(sel_edge_id) = controller.selected_canvas_edge {
        if let Some(edge_clone) = controller
            .document
            .canvas_board
            .edges
            .iter()
            .find(|e| e.id == sel_edge_id)
            .cloned()
        {
            let edge_offset_y = if is_compact { compact_top_y } else { 86.0 };
            let edge_max_w = (ctx.content_rect().width() - 16.0).max(160.0);
            egui::Area::new(egui::Id::unique(("canvas_edge_inspector", pane_tag)))
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, edge_offset_y))
                .constrain(true)
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    inspector_frame.show(ui, |ui| {
                        let render_edge_controls = |ui: &mut egui::Ui| {
                            ui.label("Edge:");
                            let mut lbl = edge_clone.label.clone();
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut lbl)
                                    .hint_text("Label...")
                                    .desired_width(if is_compact { 96.0 } else { 120.0 }),
                            );
                            if resp.changed() {
                                if let Some(slot) = controller
                                    .document
                                    .canvas_board
                                    .edges
                                    .iter_mut()
                                    .find(|e| e.id == sel_edge_id)
                                {
                                    slot.label = lbl;
                                }
                            }
                            if ui
                                .selectable_label(edge_clone.arrow_end, "Arrow")
                                .clicked()
                            {
                                let before = controller.document.canvas_board.clone();
                                let mut after = before.clone();
                                if let Some(slot) =
                                    after.edges.iter_mut().find(|e| e.id == sel_edge_id)
                                {
                                    slot.arrow_end = !slot.arrow_end;
                                }
                                controller.undo_stack.execute(
                                    EditCommand::UpdateCanvas { before, after },
                                    &mut controller.document,
                                );
                            }
                            if let Some(c) = paint_canvas_color_swatches(ui, edge_clone.color) {
                                let before = controller.document.canvas_board.clone();
                                let mut after = before.clone();
                                if let Some(slot) =
                                    after.edges.iter_mut().find(|e| e.id == sel_edge_id)
                                {
                                    slot.color = c;
                                }
                                controller.undo_stack.execute(
                                    EditCommand::UpdateCanvas { before, after },
                                    &mut controller.document,
                                );
                            }
                            if icon_pill_btn(
                                ui,
                                Icon::Trash,
                                Some("Delete"),
                                false,
                                false,
                                false,
                                dark,
                                "Delete Edge",
                            )
                            .clicked()
                            {
                                let before = controller.document.canvas_board.clone();
                                let mut after = before.clone();
                                after.remove_edge(sel_edge_id);
                                controller.undo_stack.execute(
                                    EditCommand::UpdateCanvas { before, after },
                                    &mut controller.document,
                                );
                                controller.selected_canvas_edge = None;
                            }
                        };
                        if is_compact {
                            ui.set_max_width(edge_max_w);
                            egui::ScrollArea::horizontal()
                                .id_salt(("canvas_edge_insp_scroll", pane_tag))
                                .scroll_source(egui::scroll_area::ScrollSource::ALL)
                                .show(ui, |ui| {
                                    ui.horizontal(render_edge_controls);
                                });
                        } else {
                            ui.horizontal(render_edge_controls);
                        }
                    });
                });
        }
    } else if let Some(sel_node_id) = controller.selected_canvas_node {
        if let Some(node_clone) = controller.document.canvas_board.node(sel_node_id).cloned() {
            let tl = world_to_dp(node_clone.rect.min_x, node_clone.rect.min_y);
            let br = world_to_dp(node_clone.rect.max_x, node_clone.rect.max_y);
            let node_max_w = (pane_clip_dp.width() - 16.0).max(160.0);
            let center_x = if is_compact {
                let half_w = (node_max_w * 0.5).min(pane_clip_dp.width() * 0.5);
                ((tl.x + br.x) * 0.5).clamp(
                    pane_clip_dp.min.x + half_w,
                    (pane_clip_dp.max.x - half_w).max(pane_clip_dp.min.x + half_w),
                )
            } else {
                ((tl.x + br.x) * 0.5).clamp(
                    pane_clip_dp.min.x + 140.0,
                    (pane_clip_dp.max.x - 140.0).max(pane_clip_dp.min.x + 140.0),
                )
            };
            let above_y = if is_compact {
                let min_y = pane_clip_dp.min.y.max(compact_top_y);
                (tl.y - 14.0).clamp(min_y, (pane_clip_dp.max.y - 8.0).max(min_y))
            } else {
                (tl.y - 14.0).max(pane_clip_dp.min.y + 128.0)
            };
            egui::Area::new(egui::Id::unique(("canvas_node_inspector", pane_tag)))
                .pivot(egui::Align2::CENTER_BOTTOM)
                .fixed_pos(egui::pos2(center_x, above_y))
                .constrain(true)
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    inspector_frame.show(ui, |ui| {
                        let render_node_controls = |ui: &mut egui::Ui| {
                            if let Some(c) = paint_canvas_color_swatches(ui, node_clone.color) {
                                let before = controller.document.canvas_board.clone();
                                let mut after = before.clone();
                                if let Some(slot) = after.node_mut(sel_node_id) {
                                    slot.color = c;
                                }
                                controller.undo_stack.execute(
                                    EditCommand::UpdateCanvas { before, after },
                                    &mut controller.document,
                                );
                            }
                            if let CanvasNodeKind::NoteLink { note_id, .. } = node_clone.kind {
                                ui.separator();
                                if icon_pill_btn(
                                    ui,
                                    Icon::ExternalLink,
                                    Some("Open Note"),
                                    false,
                                    false,
                                    false,
                                    dark,
                                    "Open Linked Note",
                                )
                                .clicked()
                                {
                                    ui_state.pending_open_linked_note =
                                        Some((note_id, controller.document.id));
                                }
                            }
                            ui.separator();
                            if icon_pill_btn(
                                ui,
                                Icon::Trash,
                                Some("Delete"),
                                false,
                                false,
                                false,
                                dark,
                                "Delete Node",
                            )
                            .clicked()
                            {
                                let before = controller.document.canvas_board.clone();
                                let mut after = before.clone();
                                after.remove_node(sel_node_id);
                                controller.undo_stack.execute(
                                    EditCommand::UpdateCanvas { before, after },
                                    &mut controller.document,
                                );
                                controller.selected_canvas_node = None;
                            }
                        };
                        if is_compact {
                            ui.set_max_width(node_max_w);
                            egui::ScrollArea::horizontal()
                                .id_salt(("canvas_node_insp_scroll", pane_tag))
                                .scroll_source(egui::scroll_area::ScrollSource::ALL)
                                .show(ui, |ui| {
                                    ui.horizontal(render_node_controls);
                                });
                        } else {
                            ui.horizontal(render_node_controls);
                        }
                    });
                });
        }
    }

    // Pass E: + Link Note searchable modal picker
    if ui_state.show_link_note_picker {
        let modal_w = if is_compact {
            (ctx.content_rect().width() - 24.0).clamp(200.0, 340.0)
        } else {
            340.0
        };
        let search_w = (modal_w - 16.0).max(120.0);
        let list_max_h = if is_compact {
            (ctx.content_rect().max.y - compact_top_y - 120.0).clamp(120.0, 280.0)
        } else {
            280.0
        };
        egui::Area::new(egui::Id::unique(("link_note_picker_modal", pane_tag)))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .constrain(true)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                inspector_frame.show(ui, |ui| {
                    ui.set_width(modal_w);
                    ui.horizontal(|ui| {
                        ui.strong("Link Note to Canvas");
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if crate::icons::close_icon_btn(ui, dark, "Close").clicked() {
                                ui_state.show_link_note_picker = false;
                            }
                        });
                    });
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.link_note_search)
                            .hint_text("Search notes...")
                            .desired_width(search_w),
                    );
                    ui.separator();
                    let q = ui_state.link_note_search.trim().to_lowercase();
                    let cur_id = controller.document.id;
                    let vw = controller.viewport.visible_world_rect();
                    let cx = (vw.min_x + vw.max_x) * 0.5;
                    let cy = (vw.min_y + vw.max_y) * 0.5;
                    egui::ScrollArea::vertical()
                        .id_salt(("link_note_list", pane_tag))
                        .scroll_source(egui::scroll_area::ScrollSource::ALL)
                        .max_height(list_max_h)
                        .show(ui, |ui| {
                            let mut any = false;
                            for note in &ui_state.cached_all_notes {
                                if note.note_id == cur_id {
                                    continue;
                                }
                                if !q.is_empty() && !note.title.to_lowercase().contains(&q) {
                                    continue;
                                }
                                any = true;
                                let label = format!(
                                    "{}  [{}] · {}",
                                    note.title,
                                    note.template_label,
                                    format_date_from_ms(note.modified_at_ms)
                                );
                                if ui.selectable_label(false, label).clicked() {
                                    let before = controller.document.canvas_board.clone();
                                    let mut after = before.clone();
                                    let nid = controller.id_gen.next_canvas_node_id();
                                    after.nodes.push(CanvasNode::new_note_link(
                                        nid,
                                        cx - 110.0,
                                        cy - 105.0,
                                        note.note_id,
                                        note.title.clone(),
                                    ));
                                    controller.undo_stack.execute(
                                        EditCommand::UpdateCanvas { before, after },
                                        &mut controller.document,
                                    );
                                    controller.selected_canvas_node = Some(nid);
                                    controller.selected_canvas_edge = None;
                                    ui_state.show_link_note_picker = false;
                                    ui_state.link_note_search.clear();
                                }
                            }
                            if !any {
                                ui.weak("No matching notes found.");
                            }
                        });
                });
            });
    }
}

