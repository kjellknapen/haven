use super::State;
use super::camera_connection::{self, NURSERY};
use super::components::{body, button, caption, heading, mark, tag, toggle};
use super::palette::{BONE, DARK_BORDER, DARK_CONTROL, DARK_MUTED, INK, PANEL, ROSE};
use crate::companion::domain::session::Page;
use rune::{Cx, El, LineCap, ScrollSpec, Shape, col, row};

pub(super) fn overview(state: &State, cx: &Cx<State>, width: f32) -> El {
    let content = col()
        .w_full()
        .gap(24.0)
        .child(heading("ALL CAMERAS", 64.0, INK))
        .child(camera_connection::controls(state, cx, false));
    match state.focused {
        Some(index) => content.child(tile(state, cx, index, width, 460.0)).child(
            button(cx, "back-to-cameras", "BACK TO ALL CAMERAS", INK, BONE)
                .on_press(|state: &mut State| state.focused = None),
        ),
        None => content.child(grid(
            state,
            cx,
            width,
            if width < 600.0 {
                1
            } else if width < 1000.0 {
                2
            } else {
                3
            },
        )),
    }
}

pub(super) fn grid(state: &State, cx: &Cx<State>, width: f32, columns: usize) -> El {
    let tile_width = (width - (columns - 1) as f32 * 16.0) / columns as f32;
    col().key("camera-grid").w(width).gap(16.0).children(
        state
            .cameras
            .chunks(columns)
            .enumerate()
            .map(|(row_index, cameras)| {
                row()
                    .gap(16.0)
                    .children(cameras.iter().enumerate().map(|(column, _)| {
                        tile(state, cx, row_index * columns + column, tile_width, 200.0)
                    }))
            }),
    )
}

pub(super) fn baby_mode(state: &State, cx: &Cx<State>, width: f32, height: f32) -> El {
    match state.focused {
        Some(index) => baby_detail(state, cx, index, width, height),
        None => baby_grid(state, cx, width, height),
    }
}

fn baby_grid(state: &State, cx: &Cx<State>, width: f32, height: f32) -> El {
    let phone = width < 600.0;
    let wide = width >= 1100.0;
    let padding = if phone || height < 600.0 { 16.0 } else { 28.0 };
    let gap = if phone { 12.0 } else { 16.0 };
    let header_height = if wide {
        120.0
    } else if phone {
        224.0
    } else {
        184.0
    };
    let inner_width = width - padding * 2.0;
    let tile_width = (inner_width - gap) / 2.0;
    let tile_height = (height - padding * 2.0 - header_height - 20.0 - gap) / 2.0;
    let cameras = baby_cameras(state);
    let mut actions = row().items_center().gap(8.0);
    if state.session.is_locked() {
        actions = actions.child(
            button(cx, "unlock", "UNLOCK BABY MODE", DARK_CONTROL, BONE)
                .on_press(|state: &mut State| state.unlock_requested = true),
        );
    } else {
        actions = actions
            .child(
                button(cx, "lock-baby", "LOCK BABY MODE", ROSE, INK)
                    .on_press(|state: &mut State| state.session.lock_baby_mode()),
            )
            .child(
                button(cx, "home", "BACK HOME", DARK_CONTROL, BONE)
                    .on_press(|state: &mut State| state.navigate(Page::Home)),
            );
    }
    let identity = col()
        .gap(6.0)
        .child(
            row()
                .center_y()
                .gap(10.0)
                .child(mark(22.0, ROSE))
                .child(caption("HAVEN · BABY MODE", ROSE)),
        )
        .child(heading(&state.clock, if phone { 64.0 } else { 96.0 }, BONE).key("baby-clock"));
    let status = col()
        .items_center()
        .gap(8.0)
        .child(heading("MONITORING", if wide { 64.0 } else { 40.0 }, ROSE))
        .child(caption("Cry detection is not connected", DARK_MUTED));
    let settings = col()
        .items_end()
        .gap(8.0)
        .child(
            row()
                .center_y()
                .gap(12.0)
                .child(caption("AUTO-FOCUS ON CRY", BONE))
                .child(
                    toggle(false)
                        .role("switch")
                        .label("Auto-focus on cry, not connected")
                        .checked(false)
                        .disabled(true),
                ),
        )
        .child(caption("NOT CONNECTED", DARK_MUTED));
    let header = if wide {
        row()
            .w_full()
            .items_end()
            .justify_between()
            .gap(16.0)
            .child(identity)
            .child(status)
            .child(settings.child(actions))
    } else if phone {
        col()
            .w_full()
            .gap(12.0)
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(
                        row()
                            .center_y()
                            .gap(8.0)
                            .child(mark(22.0, ROSE))
                            .child(caption("HAVEN · BABY MODE", ROSE)),
                    )
                    .child(heading(&state.clock, 34.0, BONE).key("baby-clock")),
            )
            .child(status.items_start())
            .child(settings.items_start().child(actions))
    } else {
        col()
            .w_full()
            .gap(12.0)
            .child(
                row()
                    .w_full()
                    .items_end()
                    .justify_between()
                    .child(identity)
                    .child(status),
            )
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .center_y()
                    .child(caption("AUTO-FOCUS ON CRY · NOT CONNECTED", DARK_MUTED))
                    .child(actions),
            )
    };
    col()
        .key("baby-content")
        .size(width, height)
        .padding(padding)
        .gap(20.0)
        .child(header.key("baby-header").h(header_height))
        .child(
            col()
                .key("baby-grid")
                .w_full()
                .gap(gap)
                .children(cameras.chunks(2).map(|pair| {
                    row().w_full().gap(gap).children(
                        pair.iter()
                            .map(|&index| tile(state, cx, index, tile_width, tile_height)),
                    )
                })),
        )
}

