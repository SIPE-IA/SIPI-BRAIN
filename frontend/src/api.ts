import type {
  AgentOnboardingItem, AgentRegistration,
  ConnectionDestination, ConnectionResult, ConnectionSummary,
  AssignmentIndex, AssignmentInput, AssignmentResult, CompanyRecordQuery, Conflict,
  GlobalPattern, GlobalPatternCandidate, GlobalPatternCandidateInput,
  GlobalPublicationDecisionInput, GlobalPublicationDecisionResult, InsightTaskUsage, Items, KnowledgeReview,
  KnowledgeReviewInput, LayerGovernanceRule, LayerKey, LayerRuleInput, LoginInput,
  MaintenanceInput, MemoryMapSnapshot, NexusConnection, NexusDetectionConfigInput, NexusDetectionState,
  PrivateExperience, PrivateExperienceInput, ProposalInput, ProposalResult,
  RecordDetail, RecordInput, RecordLink, RecordQuery, RecordSummary, ResolutionInput,
  SecretCreated, CliPeople, SectorOverview, SemanticSearchResponse, SessionState, Source, SourceInput,
  CreateTechEdgeInput, CreateTechEntityInput, CreateTechLinkInput, DependencyEdgeView,
  EdgeTransitionOutcome, EntityKnowledgeLinkView, HybridContextInput, HybridContextResponse,
  ImpactAnalysisResponse, TechEntityDetail, TechEntitySummary, TechEntityType,
  TechImpactDirection, TransitionTechEdgeInput, UpdateTechEntityInput,
  Wiki, WikiEvent, WikiMaintenance,
  WikiActivitySummary, WikiAdminIndex, WikiAdminItem, WikiCreateInput,
} from './types'

const errorMessages: Record<string, string> = {
  unauthenticated: 'Your session has expired. Sign in again.',
  too_many_attempts: 'Too many sign-in attempts. Try again in 15 minutes.',
  invalid_request_origin: 'Your session token is invalid. Refresh and try again.',
  forbidden: 'You do not have permission for this action.',
  not_found: 'This resource is unavailable.',
  invalid_input: 'Check the required fields and associations.',
  wiki_already_exists: 'This agent already has a wiki.',
  agent_already_exists: 'This agent ID is already registered.',
  sector_already_exists: 'A sector with this name already exists.',
  idempotency_conflict: 'This submission ID was already used for different content.',
  conflict_changed: 'The conflict changed. Reload before deciding.',
  storage_busy: 'Not saved. Storage is busy; your text is retained for retry.',
  local_vault_unavailable: 'Windows vault is unavailable.',
  secret_name_unavailable: 'This name is already reserved. No value was overwritten.',
  creation_indeterminate: 'Creation could not be confirmed. Do not retry this name.',
  nexus_required: 'SIPI Nexus must be connected before SIPI Brain can be used.',
  service_unavailable: 'Semantic search is currently unavailable. Standard search remains available.',
}

export class ApiError extends Error {
  constructor(readonly code: string, readonly status: number, message?: string) {
    super(message ?? errorMessages[code] ?? 'Request failed. Please try again.')
  }
}

export function errorMessage(error: unknown): string {
  return error instanceof ApiError ? error.message : 'Request failed. Please try again.'
}

export class ApiClient {
  private csrfToken = ''

  private async request<T>(path: string, body?: unknown, successStatus?: number, method = body === undefined ? 'GET' : 'POST'): Promise<T> {
    if (body !== undefined && !this.csrfToken) await this.session()
    let response: Response
    try {
      response = await fetch(`/api${path}`, {
        method,
        credentials: 'same-origin',
        cache: 'no-store',
        headers: body === undefined ? {} : { 'Content-Type': 'application/json', 'X-CSRF-Token': this.csrfToken },
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
      })
    } catch {
      throw new ApiError('network_error', 0, 'Connection failed. No save was confirmed; retry when connected.')
    }
    if (!response.ok) {
      const error = await response.json().catch(() => null) as { code?: unknown } | null
      const code = typeof error?.code === 'string' && Object.hasOwn(errorMessages, error.code) ? error.code : 'request_failed'
      throw new ApiError(code, response.status, path === '/login' && response.status === 401 ? 'Sign in failed.' : undefined)
    }
    if (successStatus !== undefined && response.status !== successStatus) {
      throw new ApiError('invalid_response', response.status)
    }
    if (response.status === 204) return undefined as T
    try {
      return await response.json() as T
    } catch {
      throw new ApiError('invalid_response', response.status)
    }
  }

