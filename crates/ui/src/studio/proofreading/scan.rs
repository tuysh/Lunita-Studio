//! At most one draft is requested from the file worker at a time. Results
//! are valid only for the originating text, tree, vocabulary and selection.
use super::*;
use gpui_kit::{AsyncWindowContext, WeakEntity};
use lunita_application::{ReviewSection, Worker};
use std::time::Duration;

pub(super) struct Request {
    pub start: Target,
    pub selection: Selection,
    pub revision: u64,
    pub wrap_note: Option<&'static str>,
    pub cancelled: Arc<AtomicBool>,
}

struct Hit {
    id: Id,
    body: Document,
    advice: Advice,
    wrapped: bool,
}

impl Request {
    pub(super) fn start(
        self,
        route: Vec<ReviewSection>,
        io: Worker,
        w: &Window,
        cx: &Context<Studio>,
    ) -> Stage {
        let count = route.len();
        let cancel = Arc::clone(&self.cancelled);
        let task = cx.spawn_in(w, async move |this, cx| {
            let result = self.run(route, io, &this, cx).await;
            _ = this.update_in(cx, |s, w, cx| self.finish(result, s, w, cx));
        });
        Stage::Checking {
            job: Job {
                cancel,
                _task: task,
            },
            position: 1,
            count,
        }
    }

    fn current(&self, s: &Studio, cx: &App) -> bool {
        let editor = s.editor.read(cx);
        !s.closing
            && !s.going_home
            && editor.spelling_target(cx) == Some(self.start)
            && editor.position() == self.selection
            && s.book.read(cx).revision() == self.revision
    }

    async fn run(
        &self,
        route: Vec<ReviewSection>,
        io: Worker,
        this: &WeakEntity<Studio>,
        cx: &mut AsyncWindowContext,
    ) -> Result<Option<Hit>, String> {
        let mut progress = cx.background_executor().now();
        for (index, section) in route.into_iter().enumerate() {
            if self.cancelled.load(Ordering::Relaxed) {
                break;
            }
            let id = section.id;
            let Ok(Some((reader, cached))) = this.read_with(cx, |s, cx| {
                if !self.current(s, cx) {
                    return None;
                }
                let book = s.book.read(cx);
                let reader = book.proofreader_for(id, &s.editor.read(cx).speller);
                Some((reader, book.draft(id).map(|d| d.body().clone())))
            }) else {
                break;
            };
            let now = cx.background_executor().now();
            if now.saturating_duration_since(progress) > Duration::from_millis(180) {
                progress = now;
                _ = this.update(cx, |s, cx| {
                    if let Some(Review {
                        stage: Stage::Checking { position, .. },
                        ..
                    }) = &mut s.review
                    {
                        *position = index + 1;
                        cx.notify();
                    }
                });
            }
            let body = match cached {
                Some(doc) => doc,
                None => io
                    .run(move |repo| repo.load(id))
                    .await
                    .map_err(|err| err.to_string())?,
            };
            let flag = Arc::clone(&self.cancelled);
            let result = cx
                .background_spawn(async move {
                    let issue = section.find(&reader, &body, || flag.load(Ordering::Relaxed))?;
                    if flag.load(Ordering::Relaxed) {
                        return None;
                    }
                    let advice = Advice::prepare(&body, &reader, issue);
                    Some(Hit {
                        id,
                        body,
                        advice,
                        wrapped: section.wrapped,
                    })
                })
                .await;
            if result.is_some() {
                return Ok(result);
            }
        }
        Ok(None)
    }

    fn finish(
        &self,
        result: Result<Option<Hit>, String>,
        s: &mut Studio,
        w: &mut Window,
        cx: &mut Context<Studio>,
    ) {
        let valid = self.current(s, cx);
        let Some(review) = &mut s.review else {
            return;
        };
        let Stage::Checking { job, .. } = &review.stage else {
            return;
        };
        if !Arc::ptr_eq(&job.cancel, &self.cancelled) {
            return;
        }
        if !valid || !review.focus.contains_focused(w, cx) {
            review.stage = Stage::Paused;
            cx.notify();
            return;
        }
        match result {
            Err(problem) => review.stage = Stage::Failed(problem),
            Ok(None) => review.stage = Stage::Clean,
            Ok(Some(hit)) => {
                if hit.id != self.start.id {
                    s.review_scene(hit.id, Some(hit.body), w, cx);
                }
                let Some(review) = &mut s.review else {
                    return;
                };
                review.target = s.editor.read(cx).spelling_target(cx);
                review.wrap_note = self.wrap_note.filter(|_| hit.wrapped);
                let range = &hit.advice.issue.range;
                s.editor.update(cx, |e, cx| {
                    e.select(
                        Selection {
                            anchor: range.start,
                            head: range.end,
                        },
                        w,
                        cx,
                    );
                });
                review.stage = Stage::Suggest(hit.advice);
            }
        }
        cx.notify();
    }
}
