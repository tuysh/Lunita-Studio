mod atlas;
mod comments;
mod illustrations;
mod progress;
use super::{design, disk, output, paths, thumbnails, wire};
use lunita_application::{
    Edition, Failure, Header, Hit, Opened, Repository, Result, Snapshot, WriteBatch,
};
use lunita_domain::{Details, Document, Id, Node, Project, Query};
use rusqlite::{Connection, OpenFlags, config::DbConfig, params};
use std::{
    fs::{File, OpenOptions},
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use tempfile::NamedTempFile;

const ID: i32 = 0x4c554e53;
const VERSION: i32 = 2;

pub(crate) struct FileStore {
    db: Connection,
    artwork: design::Stored,
    source: PathBuf,
    archive: PathBuf,
    // Held until SQLite closes. The lock is advisory and never creates a sidecar.
    _lock: File,
}

pub(crate) fn temporary(path: &Path) -> Result<NamedTempFile> {
    paths::require_folder_grant(path)?;
    if path.try_exists().map_err(paths::access_error)? {
        return Err(Failure::Exists);
    }
    let parent = path.parent().ok_or(Failure::Foreign)?;
    NamedTempFile::new_in(if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    })
    .map_err(paths::access_error)
}

pub(crate) fn publish(temp: NamedTempFile, path: &Path) -> Result<()> {
    temp.as_file().sync_all().map_err(disk)?;
    temp.persist_noclobber(path).map_err(|e| {
        if e.error.kind() == std::io::ErrorKind::AlreadyExists {
            Failure::Exists
        } else {
            disk(e)
        }
    })?;
    #[cfg(unix)]
    if let Some(dir) = path.parent()
        && let Ok(parent) = File::open(dir)
    {
        parent.sync_all().map_err(disk)?;
    }
    Ok(())
}

pub(crate) fn connection(path: &Path, write: bool) -> Result<Connection> {
    let mode = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let db =
        Connection::open_with_flags(path, mode | OpenFlags::SQLITE_OPEN_NO_MUTEX).map_err(disk)?;
    db.busy_timeout(Duration::from_millis(800)).map_err(disk)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)
        .map_err(disk)?;
    db.execute_batch(
        "PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;
        PRAGMA cell_size_check=ON; PRAGMA cache_size=-1024;",
    )
    .map_err(disk)?;
    Ok(db)
}

fn configure(db: &Connection) -> Result<()> {
    db.execute_batch("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL;")
        .map_err(disk)
}

fn signature(db: &Connection) -> Result<i32> {
    db.pragma_query_value(None, "application_id", |r| r.get(0))
        .map_err(|_| Failure::Foreign)
}

pub(crate) fn verify(db: &Connection) -> Result<()> {
    if signature(db)? != ID {
        return Err(Failure::Foreign);
    }
    let encoding: String = db
        .pragma_query_value(None, "encoding", |r| r.get(0))
        .map_err(disk)?;
    if encoding != "UTF-8" {
        return Err(Failure::Corrupt);
    }
    let version: i32 = db
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .map_err(disk)?;
    if version > VERSION {
        return Err(Failure::Future);
    }
    if version == 2 {
        for table in ["pictures", illustrations::BODY, illustrations::VERSION] {
            if !db.table_exists(None, table).map_err(disk)? {
                return Err(Failure::Corrupt);
            }
        }
    } else if version != 1 {
        return Err(Failure::Corrupt);
    }
    for query in [
        "SELECT id,title,goal,next_id,active FROM project",
        "SELECT id,metadata FROM nodes",
        "SELECT id,text,marks FROM bodies",
        "SELECT id,item,title,words,created,text,marks FROM versions",
    ] {
        db.prepare(query).map_err(|_| Failure::Corrupt)?;
    }
    Ok(())
}

pub(crate) fn create(path: &Path, batch: &WriteBatch) -> Result<()> {
    create_using(path, |db| write(db, batch))
}

