use super::State;
use super::palette::{BONE, DIVIDER, INK, ROSE};
use rune::{Color, Cx, El, Family, FillRule, LineCap, Shape, TextStyle, col, el, row, text};

pub(super) const CONTROL_TYPE: TextStyle = TextStyle::new(12.0, 500.0).mono().tracking(0.48);

pub(super) fn heading(value: &str, size: f32, color: Color) -> El {
    text(value)
        .font(
            TextStyle::new(size, 700.0)
                .family(Family::Named("Chakra Petch"))
                .lh(size * 0.95),
        )
        .color(color)
        .wrap()
}

pub(super) fn caption(value: &str, color: Color) -> El {
    text(value)
        .font(TextStyle::new(12.0, 500.0).mono().tracking(0.24))
        .color(color)
        .wrap()
}

pub(super) fn body(value: &str, color: Color) -> El {
    text(value)
        .font(TextStyle::new(14.0, 500.0).lh(21.0))
        .color(color)
        .wrap()
}

pub(super) fn mark(size: f32, color: Color) -> El {
    el().size(size, size).shape(
        Shape::new()
            .fill_svg_with(
                "M6 14L16 6H42V42H6ZM18 18H30V30H18Z",
                FillRule::EvenOdd,
                color,
            )
            .view_box(48.0, 48.0),
    )
}

pub(super) fn wordmark(size: f32, color: Color) -> El {
    row()
        .center_y()
        .gap(8.0)
        .label("Haven")
        .child(mark(size, color))
        .child(
            row()
                .items_end()
                .gap(2.0)
                .child(
                    heading("HAVEN", size, color).font(
                        TextStyle::new(size, 700.0)
                            .family(Family::Named("Chakra Petch"))
                            .lh(size * 0.95)
                            .tracking(size * 0.02),
                    ),
                )
                .child(el().size(size * 0.17, size * 0.17).fill(color)),
        )
}

pub(super) fn button(
    cx: &Cx<State>,
    key: &str,
    title: &str,
    background: Color,
    foreground: Color,
) -> El {
    let [width, height] = cx.layout_size(key).unwrap_or([160.0, 48.0]);
    el().key(key)
        .role("button")
        .label(title)
        .focusable(true)
        .min_h(48.0)
        .px(22.0)
        .py(12.0)
        .center()
        .shape(Shape::new().fill(
            vec![
                [0.0, 0.0],
                [width, 0.0],
                [width, height - 10.0],
                [width - 10.0, height],
                [0.0, height],
            ],
            background,
        ))
        .child(caption(title, foreground).font(CONTROL_TYPE))
}

pub(super) fn tag(value: &str, background: Color, foreground: Color) -> El {
    el().px(6.0)
        .py(3.0)
        .border(1.0, foreground)
        .fill(background)
        .child(
            text(value)
                .font(TextStyle::new(10.0, 500.0).mono())
                .truncate()
                .color(foreground),
        )
}

pub(super) fn toggle(on: bool) -> El {
    el().size(44.0, 24.0)
        .fill(if on { ROSE } else { DIVIDER })
        .border(1.0, INK)
        .child(
            el().size(18.0, 18.0)
                .fill(INK)
                .absolute(if on { 23.0 } else { 3.0 }, 3.0),
        )
}

pub(super) fn statistic(value: &str, label: &str, background: Color, foreground: Color) -> El {
    col()
        .padding(20.0)
        .gap(8.0)
        .grow(1.0)
        .border(1.0, INK)
        .fill(background)
        .child(heading(value, 40.0, foreground))
        .child(caption(label, foreground))
}

pub(super) fn background_grid(width: f32, height: f32, dark: bool) -> Shape {
    let line = if dark {
        BONE.alpha(0.07)
    } else {
        INK.alpha(0.14)
    };
    let mut shape = Shape::new();
    for x in (0..width as usize).step_by(80) {
        shape = shape.stroke_with(
            vec![[x as f32, 0.0], [x as f32, height]],
            false,
            1.0,
            LineCap::Butt,
            line,
        );
    }
    for y in (0..height as usize).step_by(80) {
        shape = shape.stroke_with(
            vec![[0.0, y as f32], [width, y as f32]],
            false,
            1.0,
            LineCap::Butt,
            line,
        );
    }
    shape
}
