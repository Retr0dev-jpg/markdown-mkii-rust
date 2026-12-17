CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;

-- A note is either in the clear (body) or encrypted (sealed), never both.
-- details holds the encrypted title, category and tags when they are hidden too.
CREATE TABLE note(
    id INTEGER PRIMARY KEY,
    uid TEXT NOT NULL UNIQUE,
    title TEXT NOT NULL,
    title_key TEXT NOT NULL,
    excerpt TEXT NOT NULL,
    kind TEXT NOT NULL,
    category TEXT NOT NULL,
    color TEXT NOT NULL,
    favorite INTEGER NOT NULL,
    state INTEGER NOT NULL CHECK(state IN (0, 1, 2)),
    protected INTEGER NOT NULL CHECK(protected IN (0, 1)),
    body TEXT,
    sealed BLOB,
    details BLOB,
    created INTEGER NOT NULL,
    updated INTEGER NOT NULL,
    rev INTEGER NOT NULL,
    CHECK((protected = 0 AND body IS NOT NULL AND sealed IS NULL AND details IS NULL)
       OR (protected = 1 AND body IS NULL AND sealed IS NOT NULL AND excerpt = ''))
);
CREATE INDEX note_updated ON note(updated DESC);
CREATE INDEX note_title ON note(title_key);

-- inline = 1: the tag is written in the text.
CREATE TABLE tag(
    note INTEGER NOT NULL REFERENCES note(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    inline INTEGER NOT NULL,
    PRIMARY KEY(note, name)
) WITHOUT ROWID;

CREATE TABLE link(
    note INTEGER NOT NULL REFERENCES note(id) ON DELETE CASCADE,
    target TEXT NOT NULL,
    PRIMARY KEY(note, target)
) WITHOUT ROWID;
CREATE INDEX link_target ON link(target);

CREATE TABLE version(
    id INTEGER PRIMARY KEY,
    note INTEGER NOT NULL REFERENCES note(id) ON DELETE CASCADE,
    at INTEGER NOT NULL,
    body TEXT,
    sealed BLOB,
    CHECK((body IS NULL) <> (sealed IS NULL))
);
CREATE INDEX version_note ON version(note, at DESC);

-- For a protected attachment, data holds the encrypted name, type and content.
CREATE TABLE file(
    uid TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    mime TEXT NOT NULL,
    size INTEGER NOT NULL,
    protected INTEGER NOT NULL,
    added INTEGER NOT NULL,
    data BLOB NOT NULL
);

CREATE TABLE file_ref(
    note INTEGER NOT NULL REFERENCES note(id) ON DELETE CASCADE,
    file TEXT NOT NULL REFERENCES file(uid) ON DELETE CASCADE,
    PRIMARY KEY(note, file)
) WITHOUT ROWID;
CREATE INDEX file_ref_file ON file_ref(file);

CREATE VIRTUAL TABLE fts USING fts5(
    title, labels, body,
    content = '', contentless_delete = 1,
    prefix = '2 3',
    tokenize = 'unicode61 remove_diacritics 2'
);
