//! Never squeeze the manuscript between two panels. A requested panel that
//! cannot fit temporarily covers the page and leaves the saved layout intact.
use super::Studio;
use crate::widgets::{content_bounds, content_size};
use gpui_kit::{
    AnyElement, App, Axis, Div, DragMoveEvent, MouseButton, Window,
    component::{
        ActiveTheme,
        resizable::{HandleEdge, resize_handle},
        v_flex,
    },
    div,
    prelude::*,
    rems,
};
use lunita_application::Preferences;

// The title bar, Inspector and spelling review share one continuous surface.
pub(super) fn inspector_surface(cx: &App) -> Div {
    let t = cx.theme();
    v_flex()
        .h_full()
        .flex_none()
        .bg(t.sidebar.opacity(0.63))
        .border_l_1()
        .border_color(t.border)
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    #[default]
    Left,
    Right,
}

impl Render for Side {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().cursor_col_resize()
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Panels {
    pub(super) left: bool,
    pub(super) right: bool,
    pub(super) center: f32,
    pub(super) bar_width: f32,
    pub(super) drawer: Option<Side>,
}

const MIN_PAGE: f32 = 30.;
const BOTH: f32 = 34.;
const VIEW_BAR: f32 = 4.85;

impl Panels {
    fn layout(
        available: f32,
        p: &Preferences,
        priority: Side,
        force: bool,
        focus: bool,
        trash: bool,
    ) -> Self {
        let mut layout = Self {
            center: available,
            ..Self::default()
        };
        if focus {
            return layout;
        }
        let inspector = p.inspector && !trash;
        if p.binder && inspector && available >= BOTH + p.left_width + p.right_width {
            layout.left = true;
            layout.right = true;
            layout.center -= p.left_width + p.right_width;
            return layout;
        }
        let left = p.binder && (!inspector || priority == Side::Left);
        let right = inspector && !left;
        let width = if left { p.left_width } else { p.right_width };
        if left || right {
            if available >= MIN_PAGE + width {
                layout.center -= width;
            } else if force {
                layout.drawer = Some(if left { Side::Left } else { Side::Right });
            } else {
                return layout;
            }
            layout.left = left;
            layout.right = right;
        }
        layout
    }
}

impl Studio {
    pub(super) fn panels(&self, w: &Window, cx: &App) -> Panels {
        let review = self.review.is_some();
        let mut temporary;
        let settings = if review && !self.prefs.inspector {
            temporary = self.prefs.clone();
            temporary.inspector = true;
            &temporary
        } else {
            &self.prefs
        };
        let size = content_size(w);
        let width = size.width / w.rem_size();
        let trash = self.in_trash(cx);
        let layout = |space| {
            Panels::layout(
                space,
                settings,
                if review { Side::Right } else { self.priority },
                self.force_panel || review,
                self.focus_mode || self.plan.mode == super::Mode::Atlas,
                trash,
            )
        };
        let plain = layout(width);
        if !settings.view_bar || self.focus_mode || width < 53. || size.height / w.rem_size() < 26.
        {
            return plain;
        }
        // The shortcut strip must never displace an explicitly opened panel.
        let mut with_bar = layout(width - VIEW_BAR);
        if (plain.left, plain.right, plain.drawer)
            != (with_bar.left, with_bar.right, with_bar.drawer)
        {
            return plain;
        }
        with_bar.bar_width = VIEW_BAR;
        with_bar
    }
    pub(super) fn dismiss_drawer(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.end_review(cx);
        self.force_panel = false;
        self.focus_content(w, cx);
        cx.notify();
    }
    pub(super) fn toggle_panel(&mut self, side: Side, w: &mut Window, cx: &mut Context<Self>) {
        if self.plan.mode == super::Mode::Atlas {
            self.mode(super::Mode::Write, w, cx);
        }
        if self.review.is_some() {
            let left_was_visible = self.panels(w, cx).left;
            self.close_review(w, cx);
            if side == Side::Right || (!left_was_visible && self.panels(w, cx).left) {
                return;
            }
        }
        let panels = self.panels(w, cx);
        if side == Side::Right && self.in_trash(cx) {
            return;
        }
        if panels.drawer == Some(side) {
            self.dismiss_drawer(w, cx);
            return;
        }
        self.priority = side;
        self.focus_mode = false;
        self.force_panel = match side {
            Side::Left => {
                self.prefs.binder = !panels.left;
                !panels.left
            }
            Side::Right => {
                self.prefs.inspector = !panels.right;
                !panels.right
            }
        };
        self.plan.transition += 1;
        self.save_preferences(cx);
        if self.panels(w, cx).drawer == Some(Side::Left) {
            self.binder.focus.focus(w, cx);
        } else {
            self.focus_content(w, cx);
        }
        cx.notify();
    }

