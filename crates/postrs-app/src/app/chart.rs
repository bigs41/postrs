use iced::widget::{column, container, row, Space};
use iced::{Alignment, Color, Length};
use postrs_load::TimelinePoint;

use crate::theme::*;
use crate::ui::El;

#[derive(Clone)]
pub struct Timeline {
    pub points: Vec<TimelinePoint>,
}

#[derive(Clone, Copy, Debug)]
pub struct TimelineScale {
    pub max_rps: f64,
    pub max_p95: f64,
    pub first: u64,
    pub last: u64,
}

impl Timeline {
    pub fn scale(&self) -> TimelineScale {
        timeline_scale(&self.points)
    }
}

pub fn timeline_scale(points: &[TimelinePoint]) -> TimelineScale {
    let max_rps = points.iter().map(|p| p.rps).fold(1.0, f64::max) * 1.1;
    let max_p95 = points.iter().map(|p| p.p95_ms).fold(1.0, f64::max) * 1.1;
    let first = points.first().map(|p| p.second).unwrap_or(0);
    let last = points.last().map(|p| p.second).unwrap_or(0);
    TimelineScale {
        max_rps,
        max_p95,
        first,
        last,
    }
}

const BAR_W: f32 = 6.0;
const BUCKET_GAP: u16 = 3;

/// Widget-only plot — `iced` canvas misplaces geometry on the tiny-skia backend.
pub fn timeline_plot(points: &[TimelinePoint], plot_h: f32) -> El<'static> {
    let scale = timeline_scale(points);
    let inner_h = plot_h.max(40.0) - 8.0;

    let mut buckets = row![]
        .height(Length::Fixed(plot_h))
        .spacing(BUCKET_GAP)
        .align_y(Alignment::End);

    for p in points {
        let hr = ((p.rps / scale.max_rps) * f64::from(inner_h)) as f32;
        let hp = ((p.p95_ms / scale.max_p95) * f64::from(inner_h)) as f32;
        buckets = buckets.push(
            row![
                vbar(hr, SECONDARY, inner_h),
                vbar(hp, PRIMARY, inner_h),
            ]
            .spacing(1)
            .align_y(Alignment::End),
        );
    }

    container(buckets)
        .width(Length::Fill)
        .height(plot_h)
        .padding(4)
        .align_x(Alignment::Center)
        .align_y(Alignment::End)
        .style(fill(SURFACE_LOW))
        .clip(true)
        .into()
}

fn vbar(h: f32, color: Color, max_h: f32) -> El<'static> {
    let h = h.clamp(0.0, max_h);
    if h < 1.0 {
        return Space::new(Length::Fixed(BAR_W), Length::Fixed(0.0)).into();
    }
    let pad = (max_h - h).max(0.0);
    column![
        Space::new(Length::Fixed(BAR_W), Length::Fixed(pad)),
        container(Space::new(Length::Fixed(BAR_W), Length::Fixed(h))).style(fill(color)),
    ]
    .height(Length::Fixed(max_h))
    .width(Length::Fixed(BAR_W))
    .into()
}