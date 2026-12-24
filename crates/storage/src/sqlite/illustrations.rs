//! Version two is enabled on the first illustrated save. Older editors must
//! refuse the file because they cannot maintain attachment offsets.
use super::{disk, write_error};
use crate::pictures;
use lunita_application::{Failure, Result};
use lunita_domain::{Document, Illustration, PictureAlignment, PictureLayout};
use rusqlite::{Connection, params};
use std::collections::HashMap;

pub(super) const BODY: &str = "body_pictures";
pub(super) const VERSION: &str = "version_pictures";

pub(super) fn enable(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE pictures(
        key BLOB PRIMARY KEY CHECK(length(key)=32), data BLOB NOT NULL
    ) STRICT;
    CREATE TABLE body_pictures(
        owner INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
        pos INTEGER NOT NULL, key BLOB NOT NULL REFERENCES pictures(key),
        PRIMARY KEY(owner,pos)
    ) STRICT, WITHOUT ROWID;
    CREATE TABLE version_pictures(
        owner INTEGER NOT NULL REFERENCES versions(id) ON DELETE CASCADE,
        pos INTEGER NOT NULL, key BLOB NOT NULL REFERENCES pictures(key),
        PRIMARY KEY(owner,pos)
    ) STRICT, WITHOUT ROWID;
    CREATE INDEX picture_in_body ON body_pictures(key);
    CREATE INDEX picture_in_version ON version_pictures(key);
    PRAGMA user_version=2;",
    )
    .map_err(write_error)
}

// Early format-2 projects have no layout columns. Read them without a
// migration and add defaults only inside the next illustrated save.
fn has_layout(db: &Connection, table: &str) -> Result<bool> {
    db.column_exists(None, table, "width_percent").map_err(disk)
}

pub(super) fn read(
    db: &Connection,
    table: &str,
    owner: u64,
    mut doc: Document,
) -> Result<Document> {
    if !db.table_exists(None, table).map_err(disk)? {
        return Ok(doc);
    }
    let layout = if has_layout(db, table)? {
        "width_percent,alignment"
    } else {
        "NULL,0"
    };
    let mut query = db
        .prepare_cached(&format!(
            "SELECT pos,key,{layout} FROM {table} WHERE owner=?1"
        ))
        .map_err(disk)?;
    let mut rows = query.query([owner]).map_err(disk)?;
    let mut loaded = HashMap::<[u8; 32], Illustration>::new();
    while let Some(row) = rows.next().map_err(disk)? {
        let pos = row.get(0).map_err(disk)?;
        let key: [u8; 32] = row.get(1).map_err(disk)?;
        let mut image = if let Some(image) = loaded.get(&key) {
            image.clone()
        } else {
            let data = db
                .query_row(
                    "SELECT data FROM pictures WHERE key=?1 AND length(data)<=?2",
                    params![key, pictures::STORED],
                    |r| r.get(0),
                )
                .map_err(|_| Failure::Corrupt)?;
            let image = pictures::stored(data)?;
            if image.key() != &key {
                return Err(Failure::Corrupt);
            }
            loaded.insert(key, image.clone());
            image
        };
        let width: Option<u8> = row.get(2).map_err(|_| Failure::Corrupt)?;
        if width.is_some_and(|v| !(1..=100).contains(&v)) {
            return Err(Failure::Corrupt);
        }
        let alignment = match row.get::<_, i64>(3).map_err(disk)? {
            -1 => PictureAlignment::Left,
            0 => PictureAlignment::Center,
            1 => PictureAlignment::Right,
            _ => return Err(Failure::Corrupt),
        };
        image.layout = PictureLayout::default().with_width(width);
        image.layout.alignment = alignment;
        doc.attach(pos, image).map_err(|_| Failure::Corrupt)?;
    }
    Ok(doc)
}

pub(super) fn save(db: &Connection, table: &str, owner: u64, doc: &Document) -> Result<()> {
    if table == BODY {
        db.execute("DELETE FROM body_pictures WHERE owner=?1", [owner])
            .map_err(write_error)?;
    }
    if doc.pictures().is_empty() {
        return Ok(());
    }
    if !has_layout(db, table)? {
        db.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN width_percent INTEGER CHECK(width_percent BETWEEN 1 AND 100);
            ALTER TABLE {table} ADD COLUMN alignment INTEGER NOT NULL DEFAULT 0 CHECK(alignment BETWEEN -1 AND 1);")).map_err(write_error)?;
    }
    for (pos, image) in doc.pictures() {
        let key = image.key();
        // Avoid even binding a multi-megabyte blob during normal autosaves.
        let exists: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pictures WHERE key=?1)",
                [key],
                |r| r.get(0),
            )
            .map_err(disk)?;
        if !exists {
            db.execute(
                "INSERT INTO pictures(key,data) VALUES(?1,?2)",
                params![key, image.bytes()],
            )
            .map_err(write_error)?;
        }
        let alignment = match image.layout.alignment {
            PictureAlignment::Left => -1,
            PictureAlignment::Center => 0,
            PictureAlignment::Right => 1,
        };
        db.prepare_cached(&format!(
            "INSERT INTO {table}(owner,pos,key,width_percent,alignment) VALUES(?1,?2,?3,?4,?5)"
        ))
        .map_err(write_error)?
        .execute(params![owner, pos, key, image.layout.width(), alignment])
        .map_err(write_error)?;
    }
    Ok(())
}

pub(super) fn prune(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM pictures WHERE key NOT IN (SELECT key FROM body_pictures)
        AND key NOT IN (SELECT key FROM version_pictures)",
        [],
    )
    .map_err(write_error)?;
    Ok(())
}
