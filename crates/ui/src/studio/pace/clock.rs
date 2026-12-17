use super::*;
use gpui_kit::{Task, component::notification::Notification};
use lunita_application::Sprint;
use std::time::Duration;

pub(in super::super) struct Clock {
    book: Entity<Workspace>,
    session: Option<Sprint>,
    ticking: Option<Task<()>>,
    pub(super) minutes: u16,
}
#[derive(Clone, Copy)]
pub(super) enum Control {
    Start(u16),
    Pause,
    Resume,
    Finish,
}

pub(super) fn time(d: Duration) -> String {
    let seconds = d.as_secs() + u64::from(d.subsec_nanos() != 0);
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn until_tick(left: Duration) -> Duration {
    let nanos = left.subsec_nanos();
    if nanos == 0 {
        Duration::from_secs(1)
    } else {
        Duration::from_nanos(nanos.into())
    }
}
impl Clock {
    pub(in super::super) fn new(book: Entity<Workspace>) -> Self {
        Self {
            book,
            session: None,
            ticking: None,
            minutes: 25,
        }
    }
    pub(super) fn report(&self, cx: &App) -> Option<SprintReport> {
        let session = self.session.as_ref()?;
        Some(session.report(
            cx.background_executor().now(),
            self.book.read(cx).session_net(),
        ))
    }
    pub(super) fn apply(&mut self, control: Control, w: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let net = self.book.read(cx).session_net();
        match control {
            Control::Start(minutes) => {
                if self.report(cx).is_some_and(|s| s.phase != Phase::Finished) {
                    return;
                }
                self.minutes = minutes;
                self.session = Some(Sprint::new(minutes, now, net));
            }
            _ => {
                let Some(session) = &mut self.session else {
                    return;
                };
                match control {
                    Control::Pause => session.pause(now, net),
                    Control::Resume => session.resume(now, net),
                    Control::Finish => {
                        session.finish(now, net);
                    }
                    Control::Start(_) => unreachable!(),
                }
            }
        }
        self.ticking = None;
        if let Some(report) = self.report(cx).filter(|s| s.phase == Phase::Running) {
            // One task while running. Waking a little late must never extend a session.
            self.ticking = Some(cx.spawn_in(w, async move |this, cx| {
                let mut delay = until_tick(report.remaining);
                loop {
                    cx.background_executor().timer(delay).await;
                    let Ok(Some(next)) = this.update_in(cx, |s, w, cx| s.tick(w, cx)) else {
                        break;
                    };
                    delay = next;
                }
            }));
        }
        cx.notify();
    }
    fn tick(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Option<Duration> {
        let report = self.report(cx)?;
        cx.notify();
        if report.phase == Phase::Finished {
            let net = self.book.read(cx).session_net();
            self.session
                .as_mut()?
                .finish(cx.background_executor().now(), net);
            let message = format!(
                "{} de escritura · {}",
                time(report.elapsed),
                net_label(report.words)
            );
            w.push_notification(Notification::success(message).title("Sesión terminada"), cx);
            return None;
        }
        Some(until_tick(report.remaining))
    }
}
impl Render for Clock {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let report = self.report(cx);
        let symbol = match report.map(|r| r.phase) {
            Some(Phase::Paused) => "pause",
            Some(Phase::Finished) => "check",
            _ => "timer",
        };
        let label = match report {
            Some(r) if r.phase == Phase::Finished => signed(r.words),
            Some(r) => time(r.remaining),
            None => String::new(),
        };
        h_flex()
            .gap_1()
            .text_size(tiny())
            .text_color(cx.theme().primary)
            .child(icon(symbol).size_3p5())
            .child(
                div()
                    .id("sprint-clock")
                    .test_support()
                    .role(Role::Label)
                    .aria_label(label.clone())
                    .child(label),
            )
    }
}
