PRAGMA application_id = 0x4c554e53;
PRAGMA user_version = 1;
CREATE TABLE project (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    title TEXT NOT NULL,
    goal INTEGER NOT NULL,
    next_id INTEGER NOT NULL,
    active INTEGER NOT NULL
) STRICT;
CREATE TABLE nodes (
    id INTEGER PRIMARY KEY,
    metadata TEXT NOT NULL
) STRICT;
CREATE TABLE bodies (
    id INTEGER PRIMARY KEY REFERENCES nodes(id) ON DELETE CASCADE,
    text TEXT NOT NULL,
    marks TEXT NOT NULL
) STRICT;
CREATE TABLE versions (
    id INTEGER PRIMARY KEY,
    item INTEGER NOT NULL REFERENCES nodes(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    words INTEGER NOT NULL,
    created INTEGER NOT NULL DEFAULT (unixepoch()),
    text TEXT NOT NULL,
    marks TEXT NOT NULL
) STRICT;
CREATE INDEX by_item ON versions (item, id DESC);
