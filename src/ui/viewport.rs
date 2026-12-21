use super::*;

pub(super) const CANVAS_PADDING: f32 = 37.;
const MIN_ZOOM: f32 = 0.25;
const MAX_ZOOM: f32 = 4.;
pub(super) const ZOOM_STEP: f32 = 1.25;

#[derive(Default)]
pub(super) struct CanvasViewport {
    pub(super) scroll: ScrollHandle,
    pub(super) over_movable_object: bool,
    pinch_start: Option<(f32, Point<Pixels>)>,
    save_zoom: Option<Task<()>>,
}

impl Editor {
    pub(super) fn scroll_canvas(
        &mut self,
        event: &ScrollEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.modal.is_some() || self.drag.is_some() {
            cx.stop_propagation();
        } else if event.modifiers.control {
            // Precision scroll supplies fractional pixels. A conventional wheel notch is
            // usually three lines on Windows.
            let steps = match event.delta {
                ScrollDelta::Pixels(delta) => f32::from(delta.y) / 84.,
                ScrollDelta::Lines(delta) => delta.y / 3.,
            };
            self.zoom_at(
                ZOOM_STEP.powf(steps.clamp(-4., 4.)),
                Some(event.position),
                cx,
            );
            cx.stop_propagation();
        }
    }

    pub(super) fn pinch_canvas(
        &mut self,
        event: &PinchEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event.phase {
            TouchPhase::Started => {
                self.viewport.pinch_start = None;
                if self.modal.is_none()
                    && self.drag.is_none()
                    && self.viewport.scroll.bounds().contains(&event.position)
                {
                    self.viewport.pinch_start =
                        Some((self.settings.zoom, self.viewport.scroll.offset()));
                    cx.stop_propagation();
                }
            }
            TouchPhase::Moved
                if self.viewport.pinch_start.is_some()
                    && self.modal.is_none()
                    && self.drag.is_none() =>
            {
                self.zoom_at(1. + event.delta, Some(event.position), cx);
                cx.stop_propagation();
            }
            TouchPhase::Ended => {
                self.viewport.pinch_start = None;
            }
            TouchPhase::Cancelled => {
                if let Some((zoom, offset)) = self.viewport.pinch_start.take()
                    && (self.settings.zoom != zoom || self.viewport.scroll.offset() != offset)
                {
                    self.settings.zoom = zoom;
                    self.viewport.scroll.set_offset(offset);
                    self.defer_zoom_save(cx);
                }
            }
            _ => {}
        }
    }

    pub(super) fn zoom_at(
        &mut self,
        multiplier: f32,
        anchor: Option<Point<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        if !multiplier.is_finite() || multiplier <= 0. {
            return;
        }
        let next = (self.settings.zoom * multiplier).clamp(MIN_ZOOM, MAX_ZOOM);
        if next == self.settings.zoom {
            return;
        }
        let (width, height) = self.document.size_mm();
        let current_paper = point(px(width * self.scale()), px(height * self.scale()));
        let ratio = next / self.settings.zoom;
        let scroll = &self.viewport.scroll;
        let viewport = scroll.bounds();
        let anchor = anchor.unwrap_or_else(|| viewport.center()) - viewport.origin;
        scroll.set_offset(zoom_offset(
            viewport.size,
            current_paper,
            scroll.offset(),
            anchor,
            ratio,
        ));
        self.settings.zoom = next;
        self.defer_zoom_save(cx);
    }

    pub(super) fn reset_zoom(&mut self, cx: &mut Context<Self>) {
        self.zoom_at(1. / self.settings.zoom, None, cx);
    }

    fn defer_zoom_save(&mut self, cx: &mut Context<Self>) {
        self.viewport.save_zoom = Some(cx.spawn(async move |editor, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let _ = editor.update(cx, |editor, cx| {
                editor.flush_zoom();
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn flush_zoom(&mut self) {
        if self.viewport.save_zoom.take().is_some() {
            self.save_settings();
        }
    }
}

fn zoom_offset(
    viewport: Size<Pixels>,
    paper: Point<Pixels>,
    offset: Point<Pixels>,
    anchor: Point<Pixels>,
    ratio: f32,
) -> Point<Pixels> {
    let viewport = Point::from(viewport);
    let padding = point(px(CANVAS_PADDING), px(CANVAS_PADDING));
    let centered = |paper| ((viewport - paper) * 0.5).max(&padding);
    let paper_anchor = anchor - centered(paper) - offset;
    let new_paper = paper * ratio;
    let next = anchor - centered(new_paper) - paper_anchor * ratio;
    let limit = (new_paper + padding * 2. - viewport).max(&Point::default());
    point(
        next.x.clamp(-limit.x, px(0.)),
        next.y.clamp(-limit.y, px(0.)),
    )
}

#[cfg(test)]
mod tests {
    use gpui::{Point, point, px, size};

    use super::zoom_offset;

    #[test]
    fn anchor_stays_at_the_pointer_when_centered_paper_starts_overflowing() {
        let offset = zoom_offset(
            size(px(600.), px(400.)),
            point(px(400.), px(180.)),
            Point::default(),
            point(px(340.), px(200.)),
            1.5,
        );
        assert_eq!(offset, point(px(-57.), px(0.)));
    }

    #[test]
    fn zoom_clamps_the_offset_to_the_new_scroll_limits() {
        let offset = zoom_offset(
            size(px(600.), px(400.)),
            point(px(1000.), px(600.)),
            point(px(-474.), px(-274.)),
            Point::default(),
            0.5,
        );
        assert_eq!(offset, point(px(0.), px(0.)));
    }
}