fn baby_detail(state: &State, cx: &Cx<State>, index: usize, width: f32, height: f32) -> El {
    let phone = width < 600.0;
    let sidebar = width >= 1000.0;
    let padding = if phone || height < 600.0 { 16.0 } else { 28.0 };
    let gap = 16.0;
    let inner_width = width - padding * 2.0;
    let main_width = if sidebar {
        inner_width - 316.0
    } else {
        inner_width
    };
    let main_height = (main_width * 9.0 / 16.0 + 8.0).min((height - 240.0).max(240.0));
    let title = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(caption("FOCUSED MANUALLY", ROSE))
        .child(heading(
            &format!("{} CAMERA", camera_name(state, index)),
            if phone {
                34.0
            } else if sidebar {
                60.0
            } else {
                44.0
            },
            ROSE,
        ));
    let back = button(cx, "back-to-grid", "BACK TO GRID", DARK_CONTROL, BONE)
        .on_press(|state: &mut State| state.focused = None);
    let header = if phone {
        col().w_full().gap(12.0).child(title).child(back)
    } else {
        row()
            .w_full()
            .items_center()
            .gap(16.0)
            .child(title)
            .child(back)
    };
    let others: Vec<_> = baby_cameras(state)
        .into_iter()
        .filter(|camera| *camera != index)
        .collect();
    let cry_status = col()
        .key("cry-status")
        .w_full()
        .h(if sidebar { 108.0 } else { 80.0 })
        .padding(12.0)
        .gap(8.0)
        .border(1.0, DARK_BORDER)
        .child(caption("CRY LEVEL · LAST 60 S", DARK_MUTED))
        .child(body("Cry detection is not connected", BONE));
    let body_el = if sidebar {
        let tile_height = (main_height - 108.0 - 30.0) / 3.0;
        row()
            .w_full()
            .gap(gap)
            .child(tile(state, cx, index, main_width, main_height))
            .child(
                col().w(300.0).gap(10.0).child(cry_status).children(
                    others
                        .iter()
                        .map(|&other| tile(state, cx, other, 300.0, tile_height)),
                ),
            )
    } else {
        let strip_width = (inner_width - gap * 2.0) / 3.0;
        col()
            .w_full()
            .gap(gap)
            .child(tile(state, cx, index, main_width, main_height))
            .child(cry_status)
            .child(caption("OTHER CAMERAS", DARK_MUTED))
            .child(
                row().w_full().gap(gap).children(
                    others
                        .iter()
                        .map(|&other| tile(state, cx, other, strip_width, 126.0)),
                ),
            )
    };
    let mut actions = row().key("baby-actions").w_full().flex_wrap().gap(14.0);
    for (key, title) in [
        ("camera-talk", "HOLD TO TALK"),
        ("camera-lullaby", "LULLABY"),
        ("camera-night-light", "NIGHT LIGHT"),
        ("camera-snapshot", "SNAPSHOT"),
    ] {
        let action = button(
            cx,
            key,
            title,
            if key == "camera-talk" {
                ROSE
            } else {
                DARK_CONTROL
            },
            if key == "camera-talk" { INK } else { BONE },
        )
        .h(64.0)
        .label(format!("{title}, not connected"))
        .disabled(true);
        actions = actions.child(if sidebar {
            action
        } else {
            action.w((inner_width - 14.0) / 2.0)
        });
    }
    if index == NURSERY {
        if sidebar {
            actions = actions.child(rune::el().grow(1.0));
        }
        actions = actions.child(
            button(
                cx,
                "camera-mute",
                if state.live.muted {
                    "UNMUTE MIC"
                } else {
                    "MUTE MIC"
                },
                BONE,
                INK,
            )
            .h(64.0)
            .on_press(|state: &mut State| state.live.muted = !state.live.muted),
        );
    }
    col()
        .key("baby-detail")
        .size(width, height)
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .padding(padding)
                .gap(gap)
                .child(header.key("baby-detail-header"))
                .child(body_el)
                .child(actions)
                .child(caption(
                    "Talk, lullaby, night light and snapshot are not connected.",
                    DARK_MUTED,
                )),
        )
}