/// For external projects on disk, decode, write and drop each body in turn.
/// Publish only when the entire conversion and validation succeeded.
pub(crate) fn create_stream(
    path: &Path,
    project: &Project,
    active: Id,
    mut load: impl FnMut(Id, &mut Details) -> Result<Document>,
) -> Result<()> {
    create_using(path, |db| {
        let tx = db.transaction().map_err(disk)?;
        write_header(&tx, &Header::new(project, active))?;
        for item in project.nodes() {
            let mut node = item.clone();
            let doc = load(item.id, &mut node.details)?;
            node.words = doc.words();
            node.characters = doc.len();
            write_node(&tx, &node)?;
            write_body(&tx, node.id, &doc)?;
        }
        tx.commit().map_err(disk)
    })
}

fn create_using(path: &Path, fill: impl FnOnce(&mut Connection) -> Result<()>) -> Result<()> {
    let temp = temporary(path)?;
    {
        let mut db = connection(temp.path(), true)?;
        configure(&db)?;
        db.execute_batch(include_str!("schema.sql")).map_err(disk)?;
        fill(&mut db)?;
        verify(&db)?;
        read_tree(&db)?;
    }
    publish(temp, path)
}

pub(crate) fn open(path: &Path, archive: PathBuf) -> Result<Opened> {
    let path = path.canonicalize().map_err(paths::access_error)?;
    paths::check_project_folder(&path)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(paths::access_error)?;
    if !file.metadata().map_err(disk)?.is_file() {
        return Err(Failure::Foreign);
    }
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => Failure::Locked,
        std::fs::TryLockError::Error(err) => disk(err),
    })?;
    let db = connection(&path, true)?;
    verify(&db)?;
    let (mut project, active) = read_tree(&db)?;
    // A version-one .lun without learned words needs no migration on open.
    if db
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type='table' AND name='vocabulary')",
            [],
            |r| r.get::<_, bool>(0),
        )
        .map_err(disk)?
    {
        let mut entries = db.prepare("SELECT word FROM vocabulary").map_err(disk)?;
        let mut rows = entries.query([]).map_err(disk)?;
        while let Some(row) = rows.next().map_err(disk)? {
            let word = row.get_ref(0).map_err(disk)?.as_str().map_err(disk)?;
            if !project
                .vocabulary_mut()
                .learn(word)
                .map_err(|_| Failure::Corrupt)?
            {
                return Err(Failure::Corrupt);
            }
        }
    }
    atlas::load(&db, &mut project)?;
    comments::load(&db, &mut project)?;
    progress::load(&db, project.progress_mut())?;
    let body = read_body(&db, active)?;
    // The covering index by_item lets SQLite count without reading version bodies.
    let snapshot_counts = db
        .prepare("SELECT item, count(*) FROM versions GROUP BY item")
        .map_err(disk)?
        .query_map([], |row| Ok((Id::new(row.get(0)?), row.get(1)?)))
        .map_err(disk)?
        .collect::<rusqlite::Result<_>>()
        .map_err(disk)?;
    configure(&db)?;
    let mut design = design::read(&db)?;
    let artwork = design::Stored::new(design.clone()).unwrap_or_else(|_| {
        // A broken optional cover must not lock the writer out of their text.
        design.cover = None;
        design::Stored {
            design: design.clone(),
            miniature: None,
        }
    });
    if artwork.miniature.is_some() {
        thumbnails::update(&path, artwork.miniature.as_ref());
    }
    Ok(Opened {
        design,
        import_report: None,
        snapshot_counts,
        path: path.clone(),
        project,
        active,
        body,
        repository: Box::new(FileStore {
            artwork,
            db,
            source: path,
            archive,
            _lock: file,
        }),
    })
}

