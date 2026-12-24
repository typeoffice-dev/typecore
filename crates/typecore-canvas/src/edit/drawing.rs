//! A path drawn over the slide by clicks and drags (「곡선」, 「자유형」, 「자유 곡선」), until it ends and
//! the owner is asked to insert it ([`Intent::DrawPath`]).
//!
//! A curve passes the points clicked. A freeform joins the points clicked with straight lines and
//! takes the pointer's way while it is dragged. A scribble is one drag. Clicked paths end at a double
//! click, at Return or at Escape, open, and at a press on their first point, closed; Backspace takes
//! the last point back. A scribble ends where the button is let go, closed when that is on its first
//! point.
//!
//! What is drawn is kept in slide px and simplified once, as it ends; until then a frame draws the
//! points and samples as they came.

use egui::{Event, Key};
use typecore_draw::{Affine, Point};
use typecore_model::geometry::{EditPath, ScribbleRule, Stroke, curve, freeform, scribble};
use typecore_render::boxes::edit::ElementFrame;
use typecore_render::boxes::path_edit::path_outline;

use super::{DRAW_CLICK, EditState, Intent, Trigger};
use crate::place::EMU_PER_PX;

/// What a path is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PathTool {
    /// 「곡선」: a curve through the points clicked.
    Curve,
    /// 「자유형」: straight lines between the points clicked, and the pointer's way in a drag.
    Freeform,
    /// 「자유 곡선」: the pointer's way in one drag.
    Scribble,
}

/// How far, in screen points on each axis, a press may land from the first point and still close the
/// path.
pub const PATH_CLOSES: f64 = 6.0;

/// The screen a path is drawn on, as the frame read it ([`EditState::path_on`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// Screen points a slide px.
    pub scale: f64,
    /// Device pixels a screen point.
    pub density: f64,
}

/// A path being drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    tool: PathTool,
    /// The first point; `None` before the first press.
    start: Option<(f64, f64)>,
    /// What was drawn from the first point on.
    strokes: Vec<Stroke>,
    /// Where the button went down, while it is held.
    held: Option<(f64, f64)>,
    screen: Screen,
}

impl Drawing {
    fn new(tool: PathTool) -> Self {
        Drawing {
            tool,
            start: None,
            strokes: Vec::new(),
            held: None,
            screen: Screen {
                scale: 1.0,
                density: 1.0,
            },
        }
    }

    /// The tool it is drawn with.
    #[must_use]
    pub fn tool(&self) -> PathTool {
        self.tool
    }

    /// Whether `at` is on the first point, with enough drawn between to close on it.
    fn closes(&self, at: (f64, f64)) -> bool {
        let Some(start) = self.start else {
            return false;
        };
        let reach = PATH_CLOSES / self.screen.scale;
        let near = (at.0 - start.0).abs() <= reach && (at.1 - start.1).abs() <= reach;
        let enough = match self.strokes.as_slice() {
            [] => false,
            [Stroke::To(_)] => false,
            [Stroke::Along(samples)] => samples.len() > 2,
            _ => true,
        };
        near && enough
    }

    /// The points clicked, the first one first.
    fn clicked(&self) -> impl Iterator<Item = (f64, f64)> {
        self.start
            .into_iter()
            .chain(self.strokes.iter().filter_map(|s| match s {
                Stroke::To(p) => Some(*p),
                Stroke::Along(_) => None,
            }))
    }

    /// What it draws, in slide px, `pointer` being where the next point would go: each run of
    /// points, and whether it closes.
    #[must_use]
    pub fn outline(&self, pointer: Option<(f64, f64)>) -> Vec<(Vec<Point>, bool)> {
        let Some(start) = self.start else {
            return Vec::new();
        };
        let next = pointer.filter(|_| self.held.is_none());
        if self.tool == PathTool::Curve {
            let points: Vec<(f64, f64)> = self.clicked().chain(next).collect();
            let Some(((x, y), path)) = curve(&points, false) else {
                return Vec::new();
            };
            return path_outline(&path, Affine::translate(x, y))
                .into_iter()
                .map(|part| (part.points, part.closed))
                .collect();
        }
        let mut points = vec![start];
        for stroke in &self.strokes {
            match stroke {
                Stroke::To(p) => points.push(*p),
                Stroke::Along(samples) => points.extend(samples),
            }
        }
        points.extend(next);
        let points = points.into_iter().map(|(x, y)| Point::new(x, y)).collect();
        vec![(points, false)]
    }

