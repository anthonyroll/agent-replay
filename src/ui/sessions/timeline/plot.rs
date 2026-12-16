use super::{Action, AgentReplay, Palette, Timeline, Trace, act, row};
use crate::imports::activity::Track;
use gpui_kit::{
    Bounds, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder,
    Pixels, Point, ScrollEvent, TestSupportExt, canvas, div, fill, point, prelude::*, px, rems,
    size,
};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy)]
struct Mark {
    x: f32,
    lane: usize,
    index: usize,
    highlight: bool,
    count: usize,
    height: Option<f32>,
    segment: usize,
}

fn relative(bounds: Bounds<Pixels>, pos: Point<Pixels>) -> f64 {
    f64::from(((pos.x - bounds.left()) / bounds.size.width.max(px(1.))).clamp(0., 1.))
}

fn hit(marks: &[Mark], bounds: Bounds<Pixels>, pos: Point<Pixels>, lanes: usize) -> Option<usize> {
    let lane = ((pos.y - bounds.top()) / bounds.size.height * lanes as f32) as usize;
    let x = relative(bounds, pos) as f32;
    marks
        .iter()
        .filter(|m| m.lane == lane && bounds.size.width * (m.x - x).abs() <= px(8.))
        .min_by(|a, b| (a.x - x).abs().total_cmp(&(b.x - x).abs()))
        .map(|m| m.index)
}

