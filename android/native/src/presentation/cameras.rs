use super::State;
use super::camera_connection::NURSERY;
use super::components::{body, button, caption, heading, mark, tag};
use super::palette::{BONE, DARK_BORDER, DARK_MUTED, INK, PANEL, ROSE};
use rune::{Cx, El, LineCap, Shape, col, row};

pub(super) fn baby_mode(state: &State, cx: &Cx<State>, width: f32, height: f32) -> El {
    if let Some(index) = state.focused {
        return detail(state, cx, index, width, height);
    }
    let header_height = if width < 600.0 { 112.0 } else { 72.0 };
    let cameras: Vec<_> = state
        .cameras
        .iter()
        .enumerate()
        .filter(|(_, camera)| camera.baby)
        .map(|(index, _)| index)
        .collect();
    let columns = 2;
    let tile_width = (width - 4.0) / columns as f32;
    let tile_height = (height - header_height - 4.0) / 2.0;
    col()
        .key("baby-content")
        .size(width, height)
        .child(
            row()
                .key("baby-header")
                .w_full()
                .h(header_height)
                .padding(12.0)
                .center_y()
                .justify_between()
                .flex_wrap()
                .gap(8.0)
                .child(
                    col()
                        .gap(4.0)
                        .child(heading("BABY CAMERAS", 24.0, ROSE))
                        .child(body("Cry detection is not connected", DARK_MUTED)),
                ),
        )
        .child(
            col()
                .key("baby-grid")
                .w_full()
                .gap(4.0)
                .children(cameras.chunks(columns).map(|pair| {
                    row().gap(4.0).children(
                        pair.iter()
                            .map(|&index| tile(state, cx, index, tile_width, tile_height)),
                    )
                })),
        )
}

fn detail(state: &State, cx: &Cx<State>, index: usize, width: f32, height: f32) -> El {
    let mut detail = rune::el()
        .key("baby-detail")
        .size(width, height)
        .child(tile(state, cx, index, width, height))
        .child(
            button(cx, "back-to-grid", "←", BONE, INK)
                .label("Back to grid")
                .w(48.0)
                .px(0.0)
                .absolute(16.0, height - 64.0)
                .on_press(|state: &mut State| state.focused = None),
        );
    if index == NURSERY {
        detail = detail.child(
            button(
                cx,
                "camera-mute",
                if state.live.muted {
                    "UNMUTE MIC"
                } else {
                    "MUTE MIC"
                },
                INK,
                BONE,
            )
            .w(160.0)
            .absolute(width - 176.0, height - 64.0)
            .on_press(|state: &mut State| state.live.muted = !state.live.muted),
        );
    }
    detail
}

fn tile(state: &State, cx: &Cx<State>, index: usize, width: f32, height: f32) -> El {
    let name = camera_name(state, index);
    let live = index == NURSERY && state.live.is_live();
    let detail = state.focused == Some(index);
    let border_width = if detail { 2.0 } else { 1.0 };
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
            if height < 180.0 { 40.0 } else { 72.0 },
            BONE.alpha(0.10),
        ));
    }
    picture = picture
        .absolute(border_width, border_width)
        .size(width - border_width * 2.0, height - border_width * 2.0);
    let header = row()
        .w(width - 24.0)
        .justify_between()
        .center_y()
        .child(tag(name, BONE, INK).key(format!("camera-overlay-{index}-name")))
        .child(tag(label, INK, BONE).key(format!("camera-overlay-{index}-status")));
    let footer = caption(
        if live {
            state.live.audio_label(state.focused == Some(NURSERY))
        } else {
            "CAMERA NOT CONNECTED"
        },
        DARK_MUTED,
    )
    .key(format!("camera-overlay-{index}-audio"));
    let header = header.absolute(12.0, 12.0);
    let footer = footer.absolute(12.0, height - 28.0);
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
        .border(border_width, if detail { ROSE } else { DARK_BORDER })
        .hover_border(ROSE)
        .children(vec![picture, header, footer])
        .on_press(move |state: &mut State| {
            if !detail && state.cameras[index].baby {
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
