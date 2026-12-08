use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool, ValueRef};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Text,
    Bool,
    Int32,
    Int64,
    Bytes,
}

impl ColumnKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Bool => "bool",
            Self::Int32 => "int32",
            Self::Int64 => "int64",
            Self::Bytes => "bytes",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ColumnSpec {
    pub name: &'static str,
    pub kind: ColumnKind,
    pub min_schema_version: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct TableSpec {
    pub name: &'static str,
    pub min_schema_version: i64,
    pub primary_key: &'static [&'static str],
    pub identity_column: Option<&'static str>,
    pub topological_parent: Option<(&'static str, &'static str)>,
    pub columns: &'static [ColumnSpec],
}

impl TableSpec {
    pub fn columns_for_version(&self, schema_version: i64) -> Vec<ColumnSpec> {
        self.columns
            .iter()
            .copied()
            .filter(|c| c.min_schema_version <= schema_version)
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypedValue {
    Null,
    Text(String),
    Bool(bool),
    Int32(i32),
    Int64(i64),
    Bytes(Vec<u8>),
}

impl TypedValue {
    pub fn update_hash(&self, hasher: &mut Sha256) {
        match self {
            Self::Null => {
                hasher.update(b"N|");
            }
            Self::Text(v) => {
                hasher.update(b"T|");
                hasher.update((v.len() as u64).to_be_bytes());
                hasher.update(v.as_bytes());
                hasher.update(b"|");
            }
            Self::Bool(v) => {
                hasher.update(if *v { b"B|1|" } else { b"B|0|" });
            }
            Self::Int32(v) => {
                hasher.update(b"I32|");
                hasher.update(v.to_be_bytes());
                hasher.update(b"|");
            }
            Self::Int64(v) => {
                hasher.update(b"I64|");
                hasher.update(v.to_be_bytes());
                hasher.update(b"|");
            }
            Self::Bytes(v) => {
                hasher.update(b"Y|");
                hasher.update((v.len() as u64).to_be_bytes());
                hasher.update(v);
                hasher.update(b"|");
            }
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn key_component(&self) -> String {
        match self {
            Self::Null => "<NULL>".to_owned(),
            Self::Text(s) => format!("T:{}:{s}", s.len()),
            Self::Bool(b) => format!("B:{b}"),
            Self::Int32(n) => format!("I32:{n}"),
            Self::Int64(n) => format!("I64:{n}"),
            Self::Bytes(b) => format!("Y:{}:{}", b.len(), hex::encode(b)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedRow {
    pub values: Vec<TypedValue>,
}

/// Engine, SQLx, and transient session tables explicitly excluded from business migration.
pub const EXCLUDED_SOURCE_TABLES: &[&str] = &[
    "_sqlx_migrations",
    "sqlite_sequence",
    "tower_sessions",
];

const fn col(name: &'static str, kind: ColumnKind, min_schema_version: i64) -> ColumnSpec {
    ColumnSpec {
        name,
        kind,
        min_schema_version,
    }
}

/// Exhaustive manifest of every persistent business table in strict dependency order.
/// Circular `records.head_revision_id -> revisions(record_id, id)` is handled via
/// `SET CONSTRAINTS ALL DEFERRED`, and `revisions.parent_revision_id` is topologically sorted.
pub const BUSINESS_TABLES: &[TableSpec] = &[
    TableSpec {
        name: "users",
        min_schema_version: 1,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 1),
            col("username", ColumnKind::Text, 1),
            col("password_hash", ColumnKind::Text, 1),
            col("active", ColumnKind::Bool, 1),
            col("role", ColumnKind::Text, 1),
            col("insight_technical_author", ColumnKind::Bool, 10),
        ],
    },
    TableSpec {
        name: "agents",
        min_schema_version: 2,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 2),
            col("name", ColumnKind::Text, 2),
            col("active", ColumnKind::Bool, 2),
            col("port", ColumnKind::Int32, 19),
            col("connection_type", ColumnKind::Text, 20),
            col("ready_url", ColumnKind::Text, 20),
            col("nexus_status", ColumnKind::Text, 20),
            col("source_origin", ColumnKind::Text, 20),
            col("last_detected_at", ColumnKind::Text, 20),
        ],
    },
    TableSpec {
        name: "wikis",
        min_schema_version: 2,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 2),
            col("agent_id", ColumnKind::Text, 2),
            col("name", ColumnKind::Text, 2),
        ],
    },
    TableSpec {
        name: "wiki_assignments",
        min_schema_version: 2,
        primary_key: &["user_id", "wiki_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("user_id", ColumnKind::Text, 2),
            col("wiki_id", ColumnKind::Text, 2),
            col("assigned_by", ColumnKind::Text, 2),
            col("assigned_at", ColumnKind::Text, 2),
        ],
    },
    TableSpec {
        name: "clients",
        min_schema_version: 3,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 3),
            col("display_name", ColumnKind::Text, 3),
        ],
    },
    TableSpec {
        name: "projects",
        min_schema_version: 3,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 3),
            col("name", ColumnKind::Text, 3),
            col("client_id", ColumnKind::Text, 3),
        ],
    },
    TableSpec {
        name: "company_permission_managers",
        min_schema_version: 16,
        primary_key: &["user_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("user_id", ColumnKind::Text, 16),
            col("designated_at", ColumnKind::Text, 16),
            col("designation_ref", ColumnKind::Text, 16),
            col("active", ColumnKind::Bool, 16),
        ],
    },
    TableSpec {
        name: "company_compartments",
        min_schema_version: 16,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 16),
            col("wiki_id", ColumnKind::Text, 16),
            col("company_id", ColumnKind::Text, 16),
            col("display_name", ColumnKind::Text, 16),
            col("created_at", ColumnKind::Text, 16),
        ],
    },
    TableSpec {
        name: "records",
        min_schema_version: 3,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 3),
            col("wiki_id", ColumnKind::Text, 3),
            col("kind", ColumnKind::Text, 3),
            col("title", ColumnKind::Text, 3),
            col("project_id", ColumnKind::Text, 3),
            col("client_id", ColumnKind::Text, 3),
            col("head_revision_id", ColumnKind::Text, 3),
            col("generation", ColumnKind::Int32, 3),
            col("state", ColumnKind::Text, 3),
            col("company_id", ColumnKind::Text, 19),
        ],
    },
    TableSpec {
        name: "revisions",
        min_schema_version: 3,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: Some(("id", "parent_revision_id")),
        columns: &[
            col("id", ColumnKind::Text, 3),
            col("record_id", ColumnKind::Text, 3),
            col("parent_revision_id", ColumnKind::Text, 3),
            col("body_markdown", ColumnKind::Text, 3),
            col("author_id", ColumnKind::Text, 3),
            col("created_at", ColumnKind::Text, 3),
            col("epistemic_kind", ColumnKind::Text, 3),
            col("author_agent_id", ColumnKind::Text, 15),
        ],
    },
    TableSpec {
        name: "record_submissions",
        min_schema_version: 3,
        primary_key: &["author_id", "submission_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("author_id", ColumnKind::Text, 3),
            col("submission_id", ColumnKind::Text, 3),
            col("payload_hash", ColumnKind::Text, 3),
            col("record_id", ColumnKind::Text, 3),
        ],
    },
    TableSpec {
        name: "original_sources",
        min_schema_version: 4,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 4),
            col("wiki_id", ColumnKind::Text, 4),
            col("body", ColumnKind::Text, 4),
            col("content_hash", ColumnKind::Text, 4),
            col("origin_kind", ColumnKind::Text, 4),
            col("origin_ref", ColumnKind::Text, 4),
            col("project_id", ColumnKind::Text, 4),
            col("contributor_id", ColumnKind::Text, 4),
            col("received_at", ColumnKind::Text, 4),
        ],
    },
    TableSpec {
        name: "source_references",
        min_schema_version: 4,
        primary_key: &["revision_id", "source_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("revision_id", ColumnKind::Text, 4),
            col("source_id", ColumnKind::Text, 4),
            col("locator", ColumnKind::Text, 4),
        ],
    },
    TableSpec {
        name: "record_links",
        min_schema_version: 4,
        primary_key: &["source_record_id", "target_record_id", "relation"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("source_record_id", ColumnKind::Text, 4),
            col("target_record_id", ColumnKind::Text, 4),
            col("relation", ColumnKind::Text, 4),
        ],
    },
    TableSpec {
        name: "wiki_maintenance",
        min_schema_version: 5,
        primary_key: &["wiki_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("wiki_id", ColumnKind::Text, 5),
            col("rules", ColumnKind::Text, 5),
            col("status", ColumnKind::Text, 5),
            col("reviewed_at", ColumnKind::Text, 5),
        ],
    },
    TableSpec {
        name: "knowledge_reviews",
        min_schema_version: 5,
        primary_key: &["sequence"],
        identity_column: Some("sequence"),
        topological_parent: None,
        columns: &[
            col("sequence", ColumnKind::Int64, 5),
            col("revision_id", ColumnKind::Text, 5),
            col("result", ColumnKind::Text, 5),
            col("reviewer_id", ColumnKind::Text, 5),
            col("reviewed_at", ColumnKind::Text, 5),
            col("note", ColumnKind::Text, 5),
        ],
    },
    TableSpec {
        name: "wiki_events",
        min_schema_version: 5,
        primary_key: &["sequence"],
        identity_column: Some("sequence"),
        topological_parent: None,
        columns: &[
            col("sequence", ColumnKind::Int64, 5),
            col("id", ColumnKind::Text, 5),
            col("wiki_id", ColumnKind::Text, 5),
            col("actor_id", ColumnKind::Text, 5),
            col("action", ColumnKind::Text, 5),
            col("reference_id", ColumnKind::Text, 5),
            col("created_at", ColumnKind::Text, 5),
        ],
    },
    TableSpec {
        name: "edit_proposals",
        min_schema_version: 6,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 6),
            col("record_id", ColumnKind::Text, 6),
            col("base_revision_id", ColumnKind::Text, 6),
            col("proposed_revision_id", ColumnKind::Text, 6),
            col("submission_id", ColumnKind::Text, 6),
            col("payload_hash", ColumnKind::Text, 6),
            col("author_id", ColumnKind::Text, 6),
            col("created_at", ColumnKind::Text, 6),
            col("state", ColumnKind::Text, 6),
        ],
    },
    TableSpec {
        name: "edit_conflicts",
        min_schema_version: 6,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 6),
            col("record_id", ColumnKind::Text, 6),
            col("base_revision_id", ColumnKind::Text, 6),
            col("generation", ColumnKind::Int32, 6),
            col("state", ColumnKind::Text, 6),
        ],
    },
    TableSpec {
        name: "conflict_candidates",
        min_schema_version: 6,
        primary_key: &["conflict_id", "proposal_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("conflict_id", ColumnKind::Text, 6),
            col("proposal_id", ColumnKind::Text, 6),
        ],
    },
    TableSpec {
        name: "conflict_resolutions",
        min_schema_version: 6,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 6),
            col("conflict_id", ColumnKind::Text, 6),
            col("expected_generation", ColumnKind::Int32, 6),
            col("result_revision_id", ColumnKind::Text, 6),
            col("administrator_id", ColumnKind::Text, 6),
            col("created_at", ColumnKind::Text, 6),
            col("reason", ColumnKind::Text, 6),
        ],
    },
    TableSpec {
        name: "agent_connections",
        min_schema_version: 7,
        primary_key: &["agent_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("agent_id", ColumnKind::Text, 7),
            col("destination_id", ColumnKind::Text, 7),
            col("expected_identity", ColumnKind::Text, 7),
            col("revision", ColumnKind::Text, 7),
        ],
    },
    TableSpec {
        name: "insight_principals",
        min_schema_version: 9,
        primary_key: &["agent_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("agent_id", ColumnKind::Text, 9),
            col("author_id", ColumnKind::Text, 9),
        ],
    },
    TableSpec {
        name: "insight_grants",
        min_schema_version: 9,
        primary_key: &["agent_id", "client_id", "project_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("agent_id", ColumnKind::Text, 9),
            col("client_id", ColumnKind::Text, 9),
            col("project_id", ColumnKind::Text, 9),
            col("can_read", ColumnKind::Bool, 9),
            col("can_write", ColumnKind::Bool, 9),
        ],
    },
    TableSpec {
        name: "insight_tasks",
        min_schema_version: 9,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 9),
            col("agent_id", ColumnKind::Text, 9),
            col("wiki_id", ColumnKind::Text, 9),
            col("client_id", ColumnKind::Text, 9),
            col("project_id", ColumnKind::Text, 9),
            col("observed_models", ColumnKind::Text, 9),
            col("total_tokens", ColumnKind::Int32, 9),
        ],
    },
    TableSpec {
        name: "insight_record_tasks",
        min_schema_version: 9,
        primary_key: &["record_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("record_id", ColumnKind::Text, 9),
            col("task_id", ColumnKind::Text, 9),
            col("revision_id", ColumnKind::Text, 9),
        ],
    },
    TableSpec {
        name: "agent_endpoints",
        min_schema_version: 12,
        primary_key: &["agent_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("agent_id", ColumnKind::Text, 12),
            col("destination", ColumnKind::Text, 12),
            col("port", ColumnKind::Int32, 12),
            col("protocol", ColumnKind::Text, 12),
            col("responsible_id", ColumnKind::Text, 12),
            col("contract_ref", ColumnKind::Text, 12),
            col("authorization_ref", ColumnKind::Text, 12),
        ],
    },
    TableSpec {
        name: "exchange_receipts",
        min_schema_version: 12,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 12),
            col("requester_id", ColumnKind::Text, 12),
            col("origin_wiki_id", ColumnKind::Text, 12),
            col("recipient_id", ColumnKind::Text, 12),
            col("purpose", ColumnKind::Text, 12),
            col("project_id", ColumnKind::Text, 12),
            col("client_id", ColumnKind::Text, 12),
            col("requested_refs", ColumnKind::Text, 12),
            col("allowed_refs", ColumnKind::Text, 12),
            col("decision", ColumnKind::Text, 12),
            col("mediator_id", ColumnKind::Text, 12),
            col("decision_ref", ColumnKind::Text, 12),
            col("decided_at", ColumnKind::Int64, 12),
            col("expires_at", ColumnKind::Int64, 12),
            col("recorded_at", ColumnKind::Int64, 12),
            col("state", ColumnKind::Text, 12),
            col("delivered_refs", ColumnKind::Text, 13),
        ],
    },
    TableSpec {
        name: "secret_reservations",
        min_schema_version: 14,
        primary_key: &["creator_id", "name"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("creator_id", ColumnKind::Text, 14),
            col("name", ColumnKind::Text, 14),
            col("target", ColumnKind::Text, 14),
            col("state", ColumnKind::Text, 14),
        ],
    },
    TableSpec {
        name: "company_permissions",
        min_schema_version: 16,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 16),
            col("subject_kind", ColumnKind::Text, 16),
            col("subject_id", ColumnKind::Text, 16),
            col("wiki_id", ColumnKind::Text, 16),
            col("company_id", ColumnKind::Text, 16),
            col("project_id", ColumnKind::Text, 16),
            col("action", ColumnKind::Text, 16),
            col("purpose", ColumnKind::Text, 16),
            col("granted_by", ColumnKind::Text, 16),
            col("granted_at", ColumnKind::Int64, 16),
            col("expires_at", ColumnKind::Int64, 16),
            col("revoked_at", ColumnKind::Int64, 16),
        ],
    },
    TableSpec {
        name: "company_fragments",
        min_schema_version: 16,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 16),
            col("wiki_id", ColumnKind::Text, 16),
            col("company_id", ColumnKind::Text, 16),
            col("project_id", ColumnKind::Text, 16),
            col("record_id", ColumnKind::Text, 16),
            col("revision_id", ColumnKind::Text, 16),
            col("projected_text", ColumnKind::Text, 16),
            col("projection_hash", ColumnKind::Text, 16),
            col("classification", ColumnKind::Text, 16),
            col("created_by", ColumnKind::Text, 16),
            col("created_at", ColumnKind::Text, 16),
        ],
    },
    TableSpec {
        name: "nexus_exchange_decisions",
        min_schema_version: 16,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 16),
            col("request_id", ColumnKind::Text, 16),
            col("context_id", ColumnKind::Text, 16),
            col("requester_agent_id", ColumnKind::Text, 16),
            col("origin_wiki_id", ColumnKind::Text, 16),
            col("recipient_agent_id", ColumnKind::Text, 16),
            col("company_id", ColumnKind::Text, 16),
            col("project_id", ColumnKind::Text, 16),
            col("purpose", ColumnKind::Text, 16),
            col("allowed_fragment_ids", ColumnKind::Text, 16),
            col("manifest_hash", ColumnKind::Text, 16),
            col("authority_ref", ColumnKind::Text, 16),
            col("decided_at", ColumnKind::Int64, 16),
            col("expires_at", ColumnKind::Int64, 16),
            col("revoked_at", ColumnKind::Int64, 16),
        ],
    },
    TableSpec {
        name: "nexus_deliveries",
        min_schema_version: 16,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 16),
            col("request_id", ColumnKind::Text, 16),
            col("context_id", ColumnKind::Text, 16),
            col("decision_id", ColumnKind::Text, 16),
            col("recipient_agent_id", ColumnKind::Text, 16),
            col("manifest_hash", ColumnKind::Text, 16),
            col("state", ColumnKind::Text, 16),
            col("receipt_event_id", ColumnKind::Text, 16),
            col("receipt_conversation_ref", ColumnKind::Text, 16),
            col("receipt_signature_ref", ColumnKind::Text, 16),
            col("confirmed_at", ColumnKind::Int64, 16),
            col("updated_at", ColumnKind::Int64, 16),
        ],
    },
    TableSpec {
        name: "private_experiences",
        min_schema_version: 17,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 17),
            col("owner_agent_id", ColumnKind::Text, 17),
            col("company_id", ColumnKind::Text, 17),
            col("project_id", ColumnKind::Text, 17),
            col("title", ColumnKind::Text, 17),
            col("body_markdown", ColumnKind::Text, 17),
            col("epistemic_kind", ColumnKind::Text, 17),
            col("origin_kind", ColumnKind::Text, 17),
            col("origin_ref", ColumnKind::Text, 17),
            col("author_id", ColumnKind::Text, 17),
            col("created_at", ColumnKind::Text, 17),
            col("state", ColumnKind::Text, 17),
            col("review_status", ColumnKind::Text, 17),
        ],
    },
    TableSpec {
        name: "global_publication_approvers",
        min_schema_version: 18,
        primary_key: &["user_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("user_id", ColumnKind::Text, 18),
            col("designated_at", ColumnKind::Text, 18),
            col("designation_ref", ColumnKind::Text, 18),
            col("active", ColumnKind::Bool, 18),
        ],
    },
    TableSpec {
        name: "global_pattern_candidates",
        min_schema_version: 18,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 18),
            col("title", ColumnKind::Text, 18),
            col("generalized_body", ColumnKind::Text, 18),
            col("epistemic_kind", ColumnKind::Text, 18),
            col("submitted_by", ColumnKind::Text, 18),
            col("submitted_at", ColumnKind::Text, 18),
            col("contains_private_or_company_info", ColumnKind::Bool, 18),
            col("status", ColumnKind::Text, 18),
            col("sanitization_note", ColumnKind::Text, 18),
            col("published_pattern_id", ColumnKind::Text, 18),
        ],
    },
    TableSpec {
        name: "global_publication_decisions",
        min_schema_version: 18,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 18),
            col("candidate_id", ColumnKind::Text, 18),
            col("approver_id", ColumnKind::Text, 18),
            col("decision", ColumnKind::Text, 18),
            col("reason", ColumnKind::Text, 18),
            col("decided_at", ColumnKind::Text, 18),
        ],
    },
    TableSpec {
        name: "global_patterns",
        min_schema_version: 18,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 18),
            col("title", ColumnKind::Text, 18),
            col("body_markdown", ColumnKind::Text, 18),
            col("epistemic_kind", ColumnKind::Text, 18),
            col("published_at", ColumnKind::Text, 18),
            col("approved_by", ColumnKind::Text, 18),
            col("status", ColumnKind::Text, 18),
            col("version", ColumnKind::Int32, 18),
        ],
    },
    TableSpec {
        name: "layer_governance_rules",
        min_schema_version: 19,
        primary_key: &["layer_key"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("layer_key", ColumnKind::Text, 19),
            col("title", ColumnKind::Text, 19),
            col("criteria_summary", ColumnKind::Text, 19),
            col("examples_text", ColumnKind::Text, 19),
            col("updated_by", ColumnKind::Text, 19),
            col("updated_at", ColumnKind::Text, 19),
        ],
    },
    TableSpec {
        name: "nexus_detection_config",
        min_schema_version: 20,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Int32, 20),
            col("nexus_root_path", ColumnKind::Text, 20),
            col("nexus_data_dir", ColumnKind::Text, 20),
            col("resolved_registry_path", ColumnKind::Text, 20),
            col("last_detected_at", ColumnKind::Text, 20),
            col("last_status", ColumnKind::Text, 20),
            col("last_error_code", ColumnKind::Text, 20),
            col("last_summary_added", ColumnKind::Int32, 20),
            col("last_summary_updated", ColumnKind::Int32, 20),
            col("last_summary_revoked", ColumnKind::Int32, 20),
            col("last_summary_total", ColumnKind::Int32, 20),
            col("updated_by", ColumnKind::Text, 20),
            col("updated_at", ColumnKind::Text, 20),
        ],
    },
    TableSpec {
        name: "insight_human_project_permissions",
        min_schema_version: 21,
        primary_key: &["user_id", "wiki_id", "client_id", "project_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("user_id", ColumnKind::Text, 21),
            col("wiki_id", ColumnKind::Text, 21),
            col("client_id", ColumnKind::Text, 21),
            col("project_id", ColumnKind::Text, 21),
            col("granted_by", ColumnKind::Text, 21),
            col("granted_at", ColumnKind::Text, 21),
            col("revoked_at", ColumnKind::Text, 21),
            col("active", ColumnKind::Bool, 21),
        ],
    },
    TableSpec {
        name: "insight_pending_questions",
        min_schema_version: 21,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 21),
            col("task_id", ColumnKind::Text, 21),
            col("wiki_id", ColumnKind::Text, 21),
            col("client_id", ColumnKind::Text, 21),
            col("project_id", ColumnKind::Text, 21),
            col("author_id", ColumnKind::Text, 21),
            col("submission_id", ColumnKind::Text, 21),
            col("payload_hash", ColumnKind::Text, 21),
            col("question_text", ColumnKind::Text, 21),
            col("origin_ref", ColumnKind::Text, 21),
            col("created_at", ColumnKind::Text, 21),
            col("state", ColumnKind::Text, 21),
        ],
    },
    TableSpec {
        name: "insight_decision_disputes",
        min_schema_version: 21,
        primary_key: &["id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("id", ColumnKind::Text, 21),
            col("record_id", ColumnKind::Text, 21),
            col("disputed_revision_id", ColumnKind::Text, 21),
            col("task_id", ColumnKind::Text, 21),
            col("wiki_id", ColumnKind::Text, 21),
            col("client_id", ColumnKind::Text, 21),
            col("project_id", ColumnKind::Text, 21),
            col("author_id", ColumnKind::Text, 21),
            col("submission_id", ColumnKind::Text, 21),
            col("payload_hash", ColumnKind::Text, 21),
            col("original_source_ids", ColumnKind::Text, 21),
            col("contradicting_source_ids", ColumnKind::Text, 21),
            col("note", ColumnKind::Text, 21),
            col("created_at", ColumnKind::Text, 21),
            col("state", ColumnKind::Text, 21),
        ],
    },
    TableSpec {
        name: "insight_revision_submissions",
        min_schema_version: 21,
        primary_key: &["author_id", "submission_id"],
        identity_column: None,
        topological_parent: None,
        columns: &[
            col("author_id", ColumnKind::Text, 21),
            col("submission_id", ColumnKind::Text, 21),
            col("payload_hash", ColumnKind::Text, 21),
            col("record_id", ColumnKind::Text, 21),
            col("outcome", ColumnKind::Text, 21),
            col("revision_id", ColumnKind::Text, 21),
            col("dispute_id", ColumnKind::Text, 21),
            col("task_id", ColumnKind::Text, 21),
        ],
    },
];