impl Timeline {
    pub(super) fn plot(
        &self,
        tr: &Trace,
        expanded: bool,
        p: Palette,
        cx: &Context<AgentReplay>,
        preview: Option<usize>,
    ) -> Div {
        use Track::*;
        let mut lanes = vec![
            (Context, "Contexte"),
            (Turn, "Tours"),
            (Compaction, "Compact."),
            (Error, "Erreurs"),
            (Edit, "Éditions"),
        ];
        if !tr.breaks.is_empty() {
            lanes.push((Break, "Pauses"));
        }
        if expanded {
            lanes.extend([
                (Tool, "Outils"),
                (Skill, "Skills"),
                (Mcp, "MCP"),
                (Agent, "Agents"),
            ]);
        }
        let count = lanes.len();
        let lane_height = if expanded && self.reference.is_some() {
            0.875
        } else {
            1.
        };
        let mut labels = div().w(rems(5.)).flex_shrink_0();
        let mut marks = Vec::new();
        let visible = self.visible(tr);
        let history = tr.history(self.selected().and_then(|e| e.agent));
        for (lane, &(track, name)) in lanes.iter().enumerate() {
            labels = labels.child(
                div()
                    .text_size(rems(0.75))
                    .text_color(p.muted)
                    .h(rems(lane_height))
                    .line_height(rems(lane_height))
                    .child(name),
            );
            let indices: &[usize] = if track == Context {
                history.map_or(&[], |h| h.samples.as_slice())
            } else {
                &tr.tracks[track as usize]
            };
            let mut start = indices.partition_point(|&ix| ix < visible.start);
            let stop = indices.partition_point(|&ix| ix < visible.end);
            // Sauter directement à la prochaine colonne occupée, même pour
            // plusieurs milliers d'événements simultanés.
            while start < stop {
                let index = indices[start];
                let pos = self.x(tr, &tr.events[index]);
                let x = ((pos - self.viewport_start) / self.width()).clamp(0., 1.);
                let next = pos + self.width() / 160.;
                let n = indices[start..stop]
                    .partition_point(|&i| self.x(tr, &tr.events[i]) < next)
                    .max(1);
                let bucket = &indices[start..start + n];
                let target = match bucket.binary_search(&self.cursor) {
                    Ok(current) if n > 1 => bucket[(current + 1) % n],
                    _ => index,
                };
                marks.push(Mark {
                    x: x as f32,
                    lane,
                    index: target,
                    highlight: preview.is_some_and(|i| bucket.binary_search(&i).is_ok()),
                    count: n,
                    height: if track == Context {
                        tr.events[index].context.as_ref().map(|r| {
                            r.tokens as f32
                                / history.and_then(|h| h.peak).unwrap_or(1).max(1) as f32
                        })
                    } else {
                        None
                    },
                    segment: if track == Context {
                        history.unwrap().segment_start(index)
                    } else {
                        0
                    },
                });
                start += n;
            }
        }
        let cursor = self
            .selected_x()
            .map(|pos| ((pos - self.viewport_start) / self.width()) as f32);
        let coordinate = |at| {
            let i = tr.events[..tr.dated].partition_point(|e| e.at < Some(at));
            tr.events.get(i).map(|event| {
                ((self.x(tr, event) - self.viewport_start) / self.width()).clamp(0., 1.) as f32
            })
        };
        let anchor = self.anchor.and_then(coordinate);
        let end = self.period_end.and_then(coordinate).or(cursor);
        let marks = Rc::new(marks);
        let painted = marks.clone();
        let hovered = marks.clone();
        let bounds = Rc::new(Cell::new(Bounds::default()));
        let measured = bounds.clone();
        let moved = bounds.clone();
        let down = bounds.clone();
        let wheel = bounds.clone();
        let graph = div()
            .id("timeline-plot")
            .test_support()
            .role(gpui_kit::Role::Region)
            .aria_label("Pistes de la timeline")
            .flex_1()
            .h_full()
            .min_w_0()
            .bg(p.panel)
            .cursor_crosshair()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |view, e: &MouseDownEvent, window, cx| {
                    let t = &mut view.current_browser().timeline;
                    t.drag = Some((relative(down.get(), e.position), t.viewport_start));
                    window.focus(&view.detail_focus, cx);
                }),
            )
            .on_mouse_move(cx.listener(move |view, e: &MouseMoveEvent, _, cx| {
                let t = &mut view.current_browser().timeline;
                if let Some((x, left)) = t.drag
                    && e.pressed_button == Some(MouseButton::Left)
                {
                    let delta = x - relative(moved.get(), e.position);
                    t.pan(left + delta * t.width());
                    cx.notify();
                } else {
                    let hover = hit(&hovered, moved.get(), e.position, count);
                    if t.hover != hover {
                        t.hover = hover;
                        cx.notify();
                    }
                }
            }))
            .on_hover(cx.listener(|view, inside: &bool, _, cx| {
                if !inside && view.current_browser().timeline.hover.take().is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|view, _, _, _| view.current_browser().timeline.drag = None),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |view, e: &MouseUpEvent, window, cx| {
                    let t = &mut view.current_browser().timeline;
                    let x = relative(bounds.get(), e.position);
                    let Some((start, _)) = t.drag.take() else {
                        return;
                    };
                    if (start - x).abs() > 0.006 {
                        return;
                    }
                    let target = hit(&marks, bounds.get(), e.position, count);
                    if e.click_count >= 2 {
                        if let Some(i) = target {
                            t.select(i);
                        }
                        t.zoom(1, t.viewport_start + x * t.width());
                        cx.notify();
                    } else if let Some(i) = target {
                        act(view, Action::Select(i), window, cx);
                        act(view, Action::Open, window, cx);
                    }
                }),
            )
            .on_scroll(cx.listener(move |view, e: &ScrollEvent, window, cx| {
                if !e.modifiers.control {
                    return;
                }
                let t = &mut view.current_browser().timeline;
                let x = relative(wheel.get(), e.position);
                let dy = e.delta.pixel_delta(window.rem_size()).y;
                t.zoom(
                    if dy > px(0.) { 1 } else { -1 },
                    t.viewport_start + x * t.width(),
                );
                cx.stop_propagation();
                cx.notify();
            }))
            .child(
                canvas(
                    move |b, _, _| measured.set(b),
                    move |b, _, window, _| {
                        let h = b.size.height / count as f32;
                        let x = |f: f32| b.left() + (b.size.width - px(4.)) * f + px(2.);
                        if let Some((a, c)) = anchor.zip(end) {
                            let from = x(a.min(c).max(0.));
                            let to = x(a.max(c).min(1.));
                            window.paint_quad(fill(
                                Bounds::new(point(from, b.top()), size(to - from, b.size.height)),
                                p.selected,
                            ));
                        }
                        if let Some(pos) = cursor.filter(|x| (0. ..=1.).contains(x)) {
                            window.paint_quad(fill(
                                Bounds::new(point(x(pos), b.top()), size(px(1.), b.size.height)),
                                p.blue,
                            ));
                        }
                        for lane in 0..count {
                            let y = b.top() + h * lane as f32;
                            window.paint_quad(fill(
                                Bounds::new(point(b.left(), y), size(b.size.width, px(1.))),
                                p.line,
                            ));
                        }
                        let mut curve = PathBuilder::stroke(px(1.5));
                        let mut segment = None;
                        for mark in painted.iter() {
                            let top = b.top() + h * mark.lane as f32;
                            let mut y = top + h * 0.5;
                            if let Some(height) = mark.height {
                                y = top + h * (0.8 - 0.6 * height);
                                let pt = point(x(mark.x), y);
                                if segment == Some(mark.segment) {
                                    curve.line_to(pt);
                                } else {
                                    curve.move_to(pt);
                                    segment = Some(mark.segment);
                                }
                            }
                            let track = lanes[mark.lane].0;
                            let color = match track {
                                Error => p.red,
                                Compaction | Context => p.purple,
                                _ => p.text,
                            };
                            if mark.highlight {
                                window.paint_quad(fill(
                                    Bounds::new(point(x(mark.x) - px(5.), top), size(px(10.), h)),
                                    p.selected,
                                ));
                            }
                            if track == Error || track == Compaction {
                                let mut shape = PathBuilder::stroke(px(2.));
                                let center = x(mark.x);
                                if track == Error {
                                    shape.move_to(point(center - px(3.), y - px(3.)));
                                    shape.line_to(point(center + px(3.), y + px(3.)));
                                    shape.move_to(point(center + px(3.), y - px(3.)));
                                    shape.line_to(point(center - px(3.), y + px(3.)));
                                } else {
                                    shape.move_to(point(center, y - px(4.)));
                                    shape.line_to(point(center + px(3.), y));
                                    shape.line_to(point(center, y + px(4.)));
                                    shape.line_to(point(center - px(3.), y));
                                    shape.line_to(point(center, y - px(4.)));
                                }
                                if let Ok(path) = shape.build() {
                                    window.paint_path(path, color);
                                }
                            } else {
                                let (w, height) = if lanes[mark.lane].0 == Break {
                                    (px(2.), h * 0.9)
                                } else if mark.count > 1 {
                                    (px(5.), h * 0.72)
                                } else {
                                    (px(3.), px(5.))
                                };
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(x(mark.x) - w * 0.5, y - height * 0.5),
                                        size(w, height),
                                    ),
                                    color,
                                ));
                            }
                        }
                        if segment.is_some()
                            && let Ok(path) = curve.build()
                        {
                            window.paint_path(path, p.purple);
                        }
                    },
                )
                .size_full(),
            );
        row()
            .h(rems(count as f32 * lane_height))
            .flex_shrink_0()
            .child(labels)
            .child(graph)
    }
}
