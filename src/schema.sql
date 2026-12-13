CREATE TABLE project (
    name TEXT PRIMARY KEY COLLATE NOCASE CHECK(length(trim(name)) BETWEEN 1 AND 70),
    paused INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE TABLE task (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 300),
    project TEXT NOT NULL REFERENCES project(name) ON UPDATE CASCADE,
    notes TEXT NOT NULL,
    minutes INTEGER NOT NULL CHECK(minutes BETWEEN 1 AND 1440),
    due TEXT CHECK(due IS NULL OR date(due,'+0 days') IS due),
    priority INTEGER NOT NULL DEFAULT 0,
    source TEXT NOT NULL,
    external_id TEXT UNIQUE,
    done TEXT,
    deferred TEXT,
    decision INTEGER NOT NULL DEFAULT 0,
    answer TEXT,
    started INTEGER
) STRICT;
CREATE INDEX task_progress ON task(project,done);
CREATE TABLE plan (
    id INTEGER PRIMARY KEY CHECK(id=1),
    revision INTEGER NOT NULL DEFAULT 0,
    capacity INTEGER,
    checked TEXT
) STRICT;
INSERT INTO plan(id) VALUES(1);
INSERT INTO project(name) VALUES ('Essor'), ('Helion'), ('WikiGems'), ('UTXOwear'), ('Personal');
INSERT INTO task(title,project,notes,minutes,source) VALUES
('Prepare your next prospect call','Essor','Pick a finance lead and prepare a question about the last time a payment didn’t match an order. Note what you want to learn.',30,'Suggestion'),
('Ask an engineer for a sample workload','Helion','Identify one WarpX user and ask for an input and the result they expect.',15,'Suggestion'),
('Review what happens when a trade is retried','WikiGems','Find the evidence for how a duplicate transaction is handled. Keep unresolved questions open.',45,'Suggestion'),
('Sketch two openings for a shirt ad','UTXOwear','Use the same design for both, then compare how quickly the print reads.',25,'Suggestion');
PRAGMA user_version=1;
