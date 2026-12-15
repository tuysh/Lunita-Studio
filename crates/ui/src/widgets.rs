//! Shared command surfaces and alignment rules.
use gpui_kit::{
    App, Div, ElementId, SharedString,
    component::{
        ActiveTheme, Icon,
        button::{Button, ButtonVariants},
    },
    div,
    prelude::*,
    rems,
};

pub fn icon(name: &str) -> Icon {
    let path = format!("icons/{name}.svg");
    #[cfg(test)]
    {
        use gpui_kit::AssetSource;
        assert!(
            matches!(crate::theme::Assets.load(&path), Ok(Some(_))),
            "Missing {path}"
        );
    }
    Icon::default().path(path).size_4()
}

pub fn tool(id: impl Into<ElementId>, name: &str, label: impl Into<SharedString>) -> Button {
    let title = label.into();
    Button::new(id)
        .ghost()
        .icon(icon(name))
        .accessibility_label(title.clone())
        .tooltip(title)
}

pub fn rule(cx: &App) -> Div {
    div().flex_none().w_px().h_4().mx_1().bg(cx.theme().border)
}

pub fn number(n: usize) -> String {
    let s = n.to_string();
    if n < 1000 {
        return s;
    }
    let mut result = String::new();
    for (i, digit) in s.chars().enumerate() {
        if i != 0 && (s.len() - i).is_multiple_of(3) {
            result.push('\u{202f}');
        }
        result.push(digit);
    }
    result
}

/// Client-side shadows are outside the usable area on untiled desktops.
pub fn content_size(w: &gpui_kit::Window) -> gpui_kit::Size<gpui_kit::Pixels> {
    let pad = gpui_kit::component::window_paddings(w);
    let edge = |v| {
        if v > gpui_kit::px(0.) {
            v + gpui_kit::px(1.)
        } else {
            v
        }
    };
    let size = w.viewport_size();
    gpui_kit::size(
        size.width - edge(pad.left) - edge(pad.right),
        size.height - edge(pad.top) - edge(pad.bottom),
    )
}

pub fn title_height(height: f32) -> f32 {
    if height < 22. { 2.55 } else { 3.65 }
}

pub fn tiny() -> gpui_kit::Rems {
    rems(0.77)
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn grouping_never_splits_a_number_between_lines() {
        assert_eq!(number(0), "0");
        assert_eq!(number(999), "999");
        assert_eq!(number(1396), "1\u{202f}396");
        assert_eq!(number(123456789), "123\u{202f}456\u{202f}789");
    }
}
