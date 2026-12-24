//! Manuscript input, independent viewport state and native text service bridge.
/// Horizontal margins in rem. With the index open, shift the page gently
/// toward the window centre. With two panels or no index, centre the prose.
pub(crate) fn margins(width: f32, font_size: u8, index: f32) -> (f32, f32) {
    let min = if width > 30. { 2. } else { 1.225 };
    let measure = font_size as f32 * 33.7 / 16.;
    let margin = ((width - measure) * 0.5).max(min);
    let shift = (index * 0.38).min((margin - min) * 0.68);
    (margin - shift, margin + shift)
}

mod clipboard;
mod context;
pub(crate) use context::Advice;
mod continuous;
pub(crate) use continuous::Landing;
use continuous::Sequence;
mod input;
mod layout;
mod picture;
mod preview;
mod selection_bar;
mod spelling;
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::{
    App, ElementInputHandler, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, ScrollEvent,
    Window, canvas, component::ActiveTheme, div, point, prelude::*, px,
};
use layout::{Frame, Page, Scroll};
use lunita_application::{Preferences, Workspace};
use lunita_domain::{Document, Draft, Id, Mark, Selection, Splice};
pub(crate) use preview::Comparison;
use spelling::Live;
pub(crate) use spelling::Target;
use std::{collections::BTreeMap, ops::Range};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Command {
    Toggle(Mark),
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    PastePlain,
    Picture,
    FormatPicture(lunita_domain::PictureLayout),
    SelectAll,
}

pub(crate) enum Event {
    Edited(Option<Splice>),
    Selection,
    Rename,
    Focused,
    Cross(Landing),
    Visible(Vec<Id>),
    Word(String, bool),
    PasteUnavailable,
    Picture(Option<std::path::PathBuf>),
}

pub(crate) struct Editor {
    pub(crate) id: Id,
    book: Entity<Workspace>,
    focus: FocusHandle,
    prefs: Preferences,
    pub(crate) speller: lunita_application::SharedSpeller,
    live: Live,
    typed_end: Option<usize>,
    pointer_word: Option<bool>,
    pub(crate) recent_fix: Option<(String, String)>,
    frame: Option<Frame>,
    sequence: Option<Sequence>,
    scroll: Scroll,
    selection: Option<Selection>,
    pub(crate) locked: bool,
    bookmarks: BTreeMap<Id, (Scroll, Option<Selection>)>,
    marked: Option<Range<usize>>,
    selecting: bool,
    tools_dismissed: bool,
    thumb_grab: Option<Pixels>,
    desired_x: Option<Pixels>,
    title: String,
    heading_revision: u64,
}

impl EventEmitter<Event> for Editor {}

impl Focusable for Editor {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Editor {
    pub fn new(
        book: Entity<Workspace>,
        speller: lunita_application::SharedSpeller,
        prefs: Preferences,
        cx: &mut Context<Self>,
    ) -> Self {
        let id = book.read(cx).selected();
        let mut editor = Self {
            book,
            id,
            prefs,
            speller,
            live: Live::default(),
            typed_end: None,
            pointer_word: None,
            recent_fix: None,
            focus: cx.focus_handle().tab_stop(true),
            frame: None,
            sequence: None,
            scroll: Scroll::default(),
            bookmarks: BTreeMap::new(),
            selection: None,
            locked: false,
            marked: None,
            selecting: false,
            tools_dismissed: false,
            thumb_grab: None,
            desired_x: None,
            title: String::new(),
            heading_revision: 0,
        };
        editor.selection = editor.book.read(cx).draft(id).map(Draft::selection);
        editor.heading(cx);
        editor
    }

    pub(crate) fn read_only(&self, cx: &App) -> bool {
        self.locked || self.book.read(cx).project().in_trash(self.id)
    }

    fn heading(&mut self, cx: &App) {
        let book = self.book.read(cx);
        self.heading_revision = book.tree_revision();
        let project = book.project();
        let Some(n) = project.node(self.id) else {
            return;
        };
        self.title = n.title.clone();
    }

