use lunita_application::{
    Bookmark, Header, Library, Opened, Preferences, Result, Typeface, WriteBatch,
};
use lunita_domain::{Document, Id, Project, Selection, Template};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use super::{disk, import, sample, sqlite};

#[derive(Debug)]
pub struct LocalLibrary {
    config: PathBuf,
    data: PathBuf,
    documents: PathBuf,
}

impl LocalLibrary {
    pub fn new(config: PathBuf, data: PathBuf, documents: PathBuf) -> Self {
        Self {
            config,
            data,
            documents,
        }
    }

    pub fn discover() -> Self {
        super::paths::discover()
    }
}

pub(crate) fn initial(
    mut p: Project,
    active: Id,
    mut content: std::collections::BTreeMap<Id, Document>,
) -> Result<WriteBatch> {
    let ids = p.nodes().map(|n| n.id).collect::<Vec<_>>();
    let mut bodies = Vec::new();
    for id in ids {
        let doc = content.remove(&id).unwrap_or_default();
        p.update_counts(id, doc.words(), doc.len())?;
        bodies.push((id, doc));
    }
    Ok(WriteBatch {
        header: Header::new(&p, active),
        revision: 0,
        nodes: p.nodes().cloned().collect(),
        bodies,
        removed: vec![],
        recovered_trash: None,
        vocabulary: None,
        days: p.progress().days().collect(),
        comments: p
            .nodes()
            .filter_map(|n| Some((n.id, p.comments(n.id)?.clone())))
            .collect(),
        daily_goal: (p.progress().goal() != 0).then(|| p.progress().goal()),
        profiles: p
            .profiles()
            .map(|(id, profile)| (id, Some(profile.clone())))
            .collect(),
        captures: vec![],
    })
}

#[derive(Serialize, Deserialize)]
struct Place {
    path: PathBuf,
    title: String,
    words: usize,
    goal: u32,
    active: u64,
    selection: [usize; 2],
    expanded: Vec<u64>,
}

#[derive(Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    places: Vec<Place>,
    #[serde(default)]
    shortcuts: std::collections::BTreeMap<String, String>,
    recent: Vec<PathBuf>,
    dark: bool,
    reduced_motion: bool,
    font: String,
    size: u8,
    spacing: f32,
    typewriter: bool,
    #[serde(default)]
    spelling: Option<bool>,
    #[serde(default)]
    autocorrect: bool,
    #[serde(default)]
    backups: Option<bool>,
    #[serde(default)]
    view_bar: Option<bool>,
    binder: bool,
    inspector: bool,
    left_width: f32,
    right_width: f32,
    scale: f32,
}

