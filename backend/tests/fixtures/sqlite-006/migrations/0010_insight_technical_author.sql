-- Existing accounts default to human; only newly provisioned users can be technical.
ALTER TABLE users ADD COLUMN insight_technical_author INTEGER NOT NULL DEFAULT 0
    CHECK(insight_technical_author IN (0,1)
          AND (insight_technical_author=0 OR (active=0 AND role='programmer')));

CREATE TRIGGER insight_technical_author_identity_immutable
BEFORE UPDATE OF insight_technical_author ON users
WHEN NEW.insight_technical_author<>OLD.insight_technical_author
BEGIN SELECT RAISE(ABORT,'technical author designation is immutable'); END;

CREATE TRIGGER insight_principal_requires_technical_author
BEFORE INSERT ON insight_principals
WHEN NOT EXISTS (SELECT 1 FROM users WHERE id=NEW.author_id AND insight_technical_author=1)
BEGIN SELECT RAISE(ABORT,'dedicated technical author required'); END;
