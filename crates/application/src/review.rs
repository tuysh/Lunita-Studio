//! Manuscript review keeps only an ordered list of locations. Each scene
//! can be read on demand and discarded as soon as its scan finishes.
use crate::{Issue, Proofreader, Workspace};
use lunita_domain::{Document, Id};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReviewScope {
    #[default]
    Scene,
    Manuscript,
}

#[derive(Debug, Clone)]
pub struct ReviewSection {
    pub id: Id,
    pub wrapped: bool,
    range: Range<usize>,
    caret: Option<usize>,
    forward: bool,
}

impl ReviewSection {
    pub fn find(
        &self,
        reader: &Proofreader,
        doc: &Document,
        cancelled: impl Fn() -> bool,
    ) -> Option<Issue> {
        if cancelled() {
            return None;
        }
        self.caret
            .and_then(|at| reader.at(doc, at))
            .or_else(|| reader.scan(doc, [self.range.clone()], self.forward, cancelled))
    }
}

impl Workspace {
    /// In both directions the cursor splits the current scene in two.
    /// Sections are independent of the expanded rows and export settings.
    /// Never cross from the manuscript to research notes or deleted drafts.
    pub fn review_route(
        &self,
        scope: ReviewScope,
        from: usize,
        forward: bool,
        include_current: bool,
    ) -> Vec<ReviewSection> {
        let id = self.selected();
        let Some(draft) = self.current() else {
            return Vec::new();
        };
        if self.project().in_trash(id) {
            return Vec::new();
        }
        let len = draft.body().len();
        let from = from.min(len);
        let (first, last) = if forward {
            (from..len, 0..from)
        } else {
            (0..from, from..len)
        };
        let mut route = vec![ReviewSection {
            id,
            wrapped: false,
            range: first,
            caret: include_current.then_some(from),
            forward,
        }];
        if scope == ReviewScope::Manuscript && self.project().root(id) == Some(Id::MANUSCRIPT) {
            let mut ids = self.project().subtree(Id::MANUSCRIPT);
            if !forward {
                ids.reverse();
            }
            let here = ids
                .iter()
                .position(|&item| item == id)
                .expect("manuscript member");
            for (wrapped, items) in [(false, &ids[here + 1..]), (true, &ids[..here])] {
                for &other in items {
                    if self
                        .project()
                        .node(other)
                        .is_some_and(|n| n.characters != 0)
                    {
                        route.push(ReviewSection {
                            id: other,
                            wrapped,
                            range: 0..usize::MAX,
                            caret: None,
                            forward,
                        });
                    }
                }
            }
        }
        if !last.is_empty() {
            route.push(ReviewSection {
                id,
                wrapped: true,
                range: last,
                caret: None,
                forward,
            });
        }
        route
    }
}
