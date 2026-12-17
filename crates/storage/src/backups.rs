//! Local archives are independent of the original path. Each one contains
//! a manifest and one closed SQLite snapshot. Publish, then rotate.
use crate::{disk, sqlite};
use lunita_application::{AUTOMATIC_LIMIT, Backup, BackupKind, Catalog, Failure, Result};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use uuid::Uuid;
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const INFO: &str = "lunita.json";
const BODY: &str = "historia.lun";
const INFO_LIMIT: u64 = 128 * 1024;
const SIZE_LIMIT: u64 = 16 * 1024 * 1024 * 1024;
const PREFIX: &str = "lunita-";

#[derive(Serialize, Deserialize)]
struct Manifest {
    schema: u32,
    key: String,
    source: PathBuf,
    title: String,
    words: usize,
    created_micros: i64,
    manual: bool,
    length: u64,
}

fn invalid() -> Failure {
    Failure::Message("No se pudo verificar esta copia de seguridad. Prueba con otra fecha.".into())
}

fn path_for(dir: &Path, key: &str) -> Result<PathBuf> {
    // No client-supplied path segments, including for removals.
    let id = Uuid::parse_str(key).map_err(|_| invalid())?;
    if id.to_string() != key {
        return Err(invalid());
    }
    Ok(dir.join(format!("{PREFIX}{id}.zip")))
}

type Archive = ZipArchive<BufReader<File>>;

fn read(dir: &Path, key: &str) -> Result<(Manifest, Archive, u64)> {
    let path = path_for(dir, key)?;
    let info = path.symlink_metadata().map_err(disk)?;
    if !info.is_file() {
        return Err(invalid());
    }
    let mut zip =
        ZipArchive::new(BufReader::new(File::open(path).map_err(disk)?)).map_err(|_| invalid())?;
    if zip.len() != 2 {
        return Err(invalid());
    }
    let mut json = vec![];
    zip.by_name(INFO)
        .map_err(|_| invalid())?
        .take(INFO_LIMIT + 1)
        .read_to_end(&mut json)
        .map_err(|_| invalid())?;
    if json.len() as u64 > INFO_LIMIT {
        return Err(invalid());
    }
    let m: Manifest = serde_json::from_slice(&json).map_err(|_| invalid())?;
    if m.schema != 1
        || m.key != key
        || m.length > SIZE_LIMIT
        || m.length == 0
        || zip.by_name(BODY).map_err(|_| invalid())?.size() != m.length
    {
        return Err(invalid());
    }
    Ok((m, zip, info.len()))
}

impl Manifest {
    fn record(self, bytes: u64) -> Backup {
        Backup {
            key: self.key,
            source: self.source,
            title: self.title,
            words: self.words,
            created: self.created_micros / 1_000_000,
            kind: if self.manual {
                BackupKind::Manual
            } else {
                BackupKind::Automatic
            },
            bytes,
        }
    }
}

pub(crate) fn list(dir: &Path, source: Option<&Path>) -> Result<Catalog> {
    let mut catalog = Catalog::default();
    if !dir.try_exists().map_err(disk)? {
        return Ok(catalog);
    }
    let mut sorted = Vec::new();
    for item in fs::read_dir(dir).map_err(disk)? {
        let Ok(item) = item else {
            catalog.unreadable += 1;
            continue;
        };
        let name = item.file_name();
        let Some(key) = name
            .to_str()
            .and_then(|n| n.strip_prefix(PREFIX))
            .and_then(|n| n.strip_suffix(".zip"))
        else {
            continue;
        };
        if path_for(dir, key).is_err() {
            continue;
        }
        match read(dir, key) {
            Ok((m, _, bytes)) if source.is_none_or(|p| p == m.source) => {
                sorted.push((m.created_micros, m.record(bytes)))
            }
            Err(_) => catalog.unreadable += 1,
            _ => (),
        }
    }
    sorted.sort_unstable_by_key(|(when, _)| std::cmp::Reverse(*when));
    catalog.entries = sorted.into_iter().map(|(_, record)| record).collect();
    Ok(catalog)
}

