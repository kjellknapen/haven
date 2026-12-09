use super::State;
use super::cameras;
use super::components::{body, button, caption, heading, statistic, toggle};
use super::palette::{BONE, CONCRETE, INK, MUTED, ROSE};
use rune::{Cx, El, col, row};

pub(super) fn dashboard(state: &State, cx: &Cx<State>, width: f32) -> El {
    let narrow = width < 600.0;
    let wide = width >= 1000.0;
    let mut hero = row().w_full().items_end().gap(24.0).child(
        heading(
            if narrow { "EVENING." } else { "GOOD\nEVENING." },
            if narrow {
                76.0
            } else {
                (width * 0.1).min(132.0)
            },
            INK,
        )
        .grow(1.0),
    );
    if wide {
        hero = hero.child(
            row()
                .w(366.0)
                .child(statistic("06", "DEMO\nCAMERAS", INK, BONE))
                .child(statistic("04", "BABY\nCAMERAS", BONE, INK))
                .child(statistic(
                    if state.live.is_live() { "01" } else { "00" },
                    "LIVE\nCONNECTIONS",
                    CONCRETE,
                    INK,
                )),
        );
    }
    let mut content = col()
        .w_full()
        .gap(if narrow { 14.0 } else { 24.0 })
        .child(hero);
    if narrow {
        content = content
            .child(body("Your home, together.", INK))
            .child(cameras::tile(state, cx, 2, width, 180.0));
    } else if wide {
        content = content.child(
            row()
                .w_full()
                .gap(20.0)
                .child(cameras::grid(state, cx, width - 320.0, 3))
                .child(scenes(state, cx).w(300.0)),
        );
    } else {
        content = content.child(cameras::grid(state, cx, width, 2));
    }
    content = content.child(controls(state, width));
    if !wide {
        content = content.child(scenes(state, cx));
    }
    content.child(body(
        "Home controls are demos. Cry detection is not connected.",
        MUTED,
    ))
}

fn scenes(state: &State, cx: &Cx<State>) -> El {
    col()
        .key("scenes")
        .gap(10.0)
        .child(caption("SCENES", INK))
        .children(
            ["EVENING", "NIGHT", "AWAY", "MOVIE"]
                .into_iter()
                .map(|name| {
                    button(
                        cx,
                        name,
                        if name == "NIGHT" {
                            "NIGHT, BABY AWAKE MODE"
                        } else {
                            name
                        },
                        if state.scene == name { INK } else { BONE },
                        if state.scene == name { BONE } else { INK },
                    )
                    .h(56.0)
                    .w_full()
                    .items_start()
                    .on_press(move |state: &mut State| {
                        state.scene = name;
                        state.living_room_on = matches!(name, "EVENING" | "MOVIE");
                        state.nursery_light_on = false;
                    })
                }),
        )
        .child(
            button(cx, "start-baby", "LOCK IN BABY MODE", INK, BONE)
                .w_full()
                .on_press(|state: &mut State| {
                    state.focused = None;
                    state.session.lock_baby_mode();
                }),
        )
}

pub(super) fn controls(state: &State, width: f32) -> El {
    let columns = if width >= 900.0 { 4 } else { 2 };
    let card_width = (width - (columns - 1) as f32 * 12.0) / columns as f32;
    let cards = [
        light("living-room", "LIVING ROOM", state.living_room_on)
            .on_press(|state: &mut State| state.living_room_on = !state.living_room_on),
        control_card("THERMOSTAT / SAMPLE", "21°", false),
        control_card("GARAGE / NOT LINKED", "UNKNOWN", false),
        light("nursery-light", "NURSERY LIGHT", state.nursery_light_on)
            .on_press(|state: &mut State| state.nursery_light_on = !state.nursery_light_on),
    ];
    row()
        .key("home-controls")
        .w_full()
        .flex_wrap()
        .gap(12.0)
        .children(cards.into_iter().map(|card| card.w(card_width)))
}

fn control_card(name: &str, value: &str, active: bool) -> El {
    let foreground = if active { BONE } else { INK };
    col()
        .h(88.0)
        .padding(16.0)
        .gap(10.0)
        .border(1.0, INK)
        .fill(if active { INK } else { BONE })
        .child(caption(name, foreground))
        .child(heading(value, 24.0, foreground))
}

fn light(key: &str, name: &str, on: bool) -> El {
    let foreground = if on { BONE } else { INK };
    col()
        .key(key)
        .role("switch")
        .label(name)
        .checked(on)
        .focusable(true)
        .h(88.0)
        .padding(16.0)
        .gap(10.0)
        .border(1.0, INK)
        .fill(if on { INK } else { BONE })
        .child(caption(name, foreground))
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(heading(if on { "ON" } else { "OFF" }, 24.0, foreground))
                .child(toggle(on)),
        )
        .hover_border(ROSE)
}
