use iced::alignment::{Horizontal, Vertical};
use iced::widget::canvas::{self, Frame, Geometry, LineDash, LineJoin, Path, Stroke};
use iced::{mouse, Color, Point, Rectangle, Renderer, Theme};
use postrs_load::TimelinePoint;

use crate::theme::*;

pub struct Timeline {
    pub points: Vec<TimelinePoint>,
}

fn axis(frame: &mut Frame, s: String, at: Point, color: Color, h: Horizontal) {
    frame.fill_text(canvas::Text {
        content: s,
        position: at,
        color,
        size: 10.0.into(),
        font: MONO,
        horizontal_alignment: h,
        vertical_alignment: Vertical::Center,
        ..Default::default()
    });
}

impl<M> canvas::Program<M> for Timeline {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let (l, r, t, b) = (44.0, bounds.width - 44.0, 10.0, bounds.height - 22.0);
        if r <= l || b <= t {
            return vec![frame.into_geometry()];
        }
        let max_rps = self.points.iter().map(|p| p.rps).fold(1.0, f64::max) * 1.1;
        let max_p95 = self.points.iter().map(|p| p.p95_ms).fold(1.0, f64::max) * 1.1;
        let first = self.points.first().map(|p| p.second).unwrap_or(0);
        let last = self.points.last().map(|p| p.second).unwrap_or(0);
        let span = (last - first).max(1) as f32;

        for i in 0..=4 {
            let y = b - (b - t) * i as f32 / 4.0;
            frame.stroke(
                &Path::line(Point::new(l, y), Point::new(r, y)),
                Stroke::default().with_color(OUTLINE),
            );
            let f = i as f64 / 4.0;
            axis(
                &mut frame,
                format!("{:.0}", max_rps * f),
                Point::new(l - 6.0, y),
                SECONDARY,
                Horizontal::Right,
            );
            axis(
                &mut frame,
                format!("{:.0}", max_p95 * f),
                Point::new(r + 6.0, y),
                PRIMARY,
                Horizontal::Left,
            );
        }
        axis(
            &mut frame,
            format!("{first}s"),
            Point::new(l, b + 14.0),
            MUTED,
            Horizontal::Left,
        );
        axis(
            &mut frame,
            format!("{last}s"),
            Point::new(r, b + 14.0),
            MUTED,
            Horizontal::Right,
        );

        let at = |p: &TimelinePoint, v: f64, max: f64| {
            Point::new(
                l + (r - l) * (p.second - first) as f32 / span,
                b - (b - t) * (v / max) as f32,
            )
        };
        for (series, color, dashed) in [(0, SECONDARY, false), (1, PRIMARY, true)] {
            let pts: Vec<Point> = self
                .points
                .iter()
                .map(|p| {
                    if series == 0 {
                        at(p, p.rps, max_rps)
                    } else {
                        at(p, p.p95_ms, max_p95)
                    }
                })
                .collect();
            if pts.len() == 1 {
                frame.fill(&Path::circle(pts[0], 3.0), color);
                continue;
            }
            let path = Path::new(|b| {
                b.move_to(pts[0]);
                for p in &pts[1..] {
                    b.line_to(*p);
                }
            });
            let mut stroke = Stroke::default().with_color(color).with_width(2.0);
            stroke.line_join = LineJoin::Round;
            if dashed {
                stroke.line_dash = LineDash {
                    segments: &[5.0, 4.0],
                    offset: 0,
                };
            }
            frame.stroke(&path, stroke);
        }
        vec![frame.into_geometry()]
    }
}
