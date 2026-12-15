//! Native GPUI adapter. The application controls persistence and the project model.
pub mod theme;
use gpui_kit::{
    App, Entity, Window,
    component::{ActiveTheme, v_flex},
    prelude::*,
};

pub struct Studio;

impl Studio {
    pub fn open(window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.set_window_title("Lunita Studio");
        cx.activate(true);
        cx.new(|_| Self)
    }
}

impl Render for Studio {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_2xl()
            .child("Lunita Studio")
    }
}
