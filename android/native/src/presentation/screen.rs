use super::{
    State, cameras,
    palette::{BONE, INK, ROSE},
};
use rune::{Cx, El, Key, KeyEvent, Tx};

pub(crate) fn view(state: &State, cx: &mut Cx<State>) -> El {
    let [width, height] = cx.layout_size("app").unwrap_or([800.0, 480.0]);
    let [top, right, bottom, left] = cx.safe_area();
    cx.foreground(BONE);
    cx.focus_ring(2.0, 3.0, ROSE);
    rune::el()
        .key("app")
        .w_full()
        .h_full()
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .fill(INK)
        .child(cameras::baby_mode(
            state,
            cx,
            width - left - right,
            height - top - bottom,
        ))
}

pub(crate) fn handle_key(state: &mut State, event: &KeyEvent, _: &mut Tx) -> bool {
    if event.key == Key::Escape && state.focused.is_some() {
        state.focused = None;
        return true;
    }
    false
}
