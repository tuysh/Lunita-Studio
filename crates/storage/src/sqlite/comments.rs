//! Margin comments are private project data. They travel with the project but
//! never enter a scene's text, rich clipboard or exported document.
use super::{disk, write_error};
use lunita_application::{Failure, Result};
use lunita_domain::{Comments, Id, Project};
use rusqlite::{Connection, Transaction, params};

pub(super) fn load(db: &Connection, p: &mut Project) -> Result<()> {
    if !db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='comments')",
            [],
            |r| r.get::<_, bool>(0),
        )
        .map_err(disk)?
    {
        return Ok(());
    }
    let mut statement = db
        .prepare("SELECT item,id,first,last,excerpt,note,resolved FROM comments ORDER BY item,id")
        .map_err(disk)?;
    let mut rows = statement.query([]).map_err(disk)?;
    while let Some(row) = rows.next().map_err(disk)? {
        let id = Id::new(row.get(0).map_err(|_| Failure::Corrupt)?);
        let key = row.get(1).map_err(|_| Failure::Corrupt)?;
        let size = p.node(id).ok_or(Failure::Corrupt)?.characters;
        let start = row
            .get::<_, Option<usize>>(2)
            .map_err(|_| Failure::Corrupt)?;
        let end = row
            .get::<_, Option<usize>>(3)
            .map_err(|_| Failure::Corrupt)?;
        let range = match (start, end) {
            (None, None) => None,
            (Some(from), Some(to)) if from < to && to <= size => Some(from..to),
            _ => return Err(Failure::Corrupt),
        };
        let text = |i| {
            row.get_ref(i)
                .map_err(disk)?
                .as_str()
                .map_err(|_| Failure::Corrupt)
        };
        let resolved = match row.get::<_, u8>(6).map_err(|_| Failure::Corrupt)? {
            0 => false,
            1 => true,
            _ => return Err(Failure::Corrupt),
        };
        p.comments_mut(id)?
            .load(key, range, size, text(4)?, text(5)?, resolved)
            .map_err(|_| Failure::Corrupt)?;
    }
    Ok(())
}

pub(super) fn save(tx: &Transaction, updates: &[(Id, Comments)]) -> Result<()> {
    if updates.is_empty() {
        return Ok(());
    }
    // Old releases can open these projects. On a legacy save, offsets
    // become detached rather than silently pointing to unrelated prose or
    // falling outside the new body. Current writers restore the right ranges
    // in this same transaction, after all bodies (including streamed ones).
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS comments(
        item INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
        id INTEGER NOT NULL CHECK(id>0),
        first INTEGER, last INTEGER, excerpt TEXT NOT NULL, note TEXT NOT NULL,
        resolved INTEGER NOT NULL CHECK(resolved IN (0,1)),
        CHECK((first IS NULL AND last IS NULL) OR
              (first IS NOT NULL AND last IS NOT NULL AND first>=0 AND first<last)),
        PRIMARY KEY(item,id)
    ) STRICT, WITHOUT ROWID;
    CREATE TRIGGER IF NOT EXISTS comments_on_update AFTER UPDATE OF text ON bodies BEGIN
        UPDATE comments SET first=NULL,last=NULL WHERE item=NEW.id AND first IS NOT NULL;
    END;
    CREATE TRIGGER IF NOT EXISTS comments_on_insert AFTER INSERT ON bodies BEGIN
        UPDATE comments SET first=NULL,last=NULL WHERE item=NEW.id AND first IS NOT NULL;
    END;",
    )
    .map_err(write_error)?;
    let mut remove = tx
        .prepare("DELETE FROM comments WHERE item=?1")
        .map_err(write_error)?;
    let mut insert = tx
        .prepare(
            "INSERT INTO comments(item,id,first,last,excerpt,note,resolved)
                              VALUES(?1,?2,?3,?4,?5,?6,?7)",
        )
        .map_err(write_error)?;
    for (id, notes) in updates {
        remove.execute([id.get()]).map_err(write_error)?;
        for note in notes.all() {
            let range = note.range();
            insert
                .execute(params![
                    id.get(),
                    note.id(),
                    range.as_ref().map(|r| r.start),
                    range.as_ref().map(|r| r.end),
                    note.excerpt(),
                    note.note(),
                    note.resolved()
                ])
                .map_err(write_error)?;
        }
    }
    Ok(())
}
