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

pub fn tiny() -> gpui_kit::Rems {
    rems(0.77)
}