impl Library for LocalLibrary {
    fn print_fonts(&self) -> Vec<String> {
        use pangocairo::pango::prelude::{FontFamilyExt, FontMapExt};
        let mut fonts = pangocairo::FontMap::default()
            .list_families()
            .iter()
            .map(|f| f.name().to_string())
            .collect::<Vec<_>>();
        fonts.sort();
        fonts.dedup();
        fonts
    }
    fn page_sample(
        &self,
        pages: &lunita_application::Pages,
        title: &str,
        author: &str,
    ) -> Result<Vec<u8>> {
        super::output::pdf::sample(pages, title, author)
    }
    fn load_picture(&self, path: &Path) -> Result<lunita_domain::Illustration> {
        super::pictures::load(path)
    }
    fn load_cover(&self, path: &Path) -> Result<std::sync::Arc<[u8]>> {
        super::design::load_cover(path)
    }
    fn default_dir(&self) -> PathBuf {
        self.documents.clone()
    }
    fn backup_dir(&self) -> PathBuf {
        self.data.join("copias")
    }
    fn backups(&self, source: Option<&Path>) -> Result<lunita_application::Catalog> {
        super::backups::list(&self.backup_dir(), source)
    }
    fn recover(&self, key: &str, destination: &Path) -> Result<()> {
        super::backups::recover(&self.backup_dir(), key, destination)
    }
    fn delete_backup(&self, key: &str) -> Result<()> {
        super::backups::remove(&self.backup_dir(), key)
    }
    fn modified(&self, path: &Path) -> Option<std::time::SystemTime> {
        let metadata = fs::metadata(path).ok()?;
        metadata
            .is_file()
            .then(|| metadata.modified().ok())
            .flatten()
    }
    fn preferences(&self) -> Result<Preferences> {
        let mut value = Preferences::default();
        let file = self.config.join("preferencias.json");
        if file.try_exists().map_err(disk)? {
            let settings: Settings =
                serde_json::from_slice(&fs::read(file).map_err(disk)?).map_err(disk)?;
            value.shortcuts = std::sync::Arc::new(settings.shortcuts);
            value.recent = settings.recent;
            value.recent.truncate(8);
            value.bookmarks = std::sync::Arc::new(
                settings
                    .places
                    .into_iter()
                    .filter(|place| value.recent.contains(&place.path))
                    .take(8)
                    .map(|p| Bookmark {
                        path: p.path,
                        title: p.title,
                        words: p.words,
                        goal: p.goal,
                        active: Id::new(p.active),
                        selection: Selection {
                            anchor: p.selection[0],
                            head: p.selection[1],
                        },
                        expanded: p.expanded.into_iter().map(Id::new).collect(),
                    })
                    .collect(),
            );
            value.dark = settings.dark;
            value.reduced_motion = settings.reduced_motion;
            value.typeface = match settings.font.as_str() {
                "sans" => Typeface::Sans,
                "mono" => Typeface::Mono,
                _ => Typeface::Serif,
            };
            value.font_size = settings.size.clamp(12, 38);
            value.line_spacing = settings.spacing.clamp(1.2, 2.2);
            value.typewriter = settings.typewriter;
            value.spelling = settings.spelling.unwrap_or(value.spelling);
            value.autocorrect = settings.autocorrect;
            value.backups = settings.backups.unwrap_or(value.backups);
            value.view_bar = settings.view_bar.unwrap_or(value.view_bar);
            value.binder = settings.binder;
            value.inspector = settings.inspector;
            value.left_width = settings.left_width.clamp(13., 24.);
            value.right_width = settings.right_width.clamp(15., 26.);
            value.scale = settings.scale.clamp(0.85, 2.);
        }
        Ok(value)
    }
    fn save_preferences(&self, p: &Preferences) -> Result<()> {
        let settings = Settings {
            shortcuts: (*p.shortcuts).clone(),
            recent: p.recent.clone(),
            places: p
                .bookmarks
                .iter()
                .map(|b| Place {
                    path: b.path.clone(),
                    title: b.title.clone(),
                    words: b.words,
                    goal: b.goal,
                    active: b.active.get(),
                    selection: [b.selection.anchor, b.selection.head],
                    expanded: b.expanded.iter().map(|id| id.get()).collect(),
                })
                .collect(),
            dark: p.dark,
            reduced_motion: p.reduced_motion,
            font: match p.typeface {
                Typeface::Serif => "serif",
                Typeface::Sans => "sans",
                Typeface::Mono => "mono",
            }
            .into(),
            size: p.font_size,
            spacing: p.line_spacing,
            typewriter: p.typewriter,
            spelling: Some(p.spelling),
            autocorrect: p.autocorrect,
            backups: Some(p.backups),
            view_bar: Some(p.view_bar),
            binder: p.binder,
            inspector: p.inspector,
            left_width: p.left_width,
            right_width: p.right_width,
            scale: p.scale,
        };
        fs::create_dir_all(&self.config).map_err(disk)?;
        let mut temp = tempfile::NamedTempFile::new_in(&self.config).map_err(disk)?;
        temp.write_all(&serde_json::to_vec_pretty(&settings).map_err(disk)?)
            .map_err(disk)?;
        temp.as_file().sync_all().map_err(disk)?;
        temp.persist(self.config.join("preferencias.json"))
            .map_err(disk)?;
        Ok(())
    }

    fn create_from(&self, path: &Path, title: &str, template: Template) -> Result<Opened> {
        let (p, id) = template.start(title)?;
        sqlite::create(path, &initial(p, id, Default::default())?)?;
        self.open(path)
    }
    fn open(&self, path: &Path) -> Result<Opened> {
        sqlite::open(path, self.backup_dir())
    }
    fn example(&self) -> Result<Opened> {
        fs::create_dir_all(&self.data).map_err(disk)?;
        let path = self.data.join("La última marea.lun");
        if !path.try_exists().map_err(disk)? {
            sqlite::create(&path, &sample::story()?)?;
        }
        self.open(&path)
    }
    fn import(&self, source: &Path, destination: &Path) -> Result<Opened> {
        let report = if source
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("docx"))
        {
            Some(super::docx::import(source, destination)?)
        } else if super::scrivener::accepts(source) {
            Some(super::scrivener::import(source, destination)?)
        } else {
            let batch = import::read(source)?;
            sqlite::create(destination, &batch)?;
            None
        };
        let mut project = self.open(destination)?;
        project.import_report = report;
        Ok(project)
    }
}
