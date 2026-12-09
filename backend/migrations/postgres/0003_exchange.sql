CREATE TABLE agent_endpoints (
    agent_id TEXT PRIMARY KEY REFERENCES agents(id),
    destination TEXT NOT NULL CHECK (
        length(destination) BETWEEN 1 AND 253 AND destination COLLATE "C" !~ '[^A-Za-z0-9._:-]'
    ),
    port INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    protocol TEXT NOT NULL CHECK (protocol COLLATE "C" ~ '^[a-z][a-z0-9+.-]{0,31}$'),
    responsible_id TEXT NOT NULL CHECK (
        length(responsible_id) BETWEEN 1 AND 128 AND responsible_id COLLATE "C" !~ '[^A-Za-z0-9._:-]'
    ),
    contract_ref TEXT NOT NULL CHECK (
        length(contract_ref) BETWEEN 1 AND 128 AND contract_ref COLLATE "C" !~ '[^A-Za-z0-9._:-]'
    ),
    authorization_ref TEXT NOT NULL CHECK (
        length(authorization_ref) BETWEEN 1 AND 128 AND authorization_ref COLLATE "C" !~ '[^A-Za-z0-9._:-]'
    )
);

CREATE TABLE exchange_receipts (
    id TEXT PRIMARY KEY,
    requester_id TEXT NOT NULL REFERENCES agents(id),
    origin_wiki_id TEXT NOT NULL REFERENCES wikis(id),
    recipient_id TEXT NOT NULL REFERENCES agents(id),
    purpose TEXT NOT NULL CHECK (length(purpose) <= 256 AND length(trim(purpose)) > 0),
    project_id TEXT NOT NULL REFERENCES projects(id),
    client_id TEXT REFERENCES clients(id),
    -- Import must preserve the original serialization as well as reference order.
    requested_refs TEXT NOT NULL,
    allowed_refs TEXT NOT NULL,
    decision TEXT NOT NULL CHECK (decision IN ('allowed', 'denied', 'unavailable')),
    mediator_id TEXT CHECK (length(mediator_id) BETWEEN 1 AND 128 AND mediator_id COLLATE "C" !~ '[^A-Za-z0-9._:-]'),
    decision_ref TEXT CHECK (length(decision_ref) BETWEEN 1 AND 128 AND decision_ref COLLATE "C" !~ '[^A-Za-z0-9._:-]'),
    decided_at BIGINT,
    expires_at BIGINT,
    recorded_at BIGINT NOT NULL CHECK (recorded_at > 0),
    state TEXT NOT NULL CHECK (state IN ('transferred', 'denied', 'unavailable', 'indeterminate')),
    delivered_refs TEXT NOT NULL DEFAULT '[]',
    CHECK (
        (decision = 'unavailable' AND state = 'unavailable' AND mediator_id IS NULL AND decision_ref IS NULL
         AND decided_at IS NULL AND expires_at IS NULL)
        OR (decision IN ('allowed', 'denied') AND mediator_id IS NOT NULL AND decision_ref IS NOT NULL
            AND decided_at IS NOT NULL AND expires_at IS NOT NULL
            AND decided_at > 0 AND expires_at > decided_at AND recorded_at >= decided_at)
    ),
    CHECK (
        (decision = 'unavailable' AND state = 'unavailable')
        OR (decision = 'denied' AND state = 'denied')
        OR (decision = 'allowed' AND state IN ('transferred', 'unavailable', 'indeterminate')
            AND (state <> 'transferred' OR recorded_at < expires_at))
    )
);

CREATE FUNCTION validate_exchange_receipt() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    requested JSON;
    allowed JSON;
    delivered JSON;
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM projects WHERE id = NEW.project_id AND client_id IS NOT DISTINCT FROM NEW.client_id
    ) THEN
        RAISE EXCEPTION 'exchange receipt project/client mismatch' USING ERRCODE = '23514';
    END IF;

    IF NOT (NEW.requested_refs IS JSON ARRAY AND NEW.allowed_refs IS JSON ARRAY AND NEW.delivered_refs IS JSON ARRAY) THEN
        RAISE EXCEPTION 'exchange receipt references must be JSON arrays' USING ERRCODE = '23514';
    END IF;
    requested := NEW.requested_refs::JSON;
    allowed := NEW.allowed_refs::JSON;
    delivered := NEW.delivered_refs::JSON;

    IF json_array_length(requested) = 0
        OR (NEW.decision = 'allowed') <> (json_array_length(allowed) > 0)
        OR (NEW.state <> 'transferred' AND json_array_length(delivered) > 0)
        OR EXISTS (
            SELECT 1 FROM json_array_elements(requested) AS item(value)
            WHERE json_typeof(item.value) <> 'string'
                OR length(item.value #>> '{}') NOT BETWEEN 1 AND 128
                OR (item.value #>> '{}') COLLATE "C" ~ '[^A-Za-z0-9._:-]'
        )
        OR EXISTS (
            SELECT 1 FROM json_array_elements(allowed) AS item(value)
            WHERE json_typeof(item.value) <> 'string' OR NOT EXISTS (
                SELECT 1 FROM json_array_elements_text(requested) AS candidate(value)
                WHERE candidate.value = item.value #>> '{}'
            )
        )
        OR EXISTS (
            SELECT 1 FROM json_array_elements(delivered) AS item(value)
            WHERE json_typeof(item.value) <> 'string' OR NOT EXISTS (
                SELECT 1 FROM json_array_elements_text(allowed) AS candidate(value)
                WHERE candidate.value = item.value #>> '{}'
            )
        )
    THEN
        RAISE EXCEPTION 'exchange receipt invalid references' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER exchange_receipt_scope
    BEFORE INSERT OR UPDATE ON exchange_receipts
    FOR EACH ROW EXECUTE FUNCTION validate_exchange_receipt();