    pub fn show(&mut self, id: Id, cx: &mut Context<Self>) {
        self.tools_dismissed = false;
        self.typed_end = None;
        self.recent_fix = None;
        if self.id != id {
            if self.sequence.is_none() {
                self.live = Live::default();
            }
            self.bookmarks
                .insert(self.id, (self.scroll, self.selection));
            self.id = id;
            (self.scroll, self.selection) = self.bookmarks.remove(&id).unwrap_or_default();
            self.frame = None;
            self.marked = None;
            self.desired_x = None;
            self.selecting = false;
            self.thumb_grab = None;
        }
        if self.read_only(cx) {
            self.marked = None;
        }
        self.adopt_selection(cx);
        self.heading(cx);
        self.update_sequence(cx);
        cx.notify();
    }
    pub(crate) fn position(&self) -> Selection {
        self.selection.unwrap_or_default()
    }
    pub(crate) fn resume_at(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.selection = Some(selection);
        self.adopt_selection(cx);
        self.scroll.reveal = selection.head != 0;
        cx.notify();
    }
    pub(crate) fn duplicate_view(&mut self, source: &Self) {
        self.scroll = source.scroll;
        self.selection = source.selection;
    }
    pub(crate) fn adopt_selection(&mut self, cx: &mut Context<Self>) {
        let Some(draft) = self.book.read(cx).draft(self.id) else {
            return;
        };
        let selection = self
            .selection
            .unwrap_or_else(|| draft.selection())
            .clamp(draft.body().len());
        self.selection = Some(selection);
        if selection != draft.selection() {
            self.book
                .update(cx, |b, _| b.set_selection(self.id, selection));
        }
    }
    pub(crate) fn follow_edit(&mut self, id: Id, change: Option<Splice>, cx: &mut Context<Self>) {
        let map = |scroll: &mut Scroll, selection: &mut Option<Selection>| {
            if let Some(edit) = change {
                scroll.anchor = edit.map(scroll.anchor);
                *selection = selection.map(|sel| edit.map_selection(sel));
            }
        };
        if id == self.id {
            self.typed_end = None;
            self.recent_fix = None;
            self.live.edited(id, change);
            map(&mut self.scroll, &mut self.selection);
            self.marked = None;
            cx.notify();
        } else if let Some((scroll, selection)) = self.bookmarks.get_mut(&id) {
            map(scroll, selection);
        }
    }
    pub(crate) fn reset(&mut self, cx: &mut Context<Self>) {
        self.scroll = Scroll::default();
        self.selection = None;
        self.marked = None;
        self.frame = None;
        self.show(self.id, cx);
    }
    pub fn configure(&mut self, p: &Preferences, cx: &mut Context<Self>) {
        if p.font_size != self.prefs.font_size
            || p.typeface != self.prefs.typeface
            || p.line_spacing != self.prefs.line_spacing
            || p.scale != self.prefs.scale
        {
            self.scroll.reveal = true;
        }
        self.prefs = p.clone();
        cx.notify();
    }
    fn snapshot(&self, cx: &App) -> Option<(Document, Selection)> {
        let draft = self.book.read(cx).draft(self.id)?;
        Some((
            draft.body().clone(),
            self.selection
                .unwrap_or_else(|| draft.selection())
                .clamp(draft.body().len()),
        ))
    }

    fn change(
        &mut self,
        edit: impl FnOnce(&mut Draft),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.typed_end = None;
        self.recent_fix = None;
        let changed = self.book.update(cx, |w, _| {
            w.edit(self.id, |draft| {
                if let Some(selection) = self.selection {
                    draft.select(selection);
                }
                edit(draft);
                self.selection = Some(draft.selection());
            })
        });
        self.scroll.reveal = true;
        self.desired_x = None;
        if changed {
            window.notify_text_input_changed(&self.focus);
            let delta = self
                .book
                .read(cx)
                .draft(self.id)
                .and_then(Draft::last_splice);
            self.live.edited(self.id, delta);
            cx.emit(Event::Edited(delta));
        } else {
            window.notify_text_selection_changed(&self.focus);
            cx.emit(Event::Selection);
        }
        cx.notify();
    }

    pub(crate) fn dismiss_tools(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if self.tools_dismissed
            || self.position().is_empty()
            || self.read_only(cx)
            || !self.focus.is_focused(window)
        {
            return false;
        }
        self.tools_dismissed = true;
        cx.notify();
        true
    }

    pub fn select(&mut self, s: Selection, window: &mut Window, cx: &mut Context<Self>) {
        self.tools_dismissed = false;
        self.marked = None;
        self.recent_fix = None;
        self.typed_end = None;
        let Some(draft) = self.book.read(cx).draft(self.id) else {
            return;
        };
        let selection = s.clamp(draft.body().len());
        self.selection = Some(selection);
        self.book
            .update(cx, |b, _| b.set_selection(self.id, selection));
        self.scroll.reveal = true;
        self.desired_x = None;
        window.notify_text_selection_changed(&self.focus);
        cx.emit(Event::Selection);
        cx.notify();
    }

    pub fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        if !self.read_only(cx) {
            self.change(|d| d.insert(text, false), window, cx);
        }
    }

