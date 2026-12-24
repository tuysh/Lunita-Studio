use crate::{Backup, BackupKind, Catalog};
use lunita_domain::{Document, Id, Node, Project, Query, Selection, TreeError};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Debug, thiserror::Error)]
pub enum Failure {
    #[error("{0}")]
    Comment(#[from] lunita_domain::CommentError),
    #[error("{0}")]
    Word(#[from] lunita_domain::WordError),
    #[error("{0}")]
    Tree(#[from] TreeError),
    #[error("{0}")]
    Message(String),
    #[error("El proyecto está abierto en otra ventana.")]
    Locked,
    #[error("Ese archivo ya existe. Elige otro nombre para conservar el original.")]
    Exists,
    #[error("Este archivo requiere una versión más reciente de Lunita Studio.")]
    Future,
    #[error("Este archivo no es un proyecto de Lunita Studio.")]
    Foreign,
    #[error("El proyecto está dañado o incompleto.")]
    Corrupt,
    #[error("El almacenamiento dejó de responder. Conserva esta ventana abierta.")]
    Disconnected,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Typeface {
    #[default]
    Serif,
    Sans,
    Mono,
}

/// Per-device place in a manuscript. Never put a body, note or synopsis in this index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bookmark {
    pub path: PathBuf,
    pub title: String,
    pub words: usize,
    pub goal: u32,
    pub active: Id,
    pub selection: Selection,
    pub expanded: Vec<Id>,
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Preferences {
    pub bookmarks: Arc<Vec<Bookmark>>,
    pub shortcuts: Arc<std::collections::BTreeMap<String, String>>,
    pub recent: Vec<PathBuf>,
    pub dark: bool,
    pub reduced_motion: bool,
    pub typeface: Typeface,
    pub font_size: u8,
    pub line_spacing: f32,
    pub typewriter: bool,
    pub spelling: bool,
    pub autocorrect: bool,
    pub backups: bool,
    pub view_bar: bool,
    pub binder: bool,
    pub inspector: bool,
    pub left_width: f32,
    pub right_width: f32,
    pub scale: f32,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            recent: Vec::new(),
            bookmarks: Arc::default(),
            shortcuts: Arc::default(),
            dark: false,
            reduced_motion: false,
            typeface: Typeface::Serif,
            font_size: 23,
            line_spacing: 1.5,
            typewriter: false,
            spelling: true,
            autocorrect: false,
            backups: true,
            view_bar: true,
            binder: true,
            inspector: false,
            left_width: 17.,
            right_width: 17.5,
            scale: 1.,
        }
    }
}

impl Preferences {
    pub fn bookmark(&self, path: &Path) -> Option<&Bookmark> {
        self.bookmarks.iter().find(|b| b.path == path)
    }
    pub fn forget(&mut self, path: &Path) {
        self.recent.retain(|p| p != path);
        Arc::make_mut(&mut self.bookmarks).retain(|b| b.path != path);
    }
    pub fn update_bookmark(&mut self, bookmark: Bookmark) {
        self.forget(&bookmark.path);
        self.remember(bookmark.path.clone());
        Arc::make_mut(&mut self.bookmarks).push(bookmark);
    }
    pub fn remember(&mut self, path: PathBuf) {
        self.recent.retain(|p| *p != path);
        self.recent.insert(0, path);
        self.recent.truncate(8);
        Arc::make_mut(&mut self.bookmarks).retain(|b| self.recent.contains(&b.path));
    }
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub id: u64,
    pub name: String,
    pub words: usize,
    pub created: i64,
}

#[derive(Debug, Clone)]
pub struct Capture {
    pub item: Id,
    pub name: String,
    pub body: Document,
}

#[derive(Clone, Debug)]
pub struct Header {
    pub title: String,
    pub goal: u32,
    pub next_id: u64,
    pub active: Id,
}

impl Header {
    pub fn new(project: &Project, active: Id) -> Self {
        Self {
            title: project.title().to_owned(),
            goal: project.goal(),
            next_id: project.next_id(),
            active,
        }
    }
}

/// One indivisible save, immutable while the author continues to type.
#[derive(Clone, Debug)]
pub struct WriteBatch {
    pub revision: u64,
    pub header: Header,
    pub nodes: Vec<Node>,
    pub bodies: Vec<(Id, Document)>,
    pub removed: Vec<Id>,
    /// Reassign pre-existing versions without reading or rewriting their dates.
    pub recovered_trash: Option<Id>,
    /// None leaves any existing dictionary alone, including on save-as.
    pub vocabulary: Option<lunita_domain::Vocabulary>,
    /// Only changed research profiles. None detaches the profile, keeping the document.
    pub profiles: Vec<(Id, Option<lunita_domain::Profile>)>,
    pub comments: Vec<(Id, lunita_domain::Comments)>,
    /// Absolute values make retries and save-as independent of the last commit.
    pub daily_goal: Option<u32>,
    pub days: Vec<(lunita_domain::Day, i64)>,
    pub captures: Vec<Capture>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    Plain,
    Markdown,
    Html,
    Docx,
    Epub,
    Pdf,
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub id: Id,
    pub preview: String,
    pub offset: Option<usize>,
    pub length: usize,
    /// Byte offsets in the preview, whose context can differ from the source.
    pub highlight: Option<std::ops::Range<usize>>,
}

/// Offline language adapter. Only the conservative, bounded automatic
/// replacements are consulted on the typing path. Other methods run off UI.
pub trait Speller: Send + Sync + 'static {
    fn accepts(&self, word: &str) -> bool;
    fn suggestions(&self, word: &str) -> Vec<String>;
    fn automatic(&self, word: &str) -> Option<String>;
}

pub type SharedSpeller = Arc<dyn Speller>;

/// A single open project. Implementations run on a dedicated serial worker.
pub trait Repository: Send + 'static {
    fn load(&self, id: Id) -> Result<Document>;
    fn save(&mut self, batch: &WriteBatch) -> Result<()>;
    fn copy(&self, destination: &Path, pending: &WriteBatch) -> Result<()>;
    /// Single-writer queue guarantees the archive contains a committed revision.
    fn backup(&self, kind: BackupKind) -> Result<Backup>;
    fn versions(&self, id: Id) -> Result<Vec<Snapshot>>;
    fn version(&self, id: Id, version: u64) -> Result<Document>;
    fn export(&self, destination: &Path, format: Output) -> Result<()> {
        self.publish(destination, &crate::Edition::new(format))
    }
    fn save_design(&mut self, design: &crate::BookDesign) -> Result<()>;
    fn publish(&self, destination: &Path, edition: &crate::Edition) -> Result<()>;
    fn search(&self, query: &str) -> Result<Vec<Hit>> {
        self.search_with(query, None)
    }
    fn search_with(&self, query: &str, pending: Option<&WriteBatch>) -> Result<Vec<Hit>> {
        self.search_query(&Query::literal(query.trim()), pending)
    }
    fn search_query(&self, query: &Query, pending: Option<&WriteBatch>) -> Result<Vec<Hit>>;
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ImportOrigin {
    #[default]
    Scrivener,
    Docx,
}

/// Ephemeral conversion result. It is never serialized into a manuscript.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ImportReport {
    pub origin: ImportOrigin,
    pub nonempty: usize,
    pub empty: usize,
    pub external_resources: usize,
}