pub(crate) fn read_tree(db: &Connection) -> Result<(Project, Id)> {
    let header = db
        .query_row(
            "SELECT title,goal,next_id,active FROM project WHERE id=1",
            [],
            |r| {
                Ok(Header {
                    title: r.get(0)?,
                    goal: r.get(1)?,
                    next_id: r.get(2)?,
                    active: Id::new(r.get(3)?),
                })
            },
        )
        .map_err(|_| Failure::Corrupt)?;
    let mut stmt = db
        .prepare("SELECT n.id,n.metadata,b.id FROM nodes n LEFT JOIN bodies b ON b.id=n.id")
        .map_err(disk)?;
    let mut rows = stmt.query([]).map_err(disk)?;
    let mut nodes = Vec::new();
    while let Some(row) = rows.next().map_err(disk)? {
        let id = row.get::<_, u64>(0).map_err(|_| Failure::Corrupt)?;
        if row.get::<_, Option<u64>>(2).map_err(disk)? != Some(id) {
            return Err(Failure::Corrupt);
        }
        nodes.push(wire::decode(
            Id::new(id),
            row.get_ref(1).map_err(disk)?.as_str().map_err(disk)?,
        )?);
    }
    let project = Project::rebuild(&header.title, header.goal, header.next_id, nodes)?;
    if project.node(header.active).is_none() {
        return Err(Failure::Corrupt);
    }
    Ok((project, header.active))
}

fn read_doc(row: &rusqlite::Row<'_>) -> rusqlite::Result<Result<Document>> {
    Ok(wire::document(
        row.get_ref(0)?.as_str()?,
        row.get_ref(1)?.as_str()?,
    ))
}

pub(crate) fn read_body(db: &Connection, id: Id) -> Result<Document> {
    let doc = db
        .query_row(
            "SELECT text,marks FROM bodies WHERE id=?1",
            [id.get()],
            read_doc,
        )
        .map_err(|_| Failure::Corrupt)??;
    illustrations::read(db, illustrations::BODY, id.get(), doc)
}

fn busy() -> Failure {
    Failure::Message("El archivo está en uso. Inténtalo de nuevo en unos segundos.".into())
}

fn write_error(error: rusqlite::Error) -> Failure {
    use rusqlite::ErrorCode;
    let message = match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => return busy(),
        Some(ErrorCode::DiskFull) => "No queda espacio en la unidad. Elige otra ubicación.",
        Some(ErrorCode::ReadOnly | ErrorCode::PermissionDenied) => {
            "Sin permiso para escribir en el archivo. Elige otra ubicación."
        }
        Some(ErrorCode::SystemIoFailure | ErrorCode::CannotOpen) => {
            "Comprueba que la unidad esté conectada y la carpeta siga disponible."
        }
        Some(ErrorCode::DatabaseCorrupt) => return Failure::Corrupt,
        _ => return disk(error),
    };
    Failure::Message(message.into())
}

fn write_header(db: &Connection, h: &Header) -> Result<()> {
    db.execute(
        "INSERT INTO project VALUES (1,?1,?2,?3,?4)
        ON CONFLICT(id) DO UPDATE SET title=excluded.title,goal=excluded.goal,
            next_id=excluded.next_id,active=excluded.active",
        params![h.title, h.goal, h.next_id, h.active.get()],
    )
    .map_err(write_error)?;
    Ok(())
}

fn write_node(db: &Connection, node: &Node) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO nodes VALUES (?1,?2)
         ON CONFLICT(id) DO UPDATE SET metadata=excluded.metadata",
    )
    .map_err(write_error)?
    .execute(params![node.id.get(), wire::encode(node)?])
    .map_err(write_error)?;
    Ok(())
}

// For a long scene, binding an owned String flattens the rope and then
// makes SQLite retain another complete copy during the statement. Reserve
// a TEXT value and fill it from rope chunks within the same transaction.
const STREAM_AT: usize = 256 * 1024;

fn stream_text(db: &Connection, table: &str, row: i64, doc: &Document) -> Result<()> {
    let mut blob = db
        .blob_open(rusqlite::MAIN_DB, table, "text", row, false)
        .map_err(write_error)?;
    if blob.len() != doc.bytes() {
        return Err(Failure::Corrupt);
    }
    {
        let mut out = BufWriter::with_capacity(64 * 1024, &mut blob);
        for chunk in doc.chunks() {
            out.write_all(chunk.as_bytes()).map_err(disk)?;
        }
        out.flush().map_err(disk)?;
    }
    blob.close().map_err(write_error)
}

