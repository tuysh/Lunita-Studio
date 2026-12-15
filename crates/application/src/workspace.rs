use lunita_domain::{
    Details, Document, Draft, Id, Kind, Location, Project, SectionTotals, Selection, TreeError,
};
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet},
};

use crate::{Capture, Header, Result, WriteBatch};

const CACHE_LIMIT: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Load {
    pub id: Id,
    ticket: u64,
}

#[derive(PartialEq, Eq, Debug)]
pub enum SaveState<'a> {
    Saved,
    Modified,
    Saving,
    Error(&'a str),
}

struct Buffer {
    draft: Draft,
    accessed: u64,
}

/// An editing session owns selection, pending revisions and the bounded working set.
pub struct Workspace {
    project: Project,
    selected: Id,
    tick: u64,
    buffers: BTreeMap<Id, Buffer>,
    bookmarks: BTreeMap<Id, Selection>,
    pinned: BTreeSet<Id>,
    dirty: BTreeMap<Id, u64>,
    bodies: BTreeMap<Id, u64>,
    removed: BTreeMap<Id, u64>,
    captures: Vec<(u64, Capture)>,
    snapshot_counts: BTreeMap<Id, usize>,
    sections: OnceCell<BTreeMap<Id, SectionTotals>>,
    scene_numbers: OnceCell<BTreeMap<Id, usize>>,
    tree_revision: u64,
    revision: u64,
    durable: u64,
    saving: Option<u64>,
    error: Option<String>,
    last_moves: Vec<(Id, Location)>,
}

impl Workspace {
    pub fn new(project: Project, active: Id, body: Document) -> Self {
        let mut buffers = BTreeMap::new();
        buffers.insert(
            active,
            Buffer {
                draft: Draft::new(body),
                accessed: 0,
            },
        );
        Self {
            project,
            selected: active,
            tick: 0,
            buffers,
            bookmarks: BTreeMap::new(),
            pinned: BTreeSet::new(),
            dirty: BTreeMap::new(),
            bodies: BTreeMap::new(),
            removed: BTreeMap::new(),
            captures: vec![],
            snapshot_counts: BTreeMap::new(),
            sections: OnceCell::new(),
            scene_numbers: OnceCell::new(),
            tree_revision: 0,
            revision: 0,
            durable: 0,
            saving: None,
            error: None,
            last_moves: vec![],
        }
    }

