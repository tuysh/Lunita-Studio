//! Version two is enabled on the first illustrated save. Older editors must
//! refuse the file because they cannot maintain attachment offsets.
use super::{disk, write_error};
use crate::pictures;
use lunita_application::{Failure, Result};
use lunita_domain::{Document, Illustration};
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

pub(super) fn read(
    db: &Connection,
    table: &str,
    owner: u64,
    mut doc: Document,
) -> Result<Document> {
    if !db.table_exists(None, table).map_err(disk)? {
        return Ok(doc);
    }
    let mut query = db
        .prepare_cached(&format!("SELECT pos,key FROM {table} WHERE owner=?1"))
        .map_err(disk)?;
    let mut rows = query.query([owner]).map_err(disk)?;
    let mut loaded = HashMap::<[u8; 32], Illustration>::new();
    while let Some(row) = rows.next().map_err(disk)? {
        let pos = row.get(0).map_err(disk)?;
        let key: [u8; 32] = row.get(1).map_err(disk)?;
        let image = if let Some(image) = loaded.get(&key) {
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
        doc.attach(pos, image).map_err(|_| Failure::Corrupt)?;
    }
    Ok(doc)
}

pub(super) fn save(db: &Connection, table: &str, owner: u64, doc: &Document) -> Result<()> {
    if table == BODY {
        db.execute("DELETE FROM body_pictures WHERE owner=?1", [owner])
            .map_err(write_error)?;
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
        db.prepare_cached(&format!(
            "INSERT INTO {table}(owner,pos,key) VALUES(?1,?2,?3)"
        ))
        .map_err(write_error)?
        .execute(params![owner, pos, key])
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