fn write_body(db: &Connection, id: Id, doc: &Document) -> Result<()> {
    if doc.bytes() >= STREAM_AT {
        db.prepare_cached(
            // Only bodies are replaced. Versions refer to nodes, never to bodies.
            // An UPSERT would materialize another full-sized excluded.text.
            "INSERT OR REPLACE INTO bodies VALUES (?1,CAST(zeroblob(?2) AS TEXT),?3)",
        )
        .map_err(write_error)?
        .execute(params![id.get(), doc.bytes(), wire::marks(doc)?])
        .map_err(write_error)?;
        return stream_text(db, "bodies", db.last_insert_rowid(), doc);
    }
    db.prepare_cached(
        "INSERT INTO bodies VALUES (?1,?2,?3)
         ON CONFLICT(id) DO UPDATE SET text=excluded.text,marks=excluded.marks",
    )
    .map_err(write_error)?
    .execute(params![id.get(), doc.text(), wire::marks(doc)?])
    .map_err(write_error)?;
    Ok(())
}

fn write(db: &mut Connection, batch: &WriteBatch) -> Result<()> {
    let tx = db.transaction().map_err(write_error)?;
    write_header(&tx, &batch.header)?;
    if let Some(words) = &batch.vocabulary {
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS vocabulary(word TEXT PRIMARY KEY) STRICT;
                          DELETE FROM vocabulary;",
        )
        .map_err(write_error)?;
        let mut insert = tx
            .prepare("INSERT INTO vocabulary(word) VALUES (?1)")
            .map_err(write_error)?;
        for word in words.words() {
            insert.execute([word]).map_err(write_error)?;
        }
    }
    for id in &batch.removed {
        tx.execute("DELETE FROM nodes WHERE id=?1", [id.get()])
            .map_err(write_error)?;
    }
    for node in &batch.nodes {
        write_node(&tx, node)?;
    }
    atlas::save(&tx, &batch.profiles)?;
    progress::save(&tx, batch)?;
    if let Some(id) = batch.recovered_trash {
        // A recovered document may itself have been discarded and purged
        // before autosave. In that case its versions must follow it, too.
        if batch.removed.contains(&id) {
            tx.execute("DELETE FROM versions WHERE item=?1", [Id::TRASH.get()])
                .map_err(write_error)?;
        } else {
            tx.execute(
                "UPDATE versions SET item=?1 WHERE item=?2",
                [id.get(), Id::TRASH.get()],
            )
            .map_err(write_error)?;
        }
    }
    let mut illustrated = tx.table_exists(None, "pictures").map_err(disk)?;
    if !illustrated
        && (batch.bodies.iter().any(|(_, d)| !d.pictures().is_empty())
            || batch.captures.iter().any(|c| !c.body.pictures().is_empty()))
    {
        illustrations::enable(&tx)?;
        illustrated = true;
    }
    for (id, doc) in &batch.bodies {
        write_body(&tx, *id, doc)?;
        if illustrated {
            illustrations::save(&tx, illustrations::BODY, id.get(), doc)?;
        }
    }
    comments::save(&tx, &batch.comments)?;
    for capture in &batch.captures {
        if capture.body.bytes() >= STREAM_AT {
            tx.execute(
                "INSERT INTO versions(item,title,words,text,marks) VALUES (?1,?2,?3,CAST(zeroblob(?4) AS TEXT),?5)",
                params![capture.item.get(), capture.name, capture.body.words(), capture.body.bytes(), wire::marks(&capture.body)?],
            ).map_err(write_error)?;
            stream_text(&tx, "versions", tx.last_insert_rowid(), &capture.body)?;
        } else {
            tx.execute(
                "INSERT INTO versions(item,title,words,text,marks) VALUES (?1,?2,?3,?4,?5)",
                params![
                    capture.item.get(),
                    capture.name,
                    capture.body.words(),
                    capture.body.text(),
                    wire::marks(&capture.body)?
                ],
            )
            .map_err(write_error)?;
        }
        if illustrated {
            illustrations::save(
                &tx,
                illustrations::VERSION,
                tx.last_insert_rowid() as u64,
                &capture.body,
            )?;
        }
    }
    if illustrated && (!batch.bodies.is_empty() || !batch.removed.is_empty()) {
        illustrations::prune(&tx)?;
    }
    tx.commit().map_err(write_error)
}

