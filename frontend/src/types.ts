export type Role = 'admin' | 'programmer'
export interface User { id: string; username: string; role: Role }
export interface SessionState { user: User | null; csrf_token: string }
export interface LoginInput { username: string; password: string }
export interface ApiErrorBody { code: string; message: string }
export interface Items<T> { items: T[] }
export interface Wiki { id: string; agent_id: string; name: string; port?: number | null }
export interface Assignment { user_id: string; wiki_id: string }
export interface AssignmentIndex extends Items<Assignment> { users: User[]; wikis: Wiki[] }
export interface AssignmentInput extends Assignment { action: 'grant' | 'revoke' }
export interface AssignmentResult extends Assignment { assigned: boolean }
export type RecordKind = 'prompt' | 'decision' | 'note' | 'rfd'
export type EpistemicKind = 'verified_fact' | 'decision' | 'assumption'
export interface SourceInput {
  body: string
  origin_kind: string
  origin_ref: string
  project_id?: string | null
}
export interface Source extends SourceInput {
  id: string
  wiki_id: string
  content_hash: string
  project_id: string | null
  contributor_id: string
  received_at: string
}
export interface RecordInput {
  submission_id: string
  kind: RecordKind
  title: string
  body_markdown: string
  project_id?: string | null
  client_id?: string | null
  epistemic_kind: EpistemicKind
  source_ids: string[]
}
export interface RecordQuery {
  q?: string
  agent_id?: string
  client_id?: string
  project_id?: string
  limit?: number
  offset?: number
}
export interface SecretCreated {
  name: string
  state: 'created'
}
export interface RecordSummary {
  id: string
  wiki_id: string
  company_id?: string | null
  kind: RecordKind
  title: string
  project_id: string | null
  client_id: string | null
  head_revision_id: string
  generation: number
  state: 'active' | 'conflicted'
}
export interface Revision {
  id: string
  record_id: string
  parent_revision_id: string | null
  body_markdown: string
  author_id: string
  created_at: string
  epistemic_kind: EpistemicKind
}
export interface RecordLink { source_record_id: string; target_record_id: string; relation: string }
export type ReviewResult = 'verified' | 'needs_review' | 'outdated'
export interface KnowledgeReviewInput { revision_id: string; result: ReviewResult; note: string }
export interface KnowledgeReview extends KnowledgeReviewInput { reviewer_id: string; reviewed_at: string }
export interface RecordDetail extends RecordSummary {
  revision: Revision
  sources: Source[]
  links: RecordLink[]
  review: KnowledgeReview | null
}
export interface ProposalInput {
  submission_id: string
  base_revision_id: string
  body_markdown: string
  epistemic_kind: EpistemicKind
  source_ids: string[]
}
export interface ProposalResult {
  record_id: string
  proposal_id: string
  revision_id: string
  state: 'active' | 'pending'
  generation: number
}
export interface Proposal {
  id: string
  submission_id: string
  base_revision_id: string
  revision: Revision
}
export interface Conflict {
  id: string
  record_id: string
  base_revision_id: string
  generation: number
  state: 'pending' | 'resolved'
  proposals: Proposal[]
}
export interface ResolutionInput {
  expected_generation: number
  body_markdown: string
  epistemic_kind: EpistemicKind
  reason: string
  source_ids: string[]
}
export interface MaintenanceInput { rules: string; status: 'pending' | 'reviewed' }
export interface WikiMaintenance extends MaintenanceInput { wiki_id: string; reviewed_at: string | null }
export interface WikiEvent {
  id: string
  wiki_id: string
  actor_id: string
  action: string
  reference_id: string
  created_at: string
}
export interface AgentSummary {
  id: string
  name: string
}

export interface WikiAdminItem {
  id: string
  name: string
  agent: AgentSummary
}

export interface WikiAdminIndex {
  items: WikiAdminItem[]
  eligible_agents: AgentSummary[]
}

export interface WikiActivitySummary extends WikiAdminItem {
  record_count: number
  source_count: number
  last_contribution_at: string | null
  recent_activity: { occurred_at: string; author_name?: string }[]
}

