use super::*;

fn render_subject_row(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ui_state: &mut UiState,
    subj: &Subject,
    owner_div: Option<i64>,
    indent_dp: f32,
    group_ids: &[i64],
    s_pos: usize,
    row_step_dp: f32,
    dragged_subj_id: Option<i64>,
    prev_drop_div: Option<i64>,
    dividers: &[Divider],
    subjects: &mut Vec<Subject>,
) {
    let dot = ColorRgba::from_hex(&subj.color_hex)
        .map(to_color32)
        .unwrap_or(egui::Color32::LIGHT_BLUE);
    let is_picked_s = dragged_subj_id == Some(subj.id);
    let lift_s = ctx.animate_bool_with_time(
        egui::Id::unique(("subj_lift", owner_div, subj.id)),
        is_picked_s,
        0.16,
    );
    let y_shift_s = if let Some((drag_id, _, acc)) = ui_state.library_drag_subject {
        if drag_id == subj.id { acc } else { 0.0 }
    } else {
        0.0
    };
    ui.push_id(("subj_row", owner_div, subj.id), |ui| {
        let is_sel_subj = ui_state.library_filter == LibraryFilter::Subject(subj.id);
        let subj_tint = egui::Color32::from_rgba_unmultiplied(
            dot.r(),
            dot.g(),
            dot.b(),
            if is_sel_subj { 78 } else { 38 },
        );
        let card_fill = if lift_s > 0.01 {
            subj_tint.lerp_to_gamma(
                egui::Color32::from_rgba_unmultiplied(dot.r(), dot.g(), dot.b(), 140),
                lift_s * 0.45,
            )
        } else {
            subj_tint
        };
        let frame_stroke = if lift_s > 0.01 {
            egui::Stroke::new(
                1.2 * lift_s,
                egui::Color32::from_rgba_unmultiplied(52, 138, 248, (210.0 * lift_s) as u8),
            )
        } else {
            egui::Stroke::NONE
        };
        let shadow = if lift_s > 0.01 {
            egui::epaint::Shadow {
                offset: [0, (4.0 * lift_s) as i8],
                blur: (10.0 * lift_s) as u8,
                spread: 0,
                color: egui::Color32::from_black_alpha((90.0 * lift_s) as u8),
            }
        } else {
            egui::epaint::Shadow::NONE
        };
        let row_frame = egui::Frame::NONE
            .fill(card_fill)
            .stroke(frame_stroke)
            .shadow(shadow)
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::symmetric(4, 2));
        ui.add_space((y_shift_s * 0.35).clamp(-10.0, 10.0));
        let row_resp = row_frame.show(ui, |ui| {
            ui.horizontal(|ui| {
                if indent_dp > 0.0 {
                    ui.add_space(indent_dp);
                }
                if ui_state.library_select_mode {
                    let mut checked = ui_state.library_selected_subjects.contains(&subj.id);
                    if ui.checkbox(&mut checked, "").changed() {
                        if checked {
                            if !ui_state.library_selected_subjects.contains(&subj.id) {
                                ui_state.library_selected_subjects.push(subj.id);
                            }
                        } else {
                            ui_state.library_selected_subjects.retain(|&x| x != subj.id);
                        }
                    }
                }
                let drag_s = ui.add_sized(
                    [if ui_state.library_select_mode { 0.0 } else { 36.0 }, 30.0],
                    egui::Label::new(
                        egui::RichText::new(if ui_state.library_select_mode { "" } else { "::" })
                            .monospace()
                            .color(if lift_s > 0.01 {
                                egui::Color32::from_rgb(80, 160, 255)
                            } else {
                                ui.visuals().weak_text_color()
                            }),
                    )
                    .sense(egui::Sense::drag()),
                );
                let s_hold_id = egui::Id::unique(("lib_subj_hold", owner_div, subj.id));
                let now_s = ctx.input(|i| i.time);
                if drag_s.is_pointer_button_down_on() {
                    let t0: f64 = ctx
                        .data(|d| d.get_temp::<Option<f64>>(s_hold_id).unwrap_or(None))
                        .unwrap_or(now_s);
                    ctx.data_mut(|d| d.insert_temp::<Option<f64>>(s_hold_id, Some(t0)));
                    if ui_state.library_drag_subject.is_none() {
                        if now_s - t0 >= 0.25 {
                            ui_state.library_drag_subject = Some((subj.id, owner_div, 0.0));
                        } else {
                            ctx.request_repaint();
                        }
                    }
                } else if ui_state.library_drag_subject.is_none() {
                    ctx.data_mut(|d| d.insert_temp::<Option<f64>>(s_hold_id, None));
                }
                if drag_s.dragged() {
                    let dy = drag_s.drag_delta().y;
                    if let Some((drag_id, _, ref mut acc)) = ui_state.library_drag_subject {
                        if drag_id == subj.id {
                            *acc += dy;
                            let swap_to = if *acc >= row_step_dp && s_pos + 1 < group_ids.len() {
                                *acc -= row_step_dp;
                                Some(s_pos + 1)
                            } else if *acc <= -row_step_dp && s_pos > 0 {
                                *acc += row_step_dp;
                                Some(s_pos - 1)
                            } else {
                                None
                            };
                            if let Some(target_pos) = swap_to {
                                let mut new_ids = group_ids.to_vec();
                                new_ids.swap(s_pos, target_pos);
                                for (ord, id_val) in new_ids.iter().enumerate() {
                                    if let Some(m) = subjects.iter_mut().find(|x| x.id == *id_val) {
                                        m.sort_order = ord as i32;
                                    }
                                }
                                subjects.sort_by_key(|x| (x.divider_id, x.sort_order, x.id));
                                ui_state.cached_subjects = subjects.clone();
                                ui_state.pending_reorder_subjects = Some((owner_div, new_ids));
                            }
                        }
                    }
                    ctx.request_repaint();
                }
                if drag_s.drag_stopped() {
                    if let Some(target_id) = prev_drop_div {
                        if Some(target_id) != owner_div {
                            let mut target_ids: Vec<i64> = subjects
                                .iter()
                                .filter(|s| s.divider_id == Some(target_id) && s.id != subj.id)
                                .map(|s| s.id)
                                .collect();
                            target_ids.push(subj.id);
                            if let Some(m) = subjects.iter_mut().find(|x| x.id == subj.id) {
                                m.divider_id = Some(target_id);
                                m.sort_order = (target_ids.len() - 1) as i32;
                            }
                            subjects.sort_by_key(|x| (x.divider_id, x.sort_order, x.id));
                            ui_state.cached_subjects = subjects.clone();
                            ui_state.pending_reorder_subjects = Some((Some(target_id), target_ids));
                            if let Some(td) = dividers.iter().find(|d| d.id == target_id) {
                                if td.collapsed {
                                    ui_state.pending_toggle_divider = Some(target_id);
                                }
                            }
                        }
                    }
                    ui_state.library_drag_subject = None;
                }

                let ren_subj_id = egui::Id::unique("lib_rename_subj");
                let mut ren_subj: Option<(i64, String)> =
                    ctx.data(|d| d.get_temp(ren_subj_id).unwrap_or(None));
                if matches!(&ren_subj, Some((id, _)) if *id == subj.id) {
                    let mut buf = ren_subj.as_ref().unwrap().1.clone();
                    let ed = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(110.0));
                    if !ed.has_focus() && !ed.lost_focus() {
                        ed.request_focus();
                    }
                    if ed.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let trimmed = buf.trim();
                        if !trimmed.is_empty() {
                            ui_state.pending_rename_subject = Some((subj.id, trimmed.to_string()));
                            if let Some(m) =
                                ui_state.cached_subjects.iter_mut().find(|x| x.id == subj.id)
                            {
                                m.name = trimmed.to_string();
                            }
                        }
                        ren_subj = None;
                    } else {
                        ren_subj = Some((subj.id, buf));
                    }
                    ctx.data_mut(|d| d.insert_temp(ren_subj_id, ren_subj));
                } else {
                    let s_resp = ui.selectable_label(is_sel_subj, &subj.name);
                    if s_resp.double_clicked() {
                        ctx.data_mut(|d| {
                            d.insert_temp(ren_subj_id, Some((subj.id, subj.name.clone())))
                        });
                    } else if s_resp.clicked() {
                        ui_state.library_filter = LibraryFilter::Subject(subj.id);
                        ui_state.library_needs_refresh = true;
                    }
                }

                let cp_id = egui::Id::unique("lib_color_picker_subj");
                let mut open_subj: Option<i64> = ctx.data(|d| d.get_temp(cp_id).unwrap_or(None));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (dot_r, dot_resp) =
                        ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::click());
                    ui.painter().circle_filled(dot_r.center(), 6.0, dot);
                    ui.painter().circle_stroke(
                        dot_r.center(),
                        6.0,
                        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(160)),
                    );
                    if dot_resp.on_hover_text("Change subject color").clicked() {
                        open_subj = if open_subj == Some(subj.id) {
                            None
                        } else {
                            Some(subj.id)
                        };
                        ctx.data_mut(|d| d.insert_temp(cp_id, open_subj));
                    }
                });
            });
        });

        let cp_id = egui::Id::unique("lib_color_picker_subj");
        let open_subj: Option<i64> = ctx.data(|d| d.get_temp(cp_id).unwrap_or(None));
        if open_subj == Some(subj.id) {
            ui.horizontal(|ui| {
                ui.add_space(if indent_dp > 0.0 { 28.0 } else { 16.0 });
                ui.spacing_mut().item_spacing.x = 5.0;
                for hex in [
                    "#3B82F6", "#10B981", "#F59E0B", "#EF4444", "#8B5CF6", "#EC4899", "#06B6D4",
                    "#64748B",
                ] {
                    let sw_col = ColorRgba::from_hex(hex)
                        .map(to_color32)
                        .unwrap_or(egui::Color32::from_rgb(59, 130, 246));
                    let (sr, sresp) =
                        ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
                    ui.painter().circle_filled(sr.center(), 6.5, sw_col);
                    if sresp.clicked() {
                        ui_state.pending_update_subject_color = Some((subj.id, hex.to_string()));
                        if let Some(m) =
                            ui_state.cached_subjects.iter_mut().find(|x| x.id == subj.id)
                        {
                            m.color_hex = hex.to_string();
                        }
                        ctx.data_mut(|d| d.insert_temp::<Option<i64>>(cp_id, None));
                    }
                }
            });
        }
        if lift_s > 0.01 && lift_s < 0.99 {
            ctx.request_repaint();
        }
        let full_subj_rect = row_resp.response.rect;
        let click_subj_rect = egui::Rect::from_min_max(
            egui::pos2((full_subj_rect.left() + 40.0).min(full_subj_rect.right()), full_subj_rect.top()),
            egui::pos2((full_subj_rect.right() - 28.0).max(full_subj_rect.left() + 40.0), full_subj_rect.bottom()),
        );
        if ui_state.library_drag_subject.is_none()
            && ui
                .interact(
                    click_subj_rect,
                    egui::Id::unique(("lib_subj_row_click", owner_div, subj.id)),
                    egui::Sense::click(),
                )
                .clicked()
        {
            ui_state.library_filter = LibraryFilter::Subject(subj.id);
            ui_state.library_needs_refresh = true;
        }
        ctx.data_mut(|d| {
            let rects_id = egui::Id::unique("lib_subj_rects");
            let mut v: Vec<(i64, egui::Rect)> = d.get_temp(rects_id).unwrap_or_default();
            v.push((subj.id, full_subj_rect));
            d.insert_temp(rects_id, v);
        });
    });
}

