CREATE TABLE secret_reservations (
    creator_id TEXT NOT NULL REFERENCES users(id),
    name TEXT NOT NULL CHECK(length(name) BETWEEN 1 AND 128 AND instr(name, char(0)) = 0),
    target TEXT NOT NULL UNIQUE,
    state TEXT NOT NULL CHECK(state IN ('reserved','created','indeterminate','failed')),
    PRIMARY KEY (creator_id, name)
) STRICT;
