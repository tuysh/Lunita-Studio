//! Vocabulary is edited independently of the scene and saved with the story.
use super::{
    super::forms,
    view::{divider, message},
    *,
};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, Entity, FontWeight, Role, Subscription, TestSupportExt as _,
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        h_flex,
        input::{Input, InputEvent, InputState},
        v_flex,
    },
    div,
};
use lunita_application::Failure;

pub(super) struct Dictionary {
    page: usize,
    filter: Entity<InputState>,
    removed: Option<String>,
    _changes: Subscription,
}

impl Dictionary {
    fn new(w: &mut Window, cx: &mut Context<Studio>) -> Self {
        let filter = cx.new(|cx| InputState::new(w, cx).placeholder("Buscar palabra…"));
        let changes = cx.subscribe(&filter, |s, _, event, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(review) = &mut s.review
                && let Some(list) = &mut review.dictionary
            {
                list.page = 0;
                list.removed = None;
                review.scroll.set_offset(Default::default());
                cx.notify();
            }
        });
        Self {
            page: 0,
            filter,
            removed: None,
            _changes: changes,
        }
    }
}

impl Studio {
    pub(super) fn open_dictionary(&mut self, page: usize, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(review) = &mut self.review {
            review.stage = Stage::Paused;
            review
                .dictionary
                .get_or_insert_with(|| Dictionary::new(w, cx))
                .page = page;
            review.scroll = ScrollHandle::new();
            review.focus.focus(w, cx);
            cx.notify();
        }
    }

    fn add_dictionary_word(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.weak_entity();
        let story = self.book.clone();
        forms::prompt(
            w,
            cx,
            "Añadir al diccionario",
            "Una palabra de hasta 64 letras, solo para esta historia.",
            String::new(),
            "Añadir",
            move |word, w, cx| {
                owner
                    .update(cx, |s, cx| {
                        if story != s.book || s.editor.read(cx).read_only(cx) {
                            return Err(Failure::Message(
                                "La historia ya no está disponible.".into(),
                            ));
                        }
                        if !story.update(cx, |b, _| b.learn_word(word))? {
                            return Err(Failure::Message(
                                "La palabra ya está en este diccionario.".into(),
                            ));
                        }
                        s.changed(w, cx);
                        let vocabulary = story.read(cx).project().vocabulary();
                        let key = lunita_domain::normalized(word.trim()).to_lowercase();
                        let index = vocabulary
                            .words()
                            .position(|s| s.to_lowercase() == key)
                            .unwrap_or(0);
                        if let Some(review) = &mut s.review {
                            review.dictionary = None;
                        }
                        s.open_dictionary(index / WORDS_PER_PAGE, w, cx);
                        Ok(())
                    })
                    .map_err(|_| Failure::Disconnected)?
            },
        );
    }

    fn forget_entry(&mut self, word: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.editor.read(cx).read_only(cx) || !self.book.update(cx, |b, _| b.forget_word(word)) {
            return;
        }
        if let Some(list) = self.review.as_mut().and_then(|r| r.dictionary.as_mut()) {
            list.removed = Some(word.to_string());
        }
        self.changed(w, cx);
    }

    fn undo_forget(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(word) = self
            .review
            .as_mut()
            .and_then(|r| r.dictionary.as_mut())
            .and_then(|d| d.removed.take())
        {
            self.word(&word, true, w, cx);
            cx.notify();
        }
    }