fn render_library_sidebar_contents(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    ui_state: &mut UiState,
    is_compact: bool,
    drawer_open_id: egui::Id,
) {
    let prev_filter = ui_state.library_filter;
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        ui.heading("Notaphile Library");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if is_compact
                && crate::icons::close_icon_btn(ui, ui_state.dark_mode, "Close sidebar").clicked()
            {
                ctx.data_mut(|d| d.insert_temp(drawer_open_id, false));
            }
            let desired = egui::vec2(68.0, 44.0);
            let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
            if resp.clicked() {
                ui_state.dark_mode = !ui_state.dark_mode;
            }
            if ui.is_rect_visible(rect) {
                let anim = ui.ctx().animate_bool_responsive(resp.id, ui_state.dark_mode);
                let track_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(58.0, 30.0));
                let radius = track_rect.height() * 0.5;
                let track_color = if ui_state.dark_mode {
                    egui::Color32::from_rgb(59, 130, 246)
                } else {
                    egui::Color32::from_rgb(203, 213, 225)
                };
                ui.painter().rect_filled(track_rect, radius, track_color);
                let sun_center = egui::pos2(track_rect.left() + radius, track_rect.center().y);
                let moon_center = egui::pos2(track_rect.right() - radius, track_rect.center().y);
                let icon_size = 15.0;
                let sun_col = if ui_state.dark_mode {
                    egui::Color32::from_white_alpha(150)
                } else {
                    egui::Color32::from_rgb(217, 119, 6)
                };
                let moon_col = if ui_state.dark_mode {
                    egui::Color32::from_rgb(30, 58, 138)
                } else {
                    egui::Color32::from_rgb(100, 116, 139)
                };
                let knob_r = radius - 3.0;
                let knob_x = egui::lerp(
                    (track_rect.left() + radius)..=(track_rect.right() - radius),
                    anim,
                );
                let knob_center = egui::pos2(knob_x, track_rect.center().y);
                ui.painter().circle_filled(
                    knob_center,
                    knob_r,
                    egui::Color32::WHITE,
                );
                crate::icons::paint_icon(
                    ui.painter(),
                    egui::Rect::from_center_size(sun_center, egui::vec2(icon_size, icon_size)),
                    Icon::Sun,
                    sun_col,
                );
                crate::icons::paint_icon(
                    ui.painter(),
                    egui::Rect::from_center_size(moon_center, egui::vec2(icon_size, icon_size)),
                    Icon::Moon,
                    moon_col,
                );
            }
            resp.on_hover_text(if ui_state.dark_mode {
                "Switch to Light Mode"
            } else {
                "Switch to Dark Mode"
            });
        });
    });
    ui.separator();

    let mut pick_filter = |ui: &mut egui::Ui, label: &str, f: LibraryFilter| {
        if ui.selectable_label(ui_state.library_filter == f, label).clicked() {
            ui_state.library_filter = f;
            ui_state.library_needs_refresh = true;
        }
    };
    pick_filter(ui, "All Notes", LibraryFilter::AllNotes);
    pick_filter(ui, "Recent", LibraryFilter::Recent);
    pick_filter(ui, "Favorites", LibraryFilter::Favorites);
    pick_filter(ui, "Trash (30d)", LibraryFilter::Trash);

    ui.separator();
    let show_add_id = egui::Id::unique("lib_show_add_menu");
    let mut show_add_menu: bool = ctx.data(|d| d.get_temp(show_add_id).unwrap_or(false));
    ui.horizontal(|ui| {
        ui.strong("Subjects");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if icon_only_btn(
                ui,
                Icon::Plus,
                show_add_menu,
                true,
                false,
                ui_state.dark_mode,
                "Add Subject or Divider",
            )
            .clicked()
            {
                show_add_menu = !show_add_menu;
                ctx.data_mut(|d| d.insert_temp(show_add_id, show_add_menu));
            }
            if icon_only_btn(
                ui,
                Icon::Card,
                ui_state.library_select_mode,
                true,
                false,
                ui_state.dark_mode,
                "Select Subjects / Dividers",
            )
            .clicked()
            {
                ui_state.library_select_mode = !ui_state.library_select_mode;
                if !ui_state.library_select_mode {
                    ui_state.library_selected_subjects.clear();
                    ui_state.library_selected_dividers.clear();
                }
            }
            let has_checked = !ui_state.library_selected_subjects.is_empty()
                || !ui_state.library_selected_dividers.is_empty();
            if ui_state.library_select_mode && has_checked {
                if icon_only_btn(
                    ui,
                    Icon::Trash,
                    false,
                    true,
                    true,
                    ui_state.dark_mode,
                    "Delete Selected",
                )
                .clicked()
                {
                    ui_state.pending_delete_subjects =
                        std::mem::take(&mut ui_state.library_selected_subjects);
                    ui_state.pending_delete_dividers =
                        std::mem::take(&mut ui_state.library_selected_dividers);
                    ui_state.library_select_mode = false;
                }
            }
        });
    });
    if show_add_menu {
        egui::Frame::NONE
            .fill(if ui_state.dark_mode {
                egui::Color32::from_rgb(36, 40, 50)
            } else {
                egui::Color32::from_rgb(238, 242, 248)
            })
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(6))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.new_divider_name)
                            .hint_text("Divider...")
                            .desired_width(120.0),
                    );
                    if ui.button("Add").clicked()
                        && !ui_state.new_divider_name.trim().is_empty()
                    {
                        ui_state.pending_create_divider =
                            Some(ui_state.new_divider_name.trim().to_string());
                        ui_state.new_divider_name.clear();
                        ctx.data_mut(|d| d.insert_temp(show_add_id, false));
                    }
                });
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut ui_state.new_subject_name)
                            .hint_text("Subject...")
                            .desired_width(120.0),
                    );
                    if ui.button("Add").clicked()
                        && !ui_state.new_subject_name.trim().is_empty()
                    {
                        let first_div = ui_state.cached_dividers.first().map(|d| d.id);
                        ui_state.pending_create_subject = Some((
                            first_div,
                            ui_state.new_subject_name.trim().to_string(),
                        ));
                        ui_state.new_subject_name.clear();
                        ctx.data_mut(|d| d.insert_temp(show_add_id, false));
                    }
                });
            });
    }

    let mut dividers = ui_state.cached_dividers.clone();
    let mut subjects = ui_state.cached_subjects.clone();
    egui::ScrollArea::vertical()
        .id_salt("library_subjects_scroll")
        .scroll_source(egui::scroll_area::ScrollSource::ALL)
        .max_height(ui.available_height().max(120.0))
        .show(ui, |ui| {
        let row_step_dp = 28.0_f32;
        let dragged_div_id = ui_state.library_drag_divider.map(|(id, _)| id);
        let dragged_subj_id = ui_state.library_drag_subject.map(|(id, _, _)| id);
        let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
        let mut div_rects: Vec<(i64, egui::Rect)> = Vec::with_capacity(dividers.len());
        let mut drop_target_div: Option<i64> = None;
        let prev_drop_div: Option<i64> = ctx.data(|d| {
            d.get_temp(egui::Id::unique("lib_drop_target_div"))
                .unwrap_or(None)
        });
        let mut deferred_div_swap: Option<(usize, usize)> = None;
        for d_idx in 0..dividers.len() {
            let div = dividers[d_idx].clone();
            let is_picked = dragged_div_id == Some(div.id);
            let is_drop_target =
                dragged_subj_id.is_some() && prev_drop_div == Some(div.id);
            let lift = ctx.animate_bool_with_time(
                egui::Id::unique(("div_lift", div.id)),
                is_picked,
                0.16,
            );
            let y_shift = if let Some((did, acc)) = ui_state.library_drag_divider {
                if did == div.id { acc } else { 0.0 }
            } else {
                0.0
            };
            ui.push_id(("div_row", div.id), |ui| {
                let base_bg = ui.visuals().widgets.inactive.bg_fill;
                let card_fill = if lift > 0.01 {
                    base_bg.lerp_to_gamma(
                        egui::Color32::from_rgba_unmultiplied(44, 128, 246, 220),
                        lift * 0.25,
                    )
                } else if is_drop_target {
                    egui::Color32::from_rgba_unmultiplied(44, 128, 246, 55)
                } else {
                    egui::Color32::TRANSPARENT
                };
                let frame_stroke = if lift > 0.01 {
                    egui::Stroke::new(
                        1.2 * lift,
                        egui::Color32::from_rgba_unmultiplied(
                            52,
                            138,
                            248,
                            (210.0 * lift) as u8,
                        ),
                    )
                } else if is_drop_target {
                    egui::Stroke::new(1.5, egui::Color32::from_rgb(52, 138, 248))
                } else {
                    egui::Stroke::NONE
                };
                let shadow = if lift > 0.01 {
                    egui::epaint::Shadow {
                        offset: [0, (4.0 * lift) as i8],
                        blur: (10.0 * lift) as u8,
                        spread: 0,
                        color: egui::Color32::from_black_alpha((90.0 * lift) as u8),
                    }
                } else {
                    egui::epaint::Shadow::NONE
                };
                let row_frame = egui::Frame::NONE
                    .fill(card_fill)
                    .stroke(frame_stroke)
                    .shadow(shadow)
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(4, 2));
                ui.add_space((y_shift * 0.35).clamp(-10.0, 10.0));
                let frame_resp = row_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui_state.library_select_mode {
                            let mut checked =
                                ui_state.library_selected_dividers.contains(&div.id);
                            if ui.checkbox(&mut checked, "").changed() {
                                if checked {
                                    if !ui_state
                                        .library_selected_dividers
                                        .contains(&div.id)
                                    {
                                        ui_state.library_selected_dividers.push(div.id);
                                    }
                                } else {
                                    ui_state
                                        .library_selected_dividers
                                        .retain(|&x| x != div.id);
                                }
                            }
                        }
                        let drag_lbl = ui.add_sized(
                            [if ui_state.library_select_mode { 0.0 } else { 36.0 }, 30.0],
                            egui::Label::new(
                                egui::RichText::new(if ui_state.library_select_mode {
                                    ""
                                } else {
                                    "::"
                                })
                                    .monospace()
                                    .color(if lift > 0.01 {
                                        egui::Color32::from_rgb(80, 160, 255)
                                    } else {
                                        ui.visuals().weak_text_color()
                                    }),
                            )
                            .sense(egui::Sense::drag()),
                        );
                        let d_hold_id = egui::Id::unique(("lib_div_hold", div.id));
                        let now_d = ctx.input(|i| i.time);
                        if drag_lbl.is_pointer_button_down_on() {
                            let t0: f64 = ctx
                                .data(|d| {
                                    d.get_temp::<Option<f64>>(d_hold_id).unwrap_or(None)
                                })
                                .unwrap_or(now_d);
                            ctx.data_mut(|d| {
                                d.insert_temp::<Option<f64>>(d_hold_id, Some(t0))
                            });
                            if ui_state.library_drag_divider.is_none() {
                                if now_d - t0 >= 0.25 {
                                    ui_state.library_drag_divider = Some((div.id, 0.0));
                                } else {
                                    ctx.request_repaint();
                                }
                            }
                        } else if ui_state.library_drag_divider.is_none() {
                            ctx.data_mut(|d| {
                                d.insert_temp::<Option<f64>>(d_hold_id, None)
                            });
                        }
                        if drag_lbl.dragged() {
                            let dy = drag_lbl.drag_delta().y;
                            if let Some((did, ref mut acc)) =
                                ui_state.library_drag_divider
                            {
                                if did == div.id {
                                    *acc += dy;
                                    if *acc >= row_step_dp && d_idx + 1 < dividers.len()
                                    {
                                        deferred_div_swap = Some((d_idx, d_idx + 1));
                                        *acc -= row_step_dp;
                                    } else if *acc <= -row_step_dp && d_idx > 0 {
                                        deferred_div_swap = Some((d_idx, d_idx - 1));
                                        *acc += row_step_dp;
                                    }
                                }
                            }
                            ctx.request_repaint();
                        }
                        if drag_lbl.drag_stopped() {
                            ui_state.library_drag_divider = None;
                        }
                        if icon_only_btn(
                            ui,
                            if div.collapsed {
                                Icon::ChevronRight
                            } else {
                                Icon::ChevronDown
                            },
                            false,
                            true,
                            false,
                            ui_state.dark_mode,
                            if div.collapsed { "Expand" } else { "Collapse" },
                        )
                        .clicked()
                        {
                            ui_state.pending_toggle_divider = Some(div.id);
                        }
                        let ren_div_id = egui::Id::unique("lib_rename_div");
                        let mut ren_div: Option<(i64, String)> =
                            ctx.data(|d| d.get_temp(ren_div_id).unwrap_or(None));
                        if matches!(&ren_div, Some((id, _)) if *id == div.id) {
                            let mut buf = ren_div.as_ref().unwrap().1.clone();
                            let ed = ui.add(
                                egui::TextEdit::singleline(&mut buf)
                                    .desired_width(120.0),
                            );
                            if !ed.has_focus() && !ed.lost_focus() {
                                ed.request_focus();
                            }
                            if ed.lost_focus()
                                || ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                let trimmed = buf.trim();
                                if !trimmed.is_empty() {
                                    ui_state.pending_rename_divider =
                                        Some((div.id, trimmed.to_string()));
                                    if let Some(m) = ui_state
                                        .cached_dividers
                                        .iter_mut()
                                        .find(|x| x.id == div.id)
                                    {
                                        m.name = trimmed.to_string();
                                    }
                                }
                                ren_div = None;
                            } else {
                                ren_div = Some((div.id, buf));
                            }
                            ctx.data_mut(|d| d.insert_temp(ren_div_id, ren_div));
                        } else {
                            let d_resp = ui.selectable_label(false, &div.name);
                            if d_resp.double_clicked() {
                                ctx.data_mut(|d| {
                                    d.insert_temp(
                                        ren_div_id,
                                        Some((div.id, div.name.clone())),
                                    )
                                });
                            } else if d_resp.clicked() {
                                ui_state.pending_toggle_divider = Some(div.id);
                            }
                        }
                    });
                });
                div_rects.push((div.id, frame_resp.response.rect));
                if lift > 0.01 && lift < 0.99 {
                    ctx.request_repaint();
                }
            });
            if !div.collapsed {
                let group_ids: Vec<i64> = subjects
                    .iter()
                    .filter(|s| s.divider_id == Some(div.id))
                    .map(|s| s.id)
                    .collect();
                for (s_pos, sid) in group_ids.iter().enumerate() {
                    let Some(subj) = subjects.iter().find(|s| s.id == *sid).cloned()
                    else {
                        continue;
                    };
                    render_subject_row(
                        ui,
                        ctx,
                        ui_state,
                        &subj,
                        Some(div.id),
                        12.0,
                        &group_ids,
                        s_pos,
                        row_step_dp,
                        dragged_subj_id,
                        prev_drop_div,
                        &dividers,
                        &mut subjects,
                    );
                }
            }
        }
        if let Some((a, b)) = deferred_div_swap {
            if a < dividers.len() && b < dividers.len() {
                dividers.swap(a, b);
                ui_state.cached_dividers = dividers.clone();
                ui_state.pending_reorder_dividers =
                    Some(dividers.iter().map(|d| d.id).collect());
            }
        }
        let ungrouped_ids: Vec<i64> = subjects
            .iter()
            .filter(|s| s.divider_id.is_none())
            .map(|s| s.id)
            .collect();
        for (s_pos, sid) in ungrouped_ids.iter().enumerate() {
            let Some(subj) = subjects.iter().find(|s| s.id == *sid).cloned() else {
                continue;
            };
            render_subject_row(
                ui,
                ctx,
                ui_state,
                &subj,
                None,
                0.0,
                &ungrouped_ids,
                s_pos,
                row_step_dp,
                dragged_subj_id,
                prev_drop_div,
                &dividers,
                &mut subjects,
            );
        }
        if let (Some(_), Some(pos)) = (ui_state.library_drag_subject, pointer_pos) {
            for (did, rect) in &div_rects {
                if pos.y >= rect.min.y - 4.0 && pos.y <= rect.max.y + 4.0 {
                    drop_target_div = Some(*did);
                    break;
                }
            }
        }
        ctx.data_mut(|d| {
            d.insert_temp(
                egui::Id::unique("lib_drop_target_div"),
                drop_target_div,
            );
        });
    });

    if is_compact && ui_state.library_filter != prev_filter {
        ctx.data_mut(|d| d.insert_temp(drawer_open_id, false));
    }
}