/// Both a rescue copy and a rotating checkpoint use SQLite's snapshot API.
/// A failed or busy source never leaves a partial destination behind.
pub(crate) fn duplicate(
    source: &Connection,
    path: &Path,
    pending: Option<&WriteBatch>,
) -> Result<()> {
    let mut dst = connection(path, true)?;
    {
        use rusqlite::backup::{Backup, StepResult};
        // run_to_completion retries an exclusive lock forever. Return to
        // the writer after SQLite's busy timeout so they can retry.
        let backup = Backup::new(source, &mut dst).map_err(write_error)?;
        loop {
            match backup.step(256).map_err(write_error)? {
                StepResult::Done => break,
                StepResult::More => continue,
                _ => return Err(busy()),
            }
        }
    }
    configure(&dst)?;
    if let Some(batch) = pending {
        write(&mut dst, batch)?;
    }
    verify(&dst)?;
    read_tree(&dst)?;
    Ok(())
}

impl Repository for FileStore {
    fn load(&self, id: Id) -> Result<Document> {
        read_body(&self.db, id)
    }
    fn save(&mut self, batch: &WriteBatch) -> Result<()> {
        write(&mut self.db, batch)?;
        if let Some(image) = &self.artwork.miniature {
            thumbnails::update(&self.source, Some(image));
        }
        Ok(())
    }
    fn copy(&self, destination: &Path, pending: &WriteBatch) -> Result<()> {
        let temp = temporary(destination)?;
        duplicate(&self.db, temp.path(), Some(pending))?;
        publish(temp, destination)?;
        if let Some(image) = &self.artwork.miniature {
            thumbnails::update(destination, Some(image));
        }
        Ok(())
    }
    fn backup(&self, kind: lunita_application::BackupKind) -> Result<lunita_application::Backup> {
        super::backups::create(&self.db, &self.source, &self.archive, kind)
    }
    fn versions(&self, id: Id) -> Result<Vec<Snapshot>> {
        let mut stmt = self
            .db
            .prepare("SELECT id,title,words,created FROM versions WHERE item=?1 ORDER BY id DESC")
            .map_err(disk)?;
        stmt.query_map([id.get()], |row| {
            Ok(Snapshot {
                id: row.get(0)?,
                name: row.get(1)?,
                words: row.get(2)?,
                created: row.get(3)?,
            })
        })
        .map_err(disk)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(disk)
    }
    fn version(&self, id: Id, version: u64) -> Result<Document> {
        let doc = self
            .db
            .query_row(
                "SELECT text,marks FROM versions WHERE item=?1 AND id=?2",
                [id.get(), version],
                read_doc,
            )
            .map_err(disk)??;
        illustrations::read(&self.db, illustrations::VERSION, version, doc)
    }
    fn save_design(&mut self, design: &lunita_application::BookDesign) -> Result<()> {
        let stored = design::save(&self.db, design)?;
        thumbnails::update(&self.source, stored.miniature.as_ref());
        self.artwork = stored;
        Ok(())
    }
    fn publish(&self, path: &Path, edition: &Edition) -> Result<()> {
        output::compile(&self.db, path, edition, &self.artwork.design)
    }
    fn search_query(&self, query: &Query, pending: Option<&WriteBatch>) -> Result<Vec<Hit>> {
        let (project, _) = read_tree(&self.db)?;
        let mut stmt = self
            .db
            .prepare_cached("SELECT text FROM bodies WHERE id=?1")
            .map_err(disk)?;
        lunita_application::search(&project, query, pending, |id, pattern| {
            stmt.query_row([id.get()], |row| {
                Ok(Hit::find_in_body(id, row.get_ref(0)?.as_str()?, pattern))
            })
            .map_err(disk)
        })
    }
}
