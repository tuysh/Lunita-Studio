//! Optional relational extension to .lun v1. Earlier projects stay byte-for-byte
//! unchanged until a profile is created. Foreign keys also handle old clients
//! purging a research item or scene without knowing about the Atlas.
use super::{disk, write_error};
use lunita_application::{Failure, Result};
use lunita_domain::{Category, Id, Profile, Project};
use rusqlite::{Connection, Transaction, params};

pub(super) fn load(db: &Connection, project: &mut Project) -> Result<()> {
    let tables:usize=db.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type='table' AND name IN ('atlas','atlas_scenes')",
        [],|r|r.get(0)
    ).map_err(disk)?;
    match tables {
        0 => return Ok(()),
        2 => (),
        _ => return Err(Failure::Corrupt),
    }
    let mut profiles = db
        .prepare("SELECT item,category FROM atlas")
        .map_err(disk)?;
    let mut rows = profiles.query([]).map_err(disk)?;
    while let Some(row) = rows.next().map_err(disk)? {
        let id = Id::new(row.get(0).map_err(|_| Failure::Corrupt)?);
        if project.profile(id).is_some() {
            return Err(Failure::Corrupt);
        }
        let category = match row.get::<_, u8>(1).map_err(|_| Failure::Corrupt)? {
            0 => Category::Character,
            1 => Category::Place,
            2 => Category::Plot,
            _ => return Err(Failure::Corrupt),
        };
        project
            .index_profile(id, category)
            .map_err(|_| Failure::Corrupt)?;
    }
    let mut links = db
        .prepare("SELECT profile,scene FROM atlas_scenes")
        .map_err(disk)?;
    let mut rows = links.query([]).map_err(disk)?;
    while let Some(row) = rows.next().map_err(disk)? {
        let id = Id::new(row.get(0).map_err(|_| Failure::Corrupt)?);
        let scene = Id::new(row.get(1).map_err(|_| Failure::Corrupt)?);
        if !project
            .index_link(id, scene)
            .map_err(|_| Failure::Corrupt)?
        {
            return Err(Failure::Corrupt);
        }
    }
    Ok(())
}

pub(super) fn save(tx: &Transaction, changed: &[(Id, Option<Profile>)]) -> Result<()> {
    if changed.is_empty() {
        return Ok(());
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS atlas(
            item INTEGER PRIMARY KEY REFERENCES nodes(id) ON DELETE CASCADE,
            category INTEGER NOT NULL CHECK(category BETWEEN 0 AND 2)
         ) STRICT;
         CREATE TABLE IF NOT EXISTS atlas_scenes(
            profile INTEGER NOT NULL REFERENCES atlas(item) ON DELETE CASCADE,
            scene INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
            PRIMARY KEY(profile,scene), CHECK(profile<>scene)
         ) STRICT, WITHOUT ROWID;
         CREATE INDEX IF NOT EXISTS by_scene ON atlas_scenes(scene);",
    )
    .map_err(write_error)?;
    let mut remove = tx
        .prepare("DELETE FROM atlas WHERE item=?1")
        .map_err(write_error)?;
    let mut insert = tx
        .prepare("INSERT INTO atlas(item,category) VALUES (?1,?2)")
        .map_err(write_error)?;
    let mut link = tx
        .prepare("INSERT INTO atlas_scenes(profile,scene) VALUES (?1,?2)")
        .map_err(write_error)?;
    for (id, value) in changed {
        remove.execute([id.get()]).map_err(write_error)?;
        if let Some(profile) = value {
            let category = match profile.category() {
                Category::Character => 0,
                Category::Place => 1,
                Category::Plot => 2,
            };
            insert
                .execute(params![id.get(), category])
                .map_err(write_error)?;
            for scene in profile.scenes() {
                link.execute([id.get(), scene.get()]).map_err(write_error)?;
            }
        }
    }
    Ok(())
}