export interface WikiCreateInput {
  name: string
  agent_id: string
}
export interface AgentRegistration {
  id: string
  name: string
}

export interface ConnectionSummary {
  destination_id: string
  expected_identity: string
  revision: string
}

export interface ConnectionDestination {
  id: string
  label: string
  port: number
}

export interface ConnectionResult {
  revision: string
  status: 'verified' | 'unreachable' | 'identity_unverified' | 'not_testable'
}

export interface AgentOnboardingItem extends AgentRegistration {
  active: boolean
  connection: ConnectionSummary | null
}
export type GlobalCandidateStatus = 'pending_approval' | 'approved' | 'rejected' | 'revoked'
export type GlobalDecisionKind = 'approved' | 'rejected' | 'revoked'
export interface GlobalPatternCandidateInput {
  title: string
  generalized_body: string
  epistemic_kind: EpistemicKind
  contains_private_or_company_info: boolean
  sanitization_note: string
}
export interface GlobalPatternCandidate extends GlobalPatternCandidateInput {
  id: string
  submitted_by: string
  submitted_at: string
  status: GlobalCandidateStatus
}
export interface GlobalPublicationDecisionInput {
  decision: GlobalDecisionKind
  confirmed_no_private_info: boolean
  reason: string
}
export interface GlobalPublicationDecisionResult {
  decision_id: string
  candidate_id: string
  decision: GlobalDecisionKind
  pattern_id: string | null
  decided_at: string
}
export interface GlobalPattern {
  id: string
  title: string
  body_markdown: string
  epistemic_kind: EpistemicKind
  published_at: string
  version: number
  status: 'approved' | 'revoked'
}

export type LayerKey = 'llmwiki_company' | 'depthwiki_private' | 'depthwiki_global'

export interface LayerGovernanceRule {
  layer_key: LayerKey
  title: string
  criteria_summary: string
  examples_text: string
  updated_by: string | null
  updated_at: string
}

export interface LayerRuleInput {
  criteria_summary: string
  examples_text: string
}

export interface CompanyCompartmentSummary {
  company_id: string
  display_name: string
  can_write: boolean
}

export type AgentConnectionType = 'a2a' | 'cli' | 'foundry'
export type NexusAgentStatus = 'active' | 'unavailable' | 'revoked' | 'absent'

export interface AgentMapColumn {
  wiki_id: string
  agent_id: string
  agent_name: string
  port: number | null
  connection_type?: AgentConnectionType
  nexus_status?: NexusAgentStatus
  read_only?: boolean
  companies: CompanyCompartmentSummary[]
}

export interface GlobalLayerSummary {
  approved_count: number
  can_review_candidates: boolean
}

export interface NexusBoundaryInfo {
  mediation_mode: 'manual_pilot_approval'
  live_integration_enabled: boolean
}

export interface MemoryMapSnapshot {
  agents: AgentMapColumn[]
  layer_rules: LayerGovernanceRule[]
  global_summary: GlobalLayerSummary
  nexus_boundary: NexusBoundaryInfo
  nexus_sync_warning?: string | null
  has_inactive_agents?: boolean
}

export interface NexusDetectionConfigInput {
  nexus_root_path: string
  nexus_data_dir?: string | null
}

export interface NexusDetectionSummary {
  added: number
  updated: number
  revoked_or_absent: number
  total: number
}

export interface DetectedNexusAgent {
  agent_id: string
  wiki_id: string
  name: string
  connection_type: AgentConnectionType
  port: number | null
  nexus_status: NexusAgentStatus
  read_only: boolean
  last_detected_at: string | null
}

export type NexusConnectionStatus = 'not_configured' | 'unreachable' | 'connected'

export interface NexusConnection {
  url: string | null
  status: NexusConnectionStatus
  last_checked_at: string | null
  last_error: string | null
  blocked: boolean
}

