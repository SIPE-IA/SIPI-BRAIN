BEGIN;
INSERT INTO users(id,username,password_hash,active,role,insight_technical_author) VALUES
    ('admin','synthetic-admin','not-a-password-hash',1,'admin',0),
    ('editor-a','synthetic-editor-a','not-a-password-hash',1,'programmer',0),
    ('editor-b','synthetic-editor-b','not-a-password-hash',1,'programmer',0),
    ('technical-a','synthetic-technical-a','not-a-password-hash',0,'programmer',1);
INSERT INTO agents(id,name) VALUES ('agent-a','Synthetic A'), ('agent-b','Synthetic B');
INSERT INTO wikis(id,agent_id,name) VALUES
    ('wiki-a','agent-a','Synthetic wiki A'), ('wiki-b','agent-b','Synthetic wiki B');
INSERT INTO wiki_assignments VALUES
    ('editor-a','wiki-a','admin','2000-01-01T00:00:00Z'),
    ('editor-b','wiki-b','admin','2000-01-01T00:00:00Z');

INSERT INTO clients VALUES ('client-a','Synthetic client A'), ('client-b','Synthetic client B');
INSERT INTO projects VALUES
    ('project-a','Synthetic project A','client-a'),
    ('project-b','Synthetic project B','client-b'),
    ('project-global','Synthetic unowned project',NULL);
-- Insert out of ID order to expose implicit ordering assumptions.
INSERT INTO records VALUES
    ('r-020','wiki-a','rfd','Synthetic requisito: sofá','project-a','client-a','rev-020-2',2,'active'),
    ('r-010','wiki-a','note','Synthetic note',NULL,NULL,'rev-010-1',1,'conflicted'),
    ('r-030','wiki-a','decision','Synthetic decision','project-global',NULL,'rev-030-1',1,'active'),
    ('r-090','wiki-b','note','Synthetic private note','project-b','client-b','rev-090-1',1,'active');
INSERT INTO revisions VALUES
    ('rev-010-1','r-010',NULL,'Synthetic note text','editor-a','2000-01-01T00:01:00Z','assumption'),
    ('rev-010-proposed','r-010','rev-010-1','Synthetic proposal','editor-a','2000-01-01T00:02:00Z','decision'),
    ('rev-020-1','r-020',NULL,'Synthetic previous RFD','editor-a','2000-01-01T00:01:00Z','verified_fact'),
    ('rev-020-2','r-020','rev-020-1','Synthetic active RFD','technical-a','2000-01-01T00:03:00Z','verified_fact'),
    ('rev-030-1','r-030',NULL,'Synthetic decision text','editor-a','2000-01-01T00:01:00Z','decision'),
    ('rev-090-1','r-090',NULL,'Synthetic private content','editor-b','2000-01-01T00:01:00Z','assumption');

INSERT INTO record_submissions VALUES ('editor-a','fixture-submission-1','synthetic-submission-hash','r-020');
INSERT INTO original_sources VALUES
    ('src-a','wiki-a','Synthetic original','508fa1f582e5d1bf16df2a005a5b2d5e76f7f114e7dae9291499786efad72841','document','fixture:document-a','project-a','editor-a','2000-01-01T00:00:00Z'),
    ('src-b','wiki-b','Synthetic private original','8d00c4136f14b16bab06cc9b0328837e4b32c2d2385173782405172e229fffda','document','fixture:document-b','project-b','editor-b','2000-01-01T00:00:00Z');
INSERT INTO source_references VALUES ('rev-020-1','src-a','§1'), ('rev-020-2','src-a',NULL);
INSERT INTO record_links VALUES ('r-020','r-030','related');

INSERT INTO wiki_maintenance VALUES ('wiki-a','Synthetic maintenance rule','pending',NULL);
INSERT INTO knowledge_reviews VALUES (6,'rev-020-2','verified','editor-a','2000-01-01T00:04:00Z','');
INSERT INTO wiki_events VALUES
    (11,'event-created','wiki-a','editor-a','record_created','r-020','2000-01-01T00:01:00Z'),
    (23,'event-reviewed','wiki-a','editor-a','knowledge_reviewed','rev-020-2','2000-01-01T00:04:00Z');

INSERT INTO edit_proposals VALUES
    ('proposal-a','r-010','rev-010-1','rev-010-proposed','fixture-proposal-1','synthetic-proposal-hash','editor-a','2000-01-01T00:02:00Z','pending');
INSERT INTO edit_conflicts VALUES
    ('conflict-old','r-020','rev-020-1',1,'resolved'),
    ('conflict-now','r-010','rev-010-1',1,'pending');
INSERT INTO conflict_candidates VALUES ('conflict-now','proposal-a');
INSERT INTO conflict_resolutions VALUES
    ('resolution-old','conflict-old',1,'rev-020-2','admin','2000-01-01T00:03:00Z','Synthetic resolution');

INSERT INTO agent_connections VALUES ('agent-a','synthetic-endpoint','synthetic-agent-a','1');
INSERT INTO insight_principals VALUES ('agent-a','technical-a');
INSERT INTO insight_grants VALUES ('agent-a','client-a','project-a',1,1);
INSERT INTO insight_tasks VALUES ('task-a','agent-a','wiki-a','client-a','project-a',NULL,0);
INSERT INTO insight_record_tasks VALUES ('r-020','task-a','rev-020-2');

INSERT INTO agent_endpoints VALUES
    ('agent-b','example.invalid',443,'https','synthetic-owner','fixture-contract','fixture-authorization');
INSERT INTO exchange_receipts VALUES
    ('receipt-denied','agent-a','wiki-b','agent-b','Synthetic denied exchange','project-global',NULL,
        '["r-090"]','[]','denied','synthetic-mediator','fixture-decision',100,200,101,'denied','[]'),
    ('receipt-transferred','agent-a','wiki-a','agent-b','Synthetic allowed exchange','project-a','client-a',
        '["r-020"]','["r-020"]','allowed','synthetic-mediator','fixture-decision-allowed',100,200,101,'transferred','["r-020"]');
COMMIT;