    pub fn with_snapshot_counts(mut self, counts: BTreeMap<Id, usize>) -> Self {
        self.snapshot_counts = counts;
        self
    }
    pub fn snapshot_count(&self, id: Id) -> usize {
        self.snapshot_counts.get(&id).copied().unwrap_or_default()
    }
    /// Build folder summaries only when a view needs them. Typing in a
    /// synopsis or changing the selection does not invalidate this cache.
    pub fn section(&self, id: Id) -> Option<SectionTotals> {
        if !self.project.node(id)?.is_folder() {
            return None;
        }
        self.sections
            .get_or_init(|| self.project.section_totals())
            .get(&id)
            .copied()
    }
    /// One-based manuscript order, shared by every writing pane. A move
    /// changes numbering, while editing prose or folding a part does not.
    pub fn scene_number(&self, id: Id) -> Option<usize> {
        self.scene_numbers
            .get_or_init(|| {
                self.project
                    .rows(Id::MANUSCRIPT, |_| true)
                    .into_iter()
                    .filter(|(id, _)| !self.project.node(*id).unwrap().is_folder())
                    .enumerate()
                    .map(|(index, (id, _))| (id, index + 1))
                    .collect()
            })
            .get(&id)
            .copied()
    }
    pub fn tree_revision(&self) -> u64 {
        self.tree_revision
    }
    pub fn project(&self) -> &Project {
        &self.project
    }
    pub fn selected(&self) -> Id {
        self.selected
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn draft(&self, id: Id) -> Option<&Draft> {
        self.buffers.get(&id).map(|b| &b.draft)
    }
    pub fn current(&self) -> Option<&Draft> {
        self.draft(self.selected)
    }
    pub fn cached(&self) -> usize {
        self.buffers.len()
    }

    /// Keep another visible document resident, e.g. in the reference pane.
    pub fn pin(&mut self, id: Id, pin: bool) {
        if pin {
            self.pinned.insert(id);
        } else {
            self.pinned.remove(&id);
            self.evict();
        }
    }
    pub fn select(&mut self, id: Id) -> Result<Option<Load>> {
        self.project.node(id).ok_or(TreeError::Missing)?;
        self.selected = id;
        self.tick += 1;
        let request = if let Some(buffer) = self.buffers.get_mut(&id) {
            buffer.accessed = self.tick;
            None
        } else {
            Some(Load {
                id,
                ticket: self.tick,
            })
        };
        self.evict();
        Ok(request)
    }

    pub fn is_current(&self, load: Load) -> bool {
        load.id == self.selected && load.ticket == self.tick && self.draft(load.id).is_none()
    }
    pub fn loaded(&mut self, load: Load, body: Document) -> bool {
        if !self.is_current(load) {
            return false;
        }
        self.cache(load.id, body);
        true
    }
    pub fn load_pinned(&mut self, id: Id, body: Document) {
        if self.pinned.contains(&id) && self.project.node(id).is_some() && self.draft(id).is_none()
        {
            self.cache(id, body);
        }
    }
    fn cache(&mut self, id: Id, body: Document) {
        let mut draft = Draft::new(body);
        if let Some(bookmark) = self.bookmarks.remove(&id) {
            draft.select(bookmark);
        }
        self.buffers.insert(
            id,
            Buffer {
                draft,
                accessed: self.tick,
            },
        );
        self.evict();
    }
    fn evict(&mut self) {
        let mut bytes = self
            .buffers
            .values()
            .map(|b| b.draft.estimated_bytes())
            .sum::<usize>();
        while bytes > CACHE_LIMIT || self.buffers.len() > 64 {
            let Some(id) = self
                .buffers
                .iter()
                .filter(|(id, _)| {
                    **id != self.selected
                        && !self.bodies.contains_key(id)
                        && !self.pinned.contains(id)
                })
                .min_by_key(|(_, b)| b.accessed)
                .map(|(id, _)| *id)
            else {
                break;
            };
            if let Some(old) = self.buffers.remove(&id) {
                bytes -= old.draft.estimated_bytes();
                self.bookmarks.insert(id, old.draft.selection());
            }
        }
    }

    fn touch(&mut self, ids: &[Id]) {
        self.revision += 1;
        for id in ids {
            self.dirty.insert(*id, self.revision);
        }
    }
    fn tree_changed(&mut self, ids: &[Id]) {
        self.touch(ids);
        self.tree_revision = self.revision;
        self.scene_numbers.take();
        self.sections.take();
    }
    /// Selection-only changes never schedule a write or a full recount.
    pub fn edit(&mut self, id: Id, f: impl FnOnce(&mut Draft)) -> bool {
        let Some(buffer) = self.buffers.get_mut(&id) else {
            return false;
        };
        let draft = &mut buffer.draft;
        let before = draft.revision();
        let words = draft.body().words();
        f(draft);
        if draft.revision() == before {
            return false;
        }
        if draft.body().words() != words {
            self.sections.take();
        }
        self.project
            .update_counts(id, draft.body().words(), draft.body().len())
            .expect("only project members are cached");
        self.touch(&[id]);
        self.bodies.insert(id, self.revision);
        true
    }
    pub fn metadata(&mut self, id: Id, f: impl FnOnce(&mut Details)) -> Result<()> {
        let details = self.project.details_mut(id)?;
        let before = details.goal;
        f(details);
        if details.goal != before {
            self.sections.take();
        }
        self.touch(&[id]);
        Ok(())
    }
    pub fn title(&mut self, value: &str) -> Result<()> {
        self.project.set_title(value)?;
        self.touch(&[]);
        Ok(())
    }
    pub fn goal(&mut self, words: u32) {
        self.project.set_goal(words);
        self.sections.take();
        self.touch(&[]);
    }
    pub fn rename(&mut self, id: Id, value: &str) -> Result<()> {
        self.project.rename(id, value)?;
        self.touch(&[id]);
        Ok(())
    }
    pub fn add(&mut self, parent: Id, kind: Kind, title: &str) -> Result<Id> {
        let id = self.project.add(parent, kind, title)?;
        self.tree_changed(&[parent, id]);
        self.bodies.insert(id, self.revision);
        self.cache(id, Document::default());
        Ok(id)
    }
    pub fn relocate(&mut self, id: Id, dest: Location) -> Result<()> {
        let old = self.project.relocate(id, dest)?;
        self.last_moves.push((id, old));
        if self.last_moves.len() > 100 {
            self.last_moves.remove(0);
        }
        self.tree_changed(&[id, old.parent, dest.parent]);
        Ok(())
    }
    pub fn has_move(&self) -> bool {
        !self.last_moves.is_empty()
    }
    pub fn undo_move(&mut self) -> Result<Option<Id>> {
        let Some(&(id, dest)) = self.last_moves.last() else {
            return Ok(None);
        };
        let old = self.project.relocate(id, dest)?;
        self.last_moves.pop();
        self.tree_changed(&[id, old.parent, dest.parent]);
        Ok(Some(id))
    }
    pub fn restore(&mut self, id: Id) -> Result<()> {
        let old = self.project.restore(id)?;
        let now = self.project.location(id).ok_or(TreeError::Missing)?;
        self.last_moves.push((id, old));
        self.tree_changed(&[id, old.parent, now.parent]);
        Ok(())
    }
    pub fn purge(&mut self, id: Id) -> Result<Option<Load>> {
        let old = self.project.location(id).ok_or(TreeError::Root)?;
        let removed = self.project.purge(id)?;
        self.tree_changed(&[old.parent]);
        self.last_moves.clear();
        for id in removed {
            self.buffers.remove(&id);
            self.bookmarks.remove(&id);
            self.pinned.remove(&id);
            self.dirty.remove(&id);
            self.bodies.remove(&id);
            self.captures.retain(|(_, c)| c.item != id);
            self.snapshot_counts.remove(&id);
            self.removed.insert(id, self.revision);
        }
        if self.project.node(self.selected).is_none() {
            return self.select(Id::TRASH);
        }
        Ok(None)
    }

    pub fn snapshot(&mut self, id: Id, name: &str) -> Result<()> {
        let body = self.draft(id).ok_or(TreeError::Missing)?.body().clone();
        self.touch(&[]);
        self.captures.push((
            self.revision,
            Capture {
                item: id,
                name: name.to_owned(),
                body,
            },
        ));
        Ok(())
    }

    /// The displaced version and restored body always share a transaction.
    pub fn restore_version(&mut self, id: Id, body: Document) -> Result<()> {
        self.snapshot(id, "Antes de restaurar")?;
        self.edit(id, |draft| draft.restore(body));
        Ok(())
    }

    pub fn state(&self) -> SaveState<'_> {
        if let Some(error) = &self.error {
            SaveState::Error(error)
        } else if self.saving.is_some() {
            SaveState::Saving
        } else if self.durable != self.revision {
            SaveState::Modified
        } else {
            SaveState::Saved
        }
    }
    pub fn is_dirty(&self) -> bool {
        self.durable != self.revision
    }
    pub fn pending(&self) -> WriteBatch {
        WriteBatch {
            header: Header::new(&self.project, self.selected),
            revision: self.revision,
            nodes: self
                .dirty
                .keys()
                .map(|id| self.project.node(*id).unwrap().clone())
                .collect(),
            bodies: self
                .bodies
                .keys()
                .map(|id| (*id, self.buffers[id].draft.body().clone()))
                .collect(),
            removed: self.removed.keys().copied().collect(),
            captures: self.captures.iter().map(|(_, c)| c.clone()).collect(),
        }
    }
    pub fn begin_save(&mut self) -> Option<WriteBatch> {
        if self.saving.is_some() || !self.is_dirty() {
            return None;
        }
        self.saving = Some(self.revision);
        self.error = None;
        Some(self.pending())
    }
    pub fn finish_save(&mut self, revision: u64, result: Result<()>) {
        if self.saving != Some(revision) {
            return;
        }
        self.saving = None;
        if let Err(err) = result {
            self.error = Some(err.to_string());
            return;
        }
        self.durable = revision;
        self.dirty.retain(|_, rev| *rev > revision);
        self.bodies.retain(|_, rev| *rev > revision);
        self.removed.retain(|_, rev| *rev > revision);
        // Count each snapshot only after commit. A failed batch is retried
        // intact, while newer snapshots may already be queued for this scene.
        self.captures.retain(|(rev, capture)| {
            if *rev > revision {
                return true;
            }
            *self.snapshot_counts.entry(capture.item).or_default() += 1;
            false
        });
        self.evict();
    }
}