    pub(crate) fn insert_picture(
        &mut self,
        image: lunita_domain::Illustration,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.read_only(cx) && self.marked.is_none() {
            self.focus.focus(w, cx);
            self.change(|d| d.insert_picture(image), w, cx);
        }
    }

    pub(crate) fn apply_replacement(
        &mut self,
        edit: lunita_domain::Replacement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.read_only(cx) {
            return false;
        }
        self.marked = None;
        let mut accepted = false;
        self.change(|draft| accepted = draft.apply_replacement(edit), window, cx);
        accepted
    }

    pub(crate) fn undo_replacement(
        &mut self,
        revision: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.read_only(cx)
            || !self
                .book
                .read(cx)
                .draft(self.id)
                .is_some_and(|d| d.has_undo() && d.revision() == revision)
        {
            return false;
        }
        self.marked = None;
        self.change(Draft::undo, w, cx);
        true
    }

    pub fn command(&mut self, command: Command, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        if self.read_only(cx) && !matches!(command, Command::SelectAll | Command::Copy) {
            return;
        }
        if self.book.read(cx).draft(self.id).is_none() {
            return;
        }
        self.marked = None;
        match command {
            Command::Picture => cx.emit(Event::Picture(None)),
            Command::FormatPicture(layout) => {
                self.change(|draft| draft.format_picture(layout), window, cx);
                self.scroll.reveal = false;
            }
            Command::Cut | Command::Copy => {
                let (doc, s) = self.snapshot(cx).unwrap();
                if !s.is_empty() {
                    clipboard::write(cx, &doc, s.range());
                    if matches!(command, Command::Cut) {
                        self.insert("", window, cx);
                    }
                }
            }
            Command::Paste | Command::PastePlain => {
                let plain = matches!(command, Command::PastePlain);
                let Some(item) = clipboard::read(cx) else {
                    cx.emit(Event::PasteUnavailable);
                    return;
                };
                if !plain && let Some(fragment) = clipboard::illustrated(cx, &item) {
                    self.change(|d| d.paste_document(&fragment), window, cx);
                } else if let Some((text, marks)) = clipboard::paste(item, plain) {
                    self.change(
                        |d| {
                            if let Some(marks) = marks
                                && d.paste_formatted(&text, marks).is_ok()
                            {
                                return;
                            }
                            d.insert(&text, false);
                        },
                        window,
                        cx,
                    );
                } else {
                    cx.emit(Event::PasteUnavailable);
                }
            }
            Command::Undo => self.change(Draft::undo, window, cx),
            Command::Redo => self.change(Draft::redo, window, cx),
            Command::SelectAll => self.select(
                Selection {
                    anchor: 0,
                    head: usize::MAX,
                },
                window,
                cx,
            ),
            Command::Toggle(mark) => self.change(|d| d.toggle(mark), window, cx),
        }
    }