pub fn tables_for_schema(schema_version: i64) -> Vec<&'static TableSpec> {
    BUSINESS_TABLES
        .iter()
        .filter(|t| t.min_schema_version <= schema_version)
        .collect()
}

pub fn mapping_fingerprint(schema_version: i64) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("sipibrain-mapping-v1|schema={schema_version}\n").as_bytes());
    for table in tables_for_schema(schema_version) {
        hasher.update(format!("T:{}:pk={}:", table.name, table.primary_key.join(",")).as_bytes());
        for col in table.columns_for_version(schema_version) {
            hasher.update(format!("{}={};", col.name, col.kind.label()).as_bytes());
        }
        hasher.update(b"\n");
    }
    hex::encode(hasher.finalize())
}

#[derive(Debug)]
pub struct MappingError {
    pub code: &'static str,
    pub message: String,
}

impl MappingError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for MappingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for MappingError {}

/// Verifies every SQLite table and every column is explicitly classified by the manifest.
/// Rejects any unknown/unclassified table or column, and any missing expected table/column.
pub async fn validate_source_schema_classification(
    sqlite: &SqlitePool,
    schema_version: i64,
) -> Result<Vec<&'static TableSpec>, MappingError> {
    let expected_tables = tables_for_schema(schema_version);
    let expected_names: HashSet<&str> = expected_tables.iter().map(|t| t.name).collect();
    let excluded_names: HashSet<&str> = EXCLUDED_SOURCE_TABLES.iter().copied().collect();

    let found_tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )
    .fetch_all(sqlite)
    .await
    .map_err(|_| MappingError::new("source_schema_read_failed", "Failed to read SQLite table list"))?;

    let mut found_business: BTreeSet<String> = BTreeSet::new();
    for name in found_tables {
        if excluded_names.contains(name.as_str()) {
            continue;
        }
        if !expected_names.contains(name.as_str()) {
            return Err(MappingError::new(
                "unclassified_table",
                format!("Unclassified persistent table found in SQLite source: {name}"),
            ));
        }
        found_business.insert(name);
    }

    for table in &expected_tables {
        if !found_business.contains(table.name) {
            return Err(MappingError::new(
                "missing_expected_table",
                format!("Expected persistent table missing from SQLite source: {}", table.name),
            ));
        }
        let pragma = format!("PRAGMA table_info(\"{}\")", table.name);
        let rows = sqlx::query(&pragma)
            .fetch_all(sqlite)
            .await
            .map_err(|_| {
                MappingError::new(
                    "source_column_read_failed",
                    format!("Failed to inspect columns for table {}", table.name),
                )
            })?;
        let found_cols: BTreeSet<String> = rows
            .iter()
            .map(|r| r.get::<String, _>("name"))
            .collect();
        let expected_cols: BTreeSet<String> = table
            .columns_for_version(schema_version)
            .into_iter()
            .map(|c| c.name.to_owned())
            .collect();

        for col in &found_cols {
            if !expected_cols.contains(col) {
                return Err(MappingError::new(
                    "unclassified_column",
                    format!("Unclassified column {}.{} in SQLite source", table.name, col),
                ));
            }
        }
        for col in &expected_cols {
            if !found_cols.contains(col) {
                return Err(MappingError::new(
                    "missing_expected_column",
                    format!("Expected column {}.{} missing from SQLite source", table.name, col),
                ));
            }
        }
    }

    Ok(expected_tables)
}