pub struct Opened {
    pub design: crate::BookDesign,
    pub import_report: Option<ImportReport>,
    pub path: PathBuf,
    pub project: Project,
    /// Sparse metadata for the history badges, without loading past text.
    pub snapshot_counts: BTreeMap<Id, usize>,
    pub active: Id,
    pub body: Document,
    pub repository: Box<dyn Repository>,
}

/// Application-wide output port for projects and local preferences.
pub trait Library: Send + Sync + 'static {
    fn print_fonts(&self) -> Vec<String>;
    fn page_sample(&self, pages: &crate::Pages, title: &str, author: &str) -> Result<Vec<u8>>;
    fn load_picture(&self, path: &Path) -> Result<lunita_domain::Illustration>;
    fn load_cover(&self, path: &Path) -> Result<Arc<[u8]>>;
    fn preferences(&self) -> Result<Preferences>;
    fn save_preferences(&self, value: &Preferences) -> Result<()>;
    fn default_dir(&self) -> PathBuf;
    fn backup_dir(&self) -> PathBuf;
    fn backups(&self, source: Option<&Path>) -> Result<Catalog>;
    fn recover(&self, key: &str, destination: &Path) -> Result<()>;
    fn delete_backup(&self, key: &str) -> Result<()>;
    /// Optional metadata for the welcome screen. Never open or lock a story here.
    fn modified(&self, path: &Path) -> Option<std::time::SystemTime>;
    fn open(&self, path: &Path) -> Result<Opened>;
    fn create(&self, path: &Path, title: &str) -> Result<Opened> {
        self.create_from(path, title, lunita_domain::Template::Blank)
    }
    fn create_from(
        &self,
        path: &Path,
        title: &str,
        template: lunita_domain::Template,
    ) -> Result<Opened>;
    fn example(&self) -> Result<Opened>;
    fn import(&self, source: &Path, destination: &Path) -> Result<Opened>;
}

pub type SharedLibrary = Arc<dyn Library>;

type Request = Box<dyn FnOnce(&mut dyn Repository) + Send>;

/// Each file has one owner. There is no database lock on the UI thread and
/// requests for that file execute in order, including snapshots and exports.
#[derive(Clone)]
pub struct Worker(async_channel::Sender<Request>);

impl Worker {
    /// Drive this future on a background executor. A single consumer owns
    /// the repository and releases it when the last sender goes away.
    pub fn queue(
        mut repository: Box<dyn Repository>,
    ) -> (Self, impl Future<Output = ()> + Send + 'static) {
        let (send, recv) = async_channel::bounded::<Request>(8);
        let work = async move {
            while let Ok(task) = recv.recv().await {
                task(repository.as_mut());
            }
        };
        (Self(send), work)
    }

    pub async fn run<T: Send + 'static>(
        &self,
        task: impl FnOnce(&mut dyn Repository) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (reply, rx) = async_channel::bounded(1);
        self.0
            .send(Box::new(move |repo| {
                if !reply.is_closed() {
                    let result = task(repo);
                    let _ = reply.try_send(result);
                }
            }))
            .await
            .map_err(|_| Failure::Disconnected)?;
        rx.recv().await.map_err(|_| Failure::Disconnected)?
    }
}
