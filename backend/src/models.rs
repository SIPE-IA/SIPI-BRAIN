use serde::{Deserialize, Serialize};

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    Unauthenticated,
    InvalidRequestOrigin,
    Forbidden,
    NotFound,
    InvalidInput,
    WikiAlreadyExists,
    AgentAlreadyExists,
    SectorAlreadyExists,
    IdempotencyConflict,
    ConflictChanged,
    StorageBusy,
    InternalError,
    NotImplemented,
    LocalVaultUnavailable,
    SecretNameUnavailable,
    CreationIndeterminate,
    ServiceUnavailable,
    TooManyAttempts,
    NexusRequired,
}

#[derive(Debug)]
pub struct ApiError(pub ErrorCode);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self.0 {
            ErrorCode::Unauthenticated => (StatusCode::UNAUTHORIZED, "Authentication required."),
            ErrorCode::InvalidRequestOrigin => {
                (StatusCode::FORBIDDEN, "Request origin or token invalid.")
            }
            ErrorCode::Forbidden => (StatusCode::FORBIDDEN, "Operation not permitted."),
            ErrorCode::NotFound => (StatusCode::NOT_FOUND, "Resource not found."),
            ErrorCode::InvalidInput => (StatusCode::BAD_REQUEST, "Invalid input."),
            ErrorCode::WikiAlreadyExists => {
                (StatusCode::CONFLICT, "This agent already has a wiki.")
            }
            ErrorCode::AgentAlreadyExists => {
                (StatusCode::CONFLICT, "This agent ID is already registered.")
            }
            ErrorCode::SectorAlreadyExists => {
                (StatusCode::CONFLICT, "A sector with this name already exists.")
            }
            ErrorCode::IdempotencyConflict => (
                StatusCode::CONFLICT,
                "Submission ID already used for different input.",
            ),
            ErrorCode::ConflictChanged => (
                StatusCode::CONFLICT,
                "Conflict changed; reload before deciding.",
            ),
            ErrorCode::StorageBusy => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Not saved; storage busy. Retry later.",
            ),
            ErrorCode::InternalError => (StatusCode::INTERNAL_SERVER_ERROR, "Operation failed."),
            ErrorCode::NotImplemented => (StatusCode::NOT_IMPLEMENTED, "Not implemented."),
            ErrorCode::LocalVaultUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Windows vault is unavailable.",
            ),
            ErrorCode::SecretNameUnavailable => {
                (StatusCode::CONFLICT, "Secret name is unavailable.")
            }
            ErrorCode::CreationIndeterminate => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Creation could not be confirmed.",
            ),
            ErrorCode::ServiceUnavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Service temporarily unavailable.",
            ),
            ErrorCode::NexusRequired => (
                StatusCode::SERVICE_UNAVAILABLE,
                "SIPI Nexus must be connected.",
            ),
            ErrorCode::TooManyAttempts => (
                StatusCode::TOO_MANY_REQUESTS,
                "Too many sign-in attempts. Try again later.",
            ),
        };
        (
            status,
            Json(ErrorBody {
                code: self.0,
                message: message.into(),
            }),
        )
            .into_response()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Admin,
    Programmer,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct User {
    pub id: String,
    pub username: String,
    pub role: Role,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SessionState {
    pub user: Option<User>,
    pub csrf_token: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginInput {
    pub username: String,
    pub password: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ErrorBody {
    pub code: ErrorCode,
    pub message: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecretInput {
    pub name: String,
    pub value: String,
}

#[derive(Serialize)]
pub struct SecretCreated {
    pub name: String,
    pub state: &'static str,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Items<T> {
    pub items: Vec<T>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Wiki {
    pub id: String,
    pub agent_id: String,
    pub name: String,
    #[serde(default)]
    pub port: Option<u16>,
}

#[derive(Serialize)]
pub struct AgentSummary {
    pub id: String,
    pub name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentRegistration {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct AgentOnboardingItem {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub connection: Option<ConnectionSummary>,
}

#[derive(Clone, Serialize)]
pub struct ConnectionSummary {
    pub destination_id: String,
    pub expected_identity: String,
    pub revision: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionInput {
    pub destination_id: String,
    pub expected_identity: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectionTestInput {
    pub revision: String,
}

#[derive(Serialize)]
pub struct WikiAdminItem {
    pub id: String,
    pub name: String,
    pub agent: AgentSummary,
}

#[derive(Serialize)]
pub struct WikiAdminIndex {
    pub items: Vec<WikiAdminItem>,
    pub eligible_agents: Vec<AgentSummary>,
}

#[derive(Serialize)]
pub struct WikiActivitySummary {
    #[serde(flatten)]
    pub wiki: WikiAdminItem,
    pub record_count: i64,
    pub source_count: i64,
    pub last_contribution_at: Option<String>,
    pub recent_activity: Vec<WikiActivityEntry>,
}

#[derive(Serialize)]
pub struct WikiActivityEntry {
    pub occurred_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WikiCreateInput {
    pub name: String,
    pub agent_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Assignment {
    pub user_id: String,
    pub wiki_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Assignments {
    pub users: Vec<User>,
    pub wikis: Vec<Wiki>,
    pub items: Vec<Assignment>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AssignmentAction {
    Grant,
    Revoke,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssignmentInput {
    pub user_id: String,
    pub wiki_id: String,
    pub action: AssignmentAction,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct AssignmentResult {
    pub user_id: String,
    pub wiki_id: String,
    pub assigned: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SourceInput {
    pub body: String,
    pub origin_kind: String,
    pub origin_ref: String,
    pub project_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Source {
    pub id: String,
    pub wiki_id: String,
    pub body: String,
    pub content_hash: String,
    pub origin_kind: String,
    pub origin_ref: String,
    pub project_id: Option<String>,
    pub contributor_id: String,
    pub received_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecordKind {
    Prompt,
    Decision,
    Note,
    Rfd,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EpistemicKind {
    VerifiedFact,
    Decision,
    Assumption,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RecordState {
    Active,
    Conflicted,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RecordInput {
    pub submission_id: String,
    pub kind: RecordKind,
    pub title: String,
    pub body_markdown: String,
    pub project_id: Option<String>,
    pub client_id: Option<String>,
    pub epistemic_kind: EpistemicKind,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct RecordQuery {
    pub q: Option<String>,
    pub agent_id: Option<String>,
    pub client_id: Option<String>,
    pub project_id: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecordSummary {
    pub id: String,
    pub wiki_id: String,
    #[serde(default)]
    pub company_id: Option<String>,
    pub kind: RecordKind,
    pub title: String,
    pub project_id: Option<String>,
    pub client_id: Option<String>,
    pub head_revision_id: String,
    pub generation: i64,
    pub state: RecordState,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Revision {
    pub id: String,
    pub record_id: String,
    pub parent_revision_id: Option<String>,
    pub body_markdown: String,
    pub author_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author_agent_id: Option<String>,
    pub created_at: String,
    pub epistemic_kind: EpistemicKind,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecordDetail {
    #[serde(flatten)]
    pub summary: RecordSummary,
    pub revision: Revision,
    pub sources: Vec<Source>,
    pub links: Vec<RecordLink>,
    pub review: Option<KnowledgeReview>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProposalInput {
    pub submission_id: String,
    pub base_revision_id: String,
    pub body_markdown: String,
    pub epistemic_kind: EpistemicKind,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProposalState {
    Active,
    Pending,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ProposalResult {
    pub record_id: String,
    pub proposal_id: String,
    pub revision_id: String,
    pub state: ProposalState,
    pub generation: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ConflictProposal {
    pub id: String,
    pub submission_id: String,
    pub base_revision_id: String,
    pub revision: Revision,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictState {
    Pending,
    Resolved,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Conflict {
    pub id: String,
    pub record_id: String,
    pub base_revision_id: String,
    pub generation: i64,
    pub state: ConflictState,
    pub proposals: Vec<ConflictProposal>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResolutionInput {
    pub expected_generation: i64,
    pub body_markdown: String,
    pub epistemic_kind: EpistemicKind,
    pub reason: String,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RecordLink {
    pub source_record_id: String,
    pub target_record_id: String,
    pub relation: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LinkInput {
    pub target_record_id: String,
    pub relation: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MaintenanceStatus {
    Pending,
    Reviewed,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MaintenanceInput {
    pub rules: String,
    pub status: MaintenanceStatus,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Maintenance {
    pub wiki_id: String,
    pub rules: String,
    pub status: MaintenanceStatus,
    pub reviewed_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReviewResult {
    Verified,
    NeedsReview,
    Outdated,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewInput {
    pub revision_id: String,
    pub result: ReviewResult,
    pub note: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct KnowledgeReview {
    pub revision_id: String,
    pub result: ReviewResult,
    pub reviewer_id: String,
    pub reviewed_at: String,
    pub note: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct WikiEvent {
    pub id: String,
    pub wiki_id: String,
    pub actor_id: String,
    pub action: String,
    pub reference_id: String,
    pub created_at: String,
}

/// Explicit endpoint metadata. References identify external approvals, never secret values.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AgentEndpoint {
    pub agent_id: String,
    pub destination: String,
    pub port: u16,
    pub protocol: String,
    pub responsible_id: String,
    pub contract_ref: String,
    pub authorization_ref: String,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExchangeDecisionKind {
    Allowed,
    Denied,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExchangeReceiptState {
    Transferred,
    Denied,
    Unavailable,
    Indeterminate,
}

/// Internal audit output. Receipts are not accepted as requester input.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ExchangeReceipt {
    pub id: String,
    pub requester_id: String,
    pub origin_wiki_id: String,
    pub recipient_id: String,
    pub purpose: String,
    pub project_id: String,
    pub client_id: Option<String>,
    pub requested_refs: Vec<String>,
    pub allowed_refs: Vec<String>,
    pub decision: ExchangeDecisionKind,
    pub mediator_id: Option<String>,
    pub decision_ref: Option<String>,
    /// Unix timestamps in seconds. A missing decision has no decision times.
    pub decided_at: Option<i64>,
    pub expires_at: Option<i64>,
    pub recorded_at: i64,
    pub state: ExchangeReceiptState,
}

#[cfg(feature = "spec001-exchange-contract")]
#[derive(Clone, Serialize)]
pub struct ScopedRfd {
    pub record: RecordSummary,
    pub revision: Revision,
    pub sources: Vec<RfdSourceReference>,
}

#[cfg(feature = "spec001-exchange-contract")]
#[derive(Clone, Deserialize, Serialize)]
pub struct RfdSourceReference {
    pub source_id: String,
    pub origin_kind: String,
    pub origin_ref: String,
    pub locator: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SubjectKind {
    User,
    Agent,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CompanyAction {
    Read,
    Write,
    Export,
    Receive,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompanyCompartmentInput {
    pub wiki_id: String,
    pub company_id: String,
    pub display_name: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct CompanyCompartment {
    pub id: String,
    pub wiki_id: String,
    pub company_id: String,
    pub display_name: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompanyPermissionInput {
    pub subject_kind: SubjectKind,
    pub subject_id: String,
    pub wiki_id: String,
    pub company_id: String,
    pub project_id: Option<String>,
    pub action: CompanyAction,
    pub purpose: Option<String>,
    pub expires_at: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct CompanyPermission {
    pub id: String,
    pub subject_kind: SubjectKind,
    pub subject_id: String,
    pub wiki_id: String,
    pub company_id: String,
    pub project_id: Option<String>,
    pub action: CompanyAction,
    pub purpose: Option<String>,
    pub granted_by: String,
    pub granted_at: i64,
    pub expires_at: Option<i64>,
    pub revoked_at: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CompanyFragmentInput {
    pub wiki_id: String,
    pub company_id: String,
    pub project_id: Option<String>,
    pub record_id: String,
    pub revision_id: String,
    pub projected_text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct CompanyFragment {
    pub id: String,
    pub wiki_id: String,
    pub company_id: String,
    pub project_id: Option<String>,
    pub record_id: String,
    pub revision_id: String,
    pub projected_text: String,
    pub projection_hash: String,
    pub classification: String,
    pub created_by: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CompanyQuery {
    pub wiki_id: String,
    pub company_id: String,
    pub project_id: Option<String>,
    pub q: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NexusDeliveryState {
    Pending,
    AwaitingReceipt,
    Confirmed,
    Denied,
    Indeterminate,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct NexusDelivery {
    pub id: String,
    pub request_id: String,
    pub context_id: String,
    pub decision_id: String,
    pub recipient_agent_id: String,
    pub manifest_hash: String,
    pub state: NexusDeliveryState,
    pub receipt_event_id: Option<String>,
    pub receipt_conversation_ref: Option<String>,
    pub receipt_signature_ref: Option<String>,
    pub confirmed_at: Option<i64>,
    pub updated_at: i64,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PrivateExperienceState {
    Active,
    Outdated,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PrivateReviewStatus {
    Unreviewed,
    Verified,
    NeedsReview,
    Outdated,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateExperienceInput {
    pub company_id: Option<String>,
    pub project_id: Option<String>,
    pub title: String,
    pub body_markdown: String,
    pub epistemic_kind: EpistemicKind,
    pub origin_kind: String,
    pub origin_ref: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct PrivateExperience {
    pub id: String,
    pub owner_agent_id: String,
    pub company_id: Option<String>,
    pub project_id: Option<String>,
    pub title: String,
    pub body_markdown: String,
    pub epistemic_kind: EpistemicKind,
    pub origin_kind: String,
    pub origin_ref: String,
    pub author_id: String,
    pub created_at: String,
    pub state: PrivateExperienceState,
    pub review_status: PrivateReviewStatus,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PrivateExperienceQuery {
    pub task_company_id: Option<String>,
    pub task_project_id: Option<String>,
    pub q: Option<String>,
    pub include_unscoped: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GlobalCandidateStatus {
    PendingApproval,
    Approved,
    Rejected,
    Revoked,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GlobalDecisionKind {
    Approved,
    Rejected,
    Revoked,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GlobalPatternStatus {
    Approved,
    Revoked,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GlobalPatternCandidateInput {
    pub title: String,
    pub generalized_body: String,
    pub epistemic_kind: EpistemicKind,
    pub contains_private_or_company_info: bool,
    pub sanitization_note: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct GlobalPatternCandidate {
    pub id: String,
    pub title: String,
    pub generalized_body: String,
    pub epistemic_kind: EpistemicKind,
    pub submitted_by: String,
    pub submitted_at: String,
    pub contains_private_or_company_info: bool,
    pub status: GlobalCandidateStatus,
    pub sanitization_note: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct GlobalPublicationDecisionInput {
    pub decision: GlobalDecisionKind,
    pub confirmed_no_private_info: bool,
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct GlobalPublicationDecisionResult {
    pub decision_id: String,
    pub candidate_id: String,
    pub decision: GlobalDecisionKind,
    pub pattern_id: Option<String>,
    pub decided_at: String,
}

/// Public projection of an approved global pattern: intentionally carries ZERO
/// foreign keys or references to candidates, companies, clients, projects, or private entries.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct GlobalPattern {
    pub id: String,
    pub title: String,
    pub body_markdown: String,
    pub epistemic_kind: EpistemicKind,
    pub published_at: String,
    pub version: i64,
    pub status: GlobalPatternStatus,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct GlobalPatternQuery {
    pub q: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct GlobalCandidateQuery {
    pub status: Option<GlobalCandidateStatus>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LayerKey {
    LlmwikiCompany,
    DepthwikiPrivate,
    DepthwikiGlobal,
}

impl LayerKey {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LlmwikiCompany => "llmwiki_company",
            Self::DepthwikiPrivate => "depthwiki_private",
            Self::DepthwikiGlobal => "depthwiki_global",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "llmwiki_company" => Some(Self::LlmwikiCompany),
            "depthwiki_private" => Some(Self::DepthwikiPrivate),
            "depthwiki_global" => Some(Self::DepthwikiGlobal),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct LayerGovernanceRule {
    pub layer_key: LayerKey,
    pub title: String,
    pub criteria_summary: String,
    pub examples_text: String,
    pub updated_by: Option<String>,
    pub updated_at: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayerRuleInput {
    pub criteria_summary: String,
    pub examples_text: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct CompanyCompartmentSummary {
    pub company_id: String,
    pub display_name: String,
    pub can_write: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentConnectionType {
    A2a,
    Cli,
    Foundry,
}

impl AgentConnectionType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::A2a => "a2a",
            Self::Cli => "cli",
            Self::Foundry => "foundry",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "a2a" => Some(Self::A2a),
            "cli" => Some(Self::Cli),
            "foundry" => Some(Self::Foundry),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NexusAgentStatus {
    Active,
    Unavailable,
    Revoked,
    Absent,
}

impl NexusAgentStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Unavailable => "unavailable",
            Self::Revoked => "revoked",
            Self::Absent => "absent",
        }
    }

    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "unavailable" => Some(Self::Unavailable),
            "revoked" => Some(Self::Revoked),
            "absent" => Some(Self::Absent),
            _ => None,
        }
    }

    pub fn is_read_only(self) -> bool {
        matches!(self, Self::Revoked | Self::Absent)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct AgentMapColumn {
    pub wiki_id: String,
    pub agent_id: String,
    pub agent_name: String,
    pub port: Option<u16>,
    pub connection_type: AgentConnectionType,
    pub nexus_status: NexusAgentStatus,
    pub read_only: bool,
    pub companies: Vec<CompanyCompartmentSummary>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct GlobalLayerSummary {
    pub approved_count: i64,
    pub can_review_candidates: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct NexusBoundaryInfo {
    pub mediation_mode: String,
    pub live_integration_enabled: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct MemoryMapSnapshot {
    pub agents: Vec<AgentMapColumn>,
    pub layer_rules: Vec<LayerGovernanceRule>,
    pub global_summary: GlobalLayerSummary,
    pub nexus_boundary: NexusBoundaryInfo,
    pub nexus_sync_warning: Option<String>,
    pub has_inactive_agents: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct MemoryMapQuery {
    #[serde(default)]
    pub include_inactive: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NexusDetectionConfigInput {
    pub nexus_root_path: String,
    #[serde(default)]
    pub nexus_data_dir: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct NexusDetectionSummary {
    pub added: i64,
    pub updated: i64,
    pub revoked_or_absent: i64,
    pub total: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct DetectedNexusAgent {
    pub agent_id: String,
    pub wiki_id: String,
    pub name: String,
    pub connection_type: AgentConnectionType,
    pub port: Option<u16>,
    pub nexus_status: NexusAgentStatus,
    pub read_only: bool,
    pub last_detected_at: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct NexusDetectionState {
    pub configured: bool,
    pub nexus_root_path: Option<String>,
    pub nexus_data_dir: Option<String>,
    pub last_detected_at: Option<String>,
    pub last_status: String,
    pub last_error_message: Option<String>,
    pub summary: NexusDetectionSummary,
    pub agents: Vec<DetectedNexusAgent>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct UiPrivateExperienceInput {
    pub title: String,
    pub body_markdown: String,
    pub epistemic_kind: EpistemicKind,
    pub origin_ref: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct UiPrivateExperienceQuery {
    pub q: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CompanyRecordQuery {
    pub project_id: Option<String>,
    pub q: Option<String>,
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

/// Body of `POST /api/nexus-exchange/v1/contributions`.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionInput {
    pub idempotency_key: String,
    pub author: String,
    /// Declared by the CLI; see `cli_people`.
    pub person_email: String,
    pub company_id: String,
    pub client_id: String,
    pub project_id: String,
    pub purpose: String,
    pub kind: String,
    pub title: String,
    pub text: String,
    pub contributed_at: String,
}

#[derive(Serialize)]
pub struct StoredContribution {
    pub status: &'static str,
    pub record_id: String,
    pub revision_id: String,
}
