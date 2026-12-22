//! Shared command surfaces and alignment rules.
use gpui_kit::{
    App, Div, ElementId, SharedString,
    component::{
        ActiveTheme, Icon,
        button::{Button, ButtonVariants},
        menu::PopupMenu,
    },
    div,
    prelude::*,
    rems,
};
use lunita_domain::{Id, Node};

pub fn node_icon(node: &Node, expanded: bool) -> &'static str {
    match node.id {
        Id::MANUSCRIPT => "feather",
        Id::RESEARCH => "book-open",
        Id::TRASH => "trash",
        _ if !node.is_folder() => "file-text",
        _ if expanded && !node.children.is_empty() => "folder-open",
        _ => "folder",
    }
}

/// For title, command and comment filters only. Preserve ñ and never
/// use this relaxed comparison to edit a writer's manuscript.
pub fn search_key(raw: &str) -> String {
    lunita_domain::normalized(raw)
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' => 'a',
            'é' | 'è' => 'e',
            'í' | 'ì' => 'i',
            'ó' | 'ò' => 'o',
            'ú' | 'ü' | 'ù' => 'u',
            _ => c,
        })
        .collect()
}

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

/// The toolkit only enables scrolling automatically above twenty entries.
/// Fewer can still overflow the usable area at high interface scales.
pub fn fit_menu(menu: PopupMenu, w: &gpui_kit::Window) -> PopupMenu {
    let area = content_size(w);
    menu.scrollable(true)
        .max_h(area.height * 0.72)
        .max_w((area.width - w.rem_size()).min(w.rem_size() * 31.25))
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
            // A full nonbreaking space remains visible at the footer's small text size.
            result.push('\u{a0}');
        }
        result.push(digit);
    }
    result
}

pub fn scene_number(ordinal: usize) -> String {
    if ordinal < 10 {
        format!("0{ordinal}")
    } else {
        number(ordinal)
    }
}

pub fn word_label(count: usize) -> String {
    if count == 1 {
        "1 palabra".into()
    } else {
        format!("{} palabras", number(count))
    }
}

pub fn word_progress(words: usize, goal: usize) -> String {
    if goal == 0 {
        word_label(words)
    } else {
        format!("{} de {}", number(words), word_label(goal))
    }
}

pub fn goal_coverage(section: lunita_domain::SectionTotals) -> String {
    if section.covered_scenes < section.scenes {
        let noun = if section.scenes == 1 {
            "escena"
        } else {
            "escenas"
        };
        format!(
            "{} de {} {noun} con meta",
            number(section.covered_scenes),
            number(section.scenes)
        )
    } else if section.covered_words < section.words {
        "Hay texto de carpeta sin meta".into()
    } else {
        "Suma de las metas de esta sección".into()
    }
}

/// Client-side shadows are outside the usable area on untiled desktops.
pub fn content_bounds(w: &gpui_kit::Window) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    let pad = gpui_kit::component::window_paddings(w);
    let edge = |v| {
        if v > gpui_kit::px(0.) {
            v + gpui_kit::px(1.)
        } else {
            v
        }
    };
    let size = w.viewport_size();
    gpui_kit::Bounds::new(
        gpui_kit::point(edge(pad.left), edge(pad.top)),
        gpui_kit::size(
            size.width - edge(pad.left) - edge(pad.right),
            size.height - edge(pad.top) - edge(pad.bottom),
        ),
    )
}

pub fn content_size(w: &gpui_kit::Window) -> gpui_kit::Size<gpui_kit::Pixels> {
    content_bounds(w).size
}

/// Allow for the three desktop controls, even if a tiling WM provides fewer.
pub fn title_width(w: &gpui_kit::Window) -> f32 {
    let controls = if matches!(w.window_decorations(), gpui_kit::Decorations::Client { .. }) {
        gpui_kit::component::TITLE_BAR_HEIGHT * 3.
    } else {
        gpui_kit::px(0.)
    };
    (content_size(w).width - controls) / w.rem_size()
}

pub fn title_height(height: f32) -> f32 {
    if height < 22. { 2.55 } else { 3.65 }
}

pub fn tiny() -> gpui_kit::Rems {
    rems(0.77)
}

#[cfg(test)]
mod tests {
    use super::{node_icon, number, scene_number, word_progress};
    use lunita_domain::{Id, Kind, Project};

    #[test]
    fn project_icons_distinguish_empty_folders_from_text_and_keep_root_identity() {
        let mut project = Project::new("Libro").unwrap();
        let folder = project.add(Id::MANUSCRIPT, Kind::Folder, "Isla").unwrap();
        let symbol = |p: &Project, id, open| node_icon(p.node(id).unwrap(), open);
        for open in [false, true] {
            assert_eq!(symbol(&project, Id::MANUSCRIPT, open), "feather");
            assert_eq!(symbol(&project, Id::RESEARCH, open), "book-open");
            assert_eq!(symbol(&project, Id::TRASH, open), "trash");
            assert_eq!(symbol(&project, folder, open), "folder");
        }
        let text = project.add(folder, Kind::Text, "Isla").unwrap();
        assert_eq!(symbol(&project, folder, false), "folder");
        assert_eq!(symbol(&project, folder, true), "folder-open");
        assert_eq!(symbol(&project, text, false), "file-text");
    }

    #[test]
    fn manuscript_labels_share_units_and_grouping() {
        assert_eq!(word_progress(1, 0), "1 palabra");
        assert_eq!(word_progress(0, 1), "0 de 1 palabra");
        assert_eq!(
            word_progress(2301, 60000),
            "2\u{a0}301 de 60\u{a0}000 palabras"
        );
        assert_eq!(scene_number(9), "09");
        assert_eq!(scene_number(10), "10");
        assert_eq!(scene_number(1822), "1\u{a0}822");
    }

    #[test]
    fn grouping_never_splits_a_number_between_lines() {
        assert_eq!(number(0), "0");
        assert_eq!(number(999), "999");
        assert_eq!(number(1396), "1\u{a0}396");
        assert_eq!(number(123456789), "123\u{a0}456\u{a0}789");
    }
}
