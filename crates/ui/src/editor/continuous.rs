//! A viewport can span several drafts. The canvas never joins their text:
//! every hit and every undo operation belongs to a single document.
use super::{Editor, Event, Frame, Page, Scroll, layout::Placement};
use gpui_kit::{App, Bounds, Context, Pixels, Point, Window};
use lunita_application::Workspace;
use lunita_domain::{Id, Project, Selection};

pub(super) struct Sequence {
    // Nearest first, in both directions. Metadata only.
    before: Vec<Id>,
    after: Vec<Id>,
    visible: Vec<(Id, Frame)>,
    needed: Option<Vec<Id>>,
}

#[derive(Clone, Copy)]
pub(crate) struct Landing {
    pub id: Id,
    scroll: Option<Scroll>,
    position: Option<Selection>,
    drag: bool,
}

/// Layout is temporary. Only shaped lines that are needed for hit testing
/// survive the paint pass.
pub(super) struct Spread {
    pub current: Frame,
    start: Option<Pixels>,
    end: Option<Pixels>,
    pub others: Vec<(Id, Page, Frame)>,
    pub needed: Vec<Id>,
}

impl Sequence {
    fn new(project: &Project, id: Id) -> Self {
        // Even at the minimum font size, 32 empty scenes exceed a 4K viewport.
        Self {
            before: project.text_neighbors(id, false).take(32).collect(),
            after: project.text_neighbors(id, true).take(32).collect(),
            visible: vec![],
            needed: None,
        }
    }

    fn neighbors(&self, forward: bool) -> &[Id] {
        if forward { &self.after } else { &self.before }
    }

    fn click(&self, point: Point<Pixels>) -> Option<Landing> {
        let (id, frame) = self
            .visible
            .iter()
            .find(|(_, frame)| frame.covers(point.y))?;
        Some(Landing {
            id: *id,
            scroll: Some(frame.scroll),
            position: Some(Selection::caret(frame.hit(point))),
            drag: true,
        })
    }

    /// Switch the anchor before scrolling a whole document out of sight.
    /// A wheel gesture never changes either draft's saved selection.
    fn wheel(&self, current: &Frame, delta: Pixels) -> Option<Landing> {
        let forward = delta < Pixels::ZERO;
        let edge = current.edge(forward)? + delta;
        let bounds = current.bounds;
        let line = current.line_height().min(bounds.size.height * 0.25);
        if (forward && edge > bounds.top() + line) || (!forward && edge < bounds.bottom() - line) {
            return None;
        }
        let y = if forward {
            bounds.top() + line
        } else {
            bounds.bottom() - line
        };
        let first = self.neighbors(forward).first()?;
        let (id, frame) = self
            .visible
            .iter()
            .find(|(_, f)| f.covers(y - delta))
            .or_else(|| self.visible.iter().find(|(id, _)| id == first))?;
        Some(Landing {
            id: *id,
            scroll: Some(frame.shift(delta)),
            position: None,
            drag: false,
        })
    }
}

impl Editor {
    pub(crate) fn continuous(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.sequence = enabled.then(|| Sequence::new(self.book.read(cx).project(), self.id));
        if self.scroll.anchor == 0 {
            self.scroll.offset = None;
        }
        self.scroll.reveal = true;
        self.thumb_grab = None;
        cx.notify();
    }

    pub(super) fn update_sequence(&mut self, cx: &App) {
        if self.sequence.is_some() {
            self.sequence = Some(Sequence::new(self.book.read(cx).project(), self.id));
        }
    }

    pub(super) fn across(&self, forward: bool, cx: &mut Context<Self>) -> bool {
        let Some(seq) = &self.sequence else {
            return false;
        };
        let Some(&id) = seq.neighbors(forward).first() else {
            return false;
        };
        let frame = seq.visible.iter().find(|(key, _)| *key == id);
        cx.emit(Event::Cross(Landing {
            id,
            scroll: frame.map(|(_, f)| f.scroll),
            position: Some(Selection::caret(if forward { 0 } else { usize::MAX })),
            drag: false,
        }));
        true
    }

    pub(super) fn click_neighbor(&self, point: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let Some(hit) = self.sequence.as_ref().and_then(|seq| seq.click(point)) else {
            return false;
        };
        cx.emit(Event::Cross(hit));
        true
    }

    pub(super) fn context_neighbor(
        &mut self,
        point: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((id, frame)) = self
            .sequence
            .as_ref()
            .and_then(|seq| seq.visible.iter().find(|(_, f)| f.covers(point.y)))
        else {
            return false;
        };
        let Some(doc) = self.book.read(cx).draft(*id).map(|d| d.body()) else {
            return false;
        };
        let (selection, word) = self.context_selection(*id, doc, frame, point, cx);
        self.pointer_word = Some(word);
        cx.emit(Event::Cross(Landing {
            id: *id,
            scroll: Some(frame.scroll),
            position: Some(selection),
            drag: false,
        }));
        true
    }

