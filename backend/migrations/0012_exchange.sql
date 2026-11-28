CREATE TABLE agent_endpoints (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id),
    destination TEXT NOT NULL CHECK(
        length(destination) BETWEEN 1 AND 253 AND instr(destination, char(0)) = 0
        AND destination NOT GLOB '*[^A-Za-z0-9._:-]*'
    ),
    port INTEGER NOT NULL CHECK(port BETWEEN 1 AND 65535),
    protocol TEXT NOT NULL CHECK(
        length(protocol) BETWEEN 1 AND 32 AND instr(protocol, char(0)) = 0
        AND protocol GLOB '[a-z]*' AND protocol NOT GLOB '*[^a-z0-9+.-]*'
    ),
    responsible_id TEXT NOT NULL CHECK(
        length(responsible_id) BETWEEN 1 AND 128 AND instr(responsible_id, char(0)) = 0
        AND responsible_id NOT GLOB '*[^A-Za-z0-9._:-]*'
    ),
    contract_ref TEXT NOT NULL CHECK(
        length(contract_ref) BETWEEN 1 AND 128 AND instr(contract_ref, char(0)) = 0
        AND contract_ref NOT GLOB '*[^A-Za-z0-9._:-]*'
    ),
    authorization_ref TEXT NOT NULL CHECK(
        length(authorization_ref) BETWEEN 1 AND 128 AND instr(authorization_ref, char(0)) = 0
        AND authorization_ref NOT GLOB '*[^A-Za-z0-9._:-]*'
    )
) STRICT;

CREATE TABLE exchange_receipts (
    id TEXT PRIMARY KEY,
    requester_id TEXT NOT NULL REFERENCES agents(id),
    origin_wiki_id TEXT NOT NULL REFERENCES wikis(id),
    recipient_id TEXT NOT NULL REFERENCES agents(id),
    purpose TEXT NOT NULL CHECK(length(purpose) <= 256 AND length(trim(purpose)) > 0 AND instr(purpose, char(0)) = 0),
    project_id TEXT NOT NULL REFERENCES projects(id),
    client_id TEXT REFERENCES clients(id),
    requested_refs TEXT NOT NULL CHECK(
        CASE WHEN json_valid(requested_refs) THEN json_type(requested_refs) = 'array'
             AND json_array_length(requested_refs) > 0 ELSE 0 END
    ),
    allowed_refs TEXT NOT NULL CHECK(
        CASE WHEN json_valid(allowed_refs) THEN json_type(allowed_refs) = 'array' ELSE 0 END
    ),
    decision TEXT NOT NULL CHECK(decision IN ('allowed', 'denied', 'unavailable')),
    mediator_id TEXT CHECK(
        length(mediator_id) BETWEEN 1 AND 128 AND instr(mediator_id, char(0)) = 0
        AND mediator_id NOT GLOB '*[^A-Za-z0-9._:-]*'
    ),
    decision_ref TEXT CHECK(
        length(decision_ref) BETWEEN 1 AND 128 AND instr(decision_ref, char(0)) = 0
        AND decision_ref NOT GLOB '*[^A-Za-z0-9._:-]*'
    ),
    -- Unix timestamps in seconds; freshness at use is checked by the exchange service.
    decided_at INTEGER,
    expires_at INTEGER,
    recorded_at INTEGER NOT NULL CHECK(recorded_at > 0),
    state TEXT NOT NULL CHECK(state IN ('transferred', 'denied', 'unavailable', 'indeterminate')),
    CHECK(
        (decision = 'unavailable' AND mediator_id IS NULL AND decision_ref IS NULL
         AND decided_at IS NULL AND expires_at IS NULL)
        OR (decision IN ('allowed', 'denied') AND mediator_id IS NOT NULL AND decision_ref IS NOT NULL
            AND decided_at IS NOT NULL AND expires_at IS NOT NULL
            AND decided_at > 0 AND expires_at > decided_at AND recorded_at >= decided_at)
    ),
    CHECK(
        (decision = 'unavailable' AND state = 'unavailable' AND CASE WHEN json_valid(allowed_refs) THEN json_array_length(allowed_refs) = 0 ELSE 0 END)
        OR (decision = 'denied' AND state = 'denied' AND CASE WHEN json_valid(allowed_refs) THEN json_array_length(allowed_refs) = 0 ELSE 0 END)
        OR (decision = 'allowed' AND state IN ('transferred', 'unavailable', 'indeterminate')
            AND CASE WHEN json_valid(allowed_refs) THEN json_array_length(allowed_refs) > 0 ELSE 0 END
            AND (state != 'transferred' OR recorded_at < expires_at))
    )
) STRICT;

-- Cross-row scope and set membership cannot be expressed in SQLite CHECK constraints.
CREATE TRIGGER exchange_receipt_scope_insert AFTER INSERT ON exchange_receipts
BEGIN
    SELECT RAISE(ABORT, 'exchange receipt project/client mismatch')
    WHERE NOT EXISTS(SELECT 1 FROM projects WHERE id = NEW.project_id AND client_id IS NEW.client_id);
    SELECT RAISE(ABORT, 'exchange receipt invalid references')
    WHERE EXISTS (
        SELECT 1 FROM json_each(NEW.requested_refs)
        WHERE type != 'text' OR length(value) NOT BETWEEN 1 AND 128
            OR instr(value, char(0)) > 0 OR value GLOB '*[^A-Za-z0-9._:-]*'
    ) OR EXISTS (
        SELECT 1 FROM json_each(NEW.allowed_refs) AS allowed
        WHERE allowed.type != 'text'
            OR NOT EXISTS (SELECT 1 FROM json_each(NEW.requested_refs) WHERE value = allowed.value)
    );
END;

CREATE TRIGGER exchange_receipt_scope_update AFTER UPDATE ON exchange_receipts
BEGIN
    SELECT RAISE(ABORT, 'exchange receipt project/client mismatch')
    WHERE NOT EXISTS(SELECT 1 FROM projects WHERE id = NEW.project_id AND client_id IS NEW.client_id);
    SELECT RAISE(ABORT, 'exchange receipt invalid references')
    WHERE EXISTS (
        SELECT 1 FROM json_each(NEW.requested_refs)
        WHERE type != 'text' OR length(value) NOT BETWEEN 1 AND 128
            OR instr(value, char(0)) > 0 OR value GLOB '*[^A-Za-z0-9._:-]*'
    ) OR EXISTS (
        SELECT 1 FROM json_each(NEW.allowed_refs) AS allowed
        WHERE allowed.type != 'text'
            OR NOT EXISTS (SELECT 1 FROM json_each(NEW.requested_refs) WHERE value = allowed.value)
    );
END;
