//! Vocabulary is edited independently of the scene and saved with the story.
use super::{
    super::forms,
    view::{divider, message},
    *,
};
use crate::{theme, widgets::*};
use gpui_kit::{
    AnyElement, FontWeight,
    component::{
        ActiveTheme, Disableable, Sizable,
        button::{Button, ButtonVariants},
        h_flex, v_flex,
    },
    div,
};
use lunita_application::Failure;

impl Studio {
    pub(super) fn open_dictionary(&mut self, page: usize, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(review) = &mut self.review {
            review.stage = Stage::Paused;
            review.dictionary = Some(page);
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
                        s.open_dictionary(index / WORDS_PER_PAGE, w, cx);
                        Ok(())
                    })
                    .map_err(|_| Failure::Disconnected)?
            },
        );
    }

    pub(super) fn dictionary_panel(&self, requested: usize, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let book = self.book.read(cx);
        let words = book.project().vocabulary().words();
        let pages = words.len().div_ceil(WORDS_PER_PAGE);
        let page = requested.min(pages.saturating_sub(1));
        let ignored = book.ignored_count();
        let mut list=v_flex().flex_none().gap_3()
            .child(h_flex().flex_none().gap_1()
                .child(tool("back-to-review","chevron-left","Volver a la revisión")
                    .small().on_click(cx.listener(|s,_,w,cx|s.review_step(true,w,cx))))
                .child(div().flex_1().min_w_0().text_sm().font_weight(FontWeight::SEMIBOLD).child("Diccionario"))
                .child(div().text_size(tiny()).text_color(t.muted_foreground).child(number(words.len()))))
            .child(div().text_size(tiny()).text_color(t.muted_foreground)
                .child("Los nombres y términos de esta lista se guardan en el archivo .lun de esta historia."))
            .child(Button::new("dictionary-add").outline().icon(icon("plus")).label("Añadir palabra")
                .on_click(cx.listener(|s,_,w,cx|s.add_dictionary_word(w,cx))))
            .when(ignored>0,|v|v.child(Button::new("clear-ignored").small().ghost()
                .label(format!("Revisar omisiones · {}",number(ignored)))
                .on_click(cx.listener(|s,_,w,cx|{
                    s.book.update(cx, |b,_|b.reset_ignored());
                    s.review_step(true,w,cx);
                }))))
            .child(divider(cx))
            .when(pages==0,|v|v.child(message("dictionary-empty","Aún no hay palabras guardadas.",cx)))
            .when(pages>1,|v|v.child(h_flex().flex_none().justify_between()
                .child(tool("word-prev","chevron-left","Página anterior").small().disabled(page==0)
                    .on_click(cx.listener(move|s,_,w,cx|s.open_dictionary(page.saturating_sub(1),w,cx))))
                .child(div().text_size(tiny()).child(format!("{} de {}",number(page+1),number(pages))))
                .child(tool("word-next","chevron-right","Página siguiente").small().disabled(page+1>=pages)
                    .on_click(cx.listener(move|s,_,w,cx|s.open_dictionary(page+1,w,cx))))));
        let mut rows = v_flex().flex_none().gap_1();
        for (index, word) in words
            .enumerate()
            .skip(page * WORDS_PER_PAGE)
            .take(WORDS_PER_PAGE)
        {
            let word = word.to_owned();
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
                            .child(word.clone()),
                    )
                    .child(
                        tool(("forget-word", index), "x", format!("Olvidar {word}"))
                            .small()
                            .on_click(cx.listener(move |s, _, w, cx| {
                                if !s.editor.read(cx).read_only(cx)
                                    && s.book.update(cx, |b, _| b.forget_word(&word))
                                {
                                    s.changed(w, cx);
                                    s.open_dictionary(page, w, cx);
                                }
                            })),
                    ),
            );
        }
        list = list.child(rows);
        list.into_any_element()
    }
}

const WORDS_PER_PAGE: usize = 12;
