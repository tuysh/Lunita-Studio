use super::{disk, write_error};
use lunita_application::{Failure, Result, WriteBatch};
use lunita_domain::{Day, Progress};
use rusqlite::{Connection, Transaction, params};

pub(super) fn load(db: &Connection, progress: &mut Progress) -> Result<()> {
    let tables:u8=db.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE type='table' AND name IN ('writing_days','writing_goal')",
        [],|r|r.get(0)
    ).map_err(disk)?;
    match tables {
        0 => return Ok(()),
        2 => (),
        _ => return Err(Failure::Corrupt),
    }
    let goal = db
        .query_row("SELECT words FROM writing_goal WHERE id=1", [], |r| {
            r.get(0)
        })
        .map_err(|_| Failure::Corrupt)?;
    progress.set_goal(goal);
    let mut statement = db
        .prepare("SELECT day,net FROM writing_days")
        .map_err(disk)?;
    let mut rows = statement.query([]).map_err(disk)?;
    while let Some(row) = rows.next().map_err(disk)? {
        let day = row
            .get_ref(0)
            .map_err(disk)?
            .as_str()
            .map_err(|_| Failure::Corrupt)?;
        let parsed = day.parse::<Day>().map_err(|_| Failure::Corrupt)?;
        if day != parsed.to_string() || progress.net(parsed) != 0 {
            return Err(Failure::Corrupt);
        }
        let words = row.get(1).map_err(|_| Failure::Corrupt)?;
        if words == 0 {
            return Err(Failure::Corrupt);
        }
        progress.set_net(parsed, words);
    }
    Ok(())
}

pub(super) fn save(tx: &Transaction, batch: &WriteBatch) -> Result<()> {
    if batch.days.is_empty() && batch.daily_goal.is_none() {
        return Ok(());
    }
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS writing_goal(
            id INTEGER PRIMARY KEY CHECK(id=1),
            words INTEGER NOT NULL CHECK(words BETWEEN 0 AND 4294967295)
         ) STRICT;
         INSERT OR IGNORE INTO writing_goal(id,words) VALUES(1,0);
         CREATE TABLE IF NOT EXISTS writing_days(
            day TEXT PRIMARY KEY, net INTEGER NOT NULL CHECK(net<>0)
         ) STRICT, WITHOUT ROWID;",
    )
    .map_err(write_error)?;
    if let Some(goal) = batch.daily_goal {
        tx.execute("UPDATE writing_goal SET words=?1 WHERE id=1", [goal])
            .map_err(write_error)?;
    }
    for (day, net) in &batch.days {
        if *net == 0 {
            tx.execute("DELETE FROM writing_days WHERE day=?1", [day.to_string()])
                .map_err(write_error)?;
        } else {
            tx.execute(
                "INSERT INTO writing_days(day,net) VALUES(?1,?2)
                ON CONFLICT(day) DO UPDATE SET net=excluded.net",
                params![day.to_string(), net],
            )
            .map_err(write_error)?;
        }
    }
    Ok(())
}
