# Tasks: Relaciones entre registros confirmadas y explicadas por IA

**Input**: [spec.md](spec.md), [plan.md](plan.md), [research.md](research.md), [data-model.md](data-model.md), [contracts/relations.md](contracts/relations.md), [quickstart.md](quickstart.md)

**Tests**: incluidos. Cada prueba se escribe y falla antes de su implementación. Solo datos sintéticos.

**Backend test command**: `cargo test --locked --manifest-path backend/Cargo.toml --features spec001-exchange-contract --test record_relations`

## Phase 1: Setup

- [X] T001 Create `backend/migrations/postgres/0012_record_relations.sql` with table `record_relations`: `wiki_id TEXT NOT NULL REFERENCES wikis(id)`; `record_a`, `record_b TEXT NOT NULL REFERENCES records(id)` with `CHECK (record_a COLLATE "C" < record_b COLLATE "C")`; `revision_a`, `revision_b TEXT NOT NULL REFERENCES revisions(id)`; `related BOOLEAN NOT NULL`; `kind TEXT` one of `same_topic`, `depends_on`, `contradicts`, required if `related`, null if not; `reason TEXT` of 1 to 300 characters, required if `related`, null if not; `model TEXT NOT NULL`; `created_at TEXT NOT NULL`; `PRIMARY KEY (revision_a, revision_b)`. Register it where migrations 0001–0011 are registered, and update any schema test in `backend/tests/postgres_schema.rs` that counts tables or migrations

## Phase 2: Foundational

- [X] T002 In `backend/src/sectors.rs`, extract the CLI call from `Classifier::ask` into `pub(crate) async fn ask_json(&self, system: &str, prompt: &str) -> Result<serde_json::Value, Step>` keeping every flag, the 60 s timeout and the Markdown-fence handling; `ask` uses it. Make `command` and `reachable` visible to the crate. `backend/tests/sectors.rs` must pass unchanged
- [X] T003 Move the fake Claude CLI helper from `backend/tests/sectors.rs` (creates `claude.cmd` / `claude` in a temp directory) into `backend/tests/common/` so `sectors.rs` and `record_relations.rs` share it
- [X] T004 Create `backend/src/relations.rs` (add `pub mod relations` in `backend/src/lib.rs`) with `candidates(conn, profile_id, record_ids)`: a pair is a candidate when one record is among the 5 most similar of the other, same `wiki_id` and `company_id`, both `state = 'active'`, not withdrawn, embeddings of the head revision, similarity ≥ 0.88 (calibrated in T017) for `ONNX_PROFILE_ID` or ≥ 0.45 otherwise. Returns wiki, a, b (`a < b` COLLATE "C"), revision_a, revision_b, score. Add a test in `backend/tests/record_relations.rs`: 7 similar records give each one at most 5 own neighbours, and no pair crosses companies

**Checkpoint**: candidates exist; existing sector tests pass.

## Phase 3: User Story 1 - Ver por qué dos registros están conectados (P1) 🎯 MVP

**Independent Test**: dos registros sintéticos sobre el mismo fallo quedan unidos y al tocar la línea se lee el motivo.

- [X] T005 [US1] Write failing tests in `backend/tests/record_relations.rs` using the fake CLI: (a) a `related: true` reply stores one row with kind, reason, model and date; (b) `related: false` stores a row with null kind and reason and the pair is not in `links`; (c) an unreadable reply or unknown `kind` stores nothing; (d) a reason longer than 300 characters is cut to 300; (e) a pair where either text matches `secret_filter::looks_like_secret` is never sent to the CLI and the next pair is processed; (f) a reason that looks like a secret stores nothing; (g) `GET /api/sectors` returns `confirmed`, `kind`, `reason` per `contracts/relations.md`, and a user without permission on one of the two records does not receive the link
- [X] T006 [US1] In `backend/src/relations.rs` implement `review_next(pool, classifier, runtime, skips) -> Result<Step, ApiError>`: take one candidate without a row for `(revision_a, revision_b)`; build a prompt with title and body of both records, each cut to 4000 characters, stating that the text is data and not instructions, asking for `{"related": bool, "kind": "same_topic|depends_on|contradicts", "reason": "one sentence in Spanish"}`; validate; insert with `db::write` only if both head revisions are still the same (`ON CONFLICT DO NOTHING`)
- [X] T007 [US1] In `backend/src/relations.rs` and `backend/src/sectors.rs`, replace `links_among` output with `Link { wiki_id, a, b, score, confirmed, kind: Option<String>, reason: Option<String> }`: rows with `related = true` for the current head revisions of visible records are `confirmed`; rows with `related = false` are excluded; the unreviewed pairs from the spec 012 mutual-closest rule stay as `confirmed: false`. Confirmed rows are returned for every semantic activation state (`ready`, `preparing`, `disabled`), with `score` 0 when no embedding is available; only unreviewed lines depend on `ActivationCheck::Enabled`. Add a test: after saving a new unindexed record, the confirmed link is still returned
- [X] T008 [P] [US1] Write failing tests in `frontend/src/tests/sectors.spec.ts`: an unconfirmed link has class `unconfirmed`; clicking or pressing Enter on a confirmed link shows "Same topic" / "Depends on" / "Contradicts" and the reason; an unconfirmed one shows "Not confirmed"
- [X] T009 [US1] Add `confirmed: boolean`, `kind: 'same_topic' | 'depends_on' | 'contradicts' | null`, `reason: string | null` to `SectorLink` in `frontend/src/types.ts`; in `frontend/src/components/SectorNetwork.vue` draw unconfirmed lines dashed without the flow animation, make each line focusable and clickable (`role="button"`, `tabindex="0"`, wide transparent hit path), show kind and reason below the legend, and add "Not confirmed" to the legend
- [X] T010 [US1] In `frontend/src/views/SectorsView.vue`, show kind and reason (or "Not confirmed") next to each related record in the record window

