//! Viewport layout. The scrolling anchor is a character in the document, not a
//! guessed height for every paragraph. One extra paragraph on either side is
//! enough for arrow-key travel, even on the first frame after a large paste.
use crate::theme;
use gpui_kit::{
    App, Bounds, Font, Hsla, Pixels, Point, StrikethroughStyle, TextAlign, TextRun, UnderlineStyle,
    Window, WrappedLine, component::ActiveTheme, fill, font, point, px, size,
};
use lunita_application::Preferences;
use lunita_domain::{Document, Mark, Selection};
use std::{collections::VecDeque, ops::Range};

#[derive(Clone, Copy, Default)]
pub(super) struct Scroll {
    pub anchor: usize,
    pub offset: Option<Pixels>,
    pub delta: Pixels,
    pub reveal: bool,
    /// Transient anchor within a wrapped paragraph for direct thumb travel.
    pub seek: bool,
}

pub(super) struct Page {
    pub read_only: bool,
    pub doc: Document,
    pub selected: Selection,
    pub marked: Option<Range<usize>>,
    pub title: String,
    pub prefs: Preferences,
    pub scroll: Scroll,
}

struct Metrics {
    family: &'static str,
    font_size: Pixels,
    line: Pixels,
    width: Pixels,
    narrow: bool,
    left: Pixels,
    rem: Pixels,
    fg: Hsla,
    marker: Hsla,
}

struct Fragment {
    range: Range<usize>,
    next: Option<usize>,
    y: Pixels,
    height: Pixels,
    picture: Option<Bounds<Pixels>>,
    shaped: WrappedLine,
    breaks: Vec<usize>,
}

// Bound shaping work for a book pasted as a single logical line. These are
// display segments only: the text and export do not acquire line breaks.
const CHUNK: usize = 1536;

fn seam(doc: &Document, line: &Range<usize>, ix: usize) -> usize {
    let raw = line.start + ix * CHUNK;
    if ix == 0 || raw >= line.end {
        return raw.min(line.end);
    }
    let left = raw - 72;
    let text = doc.slice(left..raw);
    let candidate = raw
        - text
            .chars()
            .rev()
            .position(char::is_whitespace)
            .unwrap_or(0);
    // A space can have combining marks as well.
    doc.boundary(doc.boundary(candidate, true), false)
}

fn segment(doc: &Document, at: usize) -> (Range<usize>, Option<usize>) {
    let at = at.min(doc.len());
    let line = doc.line_range(doc.line_at(at));
    let chunks = line.len().div_ceil(CHUNK).max(1);
    let mut ix = ((at - line.start) / CHUNK).min(chunks - 1);
    let mut end = seam(doc, &line, ix + 1);
    if ix + 1 < chunks && end <= at {
        ix += 1;
        end = seam(doc, &line, ix + 1);
        // A single grapheme may cover several nominal seams. Find the
        // next distinct one, otherwise advancing the viewport can stall.
        if ix + 1 < chunks && end <= at {
            let mut limit = chunks;
            while ix + 1 < limit {
                let mid = (ix + limit) / 2;
                if seam(doc, &line, mid) <= at {
                    ix = mid;
                } else {
                    limit = mid;
                }
            }
            end = seam(doc, &line, ix + 1);
        }
    }
    let mut start = seam(doc, &line, ix);
    // Deleting either surrounding newline must not hide a picture inside
    // ordinary prose. Split the visual line at the attachment in both directions.
    if !doc.pictures().is_empty() {
        if at == line.end && at > start && doc.pictures().contains_key(&(at - 1)) {
            start = at - 1;
        } else if doc.pictures().contains_key(&at) {
            start = at;
            end = at + 1;
        } else {
            if let Some((&pos, _)) = doc.pictures().range(start..at).next_back() {
                start = pos + 1;
            }
            if let Some((&pos, _)) = doc.pictures().range(at..end).next() {
                end = pos;
            }
        }
    }
    debug_assert!(start <= at && (at < end || (end == line.end && at == end)));
    let next = if end < line.end {
        Some(end)
    } else if end < doc.len() {
        Some(end + 1)
    } else {
        None
    };
    (start..end, next)
}

fn run(len: usize, face: Font, color: Hsla) -> TextRun {
    TextRun {
        len,
        font: face,
        color,
        underline: None,
        strikethrough: None,
        background_color: None,
    }
}