export interface NexusDetectionState {
  configured: boolean
  nexus_root_path: string | null
  nexus_data_dir: string | null
  last_detected_at: string | null
  last_status: 'unconfigured' | 'ok' | 'error'
  last_error_message: string | null
  summary: NexusDetectionSummary
  agents: DetectedNexusAgent[]
}

export type PrivateExperienceState = 'active' | 'outdated'
export type PrivateReviewStatus = 'unreviewed' | 'verified' | 'needs_review' | 'outdated'

export interface PrivateExperience {
  id: string
  owner_agent_id: string
  company_id: string | null
  project_id: string | null
  title: string
  body_markdown: string
  epistemic_kind: EpistemicKind
  origin_kind: string
  origin_ref: string
  author_id: string
  created_at: string
  state: PrivateExperienceState
  review_status: PrivateReviewStatus
}

export interface PrivateExperienceInput {
  title: string
  body_markdown: string
  epistemic_kind: EpistemicKind
  origin_ref: string
}

export interface CompanyRecordQuery {
  project_id?: string
  q?: string
  limit?: number
  offset?: number
}

export interface ActiveSelectionCompany {
  kind: 'llmwiki'
  wikiId: string
  companyId: string | null
}

export interface InsightTaskUsage {
  task_id: string
  wiki_id: string
  client_id: string
  project_id: string
  observed_models: string[]
  total_tokens: number | null
}

export interface SemanticSearchHit {
  record_id: string
  revision_id: string
  title: string
  source_ids: string[]
}

export interface SemanticSearchResponse {
  results: SemanticSearchHit[]
}

export type TechEntityType = 'client' | 'service' | 'sap_integration' | 'repository' | 'team'
export type TechRelationType =
  | 'depends_on'
  | 'integrates_with'
  | 'owned_by'
  | 'hosted_in'
  | 'belongs_to'
  | 'exposes'
export type TechLinkKind = 'documents' | 'impacts' | 'governs' | 'incident'
export type TechImpactDirection = 'upstream' | 'downstream' | 'both'

export interface TechEntitySummary {
  id: string
  wiki_id: string
  entity_type: TechEntityType
  canonical_key: string
  name: string
  description: string
  client_id: string | null
  project_id: string | null
  company_id: string | null
  epistemic_kind: EpistemicKind
  state: 'active' | 'retired'
  source_ids: string[]
  created_at: string
  updated_at: string
}

export interface DependencyEdgeView {
  id: string
  wiki_id: string
  source_entity_id: string
  target_entity_id: string
  relation_type: TechRelationType
  rationale: string
  epistemic_kind: EpistemicKind
  state: 'active' | 'superseded' | 'disputed'
  superseded_by_edge_id: string | null
  source_ids: string[]
  created_at: string
  updated_at: string
}

export interface DependencyDisputeView {
  dispute_id: string
  edge_id: string
  proposed_target_entity_id: string | null
  note: string
  original_source_ids: string[]
  contradicting_source_ids: string[]
  state: 'open' | 'resolved'
  created_at: string
}

export interface EntityKnowledgeLinkView {
  wiki_id: string
  entity_id: string
  record_id: string
  link_kind: TechLinkKind
  title: string
  revision_id: string
  source_ids: string[]
  created_at: string
}

export interface TechEntityDetail {
  entity: TechEntitySummary
  outgoing_edges: DependencyEdgeView[]
  incoming_edges: DependencyEdgeView[]
  disputes: DependencyDisputeView[]
  linked_records: EntityKnowledgeLinkView[]
}

export interface ImpactEntity {
  entity_id: string
  entity_type: TechEntityType
  canonical_key: string
  name: string
  hop_distance: number
  source_ids: string[]
}

export interface ImpactEdge {
  edge_id: string
  source_entity_id: string
  target_entity_id: string
  relation_type: TechRelationType
  hop_distance: number
  state: string
  source_ids: string[]
}

export interface ImpactLinkedRecord {
  record_id: string
  revision_id: string
  title: string
  entity_id: string
  link_kind: TechLinkKind
  hop_distance: number
  source_ids: string[]
}