fn baby_cameras(state: &State) -> Vec<usize> {
    state
        .cameras
        .iter()
        .enumerate()
        .filter(|(_, camera)| camera.baby)
        .map(|(index, _)| index)
        .collect()
}

pub(super) fn tile(state: &State, cx: &Cx<State>, index: usize, width: f32, height: f32) -> El {
    let name = camera_name(state, index);
    let live = index == NURSERY && state.live.is_live();
    let baby = state.session.page() == Page::Baby;
    let detail = baby && state.focused == Some(index);
    let border_width = if state.focused == Some(index) {
        3.0
    } else {
        1.0
    };
    let label = if index == NURSERY {
        match &state.live.status {
            Some(crate::camera::Status::Live) => "LIVE",
            Some(crate::camera::Status::Connecting) => "CONNECTING",
            Some(crate::camera::Status::Failed(_) | crate::camera::Status::Disconnected) => {
                "OFFLINE"
            }
            None => "DEMO",
        }
    } else {
        "DEMO"
    };
    let mut picture = col()
        .key(format!("camera-picture-{index}"))
        .w_full()
        .grow(1.0)
        .center();
    if live {
        picture = state.live.picture(picture, true);
    } else {
        picture = picture.child(mark(
            if height < 100.0 || width < 100.0 {
                40.0
            } else {
                72.0
            },
            BONE.alpha(0.10),
        ));
    }
    picture = picture
        .absolute(border_width, border_width)
        .size(width - border_width * 2.0, height - border_width * 2.0);
    let header = row()
        .w(width - 24.0)
        .gap(6.0)
        .flex_wrap()
        .justify_between()
        .center_y()
        .child(
            tag(name, BONE, INK)
                .max_w(width - 24.0)
                .key(format!("camera-overlay-{index}-name")),
        )
        .child(tag(label, INK, BONE).key(format!("camera-overlay-{index}-status")));
    let footer = caption(
        if live {
            state
                .live
                .audio_label(state.focused == Some(NURSERY) && !state.unlock_requested)
        } else {
            "CAMERA NOT CONNECTED"
        },
        DARK_MUTED,
    )
    .font(rune::TextStyle::new(11.0, 500.0).mono())
    .w(width - 24.0)
    .key(format!("camera-overlay-{index}-audio"))
    .absolute(12.0, height - 28.0);
    let header = header.absolute(12.0, 12.0);
    let key = format!("camera-{index}");
    let [actual_width, actual_height] = cx.layout_size(&key).unwrap_or([width, height]);
    let mut scanlines = Shape::new();
    for y in (0..actual_height.max(0.0) as usize).step_by(4) {
        scanlines = scanlines.stroke_with(
            vec![[0.0, y as f32], [actual_width, y as f32]],
            false,
            1.0,
            LineCap::Butt,
            BONE.alpha(0.035),
        );
    }
    col()
        .key(key)
        .w(width)
        .h(height)
        .role(if detail { "group" } else { "button" })
        .label(format!("{name} camera, {label}"))
        .focusable(!detail)
        .fill(PANEL)
        .shape(scanlines)
        .border(
            border_width,
            if state.focused == Some(index) {
                ROSE
            } else if baby {
                DARK_BORDER
            } else {
                INK
            },
        )
        .hover_border(ROSE)
        .children(if height >= 140.0 {
            vec![picture, header, footer]
        } else {
            vec![picture, header]
        })
        .on_press(move |state: &mut State| {
            let page = if state.cameras[index].baby {
                Page::Baby
            } else {
                Page::Cameras
            };
            if state.session.navigate(page).is_ok() {
                state.focused = Some(index);
            }
        })
}

fn camera_name(state: &State, index: usize) -> &str {
    if index == NURSERY {
        state
            .live
            .name
            .as_deref()
            .unwrap_or(state.cameras[index].name)
    } else {
        state.cameras[index].name
    }
}