    pub(super) fn wheel_neighbor(&self, delta: Pixels, cx: &mut Context<Self>) -> bool {
        if self.marked.is_some() || self.selecting {
            return false;
        }
        let Some(hit) = self
            .sequence
            .as_ref()
            .and_then(|s| s.wheel(self.frame.as_ref()?, delta))
        else {
            return false;
        };
        cx.emit(Event::Cross(hit));
        true
    }

    pub(crate) fn land(&mut self, at: Landing, w: &mut Window, cx: &mut Context<Self>) {
        if self.id != at.id || self.sequence.is_none() {
            return;
        }
        self.scroll = at.scroll.unwrap_or_default();
        if let Some(pos) = at.position {
            self.selection = Some(pos);
            self.adopt_selection(cx);
            self.scroll.reveal = !at.drag;
        }
        self.selecting = at.drag;
        w.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    pub(super) fn arrange(
        &self,
        page: &mut Page,
        bounds: Bounds<Pixels>,
        w: &Window,
        cx: &App,
    ) -> Spread {
        let Some(seq) = &self.sequence else {
            return Spread {
                current: Frame::layout(page, bounds, w, cx),
                start: None,
                end: None,
                needed: vec![],
                others: vec![],
            };
        };
        let book = self.book.read(cx);
        let mut layout = seq.measure(page, book, bounds, w, cx);
        // Bound scrolling once for the whole spread. Re-measure when space
        // opens up above or below a previously clipped paragraph.
        let margin = if page.prefs.typewriter {
            bounds.size.height * 0.46
        } else {
            layout.current.line_height().min(bounds.size.height * 0.12)
        };
        let limit = bounds.bottom() - margin;
        if let Some(end) = layout.end
            && end < limit
            && layout.start.is_none_or(|start| start < bounds.top())
        {
            let shift = (limit - end).min(layout.start.map_or(limit - end, |s| bounds.top() - s));
            page.scroll = layout.current.shift(shift);
            layout = seq.measure(page, book, bounds, w, cx);
        }
        if let Some(start) = layout.start
            && start > bounds.top()
        {
            page.scroll = layout.current.shift(bounds.top() - start);
            layout = seq.measure(page, book, bounds, w, cx);
        }
        layout
    }

    pub(super) fn record_spread(&mut self, spread: Spread, w: &Window, cx: &mut Context<Self>) {
        self.scroll = spread.current.scroll;
        self.frame = Some(spread.current);
        if let Some(seq) = &mut self.sequence {
            seq.visible = spread
                .others
                .into_iter()
                .map(|(id, _, frame)| (id, frame))
                .collect();
            if seq.needed.as_ref() != Some(&spread.needed) {
                seq.needed = Some(spread.needed.clone());
                let owner = cx.weak_entity();
                let id = self.id;
                // Never start I/O while painting or retain a stale view.
                w.defer(cx, move |_, cx| {
                    _ = owner.update(cx, |editor, cx| {
                        if editor.id == id
                            && editor
                                .sequence
                                .as_ref()
                                .is_some_and(|s| s.needed.as_ref() == Some(&spread.needed))
                        {
                            cx.emit(Event::Visible(spread.needed));
                        }
                    });
                });
            }
        }
    }
}

impl Sequence {
    fn measure(
        &self,
        page: &Page,
        book: &Workspace,
        bounds: Bounds<Pixels>,
        window: &Window,
        cx: &App,
    ) -> Spread {
        let current = Frame::positioned(page, bounds, Placement::Current, window, cx);
        let mut needed = vec![];
        let mut others = vec![];
        let overscan = window.rem_size() * 5.;
        let mut fill = |forward| {
            let mut edge = current.edge(forward)?;
            for &id in self.neighbors(forward) {
                if (forward && edge > bounds.bottom() + overscan)
                    || (!forward && edge < bounds.top() - overscan)
                {
                    return None;
                }
                needed.push(id);
                let Some(draft) = book.draft(id) else { break };
                let node = book.project().node(id)?;
                let position = if forward {
                    Placement::After(edge)
                } else {
                    Placement::Before(edge)
                };
                let part = Page {
                    read_only: page.read_only,
                    doc: draft.body().clone(),
                    selected: Selection::default(),
                    marked: None,
                    caption: String::new(),
                    title: node.title.clone(),
                    prefs: page.prefs.clone(),
                    scroll: Scroll {
                        anchor: if forward { 0 } else { draft.body().len() },
                        ..Default::default()
                    },
                };
                let frame = Frame::positioned(&part, bounds, position, window, cx);
                let outer = frame.edge(forward);
                others.push((id, part, frame));
                edge = outer?;
            }
            Some(edge)
        };
        let start = fill(false);
        let end = fill(true);
        Spread {
            current,
            start,
            end,
            others,
            needed,
        }
    }
}