export interface ImpactAnalysisResponse {
  root_entity_id: string
  direction: TechImpactDirection
  max_hops: number
  entities: ImpactEntity[]
  edges: ImpactEdge[]
  disputes: DependencyDisputeView[]
  linked_records: ImpactLinkedRecord[]
}

export interface HybridRecordHit {
  record_id: string
  revision_id: string
  title: string
  origin: 'semantic' | 'graph_expansion'
  hop_distance: number
  source_ids: string[]
}

export interface HybridContextResponse {
  semantic_status: 'enabled' | 'unavailable'
  records: HybridRecordHit[]
  entities: ImpactEntity[]
  edges: ImpactEdge[]
  disputes: DependencyDisputeView[]
}

export interface CreateTechEntityInput {
  submission_id: string
  entity_type: TechEntityType
  canonical_key: string
  name: string
  description: string
  client_id: string | null
  project_id: string | null
  company_id: string | null
  epistemic_kind: EpistemicKind
  source_ids: string[]
}

export interface UpdateTechEntityInput {
  submission_id: string
  name?: string
  description?: string
  epistemic_kind?: EpistemicKind
  add_source_ids?: string[]
}

export interface CreateTechEdgeInput {
  submission_id: string
  source_entity_id: string
  target_entity_id: string
  relation_type: TechRelationType
  rationale: string
  epistemic_kind: EpistemicKind
  source_ids: string[]
}

export interface TransitionTechEdgeInput {
  submission_id: string
  explicit_substitution: boolean
  new_target_entity_id: string | null
  rationale: string
  epistemic_kind: 'verified_fact' | 'decision'
  source_ids: string[]
}

export interface EdgeTransitionOutcome {
  status: 'edge_superseded' | 'dispute_recorded'
  previous_edge_id: string
  new_edge: DependencyEdgeView | null
  dispute: DependencyDisputeView | null
}

export interface CreateTechLinkInput {
  submission_id: string
  entity_id: string
  record_id: string
  link_kind: TechLinkKind
}

export interface HybridContextInput {
  query?: string
  anchor_entity_ids?: string[]
  max_hops?: number
  limit?: number
}

export type ActiveSelection =
  | null
  | { kind: 'llmwiki'; wikiId: string; companyId: string | null }
  | { kind: 'private'; wikiId: string }
  | { kind: 'global' }

export interface Sector {
  id: string
  name: string
  is_new: boolean
}

export interface SectorRecord {
  wiki_id: string
  record_id: string
  title: string
  company_id: string
  source: 'auto' | 'manual'
}

export interface SectorLink {
  wiki_id: string
  a: string
  b: string
  score: number
  confirmed: boolean
  kind: 'same_topic' | 'depends_on' | 'contradicts' | null
  reason: string | null
}

const linkKinds = { same_topic: 'Same topic', depends_on: 'Depends on', contradicts: 'Contradicts' }
export const linkSummary = (link: SectorLink) =>
  link.kind ? `${linkKinds[link.kind]}: ${link.reason}` : 'Not confirmed: the content looks similar.'

export interface SectorOverview {
  classifier: 'ready' | 'disabled' | 'unavailable'
  sectors: Sector[]
  groups: { sector: Sector | null; count: number; records: SectorRecord[] }[]
  pending: number
  links_status: 'ready' | 'preparing' | 'disabled'
  links_pending: number
  links: SectorLink[]
  relations_status: 'ready' | 'disabled' | 'unavailable'
  relations_pending: number
}

export interface CliTool {
  agent_id: string
  name: string
  status: NexusAgentStatus
  last_seen_at: string
}

export interface CliPersonRecord {
  record_id: string
  title: string
  tool: string
  received_at: string
}

export interface CliPerson {
  user_id: string
  username: string
  emails: string[]
  tools: CliTool[]
  companies: { wiki_id: string; company_id: string; records: CliPersonRecord[] }[]
}

export interface CliPeople {
  people: CliPerson[]
  unassigned: { email: string; tools: string[]; last_seen_at: string }[]
  users: { id: string; username: string }[]
}
