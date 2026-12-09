<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ApiClient, ApiError, errorMessage } from '../api'
import type {
  EpistemicKind,
  HybridContextResponse,
  ImpactAnalysisResponse,
  TechEntityDetail,
  TechEntitySummary,
  TechEntityType,
  TechImpactDirection,
  TechLinkKind,
  TechRelationType,
} from '../types'

const props = defineProps<{ api: ApiClient; wikiId: string }>()
const emit = defineEmits<{
  (e: 'open-record', recordId: string): void
  (e: 'open-source', sourceId: string): void
}>()

const entityTypes: Array<{ value: TechEntityType; label: string }> = [
  { value: 'client', label: 'Client' },
  { value: 'service', label: 'Service' },
  { value: 'sap_integration', label: 'SAP Integration' },
  { value: 'repository', label: 'Repository' },
  { value: 'team', label: 'Team' },
]

const relationTypes: TechRelationType[] = [
  'depends_on',
  'integrates_with',
  'owned_by',
  'hosted_in',
  'belongs_to',
  'exposes',
]

const linkKinds: TechLinkKind[] = ['documents', 'impacts', 'governs', 'incident']

function newSubmissionId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID()
  }
  return '00000000-0000-4000-8000-000000000001'
}

function parseSourceIds(raw: string): string[] {
  return raw
    .split(',')
    .map(part => part.trim())
    .filter(Boolean)
}

// Catalog state
const entities = ref<TechEntitySummary[]>([])
const catalogState = ref<'idle' | 'loading' | 'ready' | 'empty' | 'error'>('idle')
const catalogError = ref('')
const filterType = ref<TechEntityType | ''>('')
const filterQuery = ref('')
const includeRetired = ref(false)

// Selected entity detail & impact analysis state
const selectedEntityId = ref('')
const entityDetail = ref<TechEntityDetail | null>(null)
const impact = ref<ImpactAnalysisResponse | null>(null)
const impactDirection = ref<TechImpactDirection>('both')
const impactHops = ref(2)
const impactBusy = ref(false)
const impactError = ref('')

// Hybrid context state
const hybridQuery = ref('')
const hybridUseAnchor = ref(false)
const hybridHops = ref(2)
const hybridBusy = ref(false)
const hybridState = ref<'idle' | 'loading' | 'ready' | 'unavailable' | 'error'>('idle')
const hybridMessage = ref('')
const hybridResult = ref<HybridContextResponse | null>(null)

// Mutation forms state (preserve confirmed saves separately from refresh failures)
const notice = ref('')
const mutationError = ref('')
const saveBusy = ref(false)

const newEntityType = ref<TechEntityType>('service')
const newEntityKey = ref('')
const newEntityName = ref('')
const newEntityDesc = ref('')
const newEntityEpistemic = ref<EpistemicKind>('verified_fact')
const newEntitySources = ref('')

const edgeSourceId = ref('')
const edgeTargetId = ref('')
const edgeRelation = ref<TechRelationType>('depends_on')
const edgeRationale = ref('')
const edgeEpistemic = ref<EpistemicKind>('verified_fact')
const edgeSources = ref('')

const linkEntityId = ref('')
const linkRecordId = ref('')
const linkKind = ref<TechLinkKind>('documents')

// In-place entity metadata update form (FR-001, FR-013)
const editName = ref('')
const editDesc = ref('')
const editEpistemic = ref<EpistemicKind>('verified_fact')
const editAddSources = ref('')

// Edge dispute / explicit substitution form (FR-005, FR-013)
const transitionEdgeId = ref('')
const transitionExplicit = ref(false)
const transitionNewTarget = ref('')
const transitionRationale = ref('')
const transitionEpistemic = ref<'verified_fact' | 'decision'>('decision')
const transitionSources = ref('')

async function loadEntities() {
  catalogState.value = 'loading'
  catalogError.value = ''
  try {
    const res = await props.api.graphEntities(props.wikiId, {
      entity_type: filterType.value,
      q: filterQuery.value,
      include_retired: includeRetired.value,
      limit: 50,
    })
    entities.value = res.items
    catalogState.value = res.items.length === 0 ? 'empty' : 'ready'
  } catch (cause) {
    entities.value = []
    catalogState.value = 'error'
    catalogError.value = errorMessage(cause)
  }
}