    fn word_pages(
        &self,
        page: usize,
        pages: usize,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        h_flex()
            .flex_none()
            .justify_between()
            .child(
                tool("word-prev", "chevron-left", "Página anterior")
                    .small()
                    .disabled(page == 0)
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.open_dictionary(page.saturating_sub(1), w, cx)
                    })),
            )
            .child(div().text_size(tiny()).child(format!(
                "{} de {}",
                number(page + 1),
                number(pages)
            )))
            .child(
                tool("word-next", "chevron-right", "Página siguiente")
                    .small()
                    .disabled(page + 1 >= pages)
                    .on_click(cx.listener(move |s, _, w, cx| s.open_dictionary(page + 1, w, cx))),
            )
    }

    pub(super) fn dictionary_panel(&self, state: &Dictionary, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let book = self.book.read(cx);
        let vocabulary = book.project().vocabulary();
        let count = vocabulary.words().len();
        let filter = state.filter.read(cx).value();
        let words = vocabulary.matching(&filter).collect::<Vec<_>>();
        let pages = words.len().div_ceil(WORDS_PER_PAGE);
        let page = state.page.min(pages.saturating_sub(1));
        let ignored = book.ignored_count();
        let total = if filter.trim().is_empty() {
            number(count)
        } else {
            format!("{} de {}", number(words.len()), number(count))
        };
        let header = h_flex()
            .flex_none()
            .gap_1()
            .child(
                tool("back-to-review", "chevron-left", "Volver a la revisión")
                    .small()
                    .on_click(cx.listener(|s, _, w, cx| s.review_step(true, w, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Diccionario"),
            )
            .child(
                div()
                    .id("dictionary-total")
                    .role(Role::Label)
                    .test_support()
                    .aria_label(total.clone())
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child(total),
            );
        let label = div()
            .text_size(tiny())
            .text_color(t.muted_foreground)
            .child("Estos nombres y términos se guardan en el archivo .lun de esta historia.");
        let add = Button::new("dictionary-add")
            .outline()
            .icon(icon("plus"))
            .label("Añadir palabra")
            .on_click(cx.listener(|s, _, w, cx| s.add_dictionary_word(w, cx)));
        let mut list = v_flex()
            .flex_none()
            .gap_3()
            .child(header)
            .child(label)
            .child(add);
        if ignored > 0 {
            list = list.child(
                Button::new("clear-ignored")
                    .small()
                    .ghost()
                    .label(format!("Revisar omisiones · {}", number(ignored)))
                    .tooltip("Volver a mostrar los avisos omitidos en esta sesión")
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.book.update(cx, |b, _| b.reset_ignored());
                        s.review_step(true, w, cx);
                    })),
            );
        }
        list = list.child(divider(cx));
        if count > 0 || !filter.is_empty() {
            list = list.child(
                Input::new(&state.filter)
                    .prefix(icon("search"))
                    .cleanable(true)
                    .aria_label("Buscar en el diccionario"),
            );
        }
        if let Some(word) = &state.removed {
            list = list.child(
                Button::new("undo-forget")
                    .small()
                    .ghost()
                    .icon(icon("undo-2"))
                    .label("Deshacer eliminación")
                    .tooltip(format!("Recuperar «{word}»"))
                    .on_click(cx.listener(|s, _, w, cx| s.undo_forget(w, cx))),
            );
        }
        if pages == 0 {
            let text = if count == 0 {
                "Aún no hay palabras guardadas."
            } else {
                "Sin coincidencias."
            };
            return list
                .child(message("dictionary-empty", text, cx))
                .into_any_element();
        }
        if pages > 1 {
            list = list.child(self.word_pages(page, pages, cx));
        }
        let mut rows = v_flex().flex_none().gap_1();
        for (index, word) in words
            .into_iter()
            .enumerate()
            .skip(page * WORDS_PER_PAGE)
            .take(WORDS_PER_PAGE)
        {
            let word = word.to_string();
            let display = word.clone();
            let remove = tool(("forget-word", index), "x", format!("Olvidar {word}"))
                .small()
                .on_click(cx.listener(move |s, _, w, cx| s.forget_entry(&word, w, cx)));
            rows = rows.child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family(theme::PROSE)
                            .text_base()
                            .child(display),
                    )
                    .child(remove),
            );
        }
        list.child(rows).into_any_element()
    }
}

const WORDS_PER_PAGE: usize = 12;
