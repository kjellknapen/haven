use super::{State, cameras, components, home, palette};
use crate::companion::domain::session::Page;
use components::{background_grid, body, button, heading, tag, wordmark};
use palette::{BONE, DARK_MUTED, INK, ROSE};
use rune::{Cx, El, Key, KeyEvent, ScrollSpec, Tx, col, row};

pub(crate) fn view(state: &State, cx: &mut Cx<State>) -> El {
    let [width, height] = cx.layout_size("app").unwrap_or([1440.0, 960.0]);
    let baby = state.session.page() == Page::Baby;
    let narrow = width < 680.0;
    let padding = if narrow {
        16.0
    } else if baby {
        28.0
    } else {
        48.0
    };
    let [top, right, bottom, left] = cx.safe_area();
    let inner_width = (width - padding * 2.0 - left - right).max(0.0);
    let foreground = if baby { BONE } else { INK };
    cx.foreground(foreground);
    cx.focus_ring(2.0, 3.0, if baby { ROSE } else { INK });
    if baby && !state.unlock_requested {
        return rune::el()
            .key("app")
            .w_full()
            .h_full()
            .pt(top)
            .pr(right)
            .pb(bottom)
            .pl(left)
            .fill(INK)
            .shape(background_grid(width, height, true))
            .child(cameras::baby_mode(
                state,
                cx,
                width - left - right,
                height - top - bottom,
            ));
    }
    let content = if state.unlock_requested {
        unlock_confirmation(cx)
    } else {
        match state.session.page() {
            Page::Home => home::dashboard(state, cx, inner_width),
            Page::Cameras => cameras::overview(state, cx, inner_width),
            Page::Baby => cameras::baby_mode(state, cx, inner_width, height - 56.0 - top - bottom),
            Page::Controls => home::controls(state, inner_width),
        }
    };
    let mut root = col()
        .key("app")
        .w_full()
        .h_full()
        .pt(if baby {
            28.0 + top
        } else if narrow {
            20.0 + top
        } else {
            24.0 + top
        })
        .pr(padding + right)
        .pb(if narrow && !baby {
            bottom
        } else {
            16.0 + bottom
        })
        .pl(padding + left)
        .gap(if baby {
            24.0
        } else if narrow {
            16.0
        } else {
            8.0
        })
        .fill(if baby { INK } else { ROSE })
        .shape(background_grid(width, height, baby));
    if !baby {
        let mut header = row()
            .w_full()
            .center_y()
            .justify_between()
            .gap(16.0)
            .child(wordmark(if narrow { 22.0 } else { 28.0 }, INK));
        if !narrow {
            header = header.child(navigation(state, narrow));
        }
        root = root.child(header.child(tag("DEMO HOME", INK, BONE)));
    }
    root = root.child(
        col()
            .key("content")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .child(content),
    );
    if narrow && !baby {
        root = root.child(navigation(state, true).w(width - left - right).ml(-padding));
    }
    root
}

pub(crate) fn handle_key(state: &mut State, event: &KeyEvent, _: &mut Tx) -> bool {
    if event.key != Key::Escape {
        return false;
    }
    if state.unlock_requested {
        state.unlock_requested = false;
    } else if state.focused.is_some() {
        state.focused = None;
    } else if state.session.is_locked() {
        state.unlock_requested = true;
    } else if state.session.page() != Page::Home {
        state.navigate(Page::Home);
    } else {
        return false;
    }
    true
}

fn navigation(state: &State, narrow: bool) -> El {
    row()
        .w_full()
        .max_w(440.0)
        .fill(if narrow { INK } else { ROSE })
        .gap(if narrow { 0.0 } else { 8.0 })
        .children(
            [
                ("home", "HOME", Page::Home),
                ("cameras", "CAMERAS", Page::Cameras),
                ("baby", "BABY", Page::Baby),
                ("controls", "CONTROLS", Page::Controls),
            ]
            .into_iter()
            .map(|(key, title, page)| {
                let active = state.session.page() == page;
                rune::el()
                    .key(key)
                    .role("button")
                    .label(title)
                    .focusable(true)
                    .h(if narrow { 64.0 } else { 48.0 })
                    .grow(1.0)
                    .center()
                    .border_sides(
                        if narrow {
                            [0.0, 0.0, 2.0, 0.0]
                        } else {
                            [1.0; 4]
                        },
                        if narrow && active { ROSE } else { INK },
                    )
                    .fill(if active || narrow { INK } else { BONE })
                    .child(
                        components::caption(
                            title,
                            if active {
                                BONE
                            } else if narrow {
                                DARK_MUTED
                            } else {
                                INK
                            },
                        )
                        .font(components::CONTROL_TYPE),
                    )
                    .on_press(move |state: &mut State| state.navigate(page))
            }),
        )
}

fn unlock_confirmation(cx: &Cx<State>) -> El {
    col()
        .key("unlock-confirmation")
        .w_full()
        .padding(32.0)
        .gap(24.0)
        .fill(BONE)
        .border(1.0, INK)
        .child(heading("LEAVE BABY MODE?", 36.0, INK))
        .child(body(
            "This unlocks home navigation. It does not lock or unlock the tablet itself.",
            INK,
        ))
        .child(
            row()
                .flex_wrap()
                .gap(16.0)
                .child(
                    button(cx, "cancel-unlock", "KEEP MONITORING", INK, BONE)
                        .on_press(|state: &mut State| state.unlock_requested = false),
                )
                .child(
                    button(cx, "confirm-unlock", "UNLOCK & GO HOME", ROSE, INK).on_press(
                        |state: &mut State| {
                            state.session.confirm_exit_baby_mode();
                            state.unlock_requested = false;
                            state.focused = None;
                        },
                    ),
                ),
        )
}