pub(super) fn render_library_screen(ctx: &egui::Context, ui_state: &mut UiState) {
    let screen_rect = ctx.content_rect();
    let is_compact = screen_rect.width() < 600.0;
    let drawer_open_id = egui::Id::unique("lib_compact_drawer_open");
    let mut drawer_open: bool = if is_compact {
        ctx.data(|d| d.get_temp(drawer_open_id).unwrap_or(false))
    } else {
        false
    };
    let mut drawer_opened_this_frame = false;
    ctx.data_mut(|d| {
        d.insert_temp::<Vec<(i64, egui::Rect)>>(egui::Id::unique("lib_subj_rects"), Vec::new());
    });
    ctx.root_ui(|ui| {
        if !is_compact {
            egui::Panel::left("library_sidebar")
                .resizable(false)
                .default_size(240.0)
                .show(ui, |ui| {
                    render_library_sidebar_contents(ui, ctx, ui_state, false, drawer_open_id);
                });
        }

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                if is_compact && ui.selectable_label(drawer_open, "≡ Menu").clicked() {
                    drawer_open = !drawer_open;
                    drawer_opened_this_frame = drawer_open;
                    ctx.data_mut(|d| d.insert_temp(drawer_open_id, drawer_open));
                }
                if ui
                    .button(if is_compact { "< Back" } else { "< Back to Note" })
                    .clicked()
                {
                    ui_state.screen = AppScreen::Editor;
                }
                if !is_compact {
                    ui.separator();
                }
                let search_w = if is_compact {
                    (ui.available_width() - 8.0).clamp(120.0, 260.0)
                } else {
                    260.0
                };
                let search_resp = ui.add(
                    egui::TextEdit::singleline(&mut ui_state.search_query)
                        .hint_text("Search titles, subjects, text, bookmarks...")
                        .desired_width(search_w),
                );
                if search_resp.changed() {
                    ui_state.library_needs_refresh = true;
                }

                for sort in [
                    SortOrder::ModifiedDesc,
                    SortOrder::CreatedDesc,
                    SortOrder::NameAsc,
                ] {
                    if ui
                        .selectable_label(ui_state.library_sort == sort, sort.label())
                        .clicked()
                    {
                        ui_state.library_sort = sort;
                        ui_state.library_needs_refresh = true;
                    }
                }

                if ui
                    .selectable_label(ui_state.library_view == LibraryViewMode::Grid, "Grid")
                    .clicked()
                {
                    ui_state.library_view = LibraryViewMode::Grid;
                }
                if ui
                    .selectable_label(ui_state.library_view == LibraryViewMode::List, "List")
                    .clicked()
                {
                    ui_state.library_view = LibraryViewMode::List;
                }

                if ui_state.library_filter == LibraryFilter::Trash {
                    let has_trash = !ui_state.cached_notes.is_empty();
                    let confirm_id = egui::Id::unique("lib_confirm_empty_trash");
                    let mut confirming: bool =
                        ctx.data(|d| d.get_temp(confirm_id).unwrap_or(false));
                    if confirming {
                        ui.label(
                            egui::RichText::new("Delete all?")
                                .color(egui::Color32::from_rgb(239, 68, 68)),
                        );
                        if ui.button("Cancel").clicked() {
                            confirming = false;
                        }
                        if ui
                            .button(
                                egui::RichText::new("Confirm")
                                    .color(egui::Color32::from_rgb(239, 68, 68)),
                            )
                            .clicked()
                        {
                            ui_state.pending_empty_trash = true;
                            confirming = false;
                        }
                    } else if ui
                        .add_enabled(
                            has_trash,
                            egui::Button::new(
                                egui::RichText::new("Delete All")
                                    .color(egui::Color32::from_rgb(239, 68, 68)),
                            ),
                        )
                        .clicked()
                    {
                        confirming = true;
                    }
                    ctx.data_mut(|d| d.insert_temp(confirm_id, confirming));
                } else {
                    if ui
                        .selectable_label(ui_state.show_new_note_dialog, "+ New Note")
                        .clicked()
                    {
                        ui_state.show_new_note_dialog = !ui_state.show_new_note_dialog;
                        if ui_state.show_new_note_dialog {
                            ui_state.show_new_canvas_dialog = false;
                        }
                    }
                    if ui
                        .selectable_label(ui_state.show_new_canvas_dialog, "+ New Canvas")
                        .clicked()
                    {
                        ui_state.show_new_canvas_dialog = !ui_state.show_new_canvas_dialog;
                        if ui_state.show_new_canvas_dialog {
                            ui_state.show_new_note_dialog = false;
                        }
                    }
                    if ui.button("Import PDF").clicked() {
                        ui_state.pending_import_pdf_new_note = true;
                    }
                }
            });

            if ui_state.show_new_canvas_dialog {
                ui.group(|ui| {
                    let mut render_canvas_form = |ui: &mut egui::Ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Canvas Title:");
                            let title_w = if is_compact {
                                (ui.available_width() - 12.0).clamp(120.0, 220.0)
                            } else {
                                200.0
                            };
                            ui.add(
                                egui::TextEdit::singleline(&mut ui_state.new_canvas_title)
                                    .desired_width(title_w),
                            );
                            for bg in PaperBackground::ALL {
                                if ui
                                    .selectable_label(ui_state.new_note_background == bg, bg.label())
                                    .clicked()
                                {
                                    ui_state.new_note_background = bg;
                                }
                            }
                            if ui.button("Create Canvas").clicked() {
                                let subj_id = match ui_state.library_filter {
                                    LibraryFilter::Subject(sid) => Some(sid),
                                    _ => ui_state.cached_subjects.first().map(|s| s.id),
                                };
                                let title = if ui_state.new_canvas_title.trim().is_empty() {
                                    "Untitled Canvas".to_string()
                                } else {
                                    ui_state.new_canvas_title.trim().to_string()
                                };
                                ui_state.pending_create_canvas =
                                    Some((title, subj_id, ui_state.new_note_background));
                                ui_state.show_new_canvas_dialog = false;
                            }
                        });
                    };
                    if is_compact {
                        egui::ScrollArea::vertical()
                            .id_salt("lib_new_canvas_scroll")
                            .max_height((screen_rect.height() * 0.45).max(140.0))
                            .show(ui, render_canvas_form);
                    } else {
                        render_canvas_form(ui);
                    }
                });
            }

            if ui_state.show_new_note_dialog {
                ui.group(|ui| {
                    let mut render_note_form = |ui: &mut egui::Ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Title:");
                            let title_w = if is_compact {
                                (ui.available_width() - 12.0).clamp(120.0, 220.0)
                            } else {
                                200.0
                            };
                            ui.add(
                                egui::TextEdit::singleline(&mut ui_state.new_note_title)
                                    .desired_width(title_w),
                            );
                            for (lbl, tpl) in [
                                ("Blank", PaperTemplate::Blank),
                                ("Lined", PaperTemplate::Lined { spacing: LineSpacing::Medium }),
                                ("Grid", PaperTemplate::Grid { spacing: GridSpacing::Medium }),
                                ("Dotted", PaperTemplate::Dotted { spacing: GridSpacing::Medium }),
                                ("Cornell", PaperTemplate::Cornell { spacing: LineSpacing::Medium }),
                            ] {
                                if ui
                                    .selectable_label(
                                        ui_state.new_note_template.shader_kind() == tpl.shader_kind(),
                                        lbl,
                                    )
                                    .clicked()
                                {
                                    ui_state.new_note_template = tpl;
                                }
                            }
                            for bg in PaperBackground::ALL {
                                if ui
                                    .selectable_label(ui_state.new_note_background == bg, bg.label())
                                    .clicked()
                                {
                                    ui_state.new_note_background = bg;
                                }
                            }
                            if ui.button("Create").clicked() {
                                let subj_id = match ui_state.library_filter {
                                    LibraryFilter::Subject(sid) => Some(sid),
                                    _ => ui_state.cached_subjects.first().map(|s| s.id),
                                };
                                let title = if ui_state.new_note_title.trim().is_empty() {
                                    "Untitled Note".to_string()
                                } else {
                                    ui_state.new_note_title.trim().to_string()
                                };
                                ui_state.pending_create_note = Some((
                                    title,
                                    subj_id,
                                    ui_state.new_note_template,
                                    ui_state.new_note_background,
                                    ui_state.new_note_infinite,
                                ));
                                ui_state.show_new_note_dialog = false;
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Canvas:");
                            if ui
                                .selectable_label(!ui_state.new_note_infinite, "Paged (A4)")
                                .clicked()
                            {
                                ui_state.new_note_infinite = false;
                            }
                            if ui
                                .selectable_label(ui_state.new_note_infinite, "Infinite Canvas")
                                .clicked()
                            {
                                ui_state.new_note_infinite = true;
                            }
                        });
                    };
                    if is_compact {
                        egui::ScrollArea::vertical()
                            .id_salt("lib_new_note_scroll")
                            .max_height((screen_rect.height() * 0.5).max(160.0))
                            .show(ui, render_note_form);
                    } else {
                        render_note_form(ui);
                    }
                });
            }

            ui.separator();

            let notes = ui_state.cached_notes.clone();
            let is_trash = ui_state.library_filter == LibraryFilter::Trash;

            let note_lifted = matches!(
                ctx.data(|d| d
                    .get_temp::<Option<(NoteId, String, f64, bool)>>(egui::Id::unique("lib_note_drag"))
                    .unwrap_or(None)),
                Some((_, _, _, true))
            );
            egui::ScrollArea::vertical()
                .id_salt("library_notes_scroll")
                .scroll_source(if note_lifted {
                    egui::scroll_area::ScrollSource::NONE
                } else {
                    egui::scroll_area::ScrollSource::ALL
                })
                .show(ui, |ui| {
                if notes.is_empty() {
                    ui.label("No notes match this filter.");
                    return;
                }
                match ui_state.library_view {
                    LibraryViewMode::Grid => {
                        let gap = if is_compact { 10.0_f32 } else { 14.0_f32 };
                        let avail_w = ui.available_width();
                        let cols = if is_compact {
                            if avail_w < 320.0 { 1 } else { 2 }
                        } else {
                            ((avail_w + gap) / (192.0 + gap)).floor().max(1.0) as usize
                        };
                        let card_w = if is_compact {
                            ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).max(130.0)
                        } else {
                            192.0_f32
                        };
                        let thumb_w = if is_compact {
                            (card_w - 24.0).max(100.0)
                        } else {
                            168.0_f32
                        };
                        let thumb_h = if is_compact { thumb_w * 1.25 } else { 210.0_f32 };
                        let card_h = if is_compact { thumb_h + 118.0 } else { 328.0_f32 };
                        let text_w = if is_compact { (thumb_w - 4.0).max(96.0) } else { 164.0 };
                        ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                        for row in notes.chunks(cols) {
                            ui.horizontal_top(|ui| {
                                for note in row {
                                    ui.allocate_ui(egui::vec2(card_w, card_h), |ui| {
                                        ui.group(|ui| {
                                            ui.set_min_size(egui::vec2(card_w - 12.0, card_h - 12.0));
                                            ui.set_max_size(egui::vec2(card_w - 12.0, card_h - 12.0));
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
                                    let (thumb_rect, resp) = ui.allocate_exact_size(
                                        egui::vec2(thumb_w, thumb_h),
                                        egui::Sense::click(),
                                    );
                                    let note_drag_id = egui::Id::unique("lib_note_drag");
                                    let now = ctx.input(|i| i.time);
                                    let mut active_drag: Option<(NoteId, String, f64, bool)> =
                                        ctx.data(|d| d.get_temp(note_drag_id).unwrap_or(None));
                                    let is_this_pressed = resp.is_pointer_button_down_on();
                                    let is_this_lifted = matches!(
                                        active_drag,
                                        Some((id, _, _, true)) if id == note.note_id
                                    );
                                    if is_this_pressed && !is_trash {
                                        if active_drag.as_ref().map(|d| d.0) != Some(note.note_id) {
                                            active_drag =
                                                Some((note.note_id, note.title.clone(), now, false));
                                        } else if let Some((_, _, t0, ref mut lifted)) = active_drag {
                                            if !*lifted && now - t0 >= 0.38 {
                                                *lifted = true;
                                            } else if !*lifted {
                                                ctx.request_repaint();
                                            }
                                        }
                                        ctx.data_mut(|d| d.insert_temp(note_drag_id, active_drag.clone()));
                                    }
                                    let painter = ui.painter_at(thumb_rect);
                                    if let Some(thumb) =
                                        ui_state.cached_thumbs.get(&note.note_id).cloned()
                                    {
                                        paint_thumb_summary(
                                            &painter,
                                            thumb_rect,
                                            6.0,
                                            1.2,
                                            &thumb,
                                            ui_state,
                                        );
                                    } else {
                                        painter.rect_filled(
                                            thumb_rect,
                                            6.0,
                                            egui::Color32::from_gray(245),
                                        );
                                    }
                                    painter.rect_stroke(
                                        thumb_rect,
                                        6.0,
                                        egui::Stroke::new(1.0, egui::Color32::from_gray(190)),
                                        egui::StrokeKind::Inside,
                                    );
                                    if is_this_lifted {
                                        painter.rect_filled(
                                            thumb_rect,
                                            6.0,
                                            egui::Color32::from_rgba_unmultiplied(15, 23, 42, 95),
                                        );
                                    }
                                    if resp.clicked() && !is_trash && !is_this_lifted {
                                        ui_state.pending_open_note = Some(note.note_id);
                                    }

                                    ui.horizontal(|ui| {
                                        let ren_id = egui::Id::unique(("lib_ren_note", note.note_id.0));
                                        let mut editing: Option<String> =
                                            ctx.data(|d| d.get_temp(ren_id).unwrap_or(None));
                                        if let Some(ref mut buf) = editing {
                                            let te = ui.add_sized(
                                                egui::vec2(text_w, 22.0),
                                                egui::TextEdit::singleline(buf)
                                                    .desired_width(text_w)
                                                    .font(egui::FontId::proportional(13.0)),
                                            );
                                            if te.has_focus()
                                                && ctx.input(|i| {
                                                    i.pointer.any_pressed()
                                                        && i.pointer
                                                            .interact_pos()
                                                            .map(|p| !te.rect.contains(p))
                                                            .unwrap_or(true)
                                                })
                                            {
                                                te.surrender_focus();
                                            }
                                            let enter =
                                                te.lost_focus() && ctx.input(|i| i.key_pressed(egui::Key::Enter));
                                            if enter || te.lost_focus() {
                                                let trimmed = buf.trim().to_string();
                                                if !trimmed.is_empty() && trimmed != note.title {
                                                    ui_state.pending_rename_note =
                                                        Some((note.note_id, trimmed));
                                                }
                                                ctx.data_mut(|d| {
                                                    d.insert_temp::<Option<String>>(ren_id, None)
                                                });
                                            } else {
                                                te.request_focus();
                                                ctx.data_mut(|d| {
                                                    d.insert_temp::<Option<String>>(
                                                        ren_id,
                                                        Some(buf.clone()),
                                                    )
                                                });
                                            }
                                        } else {
                                            let label_w = if note.template_label == "Canvas" {
                                                (text_w - 48.0).max(52.0)
                                            } else {
                                                text_w
                                            };
                                            let text_col = ui.visuals().strong_text_color();
                                            let galley = ui.painter().layout(
                                                note.title.clone(),
                                                egui::FontId::proportional(13.5),
                                                text_col,
                                                label_w,
                                            );
                                            let h = galley.size().y.max(20.0);
                                            let (trect, title_resp) = ui.allocate_exact_size(
                                                egui::vec2(label_w, h),
                                                egui::Sense::click(),
                                            );
                                            ui.painter().galley(trect.min, galley, text_col);
                                            if title_resp.double_clicked() && !is_trash {
                                                ctx.data_mut(|d| {
                                                    d.insert_temp::<Option<String>>(
                                                        ren_id,
                                                        Some(note.title.clone()),
                                                    )
                                                });
                                            }
                                            if note.template_label == "Canvas" {
                                                ui.colored_label(
                                                    egui::Color32::from_rgb(54, 178, 212),
                                                    "[Canvas]",
                                                );
                                            }
                                        }
                                    });
                                    let date_ms = if ui_state.library_sort == SortOrder::CreatedDesc
                                    {
                                        note.created_at_ms
                                    } else {
                                        note.modified_at_ms
                                    };
                                    ui.small(format!(
                                        "{} | {} pg | {}",
                                        format_date_from_ms(date_ms),
                                        note.page_count,
                                        note.template_label,
                                    ));
                                    if let Some(sid) = note.subject_id {
                                        if let Some(subj) =
                                            ui_state.cached_subjects.iter().find(|s| s.id == sid)
                                        {
                                            let [sr, sg, sb, _] =
                                                ColorRgba::from_hex(&subj.color_hex)
                                                    .map(|c| c.to_rgba8())
                                                    .unwrap_or([59, 130, 246, 255]);
                                            let bg = egui::Color32::from_rgba_unmultiplied(
                                                sr, sg, sb, 44,
                                            );
                                            let fg = egui::Color32::from_rgb(sr, sg, sb);
                                            egui::Frame::NONE
                                                .fill(bg)
                                                .stroke(egui::Stroke::new(
                                                    0.8,
                                                    egui::Color32::from_rgba_unmultiplied(
                                                        sr, sg, sb, 140,
                                                    ),
                                                ))
                                                .corner_radius(egui::CornerRadius::same(6))
                                                .inner_margin(egui::Margin::symmetric(6, 2))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        egui::RichText::new(&subj.name)
                                                            .size(10.5)
                                                            .color(fg),
                                                    );
                                                });
                                        }
                                    }
                                    ui.horizontal(|ui| {
                                        if is_trash {
                                            if icon_only_btn(
                                                ui,
                                                Icon::Undo,
                                                false,
                                                true,
                                                false,
                                                ui_state.dark_mode,
                                                "Restore",
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_restore_note = Some(note.note_id);
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::Trash,
                                                false,
                                                true,
                                                true,
                                                ui_state.dark_mode,
                                                "Delete Permanently",
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_purge_note = Some(note.note_id);
                                            }
                                        } else {
                                            if icon_only_btn(
                                                ui,
                                                Icon::Bookmark,
                                                note.favorite,
                                                true,
                                                false,
                                                ui_state.dark_mode,
                                                if note.favorite { "Unfavorite" } else { "Favorite" },
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_toggle_fav =
                                                    Some((note.note_id, !note.favorite));
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::ExternalLink,
                                                false,
                                                true,
                                                false,
                                                ui_state.dark_mode,
                                                "Open",
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_open_note = Some(note.note_id);
                                            }
                                            if icon_only_btn(
                                                ui,
                                                Icon::Trash,
                                                false,
                                                true,
                                                false,
                                                ui_state.dark_mode,
                                                "Move to Trash",
                                            )
                                            .clicked()
                                            {
                                                ui_state.pending_trash_note = Some(note.note_id);
                                            }
                                        }
                                    });
                                            });
                                        });
                                    });
                                }
                            });
                        }
                    }
                    LibraryViewMode::List => {
                        for note in &notes {
                            ui.group(|ui| {
                                let render_row = |ui: &mut egui::Ui| {
                                    if !is_trash
                                        && icon_only_btn(
                                            ui,
                                            Icon::ExternalLink,
                                            false,
                                            true,
                                            false,
                                            ui_state.dark_mode,
                                            "Open",
                                        )
                                        .clicked()
                                    {
                                        ui_state.pending_open_note = Some(note.note_id);
                                    }
                                    ui.strong(&note.title);
                                    if note.template_label == "Canvas" {
                                        ui.colored_label(
                                            egui::Color32::from_rgb(54, 178, 212),
                                            "[Canvas]",
                                        );
                                    }
                                    let date_ms = if ui_state.library_sort == SortOrder::CreatedDesc
                                    {
                                        note.created_at_ms
                                    } else {
                                        note.modified_at_ms
                                    };
                                    ui.label(format!(
                                        "{}  ({} pages, {})",
                                        format_date_from_ms(date_ms),
                                        note.page_count,
                                        note.template_label
                                    ));
                                    if is_trash {
                                        if icon_only_btn(
                                            ui,
                                            Icon::Undo,
                                            false,
                                            true,
                                            false,
                                            ui_state.dark_mode,
                                            "Restore",
                                        )
                                        .clicked()
                                        {
                                            ui_state.pending_restore_note = Some(note.note_id);
                                        }
                                        if icon_only_btn(
                                            ui,
                                            Icon::Trash,
                                            false,
                                            true,
                                            true,
                                            ui_state.dark_mode,
                                            "Delete Permanently",
                                        )
                                        .clicked()
                                        {
                                            ui_state.pending_purge_note = Some(note.note_id);
                                        }
                                    } else {
                                        if icon_only_btn(
                                            ui,
                                            Icon::Bookmark,
                                            note.favorite,
                                            true,
                                            false,
                                            ui_state.dark_mode,
                                            if note.favorite { "Unfavorite" } else { "Favorite" },
                                        )
                                        .clicked()
                                        {
                                            ui_state.pending_toggle_fav =
                                                Some((note.note_id, !note.favorite));
                                        }
                                        if icon_only_btn(
                                            ui,
                                            Icon::Trash,
                                            false,
                                            true,
                                            false,
                                            ui_state.dark_mode,
                                            "Move to Trash",
                                        )
                                        .clicked()
                                        {
                                            ui_state.pending_trash_note = Some(note.note_id);
                                        }
                                    }
                                };
                                if is_compact {
                                    ui.horizontal_wrapped(render_row);
                                } else {
                                    ui.horizontal(render_row);
                                }
                            });
                        }
                    }
                }
            });
        });
    });

    if is_compact && drawer_open {
        let drawer_w = (screen_rect.width() * 0.82).min(280.0);
        let backdrop_w = (screen_rect.width() - drawer_w).max(0.0);
        if backdrop_w > 0.0 {
            let backdrop_resp = egui::Area::new(egui::Id::unique("lib_drawer_backdrop"))
                .order(egui::Order::Middle)
                .fixed_pos(egui::pos2(screen_rect.min.x + drawer_w, screen_rect.min.y))
                .interactable(true)
                .show(ctx, |ui| {
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(backdrop_w, screen_rect.height()),
                        egui::Sense::click(),
                    );
                    ui.painter()
                        .rect_filled(rect, 0.0, egui::Color32::from_black_alpha(120));
                    resp
                })
                .inner;
            if !drawer_opened_this_frame && backdrop_resp.clicked() {
                ctx.data_mut(|d| d.insert_temp(drawer_open_id, false));
            }
        }

        egui::Area::new(egui::Id::unique("lib_compact_drawer"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen_rect.min)
            .interactable(true)
            .show(ctx, |ui| {
                let panel_bg = if ui_state.dark_mode {
                    egui::Color32::from_rgb(24, 27, 34)
                } else {
                    egui::Color32::from_rgb(248, 250, 252)
                };
                let border_col = if ui_state.dark_mode {
                    egui::Color32::from_rgb(51, 65, 85)
                } else {
                    egui::Color32::from_rgb(203, 213, 225)
                };
                let frame_resp = egui::Frame::NONE
                    .fill(panel_bg)
                    .stroke(egui::Stroke::new(1.0, border_col))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_min_size(egui::vec2(drawer_w - 20.0, screen_rect.height() - 16.0));
                        ui.set_max_size(egui::vec2(drawer_w - 20.0, screen_rect.height() - 16.0));
                        render_library_sidebar_contents(
                            ui,
                            ctx,
                            ui_state,
                            true,
                            drawer_open_id,
                        );
                    });
                let r = frame_resp.response.rect;
                ui.painter().line_segment(
                    [egui::pos2(r.right(), r.top()), egui::pos2(r.right(), r.bottom())],
                    egui::Stroke::new(1.0, border_col),
                );
            });
    }
}

/// Formats a Unix timestamp in milliseconds as `YYYY-MM-DD` without external date crates.
pub(super) fn format_date_from_ms(ms: i64) -> String {
    let days = ms.div_euclid(86_400_000) + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let doe = (days - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

