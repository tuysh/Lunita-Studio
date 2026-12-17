use lunita_domain::{
    Details, Document, Draft, Id, Kind, Location, Project, SectionTotals, Selection, TreeError,
    Vocabulary,
};
use std::{
    cell::OnceCell,
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use crate::{Capture, Failure, Header, Result, WriteBatch};

const CACHE_LIMIT: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PurgeCounts {
    pub items: usize,
    pub snapshots: usize,
    pub comments: usize,
    pub links: usize,
}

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
    review_undo: Option<Id>,
    dirty: BTreeMap<Id, u64>,
    bodies: BTreeMap<Id, u64>,
    removed: BTreeMap<Id, u64>,
    captures: Vec<(u64, Capture)>,
    snapshot_counts: BTreeMap<Id, usize>,
    recovered_trash: Option<(u64, Id)>,
    sections: OnceCell<BTreeMap<Id, SectionTotals>>,
    scene_numbers: OnceCell<BTreeMap<Id, usize>>,
    ignored: Vocabulary,
    dismissed: BTreeMap<Id, Arc<Vec<crate::Issue>>>,
    daily_goal_revision: u64,
    day_revisions: BTreeMap<lunita_domain::Day, u64>,
    session_net: i64,
    comments: BTreeMap<Id, u64>,
    profiles: BTreeMap<Id, u64>,
    vocabulary_revision: u64,
    spelling_revision: u64,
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
        let mut draft = Draft::new(body);
        if let Some(notes) = project.comments(active) {
            draft.sync_comments(notes);
        }
        buffers.insert(active, Buffer { draft, accessed: 0 });
        Self {
            project,
            selected: active,
            tick: 0,
            buffers,
            bookmarks: BTreeMap::new(),
            pinned: BTreeSet::new(),
            review_undo: None,
            dirty: BTreeMap::new(),
            bodies: BTreeMap::new(),
            removed: BTreeMap::new(),
            captures: vec![],
            snapshot_counts: BTreeMap::new(),
            recovered_trash: None,
            sections: OnceCell::new(),
            scene_numbers: OnceCell::new(),
            ignored: Vocabulary::default(),
            dismissed: BTreeMap::new(),
            daily_goal_revision: 0,
            day_revisions: BTreeMap::new(),
            session_net: 0,
            comments: BTreeMap::new(),
            profiles: BTreeMap::new(),
            vocabulary_revision: 0,
            spelling_revision: 0,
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
    pub fn spelling_revision(&self) -> u64 {
        self.spelling_revision
    }
    pub fn ignored(&self) -> &Vocabulary {
        &self.ignored
    }
    /// Session exceptions do not dirty the story or enter its file.
    pub fn ignore_word(&mut self, word: &str) -> Result<bool> {
        let changed = self.ignored.learn(word)?;
        self.spelling_revision += u64::from(changed);
        Ok(changed)
    }
    pub fn ignored_count(&self) -> usize {
        self.ignored.words().len() + self.dismissed.values().map(|v| v.len()).sum::<usize>()
    }

    pub(crate) fn dismissed(&self, id: Id) -> Option<Arc<Vec<crate::Issue>>> {
        self.dismissed.get(&id).cloned()
    }

    /// Silence only this occurrence for the rest of the session. The editor
    /// supplies the revision for which the finding was produced.
    pub fn ignore_once(&mut self, id: Id, revision: u64, issue: &crate::Issue) -> bool {
        if self.project.in_trash(id)
            || issue.range.is_empty()
            || self
                .draft(id)
                .is_none_or(|d| d.revision() != revision || issue.range.end > d.body().len())
        {
            return false;
        }
        let items = Arc::make_mut(self.dismissed.entry(id).or_default());
        let index = items.partition_point(|i| i.range.start < issue.range.start);
        if let Some(old) = items
            .get_mut(index)
            .filter(|i| i.range.start == issue.range.start)
        {
            if old == issue {
                return false;
            }
            *old = issue.clone();
        } else {
            items.insert(index, issue.clone());
        }
        self.spelling_revision += 1;
        true
    }

    pub fn reset_ignored(&mut self) {
        self.dismissed.clear();
        self.ignored = Vocabulary::default();
        self.spelling_revision += 1;
    }
    pub fn learn_word(&mut self, word: &str) -> Result<bool> {
        if !self.project.vocabulary_mut().learn(word)? {
            return Ok(false);
        }
        self.ignored.forget(word);
        self.vocabulary_changed();
        Ok(true)
    }
    pub fn forget_word(&mut self, word: &str) -> bool {
        if !self.project.vocabulary_mut().forget(word) {
            return false;
        }
        self.vocabulary_changed();
        true
    }
    fn vocabulary_changed(&mut self) {
        self.touch(&[]);
        self.vocabulary_revision = self.revision;
        self.spelling_revision += 1;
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

    /// A review can advance to another scene immediately after an edit.
    /// Retain exactly one previous undo stack independently of split panes.
    pub fn keep_review_undo(&mut self, id: Option<Id>) {
        if self.review_undo != id {
            self.review_undo = id;
            self.evict();
        }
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
        if let Some(notes) = self.project.comments(id) {
            draft.sync_comments(notes);
        }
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
                        && self.review_undo != Some(**id)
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
    /// Selection and copying remain available in read-only previews.
    pub fn set_selection(&mut self, id: Id, selection: Selection) {
        if let Some(buffer) = self.buffers.get_mut(&id) {
            buffer.draft.select(selection);
        }
    }
    fn ensure_editable(&self, id: Id) -> Result<()> {
        if self.project.in_trash(id) {
            return Err(TreeError::InTrash.into());
        }
        Ok(())
    }
    pub fn daily_goal(&mut self, words: u32) {
        if self.project.progress().goal() != words {
            self.project.progress_mut().set_goal(words);
            self.touch(&[]);
            self.daily_goal_revision = self.revision;
        }
    }
    /// Independent of midnight and of moves into or out of the manuscript.
    pub fn session_net(&self) -> i64 {
        self.session_net
    }

    /// Selection-only changes never schedule a write or a full recount.
    pub fn edit(&mut self, id: Id, f: impl FnOnce(&mut Draft)) -> bool {
        self.edit_on(id, || jiff::Zoned::now().date(), f)
    }
    pub fn edit_on(
        &mut self,
        id: Id,
        day: impl FnOnce() -> lunita_domain::Day,
        f: impl FnOnce(&mut Draft),
    ) -> bool {
        if self.project.in_trash(id) {
            return false;
        }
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
        if let Some(ignored) = self.dismissed.get_mut(&id) {
            if draft.revision() != before + 1 {
                self.dismissed.remove(&id);
            } else if let Some(edit) = draft.last_splice() {
                Arc::make_mut(ignored).retain_mut(|issue| issue.follow(edit));
                if ignored.is_empty() {
                    self.dismissed.remove(&id);
                }
            }
        }
        let notes = draft.comments();
        // Every saved annotated body carries its current anchors, even for edits
        // after the last note. A legacy writer cannot supply these offsets.
        let changed_comments = self
            .project
            .comments(id)
            .is_some_and(|before| !notes.all().is_empty() || !notes.same_version(before))
            .then(|| notes.clone());
        let new_words = draft.body().words();
        if new_words != words {
            self.sections.take();
        }
        self.project
            .update_counts(id, draft.body().words(), draft.body().len())
            .expect("only project members are cached");
        self.touch(&[id]);
        self.bodies.insert(id, self.revision);
        if let Some(comments) = changed_comments {
            *self
                .project
                .comments_mut(id)
                .expect("a cached comment belongs to its document") = comments;
            self.comments.insert(id, self.revision);
        }
        if new_words != words && self.project.root(id) == Some(Id::MANUSCRIPT) {
            let delta = (new_words as i64).saturating_sub(words as i64);
            let today = day();
            self.session_net = self.session_net.saturating_add(delta);
            self.project.progress_mut().record(today, delta);
            self.day_revisions.insert(today, self.revision);
        }
        true
    }
    pub fn comment(&mut self, id: Id, range: std::ops::Range<usize>, text: &str) -> Result<u64> {
        let body = self.draft(id).ok_or(TreeError::Missing)?.body().clone();
        self.change_notes(id, |notes| notes.add(&body, range, text))
    }
    pub fn edit_comment(&mut self, id: Id, key: u64, text: &str) -> Result<()> {
        self.change_notes(id, |notes| notes.edit(key, text))
    }
    pub fn resolve_comment(&mut self, id: Id, key: u64, done: bool) -> Result<()> {
        self.change_notes(id, |notes| notes.resolve(key, done))
    }
    pub fn remove_comment(&mut self, id: Id, key: u64) -> Result<()> {
        self.change_notes(id, |notes| notes.remove(key))
    }
    pub fn attach_comment(
        &mut self,
        id: Id,
        key: u64,
        range: std::ops::Range<usize>,
    ) -> Result<u64> {
        let body = self.draft(id).ok_or(TreeError::Missing)?.body().clone();
        self.change_notes(id, |notes| notes.attach(key, &body, range))
    }
    fn change_notes<T>(
        &mut self,
        id: Id,
        f: impl FnOnce(
            &mut lunita_domain::Comments,
        ) -> std::result::Result<T, lunita_domain::CommentError>,
    ) -> Result<T> {
        self.ensure_editable(id)?;
        let notes = self.project.comments_mut(id)?;
        let result = f(notes)?;
        if let Some(buffer) = self.buffers.get_mut(&id) {
            buffer.draft.sync_comments(notes);
        }
        self.touch(&[]);
        self.comments.insert(id, self.revision);
        Ok(result)
    }
    pub fn metadata(&mut self, id: Id, f: impl FnOnce(&mut Details)) -> Result<()> {
        self.ensure_editable(id)?;
        let details = self.project.details_mut(id)?;
        let before = details.goal;
        f(details);
        if details.goal != before {
            self.sections.take();
        }
        self.touch(&[id]);
        Ok(())
    }
    /// Create the reference in the corresponding research folder if it exists.
    /// Projects with a custom structure keep that structure.
    pub fn create_profile(&mut self, category: lunita_domain::Category, title: &str) -> Result<Id> {
        let parent = self
            .project
            .node(Id::RESEARCH)
            .unwrap()
            .children
            .iter()
            .copied()
            .find(|id| {
                self.project
                    .node(*id)
                    .is_some_and(|n| n.is_folder() && n.title == category.label())
            })
            .unwrap_or(Id::RESEARCH);
        let id = self.add(parent, Kind::Text, title)?;
        self.classify(id, Some(category))?;
        Ok(id)
    }
    pub fn classify(&mut self, id: Id, category: Option<lunita_domain::Category>) -> Result<()> {
        if self.project.set_category(id, category)? {
            self.touch(&[]);
            self.profiles.insert(id, self.revision);
        }
        Ok(())
    }
    pub fn link_scene(&mut self, profile: Id, scene: Id, linked: bool) -> Result<()> {
        if self.project.link_scene(profile, scene, linked)? {
            self.touch(&[]);
            self.profiles.insert(profile, self.revision);
        }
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
        self.ensure_editable(id)?;
        self.project.rename(id, value)?;
        self.touch(&[id]);
        Ok(())
    }
    pub fn add(&mut self, parent: Id, kind: Kind, title: &str) -> Result<Id> {
        self.ensure_editable(parent)?;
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
        self.forget_removed(old.parent, removed)
    }
    pub fn empty_trash(&mut self) -> Result<Option<Load>> {
        let removed = self.project.empty_trash();
        if removed.is_empty() {
            return Ok(None);
        }
        self.forget_removed(Id::TRASH, removed)
    }
    fn forget_removed(&mut self, parent: Id, removed: Vec<Id>) -> Result<Option<Load>> {
        self.tree_changed(&[parent]);
        self.last_moves.clear();
        self.captures
            .retain(|(_, c)| self.project.node(c.item).is_some());
        for id in removed {
            self.buffers.remove(&id);
            self.bookmarks.remove(&id);
            self.pinned.remove(&id);
            self.dirty.remove(&id);
            self.profiles.remove(&id);
            self.comments.remove(&id);
            self.bodies.remove(&id);
            self.snapshot_counts.remove(&id);
            self.dismissed.remove(&id);
            if self.review_undo == Some(id) {
                self.review_undo = None;
            }
            self.removed.insert(id, self.revision);
        }
        if self.project.node(self.selected).is_none() {
            return self.select(Id::TRASH);
        }
        Ok(None)
    }

    /// Counts include nested folders and not-yet-committed snapshots, but
    /// never the protected root. No document bodies need to be loaded.
    pub fn purge_counts(&self, id: Id) -> PurgeCounts {
        if !self.project.in_trash(id) {
            return PurgeCounts::default();
        }
        let ids = self.project.subtree(id);
        let items = &ids[usize::from(id == Id::TRASH)..];
        let mut versions = items
            .iter()
            .map(|&key| self.snapshot_count(key))
            .sum::<usize>();
        let keys: BTreeSet<_> = items.iter().copied().collect();
        if !self.captures.is_empty() {
            versions += self
                .captures
                .iter()
                .filter(|(_, c)| keys.contains(&c.item))
                .count();
        }
        PurgeCounts {
            items: items.len(),
            snapshots: versions,
            comments: items
                .iter()
                .filter_map(|id| self.project.comments(*id))
                .map(|c| c.all().len())
                .sum(),
            links: self.project.affected_links(&keys),
        }
    }

    pub fn has_trash_document(&self) -> bool {
        let root = self.project.node(Id::TRASH).unwrap();
        root.characters != 0
            || !root.details.synopsis.is_empty()
            || !root.details.notes.is_empty()
            || !root.details.label.is_empty()
            || root.details.goal != 0
            || self.snapshot_count(Id::TRASH) != 0
    }

    /// Older projects could store prose on the system folder itself.
    /// Only an explicit recovery moves it, together with its original history.
    pub fn recover_trash_document(&mut self) -> Result<Id> {
        if !self.has_trash_document() {
            return Err(Failure::Message(
                "No hay texto anterior que recuperar.".into(),
            ));
        }
        let root = Id::TRASH;
        let body = self.draft(root).ok_or(TreeError::Missing)?.body().clone();
        let id = self
            .project
            .add(Id::RESEARCH, Kind::Text, "Texto recuperado de Papelera")?;
        let details = std::mem::take(self.project.details_mut(root)?);
        *self.project.details_mut(id)? = details;
        self.project.update_counts(id, body.words(), body.len())?;
        self.project.update_counts(root, 0, 0)?;
        self.tree_changed(&[root, Id::RESEARCH, id]);
        self.bodies.insert(root, self.revision);
        self.bodies.insert(id, self.revision);
        self.cache(root, Document::default());
        self.cache(id, body);
        if let Some(count) = self.snapshot_counts.remove(&root) {
            self.snapshot_counts.insert(id, count);
            self.recovered_trash = Some((self.revision, id));
        }
        Ok(id)
    }

    pub fn snapshot(&mut self, id: Id, name: &str) -> Result<()> {
        self.ensure_editable(id)?;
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
            comments: self
                .comments
                .keys()
                .filter_map(|&id| Some((id, self.project.comments(id)?.clone())))
                .collect(),
            daily_goal: (self.daily_goal_revision > self.durable)
                .then(|| self.project.progress().goal()),
            days: self
                .day_revisions
                .keys()
                .map(|&day| (day, self.project.progress().net(day)))
                .collect(),
            profiles: self
                .profiles
                .keys()
                .map(|&id| (id, self.project.profile(id).cloned()))
                .collect(),
            vocabulary: (self.vocabulary_revision > self.durable)
                .then(|| self.project.vocabulary().clone()),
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
            recovered_trash: self.recovered_trash.map(|(_, id)| id),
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
        self.profiles.retain(|_, rev| *rev > revision);
        self.comments.retain(|_, rev| *rev > revision);
        self.day_revisions.retain(|_, rev| *rev > revision);
        self.bodies.retain(|_, rev| *rev > revision);
        self.removed.retain(|_, rev| *rev > revision);
        if self.recovered_trash.is_some_and(|(rev, _)| rev <= revision) {
            self.recovered_trash = None;
        }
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
