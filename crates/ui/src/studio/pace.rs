//! Daily progress is portable. The stopwatch belongs only to this open project.
mod chart;
mod clock;
use super::{Studio, binder::meter, forms::prompt};
use crate::{theme, widgets::*};
pub(super) use clock::Clock;
use clock::{Control, time};
use gpui_kit::{
    AnyElement, App, Entity, FontWeight, Role, Subscription, TestSupportExt as _, WeakEntity,
    Window,
    component::{
        ActiveTheme, Disableable, Selectable, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        h_flex, v_flex,
    },
    div,
    prelude::*,
    rems,
};
use lunita_application::{Failure, Phase, SprintReport, Workspace};
use lunita_domain::Day;

fn signed(words: i64) -> String {
    let sign = match words.cmp(&0) {
        std::cmp::Ordering::Less => "−",
        std::cmp::Ordering::Equal => "",
        std::cmp::Ordering::Greater => "+",
    };
    format!("{sign}{}", number(words.unsigned_abs() as usize))
}
fn net_label(words: i64) -> String {
    let unit = if words.unsigned_abs() == 1 {
        "palabra neta"
    } else {
        "palabras netas"
    };
    format!("{} {unit}", signed(words))
}
fn today() -> Day {
    jiff::Zoned::now().date()
}

struct Dashboard {
    owner: WeakEntity<Studio>,
    book: Entity<Workspace>,
    clock: Entity<Clock>,
    _tick: Subscription,
    previous: Option<Day>,
    duration: u16,
}

impl Studio {
    pub(super) fn progress(&self, w: &mut Window, cx: &mut Context<Self>) {
        let owner = cx.weak_entity();
        let clock = self.clock.clone();
        let board = cx.new(|cx: &mut Context<Dashboard>| {
            let tick = cx.observe(&clock, |_, _, cx| cx.notify());
            let duration = clock.read(cx).minutes;
            Dashboard {
                owner,
                book: self.book.clone(),
                clock,
                _tick: tick,
                previous: None,
                duration,
            }
        });
        w.open_dialog(cx, move |d, w, _| {
            d.centered()
                .title("Progreso de escritura")
                .w((w.rem_size() * 41.).min(w.viewport_size().width * 0.94))
                .child(board.clone())
        });
    }
    pub(super) fn progress_link(&self, room: f32, small: bool, cx: &Context<Self>) -> AnyElement {
        let clock = self.clock.read(cx);
        let active = clock.report(cx).is_some_and(|r| r.phase != Phase::Finished);
        let button = Button::new("daily-progress")
            .small()
            .ghost()
            .tooltip(self.tip(super::Progress))
            .accessibility_label("Progreso de escritura")
            .on_click(cx.listener(|s, _, w, cx| s.progress(w, cx)));
        if active {
            return button.child(self.clock.clone()).into_any_element();
        }
        button
            .icon(icon("chart-no-axes-column").size_3p5())
            .when(room > if small { 45. } else { 37. }, |b| {
                let net = self.book.read(cx).project().progress().net(today());
                b.label(format!("Hoy {}", signed(net)))
            })
            .into_any_element()
    }
}

