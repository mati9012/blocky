use gpui_kit::{
    Canvas, Hsla, LineCap, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, Styled, Window,
    canvas, point, px,
};

use crate::Palette;

fn at(c: Point<Pixels>, r: Pixels, degrees: f32) -> Point<Pixels> {
    let a = degrees.to_radians();
    point(c.x + r * a.cos(), c.y + r * a.sin())
}

fn round_stroke(width: f32) -> PathBuilder {
    PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: width,
        line_cap: LineCap::Round,
        ..Default::default()
    }))
}

fn arc(
    window: &mut Window,
    c: Point<Pixels>,
    r: Pixels,
    from: f32,
    to: f32,
    width: f32,
    color: Hsla,
) {
    if to - from >= 360.0 {
        arc(window, c, r, from, from + 180.0, width, color);
        arc(window, c, r, from + 180.0, from + 360.0, width, color);
        return;
    }
    if to <= from {
        return;
    }
    let mut path = round_stroke(width);
    path.move_to(at(c, r, from));
    path.arc_to(point(r, r), px(0.), to - from > 180.0, true, at(c, r, to));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

fn dot(window: &mut Window, c: Point<Pixels>, r: Pixels, color: Hsla) {
    let mut path = PathBuilder::fill();
    path.move_to(at(c, r, 0.0));
    path.arc_to(point(r, r), px(0.), false, true, at(c, r, 180.0));
    path.arc_to(point(r, r), px(0.), false, true, at(c, r, 360.0));
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

pub fn gauge(value: f32, p: &Palette) -> Canvas<()> {
    let (track, fill, needle) = (p.track, p.text, p.accent);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let width = 10.0;
            let r = (bounds.size.width - px(width)).min(bounds.size.height - px(width)) / 1.5;
            let c = point(bounds.center().x, bounds.origin.y + px(width / 2.0) + r);
            let end = 150.0 + 240.0 * value;
            arc(window, c, r, 150.0, 390.0, width, track);
            arc(window, c, r, 150.0, end, width, fill);
            let mut hand = round_stroke(4.0);
            hand.move_to(c);
            hand.line_to(at(c, r * 0.72, end));
            if let Ok(hand) = hand.build() {
                window.paint_path(hand, needle);
            }
            dot(window, c, px(6.), fill);
        },
    )
}

pub fn rings(values: Vec<(f32, Hsla)>, track: Hsla, width: f32, gap: f32) -> Canvas<()> {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let c = bounds.center();
            let outer = bounds.size.width.min(bounds.size.height) / 2.0 - px(width / 2.0);
            for (i, (fraction, color)) in values.iter().enumerate() {
                let r = outer - px(i as f32 * (width + gap));
                arc(window, c, r, 0.0, 360.0, width, track);
                arc(window, c, r, -90.0, -90.0 + 360.0 * fraction, width, *color);
            }
        },
    )
    .size_full()
}

pub fn spark(values: &'static [f32], color: Hsla) -> Canvas<()> {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (low, high) = values
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
            let step = bounds.size.width / (values.len() - 1) as f32;
            let mut path = round_stroke(2.0);
            for (i, v) in values.iter().enumerate() {
                let y = bounds.origin.y + bounds.size.height * (1.0 - (v - low) / (high - low));
                let to = point(bounds.origin.x + step * i as f32, y);
                if i == 0 {
                    path.move_to(to);
                } else {
                    path.line_to(to);
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
}

pub fn logo(p: &Palette) -> Canvas<()> {
    let faces = [
        (
            [(12.0, 2.0), (22.0, 7.5), (12.0, 13.0), (2.0, 7.5)],
            p.accent,
        ),
        (
            [(2.0, 7.5), (12.0, 13.0), (12.0, 23.0), (2.0, 17.5)],
            p.strong,
        ),
        (
            [(22.0, 7.5), (12.0, 13.0), (12.0, 23.0), (22.0, 17.5)],
            p.track,
        ),
    ];
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let scale = bounds.size.width / 24.0;
            for (points, color) in faces {
                let corners: Vec<Point<Pixels>> = points
                    .iter()
                    .map(|(x, y)| point(bounds.origin.x + scale * *x, bounds.origin.y + scale * *y))
                    .collect();
                let mut path = PathBuilder::fill();
                path.add_polygon(&corners, true);
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
}
