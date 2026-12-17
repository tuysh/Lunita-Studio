//! Convert native text service offsets at the boundary, including marked IME text.
use super::Editor;
use gpui_kit::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window};
use lunita_domain::{Document, Selection};
use std::ops::Range;

fn chars(d: &Document, range: Range<usize>) -> Range<usize> {
    let a = d.from_utf16(range.start);
    let b = d.from_utf16(range.end);
    a.min(b)..a.max(b)
}
fn utf16(d: &Document, range: Range<usize>) -> Range<usize> {
    d.to_utf16(range.start)..d.to_utf16(range.end)
}

impl EntityInputHandler for Editor {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        let (doc, _) = self.snapshot(cx)?;
        let r = chars(&doc, range);
        *actual = Some(utf16(&doc, r.clone()));
        Some(doc.slice(r))
    }
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        let (doc, s) = self.snapshot(cx)?;
        Some(UTF16Selection {
            range: utf16(&doc, s.range()),
            reversed: s.head < s.anchor,
        })
    }
    fn set_selected_text_range(
        &mut self,
        range: Range<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some((doc, _)) = self.snapshot(cx) {
            let r = chars(&doc, range);
            self.select(
                Selection {
                    anchor: r.start,
                    head: r.end,
                },
                w,
                cx,
            );
        }
    }
    fn text_length_utf16(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<usize> {
        let (doc, _) = self.snapshot(cx)?;
        Some(doc.to_utf16(doc.len()))
    }
    fn marked_text_range(&self, _: &mut Window, cx: &mut Context<Self>) -> Option<Range<usize>> {
        let (doc, _) = self.snapshot(cx)?;
        self.marked.clone().map(|s| utf16(&doc, s))
    }
    fn unmark_text(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        w.notify_text_input_changed(&self.focus);
        cx.notify();
    }
    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only(cx) {
            return;
        }
        let Some((doc, _)) = self.snapshot(cx) else {
            return;
        };
        let marked = self.marked.take();
        let area = range.map(|r| chars(&doc, r)).or_else(|| marked.clone());
        if area.is_none() {
            self.typed(text, w, cx);
            return;
        }
        self.change(
            |d| {
                if let Some(r) = area {
                    if marked.as_ref() == Some(&r) {
                        d.compose(r, text, true);
                        return;
                    }
                    d.select(Selection {
                        anchor: r.start,
                        head: r.end,
                    });
                }
                d.insert(text, true);
            },
            w,
            cx,
        );
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only(cx) {
            return;
        }
        let Some((doc, s)) = self.snapshot(cx) else {
            return;
        };
        let marked = self.marked.take();
        let range = range
            .map(|r| chars(&doc, r))
            .or_else(|| marked.clone())
            .unwrap_or_else(|| s.range());
        let continuing = marked.as_ref() == Some(&range);
        let start = range.start;
        self.marked = (!text.is_empty()).then_some(start..start + text.chars().count());
        self.change(
            |d| {
                d.compose(range, text, continuing);
                if let Some(sel) = selected {
                    let pos = chars(&Document::from(text), sel);
                    d.select(Selection {
                        anchor: start + pos.start,
                        head: start + pos.end,
                    });
                }
            },
            w,
            cx,
        );
    }
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        self.selection_bounds_for_range(range, bounds, w, cx)
            .into_iter()
            .next()
    }
    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        let Some((doc, _)) = self.snapshot(cx) else {
            return Vec::new();
        };
        self.frame
            .as_ref()
            .map(|f| f.rectangles(&doc, chars(&doc, range)))
            .unwrap_or_default()
    }
    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let (doc, _) = self.snapshot(cx)?;
        let f = self.frame.as_ref()?;
        f.bounds
            .contains(&point)
            .then(|| doc.to_utf16(f.hit(point)))
    }
}