    fn resize_panel(&mut self, side: Side, width: f32, w: &Window, cx: &mut Context<Self>) {
        let panels = self.panels(w, cx);
        let both = panels.left && panels.right;
        let available = content_size(w).width / w.rem_size() - panels.bar_width;
        let p = &mut self.prefs;
        let (target, other, min, max) = match side {
            Side::Left => (&mut p.left_width, p.right_width, 13., 24.),
            Side::Right => (&mut p.right_width, p.left_width, 15., 26.),
        };
        let limit = if both {
            available - BOTH - other
        } else {
            available - MIN_PAGE
        };
        let new_width = width.clamp(min, limit.clamp(min, max));
        if *target != new_width {
            *target = new_width;
            self.resizing = true;
            cx.notify();
        }
    }

    pub(super) fn finish_resize(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.resizing) {
            self.save_preferences(cx);
        }
    }
    pub(super) fn dock(&self, side: Side, w: &Window, cx: &Context<Self>) -> AnyElement {
        let (id, edge, width, default, element) = match side {
            Side::Left => (
                "resize-left",
                HandleEdge::Trailing,
                self.prefs.left_width,
                Preferences::default().left_width,
                self.tree(w, cx),
            ),
            Side::Right => (
                "resize-right",
                HandleEdge::Leading,
                self.prefs.right_width,
                Preferences::default().right_width,
                self.panel(w, cx),
            ),
        };
        div()
            .relative()
            .h_full()
            .w(rems(width))
            .flex_none()
            .child(element)
            .child(
                resize_handle(id, Axis::Horizontal)
                    .inside(edge)
                    .on_drag(side, |s, _, _, cx| cx.new(|_| *s))
                    .on_drag_move(cx.listener(move |s, ev: &DragMoveEvent<Side>, w, cx| {
                        if *ev.drag(cx) != side {
                            return;
                        }
                        let x = ev.event.position.x;
                        let bounds = content_bounds(w);
                        let width = if side == Side::Left {
                            x - bounds.left() - w.rem_size() * s.panels(w, cx).bar_width
                        } else {
                            bounds.right() - x
                        };
                        s.resize_panel(side, width / w.rem_size(), w, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, ev: &gpui_kit::MouseDownEvent, w, cx| {
                            if ev.click_count == 2 {
                                s.resize_panel(side, default, w, cx);
                                s.finish_resize(cx);
                            }
                        }),
                    ),
            )
            .into_any_element()
    }
    pub(super) fn drawer(&self, side: Side, w: &Window, cx: &Context<Self>) -> AnyElement {
        let (width, panel) = match side {
            Side::Left => (self.prefs.left_width, self.tree(w, cx)),
            Side::Right => (self.prefs.right_width, self.panel(w, cx)),
        };
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .id("dismiss-drawer")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .bg(cx.theme().foreground.opacity(0.13))
                    .on_click(cx.listener(|s, _, w, cx| s.dismiss_drawer(w, cx))),
            )
            .child(
                div()
                    .id("drawer")
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .occlude()
                    .w((w.rem_size() * width).min(content_size(w).width - w.rem_size() * 1.75))
                    .when(side == Side::Left, |d| d.left_0())
                    .when(side == Side::Right, |d| d.right_0())
                    .bg(cx.theme().background)
                    .shadow_lg()
                    .child(panel),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_narrow_window_keeps_the_page_and_overlays_one_panel() {
        let mut prefs = Preferences::default();
        prefs.inspector = true;
        for width in [21.875, 30., 43., 50., 68., 90.] {
            for side in [Side::Left, Side::Right] {
                let p = Panels::layout(width, &prefs, side, true, false, false);
                assert!(p.center >= width.min(MIN_PAGE));
                assert_eq!(p.drawer.is_some(), width < 46.);
                assert_eq!(
                    p.left && p.right,
                    width >= BOTH + prefs.left_width + prefs.right_width
                );
                if p.drawer.is_some() {
                    assert_eq!(p.drawer, Some(side));
                    assert_eq!(p.center, width);
                }
                let focus = Panels::layout(width, &prefs, side, true, true, false);
                assert!(!focus.left && !focus.right && focus.drawer.is_none());
            }
        }
    }
}