async function inspectEntity(entityId: string) {
  selectedEntityId.value = entityId
  impactBusy.value = true
  impactError.value = ''
  entityDetail.value = null
  impact.value = null
  try {
    const [detail, impactRes] = await Promise.all([
      props.api.graphEntity(props.wikiId, entityId),
      props.api.graphImpact(props.wikiId, entityId, {
        direction: impactDirection.value,
        max_hops: impactHops.value,
        limit: 20,
      }),
    ])
    entityDetail.value = detail
    impact.value = impactRes
    editName.value = detail.entity.name
    editDesc.value = detail.entity.description
    editEpistemic.value = detail.entity.epistemic_kind
    editAddSources.value = ''
    if (!transitionEdgeId.value && impactRes.edges.length > 0) {
      transitionEdgeId.value = impactRes.edges[0]!.edge_id
    }
  } catch (cause) {
    impactError.value = errorMessage(cause)
  } finally {
    impactBusy.value = false
  }
}

async function runImpactOnly() {
  if (!selectedEntityId.value || impactBusy.value) return
  impactBusy.value = true
  impactError.value = ''
  try {
    impact.value = await props.api.graphImpact(props.wikiId, selectedEntityId.value, {
      direction: impactDirection.value,
      max_hops: impactHops.value,
      limit: 20,
    })
  } catch (cause) {
    impact.value = null
    impactError.value = errorMessage(cause)
  } finally {
    impactBusy.value = false
  }
}

async function createEntity() {
  if (saveBusy.value) return
  saveBusy.value = true
  notice.value = ''
  mutationError.value = ''
  try {
    const created = await props.api.createGraphEntity(props.wikiId, {
      submission_id: newSubmissionId(),
      entity_type: newEntityType.value,
      canonical_key: newEntityKey.value.trim(),
      name: newEntityName.value.trim(),
      description: newEntityDesc.value.trim(),
      client_id: null,
      project_id: null,
      company_id: null,
      epistemic_kind: newEntityEpistemic.value,
      source_ids: parseSourceIds(newEntitySources.value),
    })
    notice.value = `Entity ${created.entity.name} saved.`
    newEntityKey.value = ''
    newEntityName.value = ''
    newEntityDesc.value = ''
    try {
      await loadEntities()
    } catch (refreshCause) {
      mutationError.value = `Saved; catalog refresh failed. ${errorMessage(refreshCause)}`
    }
  } catch (cause) {
    mutationError.value = errorMessage(cause)
  } finally {
    saveBusy.value = false
  }
}

async function createEdge() {
  if (saveBusy.value) return
  saveBusy.value = true
  notice.value = ''
  mutationError.value = ''
  try {
    const edge = await props.api.createGraphEdge(props.wikiId, {
      submission_id: newSubmissionId(),
      source_entity_id: edgeSourceId.value.trim(),
      target_entity_id: edgeTargetId.value.trim(),
      relation_type: edgeRelation.value,
      rationale: edgeRationale.value.trim(),
      epistemic_kind: edgeEpistemic.value,
      source_ids: parseSourceIds(edgeSources.value),
    })
    notice.value = `Dependency edge ${edge.relation_type} saved.`
    edgeRationale.value = ''
    if (selectedEntityId.value) {
      try {
        await inspectEntity(selectedEntityId.value)
      } catch (refreshCause) {
        mutationError.value = `Saved; impact refresh failed. ${errorMessage(refreshCause)}`
      }
    }
  } catch (cause) {
    mutationError.value = errorMessage(cause)
  } finally {
    saveBusy.value = false
  }
}

