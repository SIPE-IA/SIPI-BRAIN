-- Spec 017: the single URL of SIPI Nexus and whether Brain may serve memory.
CREATE TABLE nexus_connection (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    url TEXT CHECK (url IS NULL OR length(url) BETWEEN 1 AND 512),
    status TEXT NOT NULL CHECK (status IN ('not_configured', 'unreachable', 'connected')),
    last_checked_at TEXT,
    last_connected_at TEXT,
    last_error TEXT CHECK (last_error IS NULL OR length(last_error) BETWEEN 1 AND 40),
    updated_by TEXT REFERENCES users(id),
    updated_at TEXT NOT NULL,
    CHECK ((url IS NULL) = (status = 'not_configured'))
);
INSERT INTO nexus_connection(id, status, updated_at) VALUES (1, 'not_configured', '1970-01-01T00:00:00Z');

-- Append-only log of URL changes and connected/blocked transitions; never holds secrets.
CREATE TABLE nexus_connection_events (
    id BIGSERIAL PRIMARY KEY,
    at TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('url_changed', 'connected', 'blocked')),
    actor TEXT NOT NULL CHECK (length(actor) BETWEEN 1 AND 80),
    detail TEXT CHECK (detail IS NULL OR length(detail) <= 200)
);