    /// The path drawn, in EMU, and the frame it stands in; `None` where nothing is drawn.
    fn path(&self, closed: bool) -> Option<(ElementFrame, EditPath)> {
        let emu = |p: (f64, f64)| (p.0 * EMU_PER_PX, p.1 * EMU_PER_PX);
        let rule = ScribbleRule::powerpoint(EMU_PER_PX / (self.screen.scale * self.screen.density));
        let start = emu(self.start?);
        let strokes: Vec<Stroke> = self
            .strokes
            .iter()
            .map(|s| match s {
                Stroke::To(p) => Stroke::To(emu(*p)),
                Stroke::Along(samples) => Stroke::Along(samples.iter().copied().map(emu).collect()),
            })
            .collect();
        let ((x, y), path) = match (self.tool, strokes.as_slice()) {
            (PathTool::Curve, _) => {
                let points: Vec<(f64, f64)> = self.clicked().map(emu).collect();
                curve(&points, closed)?
            }
            (PathTool::Scribble, [Stroke::Along(samples)]) => {
                let samples: Vec<(f64, f64)> =
                    [start].into_iter().chain(samples.iter().copied()).collect();
                scribble(&samples, &rule, closed)?
            }
            _ => freeform(start, &strokes, &rule, closed)?,
        };
        let frame = ElementFrame {
            x: x / EMU_PER_PX,
            y: y / EMU_PER_PX,
            width: path.width / EMU_PER_PX,
            height: path.height / EMU_PER_PX,
            ..ElementFrame::default()
        };
        Some((frame, path))
    }
}

impl EditState {
    /// Arms a path drawn with `tool`: the next press on the slide starts it. Escape, or
    /// [`EditState::stop_draw`], disarms it.
    pub fn start_path(&mut self, tool: PathTool) {
        self.start_draw();
        self.drawing = Some(Drawing::new(tool));
    }

    /// Ends the path being drawn and asks for it; nothing drawn asks for nothing.
    fn end_path(&mut self, closed: bool) -> Option<Intent> {
        self.armed = false;
        let (frame, path) = self.drawing.take()?.path(closed)?;
        Some(Intent::DrawPath { frame, path })
    }

    /// Names the screen the frame draws on to the path being drawn.
    pub(crate) fn path_on(&mut self, screen: Screen) {
        if let Some(drawing) = &mut self.drawing {
            drawing.screen = screen;
        }
    }

    /// The button pressed at the slide point `at` while a path is drawn, `again` for the second press
    /// of a double click. The words being edited are left, and the selection stays until the path
    /// drawn replaces it.
    pub(crate) fn path_press(&mut self, at: (f64, f64), again: bool) -> Vec<Intent> {
        let mut out = Vec::new();
        if let Some(mut words) = self.editing.take() {
            out.extend(words.end(Trigger::LeaveWords));
            out.push(Intent::Text(None));
        }
        out.extend(self.path_point(at, again));
        out
    }

    /// The point a press at `at` puts, or the path it ends.
    fn path_point(&mut self, at: (f64, f64), again: bool) -> Option<Intent> {
        let drawing = self.drawing.as_mut()?;
        // The second press of a double click adds no point of its own.
        if again && !drawing.strokes.is_empty() {
            return self.end_path(false);
        }
        if drawing.closes(at) {
            return self.end_path(true);
        }
        match drawing.start {
            None => drawing.start = Some(at),
            Some(_) => drawing.strokes.push(Stroke::To(at)),
        }
        drawing.held = Some(at);
        None
    }

    /// The pointer moved to `at` with the button held while a path is drawn.
    pub(crate) fn path_drag(&mut self, at: (f64, f64)) {
        let Some(drawing) = &mut self.drawing else {
            return;
        };
        let scale = drawing.screen.scale;
        let Some(from) = drawing.held.filter(|_| drawing.tool != PathTool::Curve) else {
            return;
        };
        match drawing.strokes.last_mut() {
            Some(Stroke::Along(samples)) if samples.first() == Some(&from) => {
                if samples.last() != Some(&at) {
                    samples.push(at);
                }
            }
            // A press that wanders less than a click may is a click.
            _ if libm::hypot(at.0 - from.0, at.1 - from.1) * scale < DRAW_CLICK => {}
            _ => drawing.strokes.push(Stroke::Along(vec![from, at])),
        }
    }

    /// The button let go at `at` while a path is drawn: a scribble ends there, and so does a
    /// freeform dragged back onto its first point.
    pub(crate) fn path_release(&mut self, at: (f64, f64)) -> Option<Intent> {
        let drawing = self.drawing.as_mut()?;
        drawing.held.take()?;
        let dragged = matches!(drawing.strokes.last(), Some(Stroke::Along(_)));
        let closed = dragged && drawing.closes(at);
        match drawing.tool {
            PathTool::Scribble => self.end_path(closed),
            PathTool::Freeform if closed => self.end_path(true),
            PathTool::Freeform | PathTool::Curve => None,
        }
    }

    /// One event while a path is drawn: Return and Escape end it, Backspace takes its last point
    /// back, and nothing reaches the elements.
    pub(crate) fn path_event(&mut self, event: &Event) -> Option<Intent> {
        let Event::Key {
            key, pressed: true, ..
        } = event
        else {
            return None;
        };
        match key {
            Key::Escape | Key::Enter => self.end_path(false),
            Key::Backspace => {
                let drawing = self.drawing.as_mut()?;
                if drawing.strokes.pop().is_none() {
                    drawing.start = None;
                }
                drawing.held = None;
                None
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