async function createLink() {
  if (saveBusy.value) return
  saveBusy.value = true
  notice.value = ''
  mutationError.value = ''
  try {
    const link = await props.api.createGraphLink(props.wikiId, {
      submission_id: newSubmissionId(),
      entity_id: linkEntityId.value.trim(),
      record_id: linkRecordId.value.trim(),
      link_kind: linkKind.value,
    })
    notice.value = `Linked record ${link.record_id} to entity ${link.entity_id}.`
    linkRecordId.value = ''
    if (selectedEntityId.value === link.entity_id) {
      try {
        await inspectEntity(selectedEntityId.value)
      } catch (refreshCause) {
        mutationError.value = `Saved; detail refresh failed. ${errorMessage(refreshCause)}`
      }
    }
  } catch (cause) {
    mutationError.value = errorMessage(cause)
  } finally {
    saveBusy.value = false
  }
}

async function updateSelectedEntity() {
  if (saveBusy.value || !selectedEntityId.value) return
  saveBusy.value = true
  notice.value = ''
  mutationError.value = ''
  try {
    const addSources = parseSourceIds(editAddSources.value)
    const updated = await props.api.updateGraphEntity(props.wikiId, selectedEntityId.value, {
      submission_id: newSubmissionId(),
      name: editName.value.trim(),
      description: editDesc.value.trim(),
      epistemic_kind: editEpistemic.value,
      ...(addSources.length > 0 ? { add_source_ids: addSources } : {}),
    })
    entityDetail.value = updated
    editAddSources.value = ''
    notice.value = `Entity ${updated.entity.name} updated.`
    try {
      await loadEntities()
    } catch (refreshCause) {
      mutationError.value = `Saved; catalog refresh failed. ${errorMessage(refreshCause)}`
    }
  } catch (cause) {
    mutationError.value = errorMessage(cause)
  } finally {
    saveBusy.value = false
  }
}

async function submitEdgeTransition() {
  if (saveBusy.value || !transitionEdgeId.value.trim()) return
  saveBusy.value = true
  notice.value = ''
  mutationError.value = ''
  try {
    const outcome = await props.api.transitionGraphEdge(props.wikiId, transitionEdgeId.value.trim(), {
      submission_id: newSubmissionId(),
      explicit_substitution: transitionExplicit.value,
      new_target_entity_id: transitionNewTarget.value.trim() || null,
      rationale: transitionRationale.value.trim(),
      epistemic_kind: transitionEpistemic.value,
      source_ids: parseSourceIds(transitionSources.value),
    })
    notice.value =
      outcome.status === 'edge_superseded'
        ? `Dependency edge ${outcome.previous_edge_id} superseded.`
        : `Dependency dispute recorded for edge ${outcome.previous_edge_id}.`
    transitionRationale.value = ''
    if (selectedEntityId.value) {
      try {
        await inspectEntity(selectedEntityId.value)
      } catch (refreshCause) {
        mutationError.value = `Saved; impact refresh failed. ${errorMessage(refreshCause)}`
      }
    }
  } catch (cause) {
    mutationError.value = errorMessage(cause)
  } finally {
    saveBusy.value = false
  }
}

async function runHybridContext() {
  const q = hybridQuery.value.trim()
  const anchors = hybridUseAnchor.value && selectedEntityId.value ? [selectedEntityId.value] : []
  if (!q && anchors.length === 0) return
  if (hybridBusy.value) return

  hybridBusy.value = true
  hybridState.value = 'loading'
  hybridMessage.value = 'Retrieving hybrid context...'
  hybridResult.value = null
  try {
    const res = await props.api.hybridContext(props.wikiId, {
      query: q || undefined,
      anchor_entity_ids: anchors,
      max_hops: hybridHops.value,
      limit: 10,
    })
    hybridResult.value = res
    if (res.semantic_status === 'unavailable') {
      hybridState.value = 'unavailable'
      hybridMessage.value =
        'Semantic search is unavailable; showing structural dependency graph context only.'
    } else {
      hybridState.value = 'ready'
      hybridMessage.value = `${res.records.length} record(s) and ${res.entities.length} technical component(s) retrieved.`
    }
  } catch (cause) {
    hybridResult.value = null
    if (cause instanceof ApiError && cause.status === 503) {
      hybridState.value = 'unavailable'
      hybridMessage.value =
        'Semantic search is currently unavailable. Structural dependency catalog and impact analysis remain fully operational.'
    } else {
      hybridState.value = 'error'
      hybridMessage.value = errorMessage(cause)
    }
  } finally {
    hybridBusy.value = false
  }
}