impl Fragment {
    fn styled_runs(page: &Page, range: Range<usize>, m: &Metrics) -> Vec<TextRun> {
        let doc = &page.doc;
        let spans = if let Some(mark) = &page.marked {
            // Keep the IME underline local even when the rest of the
            // paragraph is a single unformatted run.
            let start = mark.start.clamp(range.start, range.end);
            let end = mark.end.clamp(start, range.end);
            [range.start..start, start..end, end..range.end]
                .into_iter()
                .filter(|r| !r.is_empty())
                .flat_map(|r| doc.runs(r))
                .collect()
        } else {
            doc.runs(range)
        };
        let mut runs = Vec::with_capacity(spans.len());
        for span in spans {
            let style = span.style();
            let mut face = font(m.family);
            if style.has(Mark::Bold) {
                face = face.bold();
            }
            if style.has(Mark::Italic) {
                face = face.italic();
            }
            let area = span.range();
            let mut r = run(doc.byte(area.end) - doc.byte(area.start), face, m.fg);
            if style.has(Mark::Underline)
                || page
                    .marked
                    .as_ref()
                    .is_some_and(|s| s.start < area.end && s.end > area.start)
            {
                r.underline = Some(UnderlineStyle {
                    color: None,
                    thickness: px(1.),
                    wavy: false,
                });
            }
            if style.has(Mark::Strike) {
                r.strikethrough = Some(StrikethroughStyle {
                    color: None,
                    thickness: px(1.),
                });
            }
            if style.has(Mark::Highlight) {
                r.background_color = Some(m.marker);
            }
            runs.push(r);
        }
        runs
    }

    fn new(page: &Page, at: usize, m: &Metrics, window: &Window) -> Self {
        let doc = &page.doc;
        let (range, next) = segment(doc, at);
        if let Some(image) = doc.pictures().get(&range.start) {
            let column = f64::from(f32::from(m.width));
            let native = (f64::from(f32::from(m.rem)) * 26. / f64::from(image.height)).min(1.);
            let (width, height) = image.fitted_size(column, column * 8., native);
            let left = m.left + px(image.layout.alignment.offset(column - width) as f32);
            let picture = size(px(width as f32).max(px(1.)), px(height as f32).max(px(1.)));
            // Reserve the selected figure's controls above it so neither the
            // picture nor the preceding paragraph is hidden by the toolbar.
            let tools = if !page.read_only && page.selected.range() == range {
                m.rem * if m.narrow { 4.3 } else { 2.5 }
            } else {
                Pixels::ZERO
            };
            let inset = (picture.height.max(m.line) - picture.height + m.rem) * 0.5;
            return Self {
                range,
                next,
                y: Pixels::ZERO,
                height: picture.height.max(m.line) + m.rem + tools,
                picture: Some(Bounds::new(point(left, tools + inset), picture)),
                shaped: WrappedLine::default(),
                breaks: vec![0],
            };
        }
        let text = doc.slice(range.clone());
        let shaped = if text.is_empty() {
            WrappedLine::default()
        } else {
            // Plain prose is a single UTF-8 run. Avoid rebuilding spans and
            // translating character offsets for every visible paragraph.
            let plain;
            let styled;
            let runs: &[TextRun] = if doc.spans().is_empty() && page.marked.is_none() {
                plain = [run(text.len(), font(m.family), m.fg)];
                &plain
            } else {
                styled = Self::styled_runs(page, range.clone(), m);
                &styled
            };
            window
                .text_system()
                .shape_text(text.into(), m.font_size, runs, Some(m.width), None)
                .ok()
                .and_then(|mut l| l.pop())
                .unwrap_or_default()
        };
        let height = if range.is_empty() && next.is_some() {
            m.line * 0.7
        } else {
            shaped.size(m.line).height
        };
        let mut breaks = Vec::with_capacity(shaped.wrap_boundaries().len() + 1);
        breaks.push(0);
        for wrap in shaped.wrap_boundaries() {
            breaks.push(shaped.runs()[wrap.run_ix].glyphs[wrap.glyph_ix].index);
        }
        Self {
            range,
            next,
            y: Pixels::ZERO,
            height,
            picture: None,
            shaped,
            breaks,
        }
    }
    fn end(&self) -> Pixels {
        self.y + self.height
    }
    fn contains(&self, at: usize) -> bool {
        self.range.start <= at && at <= self.range.end && self.next != Some(at)
    }
    fn origin(&self, m: &Metrics) -> Point<Pixels> {
        point(m.left, self.y)
    }
    fn row_x(&self, index: usize, row: usize) -> Pixels {
        let layout = &self.shaped.unwrapped_layout;
        if self.shaped.text.is_empty() {
            return Pixels::ZERO;
        }
        layout.x_for_index(index) - layout.x_for_index(self.breaks[row])
    }
    fn picture_bounds(&self) -> Option<Bounds<Pixels>> {
        let mut bounds = self.picture?;
        bounds.origin.y += self.y;
        Some(bounds)
    }
    fn position(&self, doc: &Document, at: usize, m: &Metrics) -> Point<Pixels> {
        if let Some(bounds) = self.picture_bounds() {
            return point(
                if at == self.range.start {
                    bounds.left()
                } else {
                    bounds.right()
                },
                bounds.center().y - m.line * 0.5,
            );
        }
        let byte =
            doc.byte(at.clamp(self.range.start, self.range.end)) - doc.byte(self.range.start);
        let row = self
            .breaks
            .partition_point(|b| *b <= byte)
            .saturating_sub(1);
        point(m.left + self.row_x(byte, row), self.y + m.line * row)
    }
    fn hit(&self, pt: Point<Pixels>, m: &Metrics) -> usize {
        if self.range.is_empty() {
            return self.range.start;
        }
        if let Some(bounds) = self.picture_bounds() {
            return self.range.start + usize::from(pt.x >= bounds.center().x);
        }
        let local = pt - self.origin(m);
        let byte = self
            .shaped
            .closest_index_for_position(local, m.line)
            .unwrap_or_else(|ix| ix);
        let byte = self
            .shaped
            .text
            .floor_char_boundary(byte.min(self.shaped.text.len()));
        self.range.start + self.shaped.text[..byte].chars().count()
    }
    // Paint underlines and highlights directly without a Vec per marked word.
    fn for_each_rect(
        &self,
        doc: &Document,
        range: &Range<usize>,
        m: &Metrics,
        mut visit: impl FnMut(Bounds<Pixels>),
    ) {
        if range.is_empty()
            || range.start >= self.next.unwrap_or(self.range.end)
            || range.end <= self.range.start
        {
            return;
        }
        if let Some(bounds) = self.picture_bounds() {
            if range.start < self.range.end {
                visit(bounds);
            }
            return;
        }
        let base = doc.byte(self.range.start);
        let from = doc.byte(range.start.max(self.range.start)) - base;
        let to = doc.byte(range.end.min(self.range.end)) - base;
        for (ix, &row_start) in self.breaks.iter().enumerate() {
            let row_end = self
                .breaks
                .get(ix + 1)
                .copied()
                .unwrap_or_else(|| self.shaped.len());
            let start = row_start.max(from);
            let end = row_end.min(to);
            let newline = range.end > self.range.end
                && ix + 1 == self.breaks.len()
                && self.next != Some(self.range.end);
            if start < end || newline {
                let x = self.row_x(start, ix);
                let w = (self.row_x(end, ix) - x).max(Pixels::ZERO)
                    + if newline {
                        m.font_size * 0.35
                    } else {
                        Pixels::ZERO
                    };
                visit(Bounds::new(
                    point(m.left + x, self.y + m.line * ix),
                    size(w, m.line.min(self.height)),
                ));
            }
        }
    }
}