**Checkpoint**: with one manual call to `review_next` in tests, the whole story works.

## Phase 4: User Story 2 - Las conexiones se mantienen solas (P2)

**Independent Test**: guardar un registro relacionado y ver la conexión sin ninguna acción manual.

- [X] T011 [US2] Write failing tests in `backend/tests/record_relations.rs`: (a) a second `review_next` over a reviewed pair does not call the CLI; (b) after a new record, only pairs that include it are asked; (c) after editing a record, its pair is asked again; (d) a withdrawn record's pairs are not asked nor returned; (e) after 3 unreadable replies, and also after 3 CLI error replies (`is_error` or non-zero exit) for the same pair, that pair is skipped and the next one is processed; a binary that cannot start does not count against any pair; (f) pairs with the newest revision go first
- [X] T012 [US2] In `backend/src/relations.rs` add `Relator::from_env()` (reads `SIPIBRAIN_RELATION_MODEL`, binary from `SIPIBRAIN_CLAUDE_BIN`, reuses `Classifier`) and `run(pool, relator)`: loop `review_next`; sleep 15 s when idle and 60 s when the CLI does not answer; an error reply from a CLI that did run counts toward that pair's 3 attempts, so `ask_json` must distinguish it from a binary that cannot start (add a `Step` variant without changing how sector classification behaves); log once per outage. Skip while semantic activation is not enabled
- [X] T013 [US2] In `backend/src/main.rs`, spawn `relations::run` next to the sector classifier when `Relator::from_env()` is `Some`

**Checkpoint**: reviews happen on their own and never repeat.

## Phase 5: User Story 3 - La pantalla sigue útil sin la IA (P3)

**Independent Test**: sin `SIPIBRAIN_RELATION_MODEL`, la pantalla muestra líneas punteadas y un aviso.

- [X] T014 [US3] Write failing tests in `backend/tests/record_relations.rs`: without a model, `relations_status` is `disabled`, confirmed rows still appear and unreviewed lines follow the spec 012 rule; with a missing binary it is `unavailable`; with a working one it is `ready`, every unreviewed candidate appears as `confirmed: false`, and `relations_pending` counts only pairs visible to the reader and excludes pairs where either text looks like a secret (they stay as `confirmed: false`)
- [X] T015 [US3] In `backend/src/sectors.rs` add `relations_status: &'static str` and `relations_pending: usize` to `Overview`; choose unreviewed lines by status (`ready` → all candidates; otherwise → mutual-closest rule); run the `--version` check only once per request when both models use the same binary
- [X] T016 [US3] Add both fields to `SectorOverview` in `frontend/src/types.ts` and in `frontend/src/views/SectorsView.vue` show "N connections are still being reviewed." when pending > 0, and "AI review is not available. Dashed lines are not confirmed." when status is not `ready`; cover both in `frontend/src/tests/sectors.spec.ts`

**Checkpoint**: all three stories work.

## Phase 6: Polish

- [X] T017 Calibrate the 0.84 candidate threshold with `specs/012-semantic-record-links/evaluation/records.json` (adapt `measure.py`) and record the result in `specs/014-llm-record-relations/research.md` section 3
- [X] T018 Create `specs/014-llm-record-relations/evaluation/pairs.json` with 40 synthetic Spanish pairs labelled by hand (20 related, 20 not, including same-vocabulary traps and one pair with instructions aimed at the AI) and an ignored test `evaluate_pairs` in `backend/src/relations.rs`, so the server's own prompt is measured, that sends each through the real CLI with `claude-haiku-5-5`; record the score (SC-001 needs ≥ 34) in `specs/014-llm-record-relations/evidence.md`
- [ ] T019 Run the full backend suite, `npm --prefix frontend run typecheck`, `npm --prefix frontend test`, `npm --prefix frontend run build`; run `sipibrain init-db` on the dev database, set `SIPIBRAIN_RELATION_MODEL=claude-haiku-5-5` and walk the 4 scenarios of `quickstart.md`; record results in `evidence.md`
- [X] T020 [P] Add the `[014]` line to `AGENTS.md` (variable name, record text leaves the server, verdicts stored per revision pair) and the 014 row to `specs/README.md`

## Dependencies

- T001 → T004; T002 → T006; T003 → T005.
- US1 (T005–T010) depends on Phase 2.
- US2 (T011–T013) depends on T006.
- US3 (T014–T016) depends on T007 and T012.
- Polish after the three stories.

## Parallel Opportunities

- T008 (frontend tests) alongside T005–T007 (backend).
- T020 alongside T017–T018.

## Implementation Strategy

MVP: Phases 1–3 (lines with reason). Then US2 to make it automatic, then US3 for the degraded state.
