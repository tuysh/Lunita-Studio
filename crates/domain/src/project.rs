//! The order lives in the tree, never in a presentation-specific row number.
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

/// Stable within a project. The high-water mark survives deletions.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Id(u64);

impl Id {
    pub const MANUSCRIPT: Self = Self(1);
    pub const RESEARCH: Self = Self(2);
    pub const TRASH: Self = Self(3);
    pub const ROOTS: [Self; 3] = [Self::MANUSCRIPT, Self::RESEARCH, Self::TRASH];
    pub fn new(value: u64) -> Self {
        Self(value)
    }
    pub fn get(self) -> u64 {
        self.0
    }
    pub fn is_root(self) -> bool {
        Self::ROOTS.contains(&self)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Idea,
    Draft,
    Review,
    Finished,
}

impl Status {
    pub const ALL: [Self; 4] = [Self::Idea, Self::Draft, Self::Review, Self::Finished];
    pub fn label(self) -> &'static str {
        match self {
            Self::Idea => "Idea",
            Self::Draft => "Borrador",
            Self::Review => "En revisión",
            Self::Finished => "Finalizado",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Details {
    pub synopsis: String,
    pub notes: String,
    pub label: String,
    pub status: Status,
    pub goal: u32,
    pub compile: bool,
}

impl Default for Details {
    fn default() -> Self {
        Self {
            synopsis: String::new(),
            notes: String::new(),
            label: String::new(),
            status: Status::default(),
            goal: 0,
            compile: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Folder,
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    pub parent: Id,
    /// Position after removing the source node.
    pub index: usize,
}

impl Location {
    pub fn end(parent: Id) -> Self {
        Self {
            parent,
            index: usize::MAX,
        }
    }
}

/// A record for the repository port. Only Project can mutate a live tree.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Node {
    pub id: Id,
    pub parent: Option<Id>,
    pub children: Vec<Id>,
    pub kind: Kind,
    pub title: String,
    pub details: Details,
    pub words: usize,
    pub characters: usize,
    pub original: Option<Location>,
}

impl Node {
    pub fn new(id: Id, parent: Option<Id>, kind: Kind, title: impl Into<String>) -> Self {
        Self {
            id,
            parent,
            kind,
            title: title.into(),
            children: Vec::new(),
            details: Details::default(),
            original: None,
            words: 0,
            characters: 0,
        }
    }
    pub fn is_folder(&self) -> bool {
        self.kind == Kind::Folder
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum TreeError {
    #[error("El título no puede estar vacío.")]
    EmptyTitle,
    #[error("No se encontró el documento.")]
    Missing,
    #[error("Las carpetas del sistema están protegidas.")]
    Root,
    #[error("El destino tiene que ser una carpeta.")]
    NotFolder,
    #[error("No se puede mover una carpeta dentro de sí misma.")]
    Cycle,
    #[error("La estructura del proyecto no es válida.")]
    Invalid,
    #[error("Hay demasiados niveles de carpetas.")]
    Depth,
    #[error("Primero mueve el elemento a la papelera.")]
    NotInTrash,
    #[error("Restaura el elemento para poder editarlo.")]
    InTrash,
    #[error("Elige un documento de Investigación y una escena del manuscrito.")]
    Reference,
    #[error("Quita primero los perfiles del Atlas para mover su texto privado al manuscrito.")]
    PrivateProfile,
}

/// Aggregate metadata for a section, independent of any view's expansion state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SectionTotals {
    pub words: usize,
    pub goal: usize,
    pub scenes: usize,
    /// Only prose and scenes below an actual goal count toward its progress.
    pub covered_words: usize,
    pub covered_scenes: usize,
}

impl SectionTotals {
    pub fn is_partial(self) -> bool {
        self.goal > 0 && (self.covered_scenes < self.scenes || self.covered_words < self.words)
    }
}

#[derive(Clone, Debug)]
pub struct Project {
    title: String,
    goal: u32,
    next: u64,
    nodes: BTreeMap<Id, Node>,
    manuscript_words: usize,
    vocabulary: crate::Vocabulary,
    pub(crate) atlas: crate::atlas::Atlas,
    progress: crate::Progress,
    comments: BTreeMap<Id, crate::Comments>,
}

const MAX_DEPTH: usize = 64;
type Result<T> = std::result::Result<T, TreeError>;

fn name(value: &str) -> Result<String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(TreeError::EmptyTitle);
    }
    Ok(value.replace(['\n', '\r'], " "))
}

impl Project {
    pub fn new(title: &str) -> Result<Self> {
        let nodes = Id::ROOTS
            .into_iter()
            .zip(["Manuscrito", "Investigación", "Papelera"])
            .map(|(id, title)| Node::new(id, None, Kind::Folder, title));
        Self::rebuild(title, 0, 4, nodes)
    }

    /// Validate all edges before making the project available to the editor.
    pub fn rebuild(
        title: &str,
        goal: u32,
        next: u64,
        records: impl IntoIterator<Item = Node>,
    ) -> Result<Self> {
        let mut nodes = BTreeMap::new();
        for node in records {
            if node.id.0 == 0
                || node.id.0 >= next
                || node.title.trim().is_empty()
                || (!node.is_folder() && !node.children.is_empty())
                || node.words > node.characters
                || nodes.insert(node.id, node).is_some()
            {
                return Err(TreeError::Invalid);
            }
        }
        if next > i64::MAX as u64 {
            return Err(TreeError::Invalid);
        }
        let mut seen = BTreeSet::new();
        let mut stack = Id::ROOTS.map(|id| (id, None, 0)).to_vec();
        let mut characters = 0usize;
        while let Some((id, parent, depth)) = stack.pop() {
            if depth > MAX_DEPTH {
                return Err(TreeError::Depth);
            }
            let node = nodes.get(&id).ok_or(TreeError::Invalid)?;
            if node.parent != parent || (id.is_root() && !node.is_folder()) || !seen.insert(id) {
                return Err(TreeError::Invalid);
            }
            characters = characters
                .checked_add(node.characters)
                .ok_or(TreeError::Invalid)?;
            stack.extend(
                node.children
                    .iter()
                    .map(|child| (*child, Some(id), depth + 1)),
            );
        }
        if seen.len() != nodes.len() {
            return Err(TreeError::Invalid);
        }
        let mut project = Self {
            title: name(title)?,
            goal,
            next,
            nodes,
            manuscript_words: 0,
            vocabulary: crate::Vocabulary::default(),
            atlas: crate::atlas::Atlas::default(),
            progress: crate::Progress::default(),
            comments: BTreeMap::new(),
        };
        project.recount();
        Ok(project)
    }
    pub fn comments(&self, id: Id) -> Option<&crate::Comments> {
        self.comments.get(&id)
    }
    pub fn comments_mut(&mut self, id: Id) -> Result<&mut crate::Comments> {
        if self.node(id).is_none() {
            return Err(TreeError::Missing);
        }
        Ok(self.comments.entry(id).or_default())
    }
    pub fn progress(&self) -> &crate::Progress {
        &self.progress
    }
    pub fn progress_mut(&mut self) -> &mut crate::Progress {
        &mut self.progress
    }
    pub fn vocabulary(&self) -> &crate::Vocabulary {
        &self.vocabulary
    }
    pub fn vocabulary_mut(&mut self) -> &mut crate::Vocabulary {
        &mut self.vocabulary
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn goal(&self) -> u32 {
        self.goal
    }
    pub fn set_goal(&mut self, goal: u32) {
        self.goal = goal;
    }
    pub fn set_title(&mut self, title: &str) -> Result<()> {
        self.title = name(title)?;
        Ok(())
    }
    pub fn next_id(&self) -> u64 {
        self.next
    }
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }
    pub fn node(&self, id: Id) -> Option<&Node> {
        self.nodes.get(&id)
    }
    pub fn words(&self) -> usize {
        self.manuscript_words
    }
    pub fn details_mut(&mut self, id: Id) -> Result<&mut Details> {
        Ok(&mut self.nodes.get_mut(&id).ok_or(TreeError::Missing)?.details)
    }
    pub fn rename(&mut self, id: Id, value: &str) -> Result<()> {
        if id.is_root() {
            return Err(TreeError::Root);
        }
        self.nodes.get_mut(&id).ok_or(TreeError::Missing)?.title = name(value)?;
        Ok(())
    }
    pub fn update_counts(&mut self, id: Id, words: usize, characters: usize) -> Result<()> {
        let counted = self.root(id) == Some(Id::MANUSCRIPT);
        let node = self.nodes.get_mut(&id).ok_or(TreeError::Missing)?;
        if words > characters {
            return Err(TreeError::Invalid);
        }
        if counted {
            self.manuscript_words = (self.manuscript_words - node.words)
                .checked_add(words)
                .ok_or(TreeError::Invalid)?;
        }
        node.words = words;
        node.characters = characters;
        Ok(())
    }
    pub fn root(&self, mut id: Id) -> Option<Id> {
        while let Some(parent) = self.node(id)?.parent {
            id = parent;
        }
        Some(id)
    }
    pub fn in_trash(&self, id: Id) -> bool {
        self.root(id) == Some(Id::TRASH)
    }
    pub fn ancestors(&self, id: Id) -> Vec<Id> {
        let mut ancestors = Vec::new();
        let mut at = id;
        while let Some(parent) = self.node(at).and_then(|n| n.parent) {
            ancestors.push(parent);
            at = parent;
        }
        ancestors
    }
    pub fn location(&self, id: Id) -> Option<Location> {
        let parent = self.node(id)?.parent?;
        let index = self.node(parent)?.children.iter().position(|i| *i == id)?;
        Some(Location { parent, index })
    }

    /// Read in manuscript order without allocating a list of the entire book.
    /// Empty structural folders are skipped. Text in a folder precedes its children.
    pub fn text_neighbors(&self, id: Id, forward: bool) -> impl Iterator<Item = Id> + '_ {
        std::iter::successors(self.node(id), move |n| {
            if forward {
                if let Some(first) = n.children.first() {
                    return self.node(*first);
                }
                let mut at = n.id;
                while let Some(place) = self.location(at) {
                    let parent = self.node(place.parent)?;
                    if let Some(next) = parent.children.get(place.index + 1) {
                        return self.node(*next);
                    }
                    at = place.parent;
                }
                None
            } else {
                let place = self.location(n.id)?;
                let parent = self.node(place.parent)?;
                if place.index == 0 {
                    return Some(parent);
                }
                let mut prev = self.node(parent.children[place.index - 1])?;
                while let Some(last) = prev.children.last() {
                    prev = self.node(*last)?;
                }
                Some(prev)
            }
        })
        .skip(1)
        .filter(|node| !node.is_folder() || node.characters != 0)
        .map(|node| node.id)
    }

    /// Preorder traversal; the caller controls expansion with a predicate.
    pub fn rows(&self, root: Id, expanded: impl Fn(Id) -> bool) -> Vec<(Id, usize)> {
        let mut result = Vec::new();
        let mut stack = vec![(root, 0)];
        while let Some((id, depth)) = stack.pop() {
            if let Some(node) = self.node(id) {
                result.push((id, depth));
                if expanded(id) {
                    stack.extend(node.children.iter().rev().map(|i| (*i, depth + 1)));
                }
            }
        }
        result
    }
    pub fn subtree(&self, root: Id) -> Vec<Id> {
        self.rows(root, |_| true)
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }
    /// One postorder pass. A folder may have its own prose and its own
    /// target. That target replaces the sum of child targets at this level.
    /// The tree depth is bounded by MAX_DEPTH on creation, moves and open.
    pub fn section_totals(&self) -> BTreeMap<Id, SectionTotals> {
        fn visit(p: &Project, id: Id, sections: &mut BTreeMap<Id, SectionTotals>) -> SectionTotals {
            let n = &p.nodes[&id];
            let own = if id == Id::MANUSCRIPT && p.goal != 0 {
                p.goal
            } else {
                n.details.goal
            };
            let mut total = SectionTotals {
                words: n.words,
                goal: own as usize,
                scenes: usize::from(!n.is_folder()),
                ..SectionTotals::default()
            };
            for &child in &n.children {
                let sub = visit(p, child, sections);
                total.words = total.words.saturating_add(sub.words);
                total.scenes += sub.scenes;
                if own == 0 {
                    total.goal = total.goal.saturating_add(sub.goal);
                    total.covered_words = total.covered_words.saturating_add(sub.covered_words);
                    total.covered_scenes += sub.covered_scenes;
                }
            }
            if own != 0 {
                total.covered_words = total.words;
                total.covered_scenes = total.scenes;
            }
            if n.is_folder() {
                sections.insert(id, total);
            }
            total
        }

        let mut sections = BTreeMap::new();
        for root in Id::ROOTS {
            visit(self, root, &mut sections);
        }
        sections
    }
    fn recount(&mut self) {
        self.manuscript_words = self
            .subtree(Id::MANUSCRIPT)
            .iter()
            .map(|id| self.nodes[id].words)
            .sum();
    }
    pub fn add(&mut self, parent: Id, kind: Kind, title: &str) -> Result<Id> {
        if self.ancestors(parent).len() >= MAX_DEPTH {
            return Err(TreeError::Depth);
        }
        if self.next >= i64::MAX as u64 {
            return Err(TreeError::Invalid);
        }
        let owner = self.nodes.get_mut(&parent).ok_or(TreeError::Missing)?;
        if !owner.is_folder() {
            return Err(TreeError::NotFolder);
        }
        let id = Id(self.next);
        let new = Node::new(id, Some(parent), kind, name(title)?);
        self.next += 1;
        owner.children.push(id);
        self.nodes.insert(id, new);
        Ok(id)
    }
    /// Validates the destination first so a failed move never detaches the source.
    pub fn relocate(&mut self, id: Id, dest: Location) -> Result<Location> {
        if id.is_root() {
            return Err(TreeError::Root);
        }
        let before = self.location(id).ok_or(TreeError::Missing)?;
        if !self
            .node(dest.parent)
            .ok_or(TreeError::Missing)?
            .is_folder()
        {
            return Err(TreeError::NotFolder);
        }
        let parents = self.ancestors(dest.parent);
        if dest.parent == id || parents.contains(&id) {
            return Err(TreeError::Cycle);
        }
        let subtree = self.rows(id, |_| true);
        if subtree
            .iter()
            .any(|(_, d)| d + 1 + parents.len() > MAX_DEPTH)
        {
            return Err(TreeError::Depth);
        }
        let was = self.root(id);
        let now = self.root(dest.parent);
        if was != now
            && now == Some(Id::MANUSCRIPT)
            && subtree.iter().any(|(item, _)| self.atlas.contains(*item))
        {
            return Err(TreeError::PrivateProfile);
        }
        self.nodes
            .get_mut(&before.parent)
            .unwrap()
            .children
            .remove(before.index);
        let children = &mut self.nodes.get_mut(&dest.parent).unwrap().children;
        children.insert(dest.index.min(children.len()), id);
        let moved = self.nodes.get_mut(&id).unwrap();
        moved.parent = Some(dest.parent);
        if now == Some(Id::TRASH) {
            if was != now {
                moved.original = Some(before);
            }
        } else {
            moved.original = None;
        }
        if now != was {
            self.recount();
        }
        Ok(before)
    }
    /// The preview and the restore operation must agree on the destination.
    /// A child of a discarded folder can be rescued on its own.
    pub fn restore_location(&self, id: Id) -> Result<Location> {
        if id.is_root() {
            return Err(TreeError::Root);
        }
        if !self.in_trash(id) {
            return Err(TreeError::NotInTrash);
        }
        let private = self.subtree(id).iter().any(|i| self.atlas.contains(*i));
        let mut at = id;
        while at != Id::TRASH {
            let node = &self.nodes[&at];
            if let Some(loc) = node.original
                && self
                    .root(loc.parent)
                    .is_some_and(|root| root != Id::TRASH && (!private || root == Id::RESEARCH))
            {
                return Ok(loc);
            }
            at = node.parent.ok_or(TreeError::Missing)?;
        }
        Ok(Location::end(if private {
            Id::RESEARCH
        } else {
            Id::MANUSCRIPT
        }))
    }
    pub fn restore(&mut self, id: Id) -> Result<Location> {
        self.relocate(id, self.restore_location(id)?)
    }
    pub fn purge(&mut self, id: Id) -> Result<Vec<Id>> {
        if id.is_root() {
            return Err(TreeError::Root);
        }
        if !self.in_trash(id) {
            return Err(TreeError::NotInTrash);
        }
        let location = self.location(id).ok_or(TreeError::Missing)?;
        let removed = self.subtree(id);
        self.nodes
            .get_mut(&location.parent)
            .unwrap()
            .children
            .remove(location.index);
        self.atlas.purge(&removed);
        for id in &removed {
            self.comments.remove(id);
            self.nodes.remove(id);
        }
        Ok(removed)
    }
    /// Detach all descendants together. The system folder and any prose
    /// written directly on it by older versions must survive this operation.
    pub fn empty_trash(&mut self) -> Vec<Id> {
        let removed: Vec<_> = self.subtree(Id::TRASH).into_iter().skip(1).collect();
        self.nodes.get_mut(&Id::TRASH).unwrap().children.clear();
        self.atlas.purge(&removed);
        for id in &removed {
            self.comments.remove(id);
            self.nodes.remove(id);
        }
        removed
    }
}
