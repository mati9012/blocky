use gpui_kit::{
    Canvas, Hsla, LineCap, PathBuilder, PathStyle, Pixels, Point, StrokeOptions, canvas, point,
};

use crate::Palette;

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

pub fn spark(values: Vec<f32>, color: Hsla) -> Canvas<()> {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if values.len() < 2 {
                return;
            }
            let high = values.iter().copied().fold(1.0_f32, f32::max);
            let step = bounds.size.width / (values.len() - 1) as f32;
            let mut path = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
                line_width: 2.0,
                line_cap: LineCap::Round,
                ..Default::default()
            }));
            for (index, value) in values.iter().enumerate() {
                let to = point(
                    bounds.origin.x + step * index as f32,
                    bounds.origin.y + bounds.size.height * (1.0 - value / high),
                );
                if index == 0 {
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