/// One left edge for the title, body and footer, even with both docks open.
struct Heading {
    title: WrappedLine,
    inset: Pixels,
    line: Pixels,
    height: Pixels,
    divider: bool,
}

impl Heading {
    fn new(page: &Page, m: &Metrics, room: f32, continuous: bool, window: &Window) -> Self {
        // Comparison panes supply their own heading. On a short page leave
        // room to see the caret and at least a few lines of the manuscript.
        let (title_size, rows, top, bottom) = if page.title.is_empty() || room < 6.5 {
            return Self {
                title: WrappedLine::default(),
                inset: Pixels::ZERO,
                line: Pixels::ZERO,
                height: Pixels::ZERO,
                divider: false,
            };
        } else if continuous {
            (m.rem * 1.48, 2, 2.4, 0.88)
        } else if room >= 22. && m.width / m.rem >= 27. {
            (
                (m.font_size * 2.36).clamp(m.rem * 1.88, m.rem * 3.36),
                3,
                4.,
                2.46,
            )
        } else if room >= 12. {
            (m.rem * 1.88, 2, 1.55, 1.12)
        } else {
            (m.rem * 1.36, 1, 0.58, 0.6)
        };
        let title = window
            .text_system()
            .shape_text(
                page.title.clone().into(),
                title_size,
                &[run(page.title.len(), font(theme::PROSE), m.fg)],
                Some(m.width),
                Some(rows),
            )
            .ok()
            .and_then(|mut lines| lines.pop())
            .unwrap_or_default();
        let line = title_size * 1.24;
        let height = m.rem * (top + bottom) + title.size(line).height;
        Self {
            title,
            line,
            height,
            inset: m.rem * top,
            divider: continuous,
        }
    }
    fn paint(&self, y: Pixels, m: &Metrics, window: &mut Window, cx: &mut App) {
        if self.height == Pixels::ZERO {
            return;
        }
        if self.divider {
            window.paint_quad(fill(
                Bounds::new(point(m.left, y + m.rem * 1.14), size(m.width, px(1.))),
                cx.theme().border,
            ));
        }
        let origin = point(m.left, y + self.inset);
        let _ = self.title.paint(
            origin,
            self.line,
            TextAlign::Left,
            Some(Bounds::new(origin, size(m.width, self.line))),
            window,
            cx,
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Placement {
    Single,
    Current,
    /// Lay out the tail of an earlier document up to this coordinate.
    Before(Pixels),
    /// Start the next scene heading at this coordinate.
    After(Pixels),
}

pub(super) struct Frame {
    pub bounds: Bounds<Pixels>,
    pub scroll: Scroll,
    pub thumb: Option<Bounds<Pixels>>,
    metrics: Metrics,
    blocks: VecDeque<Fragment>,
    heading: Heading,
}

/// Non-printing overlays. The document's styles and selection stay untouched.
pub(super) struct Highlights<'a> {
    pub ranges: &'a [Range<usize>],
    pub active: Option<usize>,
    pub tint: Hsla,
    pub ink: Hsla,
}

impl Frame {
    pub fn layout(page: &Page, bounds: Bounds<Pixels>, w: &Window, cx: &App) -> Self {
        Self::positioned(page, bounds, Placement::Single, w, cx)
    }

    pub fn positioned(
        page: &Page,
        bounds: Bounds<Pixels>,
        placement: Placement,
        w: &Window,
        cx: &App,
    ) -> Self {
        let single = placement == Placement::Single;
        let rem = w.rem_size();
        let font_size = rem * (page.prefs.font_size as f32 / 16.);
        let window = crate::widgets::content_bounds(w);
        let inset = (bounds.left() - window.left()) / rem;
        let index = if inset >= 12.
            && bounds.size.width > window.size.width * 0.5
            && (window.right() - bounds.right()).abs() <= px(1.)
        {
            inset
        } else {
            0.
        };
        let (before, after) = super::margins(bounds.size.width / rem, page.prefs.font_size, index);
        let width = (bounds.size.width - rem * (before + after)).max(rem * 4.);
        let m = Metrics {
            family: theme::family(page.prefs.typeface),
            font_size,
            line: font_size * page.prefs.line_spacing,
            width,
            narrow: bounds.size.width < rem * 14.,
            left: bounds.left() + rem * before,
            rem,
            fg: cx.theme().foreground,
            marker: theme::marker(cx),
        };
        let heading = Heading::new(page, &m, bounds.size.height / rem, !single, w);
        let mut blocks = VecDeque::new();
        let scroll = page.scroll;
        let head = page.selected.head;
        let mut anchor = scroll.anchor.min(page.doc.len());
        let mut top = bounds.top() + scroll.offset.unwrap_or(heading.height) + scroll.delta;
        let first_top = bounds.top() + heading.height;
        let mut first = Fragment::new(page, anchor, &m, w);
        match placement {
            Placement::Before(bottom) => top = bottom - first.height,
            Placement::After(start) => top = start + heading.height,
            _ => {}
        }
        if scroll.seek {
            let y = first.position(&page.doc, anchor, &m).y;
            let progress = if page.title.is_empty() {
                // Comparisons align the changed passage on both sides, even
                // if the paragraph is far down the page in only one version.
                0.35
            } else {
                anchor as f32 / page.doc.len().max(1) as f32
            };
            top = bounds.top()
                + (bounds.size.height - (m.line * 2.).min(bounds.size.height)) * progress
                - y;
        }
        if scroll.reveal {
            // Jump to the insertion point without shaping the text between old and new positions.
            let far = head < first.range.start || head > first.range.end.saturating_add(CHUNK * 2);
            if far {
                first = Fragment::new(page, head, &m, w);
                top = bounds.top() + bounds.size.height * 0.58
                    - first.position(&page.doc, head, &m).y;
            }
        }
        first.y = top;
        blocks.push_back(first);
        let margin = m.line.min(bounds.size.height * 0.12);
        // Fill below the anchor. Stop at the first off-screen neighbor.
        let fill_below = |blocks: &mut VecDeque<Fragment>| {
            while let Some(last) = blocks.back() {
                let Some(next) = last.next else {
                    break;
                };
                if last.y > bounds.bottom() {
                    break;
                }
                let mut below = Fragment::new(page, next, &m, w);
                below.y = last.end();
                blocks.push_back(below);
            }
        };
        for pass in 0..2 {
            fill_below(&mut blocks);
            let last = blocks.back().unwrap();
            let limit = bounds.bottom()
                - if page.prefs.typewriter {
                    bounds.size.height * 0.46
                } else {
                    margin
                };
            if single && last.next.is_none() && last.end() < limit {
                let dy = limit - last.end();
                for b in &mut blocks {
                    b.y += dy;
                }
            }
            while let Some(first) = blocks.front() {
                if first.range.start == 0 || first.end() < bounds.top() {
                    break;
                }
                let mut above = Fragment::new(page, first.range.start - 1, &m, w);
                above.y = first.y - above.height;
                blocks.push_front(above);
            }
            if single && blocks[0].range.start == 0 && blocks[0].y > first_top {
                let dy = blocks[0].y - first_top;
                for b in &mut blocks {
                    b.y -= dy;
                }
                // Clamping the start can bring more paragraphs into view at
                // the bottom. Measure them before painting this same frame.
                fill_below(&mut blocks);
            }
            if pass != 0 || !scroll.reveal {
                break;
            }
            if let Some(b) = blocks.iter().find(|b| b.contains(head)) {
                let y = b.position(&page.doc, head, &m).y;
                let dy = if page.prefs.typewriter {
                    bounds.top() + bounds.size.height * 0.48 - y
                } else if y < bounds.top() + margin {
                    bounds.top() + margin - y
                } else if y + m.line > bounds.bottom() - margin {
                    bounds.bottom() - margin - m.line - y
                } else {
                    Pixels::ZERO
                };
                if dy == Pixels::ZERO {
                    break;
                }
                for b in &mut blocks {
                    b.y += dy;
                }
            } else {
                let mut active = Fragment::new(page, head, &m, w);
                active.y = bounds.top() + bounds.size.height * 0.58
                    - active.position(&page.doc, head, &m).y;
                blocks.clear();
                blocks.push_back(active);
            }
        }
        let visible = blocks
            .iter()
            .find(|b| b.end() > bounds.top())
            .unwrap_or(&blocks[0]);
        anchor = visible.range.start;
        let offset = (anchor != 0 || (visible.y - first_top).abs() > px(0.1))
            .then_some(visible.y - bounds.top());
        let scroll = Scroll {
            anchor,
            offset,
            ..Default::default()
        };
        let thumb = if single {
            thumb(&blocks, bounds, &heading, &m, page.doc.len())
        } else {
            None
        };
        Self {
            bounds,
            scroll,
            metrics: m,
            blocks,
            heading,
            thumb,
        }
    }

    /// None means the corresponding edge is outside the measured region.
    pub fn edge(&self, forward: bool) -> Option<Pixels> {
        if forward {
            let last = self.blocks.back()?;
            last.next.is_none().then(|| last.end())
        } else {
            let first = self.blocks.front()?;
            (first.range.start == 0).then(|| first.y - self.heading.height)
        }
    }

    pub fn covers(&self, y: Pixels) -> bool {
        self.edge(false).is_none_or(|a| a <= y) && self.edge(true).is_none_or(|b| y < b)
    }

    pub fn shift(&self, delta: Pixels) -> Scroll {
        Scroll {
            offset: Some(self.scroll.offset.unwrap_or(self.heading.height) + delta),
            ..self.scroll
        }
    }

    pub(super) fn visible_range(&self) -> Range<usize> {
        let mut visible = self
            .blocks
            .iter()
            .filter(|b| b.end() >= self.bounds.top() && b.y < self.bounds.bottom());
        let Some(first) = visible.next() else {
            return 0..0;
        };
        let last = visible.next_back().unwrap_or(first);
        first.range.start.saturating_sub(64)..last.range.end
    }

    pub(super) fn underline(
        &self,
        doc: &Document,
        issues: &[lunita_application::Issue],
        w: &mut Window,
        cx: &App,
    ) {
        let m = &self.metrics;
        for block in &self.blocks {
            if block.end() < self.bounds.top() || block.y > self.bounds.bottom() {
                continue;
            }
            let start = issues.partition_point(|issue| issue.range.end <= block.range.start);
            for issue in &issues[start..] {
                if issue.range.start >= block.range.end {
                    break;
                }
                let repeated =
                    matches!(issue.finding, lunita_application::Finding::Repeated { .. });
                let line = UnderlineStyle {
                    thickness: (m.rem * 0.074).max(px(1.)),
                    color: Some(if repeated {
                        cx.theme().primary
                    } else {
                        cx.theme().danger
                    }),
                    wavy: !repeated,
                };
                block.for_each_rect(doc, &issue.range, m, |rect| {
                    let y = rect.top() + m.line * 0.5 + m.font_size * 0.59;
                    w.paint_underline(point(rect.left(), y), rect.size.width, &line);
                });
            }
        }
    }

    pub fn paint(
        &self,
        page: &Page,
        focus: bool,
        notes: Option<lunita_domain::Comments>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(notes) = notes.filter(|c| !c.all().is_empty()) else {
            self.paint_with_highlights(page, focus, None, window, cx);
            return;
        };
        let visible = self.visible_range();
        let mut ranges: Vec<_> = notes
            .all()
            .iter()
            .filter(|n| !n.resolved())
            .filter_map(|n| n.range())
            .filter(|r| r.start < visible.end && r.end > visible.start)
            .collect();
        ranges.sort_unstable_by_key(|r| r.start);
        // A sentence with multiple comments should receive a single wash.
        ranges.dedup_by(|b, a| {
            if b.start < a.end {
                a.end = a.end.max(b.end);
                true
            } else {
                false
            }
        });
        let ink = theme::comment(cx);
        self.paint_with_highlights(
            page,
            focus,
            Some(Highlights {
                ranges: &ranges,
                active: None,
                ink,
                tint: ink.opacity(if cx.theme().is_dark() { 0.16 } else { 0.12 }),
            }),
            window,
            cx,
        );
    }

    pub fn paint_with_highlights(
        &self,
        page: &Page,
        focus: bool,
        highlights: Option<Highlights<'_>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let m = &self.metrics;
        let first = &self.blocks[0];
        if first.range.start == 0 && first.y > self.bounds.top() {
            self.heading
                .paint(first.y - self.heading.height, m, window, cx);
        }
        for block in &self.blocks {
            if block.end() < self.bounds.top() || block.y > self.bounds.bottom() {
                continue;
            }
            let origin = block.origin(m);
            if let Some(bounds) = block.picture_bounds() {
                super::picture::paint(&page.doc.pictures()[&block.range.start], bounds, window, cx);
            }
            let _ =
                block
                    .shaped
                    .paint_background(origin, m.line, TextAlign::Left, None, window, cx);
            if let Some(marks) = &highlights {
                // Ranges are sorted. Visit only the ones overlapping this
                // on-screen fragment, regardless of the length of the draft.
                let bubbles = marks.active.is_none() && m.left - self.bounds.left() >= m.rem * 1.6;
                let mut last_bubble = None;
                let index = marks.ranges.partition_point(|r| r.end <= block.range.start);
                for (i, range) in marks.ranges.iter().enumerate().skip(index) {
                    if range.start >= block.next.unwrap_or(block.range.end) {
                        break;
                    }
                    if range.is_empty() {
                        continue;
                    }
                    let mut first_line = range.start >= block.range.start;
                    block.for_each_rect(&page.doc, range, m, |mut rect| {
                        rect.origin.y += m.line * 0.065;
                        rect.size.height *= 0.87;
                        window.paint_quad(fill(rect, marks.tint).corner_radii(m.rem * 0.18));
                        if bubbles {
                            // A wrapped passage gets one marker. Comments starting
                            // on the same line share the margin icon.
                            if first_line && last_bubble != Some(rect.top()) {
                                last_bubble = Some(rect.top());
                                let origin =
                                    point(m.left - m.rem * 1.48, rect.center().y - m.rem * 0.5);
                                let _ = window.paint_svg(
                                    Bounds::new(origin, size(m.rem, m.rem)),
                                    "icons/message-circle.svg".into(),
                                    None,
                                    Default::default(),
                                    marks.ink,
                                    cx,
                                );
                            }
                            first_line = false;
                        } else if marks.active.is_none_or(|active| i == active) {
                            // Several independent edits can share a line.
                            // The underline moves even when the gutter cannot.
                            if marks.active.is_some() && marks.ranges.len() > 1 {
                                let underline = Bounds::new(
                                    point(rect.left(), rect.bottom() - m.rem * 0.045),
                                    size(rect.size.width, m.rem * 0.12),
                                );
                                window.paint_quad(
                                    fill(underline, marks.ink).corner_radii(m.rem * 0.06),
                                );
                            }
                            let tick = Bounds::new(
                                point(m.left - m.rem * 0.62, rect.top()),
                                size(m.rem * 0.16, rect.size.height),
                            );
                            window.paint_quad(fill(tick, marks.ink).corner_radii(m.rem * 0.08));
                        }
                    });
                }
            }
            block.for_each_rect(&page.doc, &page.selected.range(), m, |rect| {
                if block.picture.is_some() && page.selected.range().len() == 1 {
                    window.paint_quad(
                        gpui_kit::outline(
                            rect.inset(-px(3.)),
                            cx.theme().primary,
                            Default::default(),
                        )
                        .border_widths(px(2.)),
                    );
                } else {
                    window.paint_quad(fill(rect, cx.theme().selection));
                }
            });
            let _ = block
                .shaped
                .paint(origin, m.line, TextAlign::Left, None, window, cx);
            if focus && page.selected.is_empty() && block.contains(page.selected.head) {
                let pt = block.position(&page.doc, page.selected.head, m);
                let height = block.height.min(m.font_size * 1.25);
                let caret = Bounds::new(
                    point(pt.x, pt.y + (m.line.min(block.height) - height) * 0.5),
                    size(px(1.6), height),
                );
                window.paint_quad(fill(caret, cx.theme().caret));
            }
        }
        if page.doc.is_empty() {
            let hint = if page.read_only {
                "Sin texto"
            } else {
                "Empieza a escribir…"
            };
            let line = window.text_system().shape_line(
                hint.into(),
                m.font_size,
                &[run(
                    hint.len(),
                    font(m.family).italic(),
                    cx.theme().muted_foreground,
                )],
                None,
            );
            let _ = line.paint(first.origin(m), m.line, TextAlign::Left, None, window, cx);
        }
        if let Some(thumb) = self.thumb {
            window.paint_quad(
                fill(thumb, cx.theme().muted_foreground.opacity(0.19)).corner_radii(m.rem * 0.2),
            );
        }
    }
    pub fn hit(&self, point: Point<Pixels>) -> usize {
        let block = self
            .blocks
            .iter()
            .find(|b| b.end() > point.y)
            .unwrap_or_else(|| self.blocks.back().unwrap());
        if point.y < block.y {
            block.range.start
        } else if point.y >= block.end() {
            block.range.end
        } else {
            block.hit(point, &self.metrics)
        }
    }
    pub fn caret(&self, doc: &Document, at: usize) -> Option<Point<Pixels>> {
        self.blocks
            .iter()
            .find(|b| b.contains(at))
            .map(|b| b.position(doc, at, &self.metrics))
    }
    /// Look for a nearby blank paragraph using only the blocks already on
    /// screen. Prefer the one above the excerpt when distances are equal.
    pub(super) fn selection_gap(
        &self,
        top: Pixels,
        bottom: Pixels,
        height: Pixels,
    ) -> Option<Pixels> {
        let m = &self.metrics;
        let extra = (m.line - m.font_size).max(Pixels::ZERO);
        let mut best = None;
        let mut limit = m.line * 1.6;
        for block in &self.blocks {
            if !block.range.is_empty() || block.height + extra < height {
                continue;
            }
            let distance = if block.end() <= top + px(0.5) {
                top - block.end()
            } else if block.y >= bottom - px(0.5) {
                block.y - bottom
            } else {
                continue;
            };
            let y = block.y + (block.height - height) * 0.5;
            if distance < limit
                && y > self.bounds.top()
                && y + height < self.bounds.bottom()
                && (y + height <= top || y >= bottom)
            {
                limit = distance;
                best = Some(y);
            }
        }
        best
    }

    pub(super) fn narrow(&self) -> bool {
        self.metrics.narrow
    }

    pub(super) fn width_percent(&self, width: Pixels) -> u8 {
        (100. * (width / self.metrics.width))
            .round()
            .clamp(1., 100.) as u8
    }

    pub fn picture_at(&self, pt: Point<Pixels>) -> Option<usize> {
        self.blocks
            .iter()
            .find(|b| b.picture_bounds().is_some_and(|r| r.contains(&pt)))
            .map(|b| b.range.start)
    }
    pub fn vertical_target(&self, at: usize, x: Pixels, down: bool) -> Option<usize> {
        let block = self
            .blocks
            .iter()
            .find(|b| b.contains(at) && b.picture.is_some())?;
        Some(self.hit(point(
            x,
            if down {
                block.end() + px(1.)
            } else {
                block.y - px(1.)
            },
        )))
    }
    pub fn line_height(&self) -> Pixels {
        self.metrics.line
    }
    pub fn rectangles(&self, doc: &Document, range: Range<usize>) -> Vec<Bounds<Pixels>> {
        if range.is_empty() {
            return self
                .caret(doc, range.start)
                .map(|pt| Bounds::new(pt, size(px(1.), self.metrics.line)))
                .into_iter()
                .collect();
        }
        let mut rects = Vec::new();
        for block in &self.blocks {
            block.for_each_rect(doc, &range, &self.metrics, |rect| rects.push(rect));
        }
        rects
    }
}

fn thumb(
    blocks: &VecDeque<Fragment>,
    bounds: Bounds<Pixels>,
    heading: &Heading,
    m: &Metrics,
    len: usize,
) -> Option<Bounds<Pixels>> {
    let first = &blocks[0];
    let last = blocks.back()?;
    let from = first.y
        - if first.range.start == 0 {
            heading.height
        } else {
            Pixels::ZERO
        };
    let viewport = bounds.size.height;
    let (height, progress) = if first.range.start == 0 && last.next.is_none() {
        let full = last.end() - from + m.line;
        if full <= viewport {
            return None;
        }
        (viewport / full, (bounds.top() - from) / (full - viewport))
    } else {
        let span = (last.range.end - first.range.start).max(1) as f32;
        let per_pixel = span / f32::from(last.end() - first.y).max(1.);
        let size = f32::from(viewport) * per_pixel;
        let start = first.range.start as f32 + f32::from(bounds.top() - first.y) * per_pixel;
        (
            size / len.max(1) as f32,
            start / (len as f32 - size).max(1.),
        )
    };
    let h = (viewport * height).clamp((m.rem * 2.).min(viewport), viewport);
    let top = bounds.top() + (viewport - h) * progress.clamp(0., 1.);
    Some(Bounds::new(
        point(bounds.right() - m.rem * 0.55, top),
        size(m.rem * 0.28, h),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_remain_separate_after_joining_paragraphs() {
        use lunita_domain::{Illustration, OBJECT, PictureFormat};
        for text in [
            format!("Vera{OBJECT}Luz"),
            format!("{OBJECT}{OBJECT}"),
            format!("{}{OBJECT}a", "x".repeat(CHUNK - 1)),
        ] {
            let mut doc = Document::from(text.as_str());
            for (at, c) in text.chars().enumerate() {
                if c == OBJECT {
                    doc.attach(at, Illustration::new(vec![1], PictureFormat::Png, 1, 1))
                        .unwrap();
                    assert_eq!(segment(&doc, at).0, at..at + 1);
                }
            }
            check_segments(doc);
        }
    }

    fn verify_ranges(source: &str) {
        check_segments(Document::from(source));
    }

    fn check_segments(doc: Document) {
        let mut cursor = 0;
        let mut steps = 0;
        loop {
            let (r, next) = segment(&doc, cursor);
            assert_eq!(r.start, cursor);
            for ix in [
                r.start,
                r.start + r.len() / 2,
                r.end.saturating_sub(1).max(r.start),
            ] {
                assert_eq!(segment(&doc, ix).0, r);
            }
            if let Some(to) = next {
                assert!(to > cursor, "No progress at {cursor}");
                assert_eq!(segment(&doc, to - 1).0, r);
                assert_eq!(doc.boundary(doc.boundary(to, false), true), to);
                cursor = to;
            } else {
                assert_eq!(r.end, doc.len());
                assert_eq!(segment(&doc, doc.len()).0, r);
                break;
            }
            steps += 1;
            assert!(steps <= doc.len());
        }
    }

    #[test]
    fn wrapped_segments_do_not_drop_or_repeat_characters() {
        for input in ["", "\n", "\n\n\n", "uno\n\npuerto\n", "á 🌅\n\n👩🏽‍🚀"] {
            verify_ranges(input);
        }
        for length in [CHUNK - 1, CHUNK, CHUNK + 1, CHUNK * 3, CHUNK * 3 + 1] {
            verify_ranges(&"a".repeat(length));
            verify_ranges(&format!(
                "{}\n\n{}",
                "a ".repeat(length),
                "👩🏽‍🚀".repeat(length)
            ));
        }
    }
    #[test]
    fn a_grapheme_can_span_multiple_layout_segments() {
        let marks = "\u{301}".repeat(CHUNK * 5);
        verify_ranges(&format!("a{marks}barco"));
        verify_ranges(&format!("{} {marks} \\nfin", "x".repeat(CHUNK - 2)));
    }
}
