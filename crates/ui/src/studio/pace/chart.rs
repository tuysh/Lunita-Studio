use super::*;
use gpui_kit::component::tooltip::Tooltip;
use jiff::ToSpan;

fn window_ending(end: Day) -> [Day; 7] {
    std::array::from_fn(|i| end.saturating_sub((6 - i as i32).days()))
}
fn short_day(day: Day) -> String {
    let label =
        ["lu", "ma", "mi", "ju", "vi", "sá", "do"][day.weekday().to_monday_zero_offset() as usize];
    format!("{label} {}", day.day())
}
fn sum(dates: [Day; 7], progress: &lunita_domain::Progress) -> i64 {
    dates
        .into_iter()
        .fold(0i64, |sum, d| sum.saturating_add(progress.net(d)))
}

impl Dashboard {
    pub(super) fn totals(&self, day: Day, small: bool, cx: &Context<Self>) -> AnyElement {
        let p = self.book.read(cx).project().progress();
        let t = cx.theme();
        let streak = p.streak(day);
        let total = sum(window_ending(day), p);
        let metric = |id: &'static str, caption: &'static str, value: String, accent: bool| {
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_size(tiny())
                        .text_color(t.muted_foreground)
                        .child(caption),
                )
                .child(
                    div()
                        .id(id)
                        .role(Role::Label)
                        .test_support()
                        .aria_label(value.clone())
                        .truncate()
                        .font_family(theme::PROSE)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(rems(if small { 1.26 } else { 1.86 }))
                        .when(accent, |v| v.text_color(t.primary))
                        .child(value),
                )
        };
        let streak = if streak == 1 {
            "1 día".into()
        } else {
            format!("{} días", number(streak))
        };
        h_flex()
            .w_full()
            .flex_none()
            .gap_2()
            .rounded_lg()
            .bg(t.sidebar)
            .when(small, |v| v.p_2())
            .when(!small, |v| v.p_4())
            .child(metric(
                "words-today",
                if small { "Hoy" } else { "Palabras de hoy" },
                signed(p.net(day)),
                true,
            ))
            .child(metric(
                "words-week",
                if small { "7 días" } else { "Últimos 7 días" },
                signed(total),
                false,
            ))
            .child(metric("streak", "Racha", streak, false))
            .into_any_element()
    }
    pub(super) fn chart(
        &self,
        day: Day,
        small: bool,
        short: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let t = cx.theme();
        let p = self.book.read(cx).project().progress();
        let end = self.previous.unwrap_or(day).min(day);
        let days = window_ending(end);
        let net = days.map(|d| p.net(d));
        if p.first().is_none() {
            return h_flex().flex_none().w_full().gap_3().py_3()
                .child(icon("chart-no-axes-column").size_6().text_color(t.primary))
                .child(v_flex().min_w_0().flex_1().gap_1()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("Tu semana de escritura"))
                    .child(div().text_sm().text_color(t.muted_foreground)
                        .child("Cuando cambie el número de palabras de tu manuscrito, aquí aparecerá el avance de cada día.")))
                .into_any_element();
        }
        let highest = net.iter().copied().max().unwrap_or(0).max(0) as f64;
        let lowest = net.iter().copied().min().unwrap_or(0).min(0).unsigned_abs() as f64;
        let height = if short { 3.5 } else { 5.9 };
        let down = if lowest == 0. {
            0.
        } else if highest == 0. {
            height
        } else {
            (height * lowest / (lowest + highest)).clamp(0.42, height - 0.42)
        };
        let up = height - down;
        let date = |d: Day| {
            d.strftime(if small { "%d/%m" } else { "%d/%m/%Y" })
                .to_string()
        };
        let period = format!("{} – {}", date(days[0]), date(days[6]));
        let previous = days[0].saturating_sub(1.day());
        let next = end.saturating_add(7.days());
        let controls = h_flex()
            .gap_1()
            .w_full()
            .flex_none()
            .child(
                div()
                    .id("progress-period")
                    .role(Role::Label)
                    .test_support()
                    .aria_label(period.clone())
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(period),
            )
            .child(div().flex_1())
            .child(
                tool("progress-prev", "chevron-left", "Semana anterior")
                    .small()
                    .disabled(p.first().is_none_or(|date| date > previous))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.previous = Some(previous);
                        cx.notify();
                    })),
            )
            .child(
                Button::new("progress-now")
                    .ghost()
                    .small()
                    .label("Hoy")
                    .disabled(day == end)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.previous = None;
                        cx.notify();
                    })),
            )
            .child(
                tool("progress-next", "chevron-right", "Semana siguiente")
                    .small()
                    .disabled(day == end)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.previous = (next < day).then_some(next);
                        cx.notify();
                    })),
            );
        let mut bars = h_flex().flex_none().w_full().items_start();
        for (index, words) in net.into_iter().enumerate() {
            let current = day == days[index];
            let rise = (up * words.max(0) as f64 / highest.max(1.)) as f32;
            let fall = (down * words.min(0).unsigned_abs() as f64 / lowest.max(1.)) as f32;
            let value = signed(words);
            let label = short_day(days[index]);
            let detail = format!("{} · {}", date(days[index]), net_label(words));
            let color = if words < 0 {
                theme::status(lunita_domain::Status::Draft, cx)
            } else if current {
                t.primary
            } else {
                t.primary.opacity(0.60)
            };
            let bar = |extent: f32| {
                div()
                    .w(rems(if small { 1. } else { 1.6 }))
                    .flex_none()
                    .h(rems(extent.max(0.16)))
                    .rounded_sm()
                    .bg(color)
            };
            bars = bars.child(
                v_flex()
                    .id(("day", index))
                    .role(Role::Label)
                    .test_support()
                    .aria_label(detail.clone())
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .rounded_md()
                    .when(current, |v| v.bg(t.primary.opacity(0.06)))
                    .hover(|v| v.bg(t.secondary_hover))
                    .py_1()
                    .tooltip(move |w, cx| Tooltip::new(detail.clone()).build(w, cx))
                    .child(
                        div()
                            .truncate()
                            .w_full()
                            .text_center()
                            .pb_2()
                            .text_size(rems(if small { 0.7 } else { 0.82 }))
                            .font_weight(FontWeight::MEDIUM)
                            .when(current, |v| v.text_color(t.primary))
                            .child(value),
                    )
                    .child(
                        v_flex()
                            .h(rems(up as f32))
                            .justify_end()
                            .items_center()
                            .when(words > 0, |v| v.child(bar(rise))),
                    )
                    .child(div().w_full().h_px().bg(t.border))
                    .child(
                        v_flex()
                            .h(rems(down as f32))
                            .items_center()
                            .when(words < 0, |v| v.child(bar(fall))),
                    )
                    .child(
                        div()
                            .pt_2()
                            .text_size(rems(if small { 0.68 } else { 0.81 }))
                            .text_color(if current {
                                t.primary
                            } else {
                                t.muted_foreground
                            })
                            .child(label),
                    ),
            );
        }
        v_flex()
            .gap_2()
            .w_full()
            .flex_none()
            .child(controls)
            .child(bars)
            .into_any_element()
    }
}