pub(crate) fn create(
    db: &Connection,
    source: &Path,
    dir: &Path,
    kind: BackupKind,
) -> Result<Backup> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir).map_err(disk)?;
    let original = tempfile::NamedTempFile::new_in(dir).map_err(disk)?;
    sqlite::duplicate(db, original.path(), None)?;
    let (project, _) = sqlite::read_tree(db)?;
    let m = Manifest {
        schema: 1,
        key: Uuid::new_v4().to_string(),
        source: source.to_owned(),
        title: project.title().to_owned(),
        words: project.words(),
        created_micros: SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(disk)?
            .as_micros()
            .try_into()
            .map_err(disk)?,
        manual: kind == BackupKind::Manual,
        length: original.as_file().metadata().map_err(disk)?.len(),
    };
    let meta = serde_json::to_vec(&m).map_err(disk)?;
    if meta.len() as u64 > INFO_LIMIT || m.length > SIZE_LIMIT {
        return Err(Failure::Message(
            "La historia es demasiado grande para el archivo de copias. Usa Guardar una copia."
                .into(),
        ));
    }
    let path = path_for(dir, &m.key)?;
    let mut temp = sqlite::temporary(&path)?;
    {
        let mut zip = ZipWriter::new(BufWriter::new(temp.as_file_mut()));
        zip.start_file(
            INFO,
            SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
        )
        .map_err(disk)?;
        zip.write_all(&meta).map_err(disk)?;
        zip.start_file(
            BODY,
            SimpleFileOptions::default()
                .compression_method(CompressionMethod::Deflated)
                .compression_level(Some(2))
                .large_file(m.length >= u32::MAX as u64),
        )
        .map_err(disk)?;
        let mut input = BufReader::new(original.reopen().map_err(disk)?);
        if io::copy(&mut input, &mut zip).map_err(disk)? != m.length {
            return Err(invalid());
        }
        zip.finish().map_err(disk)?.flush().map_err(disk)?;
    }
    let bytes = temp.as_file().metadata().map_err(disk)?.len();
    sqlite::publish(temp, &path)?;
    if !m.manual {
        // A rollback of the system clock must not discard the new archive.
        let previous = list(dir, Some(source))?;
        for old in previous
            .entries
            .iter()
            .filter(|b| b.kind == BackupKind::Automatic && b.key != m.key)
            .skip(AUTOMATIC_LIMIT - 1)
        {
            remove(dir, &old.key)?;
        }
    }
    Ok(m.record(bytes))
}

pub(crate) fn recover(dir: &Path, key: &str, destination: &Path) -> Result<()> {
    let (m, mut zip, _) = read(dir, key)?;
    let mut temp = sqlite::temporary(destination)?;
    {
        let body = zip.by_name(BODY).map_err(|_| invalid())?;
        let mut out = BufWriter::new(temp.as_file_mut());
        let count = io::copy(&mut body.take(m.length + 1), &mut out).map_err(disk)?;
        out.flush().map_err(disk)?;
        if count != m.length {
            return Err(invalid());
        }
    }
    // ZIP CRC, SQLite consistency and the domain's complete tree invariants
    // are checked before a path visible to the writer is created.
    {
        let db = sqlite::connection(temp.path(), false)?;
        let status: String = db
            .pragma_query_value(None, "quick_check", |r| r.get(0))
            .map_err(|_| invalid())?;
        if status != "ok" {
            return Err(invalid());
        }
    }
    let check = sqlite::open(temp.path(), dir.to_owned())?;
    if check.project.title() != m.title || check.project.words() != m.words {
        return Err(invalid());
    }
    drop(check);
    sqlite::publish(temp, destination)
}

pub(crate) fn remove(dir: &Path, key: &str) -> Result<()> {
    let _ = read(dir, key)?;
    fs::remove_file(path_for(dir, key)?).map_err(disk)
}