pub async fn read_sqlite_table_rows(
    sqlite: &SqlitePool,
    table: &TableSpec,
    schema_version: i64,
) -> Result<Vec<TypedRow>, MappingError> {
    let cols = table.columns_for_version(schema_version);
    let col_list = cols
        .iter()
        .map(|c| format!("\"{}\"", c.name))
        .collect::<Vec<_>>()
        .join(", ");
    let order_by = table
        .primary_key
        .iter()
        .map(|pk| format!("\"{pk}\" ASC"))
        .collect::<Vec<_>>()
        .join(", ");
    let query = format!(
        "SELECT {col_list} FROM \"{}\" ORDER BY {order_by}",
        table.name
    );

    let rows = sqlx::query(&query)
        .fetch_all(sqlite)
        .await
        .map_err(|_| {
            MappingError::new(
                "source_table_read_failed",
                format!("Failed reading rows from SQLite table {}", table.name),
            )
        })?;

    let mut typed_rows = Vec::with_capacity(rows.len());
    for row in rows {
        let mut values = Vec::with_capacity(cols.len());
        for (idx, col) in cols.iter().enumerate() {
            let raw = row.try_get_raw(idx).map_err(|_| {
                MappingError::new(
                    "source_value_read_failed",
                    format!("Failed reading {}.{}", table.name, col.name),
                )
            })?;
            if raw.is_null() {
                values.push(TypedValue::Null);
                continue;
            }
            let value = match col.kind {
                ColumnKind::Text => {
                    let v: String = row.try_get(idx).map_err(|_| {
                        MappingError::new(
                            "source_type_mismatch",
                            format!("Expected TEXT in {}.{}", table.name, col.name),
                        )
                    })?;
                    TypedValue::Text(v)
                }
                ColumnKind::Bool => {
                    let v: i64 = row.try_get(idx).map_err(|_| {
                        MappingError::new(
                            "source_type_mismatch",
                            format!("Expected legacy integer boolean in {}.{}", table.name, col.name),
                        )
                    })?;
                    match v {
                        0 => TypedValue::Bool(false),
                        1 => TypedValue::Bool(true),
                        _ => {
                            return Err(MappingError::new(
                                "invalid_legacy_boolean",
                                format!(
                                    "Invalid boolean integer in {}.{} (expected 0 or 1)",
                                    table.name, col.name
                                ),
                            ));
                        }
                    }
                }
                ColumnKind::Int32 => {
                    let v: i64 = row.try_get(idx).map_err(|_| {
                        MappingError::new(
                            "source_type_mismatch",
                            format!("Expected INT32 in {}.{}", table.name, col.name),
                        )
                    })?;
                    let narrowed = i32::try_from(v).map_err(|_| {
                        MappingError::new(
                            "source_integer_overflow",
                            format!("Integer out of 32-bit range in {}.{}", table.name, col.name),
                        )
                    })?;
                    TypedValue::Int32(narrowed)
                }
                ColumnKind::Int64 => {
                    let v: i64 = row.try_get(idx).map_err(|_| {
                        MappingError::new(
                            "source_type_mismatch",
                            format!("Expected INT64 in {}.{}", table.name, col.name),
                        )
                    })?;
                    TypedValue::Int64(v)
                }
                ColumnKind::Bytes => {
                    let v: Vec<u8> = row.try_get(idx).map_err(|_| {
                        MappingError::new(
                            "source_type_mismatch",
                            format!("Expected BLOB in {}.{}", table.name, col.name),
                        )
                    })?;
                    TypedValue::Bytes(v)
                }
            };
            values.push(value);
        }
        typed_rows.push(TypedRow { values });
    }

    Ok(typed_rows)
}