  private acceptSession(state: SessionState): SessionState {
    this.csrfToken = state.csrf_token
    return state
  }

  async session(): Promise<SessionState> {
    return this.acceptSession(await this.request<SessionState>('/session'))
  }

  async login(input: LoginInput): Promise<SessionState> {
    return this.acceptSession(await this.request<SessionState>('/login', input))
  }

  async logout(): Promise<SessionState> {
    return this.acceptSession(await this.request<SessionState>('/logout', {}))
  }

  wikis(): Promise<Items<Wiki>> {
    return this.request('/wikis')
  }

  createSecret(name: string, value: string): Promise<SecretCreated> {
    return this.request('/secrets', { name, value })
  }

  adminWikis(): Promise<WikiAdminIndex> {
    return this.request('/admin/wikis')
  }

  adminAgents(): Promise<Items<AgentOnboardingItem>> {
    return this.request('/admin/agents')
  }

  connectionDestinations(): Promise<Items<ConnectionDestination>> {
    return this.request('/admin/connection-destinations')
  }

  saveConnection(agent: string, input: Omit<ConnectionSummary, 'revision'>): Promise<ConnectionSummary> {
    return this.request(`/admin/agents/${encodeURIComponent(agent)}/connection`, input, 200, 'PUT')
  }

  testConnection(agent: string, revision: string): Promise<ConnectionResult> {
    return this.request(`/admin/agents/${encodeURIComponent(agent)}/connection/test`, { revision }, 200)
  }

  async registerAgent(input: AgentRegistration): Promise<AgentOnboardingItem> {
    const agent = await this.request<AgentOnboardingItem>('/admin/agents', input, 201)
    if (agent?.id !== input.id || typeof agent.name !== 'string' || !agent.name.trim() || agent.active !== true) {
      throw new ApiError('invalid_response', 201)
    }
    return agent
  }

  wikiActivity(): Promise<Items<WikiActivitySummary>> {
    return this.request('/admin/wiki-activity')
  }

  async createWiki(input: WikiCreateInput): Promise<WikiAdminItem> {
    const wiki = await this.request<WikiAdminItem>('/admin/wikis', input, 201)
    if (typeof wiki?.id !== 'string' || !wiki.id || typeof wiki.name !== 'string' || !wiki.name.trim()
      || wiki.agent?.id !== input.agent_id || typeof wiki.agent.name !== 'string') {
      throw new ApiError('invalid_response', 201)
    }
    return wiki
  }

  assignments(): Promise<AssignmentIndex> {
    return this.request('/admin/assignments')
  }

  setAssignment(input: AssignmentInput): Promise<AssignmentResult> {
    return this.request('/admin/assignments', input)
  }

