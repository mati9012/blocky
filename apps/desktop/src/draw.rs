use gpui_kit::{Canvas, PathBuilder, Pixels, Point, canvas, point};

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