/// Topologically orders self-referencing rows (such as `revisions.parent_revision_id`)
/// so every ancestor is inserted before any descendant. Fails if a cycle or missing parent exists.
pub fn order_rows_ancestors_first(
    table: &TableSpec,
    schema_version: i64,
    rows: Vec<TypedRow>,
) -> Result<Vec<TypedRow>, MappingError> {
    let Some((id_col, parent_col)) = table.topological_parent else {
        return Ok(rows);
    };
    let cols = table.columns_for_version(schema_version);
    let id_idx = cols
        .iter()
        .position(|c| c.name == id_col)
        .ok_or_else(|| MappingError::new("mapping_internal", "Missing id column for topological sort"))?;
    let parent_idx = cols
        .iter()
        .position(|c| c.name == parent_col)
        .ok_or_else(|| MappingError::new("mapping_internal", "Missing parent column for topological sort"))?;

    let mut by_id: BTreeMap<String, TypedRow> = BTreeMap::new();
    let mut parent_of: HashMap<String, Option<String>> = HashMap::new();
    for row in rows {
        let id = row.values[id_idx]
            .as_text()
            .ok_or_else(|| MappingError::new("invalid_hierarchy_key", "Expected text key in hierarchical table"))?
            .to_owned();
        let parent = match &row.values[parent_idx] {
            TypedValue::Null => None,
            TypedValue::Text(p) => Some(p.clone()),
            _ => {
                return Err(MappingError::new(
                    "invalid_hierarchy_parent",
                    "Expected text or NULL parent key in hierarchical table",
                ));
            }
        };
        parent_of.insert(id.clone(), parent);
        by_id.insert(id, row);
    }

    let mut ordered = Vec::with_capacity(by_id.len());
    let mut visited: HashSet<String> = HashSet::new();
    let mut visiting: HashSet<String> = HashSet::new();

    fn visit(
        id: &str,
        parent_of: &HashMap<String, Option<String>>,
        by_id: &mut BTreeMap<String, TypedRow>,
        visited: &mut HashSet<String>,
        visiting: &mut HashSet<String>,
        ordered: &mut Vec<TypedRow>,
    ) -> Result<(), MappingError> {
        if visited.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id.to_owned()) {
            return Err(MappingError::new(
                "revision_cycle_detected",
                "Cycle detected in parent_revision_id chain",
            ));
        }
        if let Some(Some(parent)) = parent_of.get(id) {
            if !parent_of.contains_key(parent) {
                return Err(MappingError::new(
                    "missing_parent_revision",
                    "Revision references missing parent_revision_id",
                ));
            }
            visit(parent, parent_of, by_id, visited, visiting, ordered)?;
        }
        visiting.remove(id);
        visited.insert(id.to_owned());
        if let Some(row) = by_id.remove(id) {
            ordered.push(row);
        }
        Ok(())
    }

    let keys: Vec<String> = by_id.keys().cloned().collect();
    for key in keys {
        visit(
            &key,
            &parent_of,
            &mut by_id,
            &mut visited,
            &mut visiting,
            &mut ordered,
        )?;
    }

    Ok(ordered)
}

/// Computes canonical SHA-256 digests over ordered primary keys and typed values for a table.
/// Rows must already be ordered by primary key ascending.
pub fn digest_table_rows(
    table: &TableSpec,
    schema_version: i64,
    rows: &[TypedRow],
) -> (String, String) {
    let cols = table.columns_for_version(schema_version);
    let pk_indices: Vec<usize> = table
        .primary_key
        .iter()
        .map(|pk| cols.iter().position(|c| c.name == *pk).expect("pk in cols"))
        .collect();

    let mut pk_hasher = Sha256::new();
    let mut content_hasher = Sha256::new();
    pk_hasher.update(format!("PK|{}|{}\n", table.name, rows.len()).as_bytes());
    content_hasher.update(format!("CONTENT|{}|{}\n", table.name, rows.len()).as_bytes());

    for row in rows {
        for &idx in &pk_indices {
            pk_hasher.update(row.values[idx].key_component().as_bytes());
            pk_hasher.update(b"\x1f");
        }
        pk_hasher.update(b"\n");

        for val in &row.values {
            val.update_hash(&mut content_hasher);
        }
        content_hasher.update(b"\n");
    }

    (
        hex::encode(pk_hasher.finalize()),
        hex::encode(content_hasher.finalize()),
    )
}