impl Dashboard {
    fn goal(&self, w: &mut Window, cx: &mut Context<Self>) {
        let old = self.book.read(cx).project().progress().goal();
        let handle = cx.weak_entity();
        let owner = self.owner.clone();
        let book = self.book.clone();
        prompt(
            w,
            cx,
            "Meta diaria",
            "Palabras por día · 0 desactiva la meta",
            old.to_string(),
            "Guardar",
            move |value, w, cx| {
                let count = value
                    .trim()
                    .replace([' ', '\u{a0}', '\u{202f}'], "")
                    .parse::<u32>()
                    .map_err(|_| {
                        Failure::Message("Escribe una cantidad entera de palabras.".into())
                    })?;
                owner
                    .update(cx, |s, cx| {
                        if s.book != book {
                            return Err(Failure::Disconnected);
                        }
                        s.book.update(cx, |b, _| b.daily_goal(count));
                        if count != old {
                            s.changed(w, cx);
                        }
                        Ok(())
                    })
                    .map_err(|_| Failure::Disconnected)??;
                _ = handle.update(cx, |_, cx| cx.notify());
                Ok(())
            },
        );
    }
    fn custom(&self, w: &mut Window, cx: &mut Context<Self>) {
        let handle = cx.weak_entity();
        prompt(
            w,
            cx,
            "Duración de la sesión",
            "Minutos · de 1 a 180",
            self.duration.to_string(),
            "Aplicar",
            move |value, _, cx| {
                let minutes = value
                    .trim()
                    .parse::<u16>()
                    .ok()
                    .filter(|v| (1..=180).contains(v))
                    .ok_or_else(|| Failure::Message("Indica entre 1 y 180 minutos.".into()))?;
                handle
                    .update(cx, |s, cx| {
                        s.duration = minutes;
                        cx.notify();
                    })
                    .map_err(|_| Failure::Disconnected)
            },
        );
    }
    fn session(&self, short: bool, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let report = self.clock.read(cx).report(cx);
        let run = report.is_some_and(|r| r.phase != Phase::Finished);
        let paused = report.is_some_and(|r| r.phase == Phase::Paused);
        let mut buttons = h_flex().gap_1().flex_wrap();
        if run {
            let pause = if paused { "Reanudar" } else { "Pausar" };
            buttons = buttons
                .child(
                    Button::new("sprint-pause")
                        .outline()
                        .small()
                        .icon(icon(if paused { "play" } else { "pause" }))
                        .label(pause)
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.control(
                                if paused {
                                    Control::Resume
                                } else {
                                    Control::Pause
                                },
                                w,
                                cx,
                            )
                        })),
                )
                .child(
                    Button::new("sprint-stop")
                        .ghost()
                        .small()
                        .icon(icon("square"))
                        .label("Finalizar")
                        .on_click(cx.listener(|s, _, w, cx| s.control(Control::Finish, w, cx))),
                );
        } else {
            for m in [10, 25, 45] {
                buttons = buttons.child(
                    Button::new(("duration", m as usize))
                        .small()
                        .outline()
                        .label(format!("{m} min"))
                        .selected(self.duration == m)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.duration = m;
                            cx.notify();
                        })),
                );
            }
            let custom = ![10, 25, 45].contains(&self.duration);
            buttons = buttons
                .child(
                    Button::new("custom-duration")
                        .small()
                        .ghost()
                        .icon(icon("pencil"))
                        .selected(custom)
                        .accessibility_label("Otra duración")
                        .when(custom, |b| b.label(format!("{} min", self.duration)))
                        .tooltip("Otra duración")
                        .on_click(cx.listener(|s, _, w, cx| s.custom(w, cx))),
                )
                .child(
                    Button::new("sprint-start")
                        .small()
                        .primary()
                        .icon(icon("play"))
                        .label("Empezar")
                        .on_click(
                            cx.listener(|s, _, w, cx| s.control(Control::Start(s.duration), w, cx)),
                        ),
                );
        }
        let mut title = h_flex().gap_2().child(icon("timer").text_color(t.primary));
        let headline = match report {
            Some(r) if run => format!(
                "{} · {}",
                if paused { "En pausa" } else { "Sesión" },
                time(r.remaining)
            ),
            Some(_) => "Última sesión".into(),
            None => "Sesión de escritura".into(),
        };
        title = title.child(
            div()
                .id("sprint-title")
                .test_support()
                .role(Role::Label)
                .aria_label(headline.clone())
                .font_weight(FontWeight::SEMIBOLD)
                .text_sm()
                .child(headline),
        );
        let summary = report.map(|r| {
            let words = net_label(r.words);
            if run {
                words
            } else {
                format!("{} · {words}", time(r.elapsed))
            }
        });
        h_flex()
            .flex_none()
            .w_full()
            .gap_3()
            .justify_between()
            .flex_wrap()
            .when(short, |v| v.flex_col().items_start())
            .child(v_flex().gap_1().child(title).when_some(summary, |v, msg| {
                v.child(
                    div()
                        .id("sprint-result")
                        .test_support()
                        .role(Role::Label)
                        .aria_label(msg.clone())
                        .text_size(tiny())
                        .text_color(t.muted_foreground)
                        .child(msg),
                )
            }))
            .child(buttons)
            .into_any_element()
    }
    fn control(&self, op: Control, w: &mut Window, cx: &mut Context<Self>) {
        self.clock.update(cx, |c, cx| c.apply(op, w, cx));
        _ = self.owner.update(cx, |_, cx| cx.notify());
        if matches!(op, Control::Start(_) | Control::Resume) {
            w.close_dialog(cx);
        }
    }
    fn goal_row(&self, day: Day, small: bool, cx: &Context<Self>) -> AnyElement {
        let t = cx.theme();
        let progress = self.book.read(cx).project().progress();
        let goal = progress.goal();
        let net = progress.net(day);
        let fraction = net.max(0) as f32 / goal.max(1) as f32;
        let status = match progress.remaining(day) {
            None => "Definir meta diaria".to_owned(),
            Some(0) => format!("Meta alcanzada · {}", word_label(goal as usize)),
            Some(_) if small => format!("Meta · {}", number(goal as usize)),
            Some(left) => format!(
                "Meta diaria · {} · {} por escribir",
                word_label(goal as usize),
                number(left as usize)
            ),
        };
        v_flex()
            .flex_none()
            .gap_2()
            .w_full()
            .child(
                h_flex()
                    .gap_1()
                    .child(icon("target").size_4().text_color(t.primary))
                    .child(
                        Button::new("daily-goal")
                            .ghost()
                            .small()
                            .accessibility_label(status.clone())
                            .child(div().text_size(tiny()).child(status))
                            .child(icon("pencil").size_3p5())
                            .on_click(cx.listener(|s, _, w, cx| s.goal(w, cx))),
                    ),
            )
            .when(goal != 0, |v| v.child(meter(fraction, cx)))
            .into_any_element()
    }
}

impl Render for Dashboard {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let small = w.viewport_size().width / w.rem_size() < 39.;
        let short = w.viewport_size().height / w.rem_size() < 34.;
        let day = today();
        let t = cx.theme();
        let note = "El saldo incluye texto pegado, correcciones y borrados del manuscrito. Las notas, la investigación y los cambios de orden quedan fuera.";
        let summary = self.totals(day, small, cx);
        let history = self.chart(day, small, short, cx);
        let divider = || div().h_px().w_full().bg(t.border);
        v_flex()
            .w_full()
            .flex_none()
            .gap_4()
            .child(summary)
            .child(self.goal_row(day, small, cx))
            .when(short, |v| v.child(divider()).child(self.session(small, cx)))
            .child(divider())
            .child(history)
            .child(
                div()
                    .text_size(tiny())
                    .text_color(t.muted_foreground)
                    .child(note),
            )
            .when(!short, |v| {
                v.child(divider()).child(self.session(small, cx))
            })
    }
}