    fn navigate(
        &mut self,
        key: &str,
        extend: bool,
        ctrl: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((doc, sel)) = self.snapshot(cx) else {
            return;
        };
        if sel.is_empty() && !extend && !ctrl {
            let forward = matches!(key, "right" | "down" | "pagedown");
            let backward = matches!(key, "left" | "up" | "pageup");
            if ((forward && sel.head == doc.len()) || (backward && sel.head == 0))
                && self.across(forward, cx)
            {
                return;
            }
        }
        let mut column = None;
        let next = match key {
            "left" | "right" => {
                let forward = key == "right";
                if !extend && !sel.is_empty() {
                    if forward {
                        sel.range().end
                    } else {
                        sel.range().start
                    }
                } else if ctrl {
                    doc.word_boundary(sel.head, forward)
                } else {
                    doc.boundary(sel.head, forward)
                }
            }
            "home" if ctrl => 0,
            "end" if ctrl => doc.len(),
            "up" | "down" if ctrl => {
                let row = doc.line_at(sel.head);
                if key == "up" {
                    doc.line_range(row.saturating_sub(1)).start
                } else {
                    doc.line_range(row + 1).start
                }
            }
            _ => {
                let Some(f) = self.frame.as_ref() else {
                    return;
                };
                let Some(pt) = f.caret(&doc, sel.head) else {
                    self.scroll.reveal = true;
                    cx.notify();
                    return;
                };
                let h = f.line_height();
                let x = self.desired_x.unwrap_or(pt.x);
                let target = match key {
                    "up" => point(x, pt.y - h * 0.5),
                    "down" => point(x, pt.y + h * 1.15),
                    "pageup" => point(x, f.bounds.top() - h * 0.5),
                    "pagedown" => point(x, f.bounds.bottom() + h * 0.5),
                    "home" => point(f.bounds.left(), pt.y + h * 0.2),
                    "end" => point(f.bounds.right(), pt.y + h * 0.2),
                    _ => return,
                };
                if matches!(key, "up" | "down") {
                    column = Some(x);
                    f.vertical_target(sel.head, x, key == "down")
                        .unwrap_or_else(|| f.hit(target))
                } else {
                    f.hit(target)
                }
            }
        };
        self.select(
            Selection {
                anchor: if extend { sel.anchor } else { next },
                head: next,
            },
            window,
            cx,
        );
        self.desired_x = column;
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let m = stroke.modifiers;
        if m.alt || m.platform || self.marked.is_some() {
            return;
        }
        let key = stroke.key.as_str();
        let command = if m.control {
            match key {
                "b" => Some(Command::Toggle(Mark::Bold)),
                "i" => Some(Command::Toggle(Mark::Italic)),
                "u" => Some(Command::Toggle(Mark::Underline)),
                "a" => Some(Command::SelectAll),
                "x" => Some(Command::Cut),
                "c" => Some(Command::Copy),
                "v" if m.shift => Some(Command::PastePlain),
                "v" => Some(Command::Paste),
                "z" if !m.shift => Some(Command::Undo),
                "y" | "z" => Some(Command::Redo),
                _ => None,
            }
        } else {
            None
        };
        if let Some(cmd) = command {
            self.command(cmd, window, cx);
        } else {
            match key {
                "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown" => {
                    self.navigate(key, m.shift, m.control, window, cx)
                }
                "enter" if !m.control => self.typed("\n", window, cx),
                "backspace" | "delete" if !self.read_only(cx) => {
                    self.change(|d| d.erase(key == "delete", m.control), window, cx)
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        window.prevent_default();
    }

    fn mouse_down(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let Some((doc, sel)) = self.snapshot(cx) else {
            return;
        };
        self.focus.focus(w, cx);
        cx.emit(Event::Focused);
        if self.click_neighbor(e.position, cx) {
            return;
        }
        let Some(frame) = &self.frame else {
            return;
        };
        if let Some(thumb) = frame.thumb
            && e.position.x > frame.bounds.right() - w.rem_size() * 0.85
        {
            self.thumb_grab = Some(
                if e.position.y >= thumb.top() && e.position.y <= thumb.bottom() {
                    e.position.y - thumb.top()
                } else {
                    thumb.size.height * 0.5
                },
            );
            self.scrub(e.position, doc.len(), cx);
            return;
        }
        if e.click_count == 2
            && let Some(top) = frame.caret(&doc, 0)
            && e.position.y < top.y
        {
            if !self.read_only(cx) {
                cx.emit(Event::Rename);
            }
            return;
        }
        let at = frame.hit(e.position);
        if !e.modifiers.shift
            && let Some(pos) = frame.picture_at(e.position)
        {
            self.select(
                Selection {
                    anchor: pos,
                    head: pos + 1,
                },
                w,
                cx,
            );
            self.scroll.reveal = false;
            return;
        }
        let selection = if e.click_count >= 2 {
            let range = if e.click_count == 2 {
                doc.word_at(at)
            } else {
                doc.line_range(doc.line_at(at))
            };
            Selection {
                anchor: range.start,
                head: range.end,
            }
        } else {
            Selection {
                anchor: if e.modifiers.shift { sel.anchor } else { at },
                head: at,
            }
        };
        self.selecting = e.click_count == 1;
        self.select(selection, w, cx);
        self.scroll.reveal = false;
    }
    fn scrub(&mut self, pt: Point<Pixels>, len: usize, cx: &mut Context<Self>) {
        let Some(frame) = &self.frame else {
            return;
        };
        let Some(thumb) = frame.thumb else {
            return;
        };
        let ratio = ((pt.y - frame.bounds.top() - self.thumb_grab.unwrap_or_default())
            / (frame.bounds.size.height - thumb.size.height).max(px(1.)))
        .clamp(0., 1.);
        self.scroll = if ratio <= 0. {
            Scroll::default()
        } else {
            Scroll {
                anchor: (len as f32 * ratio) as usize,
                offset: Some(Pixels::ZERO),
                seek: true,
                ..Default::default()
            }
        };
        cx.notify();
    }
    fn mouse_move(&mut self, e: &MouseMoveEvent, w: &mut Window, cx: &mut Context<Self>) {
        if e.pressed_button != Some(MouseButton::Left) {
            return;
        }
        if !self.selecting && self.thumb_grab.is_none() {
            return;
        }
        let Some((doc, sel)) = self.snapshot(cx) else {
            return;
        };
        if self.thumb_grab.is_some() {
            self.scrub(e.position, doc.len(), cx);
            return;
        }
        let Some(f) = &self.frame else {
            return;
        };
        let outside =
            e.position.y < f.bounds.top() + px(8.) || e.position.y > f.bounds.bottom() - px(8.);
        let head = f.hit(e.position);
        if head != sel.head {
            self.select(
                Selection {
                    anchor: sel.anchor,
                    head,
                },
                w,
                cx,
            );
            self.scroll.reveal = outside;
        }
    }
    fn mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.selecting) && !self.position().is_empty() {
            cx.notify();
        }
        self.thumb_grab = None;
    }
    fn scroll(&mut self, e: &ScrollEvent, w: &mut Window, cx: &mut Context<Self>) {
        if e.modifiers.control {
            return;
        }
        self.scroll.reveal = false;
        let delta = self.scroll.delta + e.delta.pixel_delta(w.rem_size() * 1.8).y;
        if self.sequence.is_some()
            && let Some(f) = &self.frame
        {
            let limit = f.bounds.size.height * 0.8;
            let delta = delta.clamp(-limit, limit);
            if self.wheel_neighbor(delta, cx) {
                return;
            }
            self.scroll.delta = delta;
        } else {
            self.scroll.delta = delta;
        }
        cx.notify();
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Reflect renames made from the other pane.
        let book = self.book.read(cx);
        if self.heading_revision != book.tree_revision()
            || book
                .project()
                .node(self.id)
                .is_some_and(|n| n.title != self.title)
        {
            self.heading(cx);
        }
        let locked = self.read_only(cx);
        let mut region = div()
            .id("manuscript")
            .role(if locked {
                Role::Document
            } else {
                Role::MultilineTextInput
            })
            .aria_label(format!("Texto de {}", self.title))
            .size_full()
            .overflow_hidden()
            .track_focus(&self.focus)
            .key_context("Prose")
            .when(!locked, |region| region.cursor_text())
            .on_drop(cx.listener(|e, paths: &gpui_kit::ExternalPaths, w, cx| {
                if !e.read_only(cx)
                    && let [path] = paths.0.as_slice()
                    && let Some(frame) = &e.frame
                {
                    let at = frame.hit(w.mouse_position());
                    e.focus.focus(w, cx);
                    e.select(Selection::caret(at), w, cx);
                    cx.emit(Event::Picture(Some(path.clone())));
                }
            }))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::context_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_scroll(cx.listener(Self::scroll));
        if let Some((doc, selected)) = self.snapshot(cx) {
            let mut page = Page {
                read_only: locked,
                doc,
                selected,
                marked: self.marked.clone(),
                title: self.title.clone(),
                prefs: self.prefs.clone(),
                scroll: self.scroll,
            };
            let editor = cx.entity();
            let layout = editor.clone();
            let focus = self.focus.clone();
            region = region.child(
                canvas(
                    move |bounds, w, cx| {
                        let spread = layout.read(cx).arrange(&mut page, bounds, w, cx);
                        let bar = selection_bar::prepaint(&layout, &page, &spread.current, w, cx);
                        (page, spread, bar)
                    },
                    move |bounds, (page, spread, bar), w, cx| {
                        if !locked {
                            w.handle_input(
                                &focus,
                                ElementInputHandler::new(bounds, editor.clone()),
                                cx,
                            );
                        }
                        let book = editor.read(cx).book.clone();
                        let notes = |id, cx: &App| book.read(cx).project().comments(id).cloned();
                        for (id, part, frame) in &spread.others {
                            frame.paint(part, false, notes(*id, cx), w, cx);
                            editor.read(cx).paint_issues(*id, part, frame, w, cx);
                        }
                        spread.current.paint(
                            &page,
                            !locked && focus.is_focused(w),
                            notes(editor.read(cx).id, cx),
                            w,
                            cx,
                        );
                        editor.read(cx).paint_issues(
                            editor.read(cx).id,
                            &page,
                            &spread.current,
                            w,
                            cx,
                        );
                        if let Some(mut bar) = bar {
                            bar.paint(w, cx);
                        }
                        editor.update(cx, |this, cx| {
                            this.request_spelling(&spread, w, cx);
                            this.record_spread(spread, w, cx)
                        });
                    },
                )
                .size_full(),
            );
        } else {
            region = region
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child("Abriendo documento…");
        }
        let owner = cx.weak_entity();
        region.context_menu(move |menu, w, cx| Self::context_menu(&owner, menu, w, cx))
    }
}

#[cfg(test)]
mod tests;