onMounted(() => {
  void loadEntities()
})
</script>

<template>
  <div class="dependency-graph-workspace">
    <p v-if="notice" role="status" aria-live="polite" class="notice">{{ notice }}</p>
    <p v-if="mutationError" role="alert" aria-live="polite" class="error">{{ mutationError }}</p>

    <section aria-labelledby="graph-catalog-heading" :aria-busy="catalogState === 'loading'">
      <h3 id="graph-catalog-heading">Technical dependency catalog</h3>
      <form name="graph-filter" @submit.prevent="loadEntities">
        <div class="field-grid">
          <label for="graph-filter-type">
            Entity type
            <select id="graph-filter-type" v-model="filterType" name="entity-type">
              <option value="">All types</option>
              <option v-for="item in entityTypes" :key="item.value" :value="item.value">
                {{ item.label }}
              </option>
            </select>
          </label>
          <label for="graph-filter-q">
            Filter by name or key
            <input
              id="graph-filter-q"
              v-model="filterQuery"
              name="graph-q"
              type="search"
              placeholder="billing, sap, team..."
            />
          </label>
          <label class="checkbox" for="graph-include-retired">
            <input id="graph-include-retired" v-model="includeRetired" type="checkbox" />
            Include retired entities
          </label>
        </div>
        <div class="actions">
          <button type="submit" :disabled="catalogState === 'loading'">Apply filter</button>
        </div>
      </form>

      <p v-if="catalogState === 'error'" role="alert" class="error">{{ catalogError }}</p>
      <p v-else-if="catalogState === 'empty'" role="status">
        No technical entities registered for this filter.
      </p>

      <ul v-if="entities.length > 0" class="wiki-list" aria-label="Technical entities">
        <li v-for="entity in entities" :key="entity.id">
          <div class="actions">
            <button
              type="button"
              :aria-pressed="selectedEntityId === entity.id"
              @click="inspectEntity(entity.id)"
            >
              {{ entity.name }}
            </button>
            <small>
              {{ entity.entity_type }} · {{ entity.canonical_key }} · {{ entity.epistemic_kind }} · {{ entity.state }}
            </small>
          </div>
          <p v-if="entity.description">{{ entity.description }}</p>
          <small v-if="entity.source_ids.length > 0">
            Sources:
            <button
              v-for="sid in entity.source_ids"
              :key="sid"
              type="button"
              @click="emit('open-source', sid)"
            >
              {{ sid }}
            </button>
          </small>
        </li>
      </ul>
    </section>

    <section
      v-if="selectedEntityId"
      aria-labelledby="graph-impact-heading"
      :aria-busy="impactBusy"
    >
      <h3 id="graph-impact-heading">Impact analysis</h3>
      <form name="graph-impact-controls" @submit.prevent="runImpactOnly">
        <div class="field-grid">
          <label for="impact-direction">
            Direction
            <select id="impact-direction" v-model="impactDirection" name="direction">
              <option value="both">Both (upstream and downstream)</option>
              <option value="downstream">Downstream (what this depends on)</option>
              <option value="upstream">Upstream (what depends on this)</option>
            </select>
          </label>
          <label for="impact-hops">
            Max hops (1 to 3)
            <select id="impact-hops" v-model.number="impactHops" name="max-hops">
              <option :value="1">1 hop</option>
              <option :value="2">2 hops</option>
              <option :value="3">3 hops</option>
            </select>
          </label>
        </div>
        <div class="actions">
          <button type="submit" :disabled="impactBusy">Update impact view</button>
        </div>
      </form>

      <p v-if="impactError" role="alert" class="error">{{ impactError }}</p>

      <div v-if="impact">
        <h4>Impacted components ({{ impact.entities.length }})</h4>
        <p v-if="impact.entities.length === 0" role="status">
          No connected active components found within {{ impact.max_hops }} hop(s).
        </p>
        <table v-else aria-label="Impacted technical components">
          <thead>
            <tr>
              <th>Component</th>
              <th>Type</th>
              <th>Hops</th>
              <th>Sources</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="item in impact.entities" :key="item.entity_id">
              <td>
                <button type="button" @click="inspectEntity(item.entity_id)">
                  {{ item.name }}
                </button>
                <small>{{ item.canonical_key }}</small>
              </td>
              <td>{{ item.entity_type }}</td>
              <td>{{ item.hop_distance }}</td>
              <td>
                <button
                  v-for="sid in item.source_ids"
                  :key="sid"
                  type="button"
                  @click="emit('open-source', sid)"
                >
                  {{ sid }}
                </button>
              </td>
            </tr>
          </tbody>
        </table>

        <div v-if="impact.disputes.length > 0" class="warning" role="region" aria-label="Open dependency disputes">
          <h4>Open dependency disputes ({{ impact.disputes.length }})</h4>
          <ul class="record-list">
            <li v-for="d in impact.disputes" :key="d.dispute_id">
              <strong>Edge {{ d.edge_id }}:</strong> {{ d.note }}
              <small>
                Original sources: {{ d.original_source_ids.join(', ') }} ·
                Contradicting sources: {{ d.contradicting_source_ids.join(', ') }}
              </small>
            </li>
          </ul>
        </div>

        <h4>Linked knowledge records ({{ impact.linked_records.length }})</h4>
        <ul v-if="impact.linked_records.length > 0" class="record-list" aria-label="Linked records">
          <li v-for="rec in impact.linked_records" :key="`${rec.record_id}-${rec.entity_id}`">
            <button type="button" @click="emit('open-record', rec.record_id)">
              {{ rec.title }}
            </button>
            <small>{{ rec.link_kind }} · hop {{ rec.hop_distance }} · revision {{ rec.revision_id }}</small>
            <span v-if="rec.source_ids.length > 0">
              <button
                v-for="sid in rec.source_ids"
                :key="sid"
                type="button"
                @click="emit('open-source', sid)"
              >
                {{ sid }}
              </button>
            </span>
          </li>
        </ul>
      </div>

      <form
        v-if="entityDetail && entityDetail.entity.state === 'active'"
        name="update-tech-entity"
        @submit.prevent="updateSelectedEntity"
      >
        <h4>Update selected entity metadata</h4>
        <div class="field-grid">
          <label for="edit-entity-name">
            Display name
            <input id="edit-entity-name" v-model="editName" name="edit-name" required :disabled="saveBusy" />
          </label>
          <label for="edit-entity-epistemic">
            Epistemic kind
            <select id="edit-entity-epistemic" v-model="editEpistemic" name="edit-epistemic" :disabled="saveBusy">
              <option value="verified_fact">verified_fact</option>
              <option value="decision">decision</option>
              <option value="assumption">assumption</option>
            </select>
          </label>
          <label for="edit-entity-sources">
            Additional source IDs (comma-separated, optional)
            <input id="edit-entity-sources" v-model="editAddSources" name="edit-add-sources" placeholder="source-2" :disabled="saveBusy" />
          </label>
        </div>
        <label for="edit-entity-desc">
          Description
          <textarea id="edit-entity-desc" v-model="editDesc" name="edit-description" rows="2" :disabled="saveBusy" />
        </label>
        <div class="actions">
          <button type="submit" :disabled="saveBusy">Save entity changes</button>
        </div>
      </form>

      <form name="transition-tech-edge" @submit.prevent="submitEdgeTransition">
        <h4>Record dispute or supersede dependency edge</h4>
        <div class="field-grid">
          <label for="transition-edge-id">
            Edge ID
            <input id="transition-edge-id" v-model="transitionEdgeId" name="transition-edge-id" required :disabled="saveBusy" />
          </label>
          <label for="transition-mode">
            Action
            <select
              id="transition-mode"
              :value="transitionExplicit ? 'substitute' : 'dispute'"
              name="transition-mode"
              :disabled="saveBusy"
              @change="transitionExplicit = ($event.target as HTMLSelectElement).value === 'substitute'"
            >
              <option value="dispute">Record open dispute (keep current edge active)</option>
              <option value="substitute">Explicit substitution (supersede edge & resolve disputes)</option>
            </select>
          </label>
          <label for="transition-target-id">
            Proposed or replacement target entity ID (optional)
            <input id="transition-target-id" v-model="transitionNewTarget" name="transition-target-id" :disabled="saveBusy" />
          </label>
          <label for="transition-epistemic">
            Epistemic kind
            <select id="transition-epistemic" v-model="transitionEpistemic" name="transition-epistemic" :disabled="saveBusy">
              <option value="decision">decision</option>
              <option value="verified_fact">verified_fact</option>
            </select>
          </label>
          <label for="transition-sources">
            Supporting source IDs (comma-separated)
            <input id="transition-sources" v-model="transitionSources" name="transition-sources" required :disabled="saveBusy" />
          </label>
        </div>
        <label for="transition-rationale">
          Rationale / contradiction note
          <input id="transition-rationale" v-model="transitionRationale" name="transition-rationale" required :disabled="saveBusy" />
        </label>
        <div class="actions">
          <button type="submit" :disabled="saveBusy">
            {{ transitionExplicit ? 'Supersede edge' : 'Record dispute' }}
          </button>
        </div>
      </form>
    </section>

    <section aria-labelledby="hybrid-context-heading" :aria-busy="hybridBusy">
      <h3 id="hybrid-context-heading">Hybrid context retrieval</h3>
      <p>Combines semantic matching with bounded technical dependency expansion.</p>
      <form name="hybrid-context-form" @submit.prevent="runHybridContext">
        <div class="field-grid">
          <label for="hybrid-query-input">
            Semantic query
            <input
              id="hybrid-query-input"
              v-model="hybridQuery"
              name="hybrid-query"
              type="search"
              maxlength="512"
              placeholder="e.g., electronic invoice tax rules or SAP BAPI timeout"
              :disabled="hybridBusy"
            />
          </label>
          <label for="hybrid-hops-input">
            Expansion hops
            <select id="hybrid-hops-input" v-model.number="hybridHops" name="hybrid-hops" :disabled="hybridBusy">
              <option :value="1">1 hop</option>
              <option :value="2">2 hops</option>
              <option :value="3">3 hops</option>
            </select>
          </label>
          <label v-if="selectedEntityId" class="checkbox" for="hybrid-anchor-check">
            <input id="hybrid-anchor-check" v-model="hybridUseAnchor" type="checkbox" :disabled="hybridBusy" />
            Include selected entity as structural anchor
          </label>
        </div>
        <div class="actions">
          <button
            type="submit"
            :disabled="hybridBusy || (!hybridQuery.trim() && !(hybridUseAnchor && selectedEntityId))"
          >
            Retrieve hybrid context
          </button>
        </div>
      </form>

      <p
        v-if="hybridMessage"
        :role="hybridState === 'unavailable' || hybridState === 'error' ? 'alert' : 'status'"
        aria-live="polite"
        :class="hybridState === 'unavailable' ? 'warning' : hybridState === 'error' ? 'error' : 'notice'"
      >
        {{ hybridMessage }}
      </p>

      <div v-if="hybridResult">
        <h4>Retrieved records ({{ hybridResult.records.length }})</h4>
        <ul v-if="hybridResult.records.length > 0" class="record-list" aria-label="Hybrid context records">
          <li v-for="hit in hybridResult.records" :key="hit.record_id">
            <button type="button" @click="emit('open-record', hit.record_id)">
              {{ hit.title }}
            </button>
            <small>{{ hit.origin }} · hop {{ hit.hop_distance }} · revision {{ hit.revision_id }}</small>
            <span v-if="hit.source_ids.length > 0">
              <button
                v-for="sid in hit.source_ids"
                :key="sid"
                type="button"
                @click="emit('open-source', sid)"
              >
                {{ sid }}
              </button>
            </span>
          </li>
        </ul>
        <h4>Connected technical entities ({{ hybridResult.entities.length }})</h4>
        <ul v-if="hybridResult.entities.length > 0" class="record-list" aria-label="Hybrid context entities">
          <li v-for="ent in hybridResult.entities" :key="ent.entity_id">
            <button type="button" @click="inspectEntity(ent.entity_id)">
              {{ ent.name }}
            </button>
            <small>{{ ent.entity_type }} · {{ ent.canonical_key }} · hop {{ ent.hop_distance }}</small>
          </li>
        </ul>
      </div>
    </section>

    <section aria-labelledby="graph-manage-heading" :aria-busy="saveBusy">
      <h3 id="graph-manage-heading">Register components, dependencies, and links</h3>
      <form name="create-tech-entity" @submit.prevent="createEntity">
        <h4>New technical entity</h4>
        <div class="field-grid">
          <label for="new-entity-type">
            Entity type
            <select id="new-entity-type" v-model="newEntityType" required :disabled="saveBusy">
              <option v-for="item in entityTypes" :key="item.value" :value="item.value">
                {{ item.label }}
              </option>
            </select>
          </label>
          <label for="new-entity-key">
            Canonical key
            <input id="new-entity-key" v-model="newEntityKey" required placeholder="svc/billing-api" :disabled="saveBusy" />
          </label>
          <label for="new-entity-name">
            Display name
            <input id="new-entity-name" v-model="newEntityName" required placeholder="Electronic Billing API" :disabled="saveBusy" />
          </label>
          <label for="new-entity-epistemic">
            Epistemic kind
            <select id="new-entity-epistemic" v-model="newEntityEpistemic" :disabled="saveBusy">
              <option value="verified_fact">verified_fact</option>
              <option value="decision">decision</option>
              <option value="assumption">assumption</option>
            </select>
          </label>
          <label for="new-entity-sources">
            Source IDs (comma-separated)
            <input id="new-entity-sources" v-model="newEntitySources" required placeholder="source-1" :disabled="saveBusy" />
          </label>
        </div>
        <label for="new-entity-desc">
          Description
          <textarea id="new-entity-desc" v-model="newEntityDesc" rows="2" :disabled="saveBusy" />
        </label>
        <div class="actions">
          <button type="submit" :disabled="saveBusy">Register entity</button>
        </div>
      </form>

      <form name="create-tech-edge" @submit.prevent="createEdge">
        <h4>New directed dependency</h4>
        <div class="field-grid">
          <label for="edge-source-id">
            Source entity ID
            <input id="edge-source-id" v-model="edgeSourceId" required :disabled="saveBusy" />
          </label>
          <label for="edge-target-id">
            Target entity ID
            <input id="edge-target-id" v-model="edgeTargetId" required :disabled="saveBusy" />
          </label>
          <label for="edge-relation">
            Relation type
            <select id="edge-relation" v-model="edgeRelation" :disabled="saveBusy">
              <option v-for="rel in relationTypes" :key="rel" :value="rel">{{ rel }}</option>
            </select>
          </label>
          <label for="edge-epistemic">
            Epistemic kind
            <select id="edge-epistemic" v-model="edgeEpistemic" :disabled="saveBusy">
              <option value="verified_fact">verified_fact</option>
              <option value="decision">decision</option>
              <option value="assumption">assumption</option>
            </select>
          </label>
          <label for="edge-sources">
            Source IDs (comma-separated)
            <input id="edge-sources" v-model="edgeSources" required :disabled="saveBusy" />
          </label>
        </div>
        <label for="edge-rationale">
          Rationale
          <input id="edge-rationale" v-model="edgeRationale" required :disabled="saveBusy" />
        </label>
        <div class="actions">
          <button type="submit" :disabled="saveBusy">Register dependency</button>
        </div>
      </form>

      <form name="create-tech-link" @submit.prevent="createLink">
        <h4>Link entity to knowledge record</h4>
        <div class="field-grid">
          <label for="link-entity-id">
            Entity ID
            <input id="link-entity-id" v-model="linkEntityId" required :disabled="saveBusy" />
          </label>
          <label for="link-record-id">
            Record ID
            <input id="link-record-id" v-model="linkRecordId" required :disabled="saveBusy" />
          </label>
          <label for="link-kind">
            Link kind
            <select id="link-kind" v-model="linkKind" :disabled="saveBusy">
              <option v-for="lk in linkKinds" :key="lk" :value="lk">{{ lk }}</option>
            </select>
          </label>
        </div>
        <div class="actions">
          <button type="submit" :disabled="saveBusy">Link record</button>
        </div>
      </form>
    </section>
  </div>
</template>