  records(wikiId: string, offset = 0, filters: RecordQuery = {}): Promise<Items<RecordSummary>> {
    const query = new URLSearchParams({ offset: String(offset), limit: '50' })
    for (const key of ['q', 'agent_id', 'client_id', 'project_id'] as const) {
      const value = filters[key]
      if (value) query.set(key, value)
    }
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/records?${query}`)
  }

  record(wikiId: string, recordId: string): Promise<RecordDetail> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/records/${encodeURIComponent(recordId)}`)
  }

  createRecord(wikiId: string, input: RecordInput): Promise<RecordDetail> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/records`, input)
  }

  propose(wikiId: string, recordId: string, input: ProposalInput): Promise<ProposalResult> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/records/${encodeURIComponent(recordId)}/proposals`, input)
  }

  createSource(wikiId: string, input: SourceInput): Promise<Source> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/sources`, input)
  }

  source(wikiId: string, sourceId: string): Promise<Source> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/sources/${encodeURIComponent(sourceId)}`)
  }

  conflicts(wikiId: string): Promise<Items<Conflict>> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/conflicts`)
  }

  resolve(wikiId: string, conflictId: string, input: ResolutionInput): Promise<RecordDetail> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/conflicts/${encodeURIComponent(conflictId)}/resolve`, input)
  }

  link(wikiId: string, recordId: string, input: { target_record_id: string; relation: string }): Promise<RecordLink> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/records/${encodeURIComponent(recordId)}/links`, input)
  }

  review(wikiId: string, recordId: string, input: KnowledgeReviewInput): Promise<KnowledgeReview> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/records/${encodeURIComponent(recordId)}/reviews`, input)
  }

  maintenance(wikiId: string): Promise<WikiMaintenance> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/maintenance`)
  }

  setMaintenance(wikiId: string, input: MaintenanceInput): Promise<WikiMaintenance> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/maintenance`, input)
  }

  events(wikiId: string): Promise<Items<WikiEvent>> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/events`)
  }

  cliPeople(): Promise<CliPeople> {
    return this.request('/cli-people')
  }

  assignCliEmail(email: string, userId: string | null): Promise<void> {
    return this.request('/cli-emails', { email, user_id: userId }, 204, 'PUT')
  }

  sectors(): Promise<SectorOverview> {
    return this.request('/sectors')
  }

  setRecordSector(wikiId: string, recordId: string, sectorId: string | null): Promise<void> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/records/${encodeURIComponent(recordId)}/sector`, { sector_id: sectorId }, 204, 'PUT')
  }

  setCompanySector(wikiId: string, companyId: string, sectorId: string): Promise<void> {
    return this.request(`/admin/wikis/${encodeURIComponent(wikiId)}/companies/${encodeURIComponent(companyId)}/sector`, { sector_id: sectorId }, 204, 'PUT')
  }

  createSector(name: string): Promise<{ id: string }> {
    return this.request('/admin/sectors', { name }, 201)
  }

  renameSector(sectorId: string, name: string): Promise<void> {
    return this.request(`/admin/sectors/${encodeURIComponent(sectorId)}`, { name }, 204, 'PUT')
  }

  mergeSector(sectorId: string, into: string): Promise<void> {
    return this.request(`/admin/sectors/${encodeURIComponent(sectorId)}/merge`, { into }, 204)
  }

  globalPatterns(q = ''): Promise<Items<GlobalPattern>> {
    const query = new URLSearchParams()
    if (q.trim()) query.set('q', q.trim())
    const suffix = query.toString() ? `?${query}` : ''
    return this.request(`/global-patterns${suffix}`)
  }

  submitGlobalCandidate(input: GlobalPatternCandidateInput): Promise<GlobalPatternCandidate> {
    return this.request('/global-patterns/candidates', input)
  }

  globalCandidates(): Promise<Items<GlobalPatternCandidate>> {
    return this.request('/global-patterns/candidates')
  }

  decideGlobalCandidate(
    candidateId: string,
    input: GlobalPublicationDecisionInput,
  ): Promise<GlobalPublicationDecisionResult> {
    return this.request(`/global-patterns/candidates/${encodeURIComponent(candidateId)}/decision`, input)
  }

  memoryMap(includeInactive = false): Promise<MemoryMapSnapshot> {
    const suffix = includeInactive ? '?include_inactive=true' : ''
    return this.request(`/memory-map${suffix}`)
  }

  nexusConnection(): Promise<NexusConnection> {
    return this.request('/nexus-connection')
  }

  nexusDetection(): Promise<NexusDetectionState> {
    return this.request('/nexus-detection')
  }

  configureNexusDetection(input: NexusDetectionConfigInput): Promise<NexusDetectionState> {
    return this.request('/admin/nexus-detection/config', input)
  }

  detectNexusAgents(): Promise<NexusDetectionState> {
    return this.request('/admin/nexus-detection/detect', {})
  }

  companyRecords(
    wikiId: string,
    companyId: string,
    filters: CompanyRecordQuery = {},
  ): Promise<Items<RecordSummary>> {
    const query = new URLSearchParams()
    if (filters.project_id) query.set('project_id', filters.project_id)
    if (filters.q) query.set('q', filters.q)
    if (filters.limit !== undefined) query.set('limit', String(filters.limit))
    if (filters.offset !== undefined) query.set('offset', String(filters.offset))
    const suffix = query.toString() ? `?${query}` : ''
    return this.request(
      `/wikis/${encodeURIComponent(wikiId)}/companies/${encodeURIComponent(companyId)}/records${suffix}`,
    )
  }

  createCompanyRecord(
    wikiId: string,
    companyId: string,
    input: RecordInput,
  ): Promise<RecordDetail> {
    return this.request(
      `/wikis/${encodeURIComponent(wikiId)}/companies/${encodeURIComponent(companyId)}/records`,
      input,
    )
  }

  privateExperiences(wikiId: string, q = ''): Promise<Items<PrivateExperience>> {
    const query = new URLSearchParams()
    if (q.trim()) query.set('q', q.trim())
    const suffix = query.toString() ? `?${query}` : ''
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/private-experiences${suffix}`)
  }

  createPrivateExperience(
    wikiId: string,
    input: PrivateExperienceInput,
  ): Promise<PrivateExperience> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/private-experiences`, input)
  }

  layerRules(): Promise<Items<LayerGovernanceRule>> {
    return this.request('/layer-rules')
  }

  updateLayerRule(layerKey: LayerKey, input: LayerRuleInput): Promise<LayerGovernanceRule> {
    return this.request(`/admin/layer-rules/${encodeURIComponent(layerKey)}`, input)
  }

  insightTaskUsage(wikiId: string, taskId: string): Promise<InsightTaskUsage> {
    return this.request(
      `/wikis/${encodeURIComponent(wikiId)}/insight-tasks/${encodeURIComponent(taskId)}/usage`,
    )
  }

  semanticSearch(wikiId: string, query: string, limit = 5): Promise<SemanticSearchResponse> {
    return this.request(
      `/wikis/${encodeURIComponent(wikiId)}/semantic-search`,
      { query, limit },
      200,
    )
  }

  graphEntities(
    wikiId: string,
    filters: { entity_type?: TechEntityType | ''; q?: string; include_retired?: boolean; limit?: number } = {},
  ): Promise<Items<TechEntitySummary>> {
    const query = new URLSearchParams()
    if (filters.entity_type) query.set('entity_type', filters.entity_type)
    if (filters.q?.trim()) query.set('q', filters.q.trim())
    if (filters.include_retired) query.set('include_retired', 'true')
    if (filters.limit !== undefined) query.set('limit', String(filters.limit))
    const suffix = query.toString() ? `?${query}` : ''
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/graph/entities${suffix}`)
  }

  graphEntity(wikiId: string, entityId: string): Promise<TechEntityDetail> {
    return this.request(
      `/wikis/${encodeURIComponent(wikiId)}/graph/entities/${encodeURIComponent(entityId)}`,
    )
  }

  createGraphEntity(wikiId: string, input: CreateTechEntityInput): Promise<TechEntityDetail> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/graph/entities`, input)
  }

  updateGraphEntity(
    wikiId: string,
    entityId: string,
    input: UpdateTechEntityInput,
  ): Promise<TechEntityDetail> {
    return this.request(
      `/wikis/${encodeURIComponent(wikiId)}/graph/entities/${encodeURIComponent(entityId)}`,
      input,
      200,
      'PATCH',
    )
  }

  createGraphEdge(wikiId: string, input: CreateTechEdgeInput): Promise<DependencyEdgeView> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/graph/edges`, input)
  }

  transitionGraphEdge(
    wikiId: string,
    edgeId: string,
    input: TransitionTechEdgeInput,
  ): Promise<EdgeTransitionOutcome> {
    return this.request(
      `/wikis/${encodeURIComponent(wikiId)}/graph/edges/${encodeURIComponent(edgeId)}/transitions`,
      input,
      201,
      'POST',
    )
  }

  createGraphLink(wikiId: string, input: CreateTechLinkInput): Promise<EntityKnowledgeLinkView> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/graph/links`, input)
  }

  graphImpact(
    wikiId: string,
    entityId: string,
    options: { direction?: TechImpactDirection; max_hops?: number; limit?: number } = {},
  ): Promise<ImpactAnalysisResponse> {
    const query = new URLSearchParams()
    if (options.direction) query.set('direction', options.direction)
    if (options.max_hops !== undefined) query.set('max_hops', String(options.max_hops))
    if (options.limit !== undefined) query.set('limit', String(options.limit))
    const suffix = query.toString() ? `?${query}` : ''
    return this.request(
      `/wikis/${encodeURIComponent(wikiId)}/graph/entities/${encodeURIComponent(entityId)}/impact${suffix}`,
    )
  }

  hybridContext(wikiId: string, input: HybridContextInput): Promise<HybridContextResponse> {
    return this.request(`/wikis/${encodeURIComponent(wikiId)}/hybrid-context`, input, 200)
  }
}
