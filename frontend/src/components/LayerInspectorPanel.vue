<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue'
import { ApiClient, errorMessage } from '../api'
import type {
  ActiveSelection,
  AgentMapColumn,
  EpistemicKind,
  GlobalDecisionKind,
  GlobalLayerSummary,
  GlobalPattern,
  GlobalPatternCandidate,
  LayerGovernanceRule,
  PrivateExperience,
  RecordDetail,
  RecordSummary,
} from '../types'
import RecordView from '../views/RecordView.vue'

const props = defineProps<{
  api: ApiClient
  selection: Exclude<ActiveSelection, null>
  agents: AgentMapColumn[]
  rules: LayerGovernanceRule[]
  globalSummary: GlobalLayerSummary
}>()

const emit = defineEmits<{
  'select-company': [wikiId: string, companyId: string]
  'open-wiki': [wikiId: string]
  'request-contribute': [layer: 'llmwiki_company' | 'depthwiki_private' | 'depthwiki_global', wikiId?: string, companyId?: string]
  'refresh-map': []
}>()

// Common inspector state (atomically cleared on every selection switch)
const loading = ref(false)
const busy = ref(false)
const error = ref('')
const notice = ref('')

// LLMWiki company state
const companyRecords = ref<RecordSummary[]>([])
const selectedRecord = ref<RecordDetail | null>(null)
const companySearch = ref('')

// DepthWiki private state
const privateEntries = ref<PrivateExperience[]>([])
const privateSearch = ref('')
const privateTitle = ref('')
const privateBody = ref('')
const privateEpistemic = ref<EpistemicKind>('decision')
const privateOriginRef = ref('logica-operativa-agente')

// DepthWiki global state
const globalPatterns = ref<GlobalPattern[]>([])
const globalSearch = ref('')
const globalCandidates = ref<GlobalPatternCandidate[]>([])
const candidateError = ref('')
const candidateTitle = ref('')
const candidateBody = ref('')
const candidateEpistemic = ref<EpistemicKind>('verified_fact')
const candidateSanitization = ref('')
const candidateNoPrivate = ref(false)
const decisionForms = reactive<
  Record<string, { decision: GlobalDecisionKind; confirmed: boolean; reason: string }>
>({})

function ensureDecisionForm(candidateId: string) {
  if (!decisionForms[candidateId]) {
    decisionForms[candidateId] = { decision: 'approved', confirmed: false, reason: '' }
  }
  return decisionForms[candidateId]
}

const currentAgent = computed(() => {
  const sel = props.selection
  if (sel.kind === 'global') return null
  return props.agents.find((agent) => agent.wiki_id === sel.wikiId) ?? null
})

const isReadOnlyAgent = computed(() => Boolean(currentAgent.value?.read_only))

const currentCompany = computed(() => {
  const sel = props.selection
  if (sel.kind !== 'llmwiki' || !sel.companyId) return null
  return (
    currentAgent.value?.companies.find((c) => c.company_id === sel.companyId) ?? null
  )
})

const currentRule = computed(() => {
  const key =
    props.selection.kind === 'llmwiki'
      ? 'llmwiki_company'
      : props.selection.kind === 'private'
        ? 'depthwiki_private'
        : 'depthwiki_global'
  return props.rules.find((r) => r.layer_key === key) ?? null
})

const selectionKey = computed(() => {
  if (props.selection.kind === 'llmwiki') {
    return `llmwiki:${props.selection.wikiId}:${props.selection.companyId ?? ''}`
  }
  if (props.selection.kind === 'private') {
    return `private:${props.selection.wikiId}`
  }
  return 'global'
})

function resetLocalState() {
  error.value = ''
  notice.value = ''
  candidateError.value = ''
  companyRecords.value = []
  selectedRecord.value = null
  privateEntries.value = []
  globalPatterns.value = []
  globalCandidates.value = []
}

async function loadCompanyRecords() {
  if (props.selection.kind !== 'llmwiki' || !props.selection.companyId) {
    companyRecords.value = []
    return
  }
  loading.value = true
  error.value = ''
  selectedRecord.value = null
  try {
    const response = await props.api.companyRecords(
      props.selection.wikiId,
      props.selection.companyId,
      { q: companySearch.value.trim() || undefined },
    )
    companyRecords.value = response.items
  } catch (cause) {
    companyRecords.value = []
    error.value = errorMessage(cause)
  } finally {
    loading.value = false
  }
}

async function openRecord(recordId: string) {
  if (props.selection.kind !== 'llmwiki') return
  busy.value = true
  error.value = ''
  try {
    selectedRecord.value = await props.api.record(props.selection.wikiId, recordId)
  } catch (cause) {
    selectedRecord.value = null
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

async function loadPrivateExperiences() {
  if (props.selection.kind !== 'private') return
  loading.value = true
  error.value = ''
  try {
    privateEntries.value = (
      await props.api.privateExperiences(props.selection.wikiId, privateSearch.value)
    ).items
  } catch (cause) {
    privateEntries.value = []
    error.value = errorMessage(cause)
  } finally {
    loading.value = false
  }
}

async function createPrivateExperience() {
  if (props.selection.kind !== 'private' || busy.value || isReadOnlyAgent.value) return
  busy.value = true
  error.value = ''
  notice.value = ''
  try {
    await props.api.createPrivateExperience(props.selection.wikiId, {
      title: privateTitle.value,
      body_markdown: privateBody.value,
      epistemic_kind: privateEpistemic.value,
      origin_ref: privateOriginRef.value,
    })
    privateTitle.value = ''
    privateBody.value = ''
    notice.value = 'Experiencia operativa guardada en DepthWiki privado del agente.'
    await loadPrivateExperiences()
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

async function loadGlobalPatterns() {
  if (props.selection.kind !== 'global') return
  loading.value = true
  error.value = ''
  try {
    globalPatterns.value = (await props.api.globalPatterns(globalSearch.value)).items
  } catch (cause) {
    globalPatterns.value = []
    error.value = errorMessage(cause)
  } finally {
    loading.value = false
  }
}

async function loadGlobalCandidates() {
  if (!props.globalSummary.can_review_candidates) return
  busy.value = true
  candidateError.value = ''
  try {
    globalCandidates.value = (await props.api.globalCandidates()).items
    for (const candidate of globalCandidates.value) {
      ensureDecisionForm(candidate.id)
    }
  } catch (cause) {
    globalCandidates.value = []
    candidateError.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

async function submitGlobalCandidate() {
  if (busy.value || !candidateNoPrivate.value) return
  busy.value = true
  error.value = ''
  notice.value = ''
  try {
    await props.api.submitGlobalCandidate({
      title: candidateTitle.value,
      generalized_body: candidateBody.value,
      epistemic_kind: candidateEpistemic.value,
      contains_private_or_company_info: !candidateNoPrivate.value,
      sanitization_note: candidateSanitization.value,
    })
    candidateTitle.value = ''
    candidateBody.value = ''
    candidateSanitization.value = ''
    candidateNoPrivate.value = false
    notice.value = 'Propuesta registrada como pendiente de aprobación global.'
    if (props.globalSummary.can_review_candidates) {
      await loadGlobalCandidates()
    }
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

async function decideCandidate(candidateId: string) {
  if (!props.globalSummary.can_review_candidates || busy.value) return
  const form = ensureDecisionForm(candidateId)
  busy.value = true
  candidateError.value = ''
  notice.value = ''
  try {
    const result = await props.api.decideGlobalCandidate(candidateId, {
      decision: form.decision,
      confirmed_no_private_info: form.confirmed,
      reason: form.reason,
    })
    notice.value = result.pattern_id
      ? `Decisión registrada (${result.decision}: ${result.pattern_id}).`
      : `Decisión registrada (${result.decision}).`
    await loadGlobalPatterns()
    await loadGlobalCandidates()
    emit('refresh-map')
  } catch (cause) {
    candidateError.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

watch(
  selectionKey,
  () => {
    resetLocalState()
    if (props.selection.kind === 'llmwiki' && props.selection.companyId) {
      void loadCompanyRecords()
    } else if (props.selection.kind === 'private') {
      void loadPrivateExperiences()
    } else if (props.selection.kind === 'global') {
      void loadGlobalPatterns()
    }
  },
  { immediate: true },
)
</script>

<template>
  <section class="inspector-box" aria-labelledby="inspector-heading">
    <!-- MODE 1: LLMWiki + Company Compartments -->
    <template v-if="selection.kind === 'llmwiki'">
      <div class="inspector-header">
        <div>
          <h3 id="inspector-heading">
            LLMWiki — {{ currentAgent?.agent_name ?? selection.wikiId }}
          </h3>
          <p v-if="currentRule" class="inspector-rule">{{ currentRule.criteria_summary }}</p>
        </div>
        <div class="header-actions">
          <button type="button" @click="emit('open-wiki', selection.wikiId)">
            Abrir vista completa de wiki y conflictos
          </button>
          <button
            v-if="currentCompany?.can_write && !isReadOnlyAgent"
            type="button"
            @click="emit('request-contribute', 'llmwiki_company', selection.wikiId, currentCompany.company_id)"
          >
            Aportar a {{ currentCompany.display_name }}
          </button>
        </div>
      </div>

      <p v-if="isReadOnlyAgent" role="status" class="warning">
        Agente en modo solo lectura ({{ currentAgent?.nexus_status === 'revoked' ? 'revocado' : 'ausente' }} en SIPI
        Nexus). Puedes consultar su historial empresarial autorizado, pero las nuevas escrituras están bloqueadas.
      </p>

      <p v-if="error" role="alert" class="error">{{ error }}</p>
      <p v-if="notice" role="status" class="notice">{{ notice }}</p>

      <div class="companies-section">
        <h4>Empresas autorizadas</h4>
        <p v-if="!currentAgent || currentAgent.companies.length === 0" role="status" class="empty-box">
          No hay empresas autorizadas en este agente.
        </p>
        <div v-else class="company-boxes" role="group" aria-label="Compartimentos de empresa">
          <button
            v-for="company in currentAgent.companies"
            :key="company.company_id"
            type="button"
            class="company-card"
            :class="{ active: selection.companyId === company.company_id }"
            :aria-pressed="selection.companyId === company.company_id"
            @click="emit('select-company', selection.wikiId, company.company_id)"
          >
            <strong>{{ company.display_name }}</strong>
            <small>{{ company.company_id }} · {{ company.can_write ? 'Lectura y escritura' : 'Solo lectura' }}</small>
          </button>
        </div>
      </div>

      <div v-if="currentCompany" class="records-section">
        <div class="section-bar">
          <h4>Registros de {{ currentCompany.display_name }}</h4>
          <form class="inline-search" @submit.prevent="loadCompanyRecords">
            <input
              v-model="companySearch"
              name="company-record-search"
              placeholder="Filtrar registros…"
              :disabled="loading"
            />
            <button type="submit" :disabled="loading">Filtrar</button>
          </form>
        </div>

        <p v-if="loading" role="status">Cargando registros de la empresa…</p>
        <p v-else-if="companyRecords.length === 0" role="status" class="empty-box">
          No hay registros en esta empresa.
        </p>
        <ul v-else class="entry-list">
          <li v-for="record in companyRecords" :key="record.id" class="entry-box">
            <div class="entry-main">
              <strong>{{ record.title }}</strong>
              <small>
                Tipo: {{ record.kind }} · Proyecto: {{ record.project_id ?? 'Sin proyecto' }} · Generación: {{ record.generation }}
              </small>
              <span v-if="record.state === 'conflicted'" class="conflict-badge">
                Conflicto pendiente
              </span>
            </div>
            <button type="button" :disabled="busy" @click="openRecord(record.id)">
              Ver detalle
            </button>
          </li>
        </ul>

        <RecordView v-if="selectedRecord" :record="selectedRecord" @open="openRecord" />
      </div>
    </template>

    <!-- MODE 2: DepthWiki privado per agent -->
    <template v-else-if="selection.kind === 'private'">
      <div class="inspector-header">
        <div>
          <h3 id="inspector-heading">
            DepthWiki privado — {{ currentAgent?.agent_name ?? selection.wikiId }}
          </h3>
          <p class="inspector-subtitle">Experiencias locales y lógica operativa propia de este agente (sin requerir empresa).</p>
          <p v-if="currentRule" class="inspector-rule">{{ currentRule.criteria_summary }}</p>
        </div>
        <form class="inline-search" @submit.prevent="loadPrivateExperiences">
          <input
            v-model="privateSearch"
            name="private-search"
            placeholder="Filtrar experiencias locales…"
            :disabled="loading"
          />
          <button type="submit" :disabled="loading">Filtrar</button>
        </form>
      </div>

      <p v-if="error" role="alert" class="error">{{ error }}</p>
      <p v-if="notice" role="status" class="notice">{{ notice }}</p>

      <p v-if="loading" role="status">Cargando experiencias locales…</p>
      <p v-else-if="privateEntries.length === 0" role="status" class="empty-box">
        No hay experiencias privadas registradas para este agente.
      </p>
      <ul v-else class="entry-list">
        <li v-for="entry in privateEntries" :key="entry.id" class="entry-box entry-stack">
          <strong>{{ entry.title }}</strong>
          <small>
            Categoría: {{ entry.epistemic_kind }} · Origen: {{ entry.origin_ref }} · Autor: {{ entry.author_id }} ·
            {{ entry.company_id ? `Empresa: ${entry.company_id}` : 'Ámbito propio del agente' }}
          </small>
          <pre class="entry-body">{{ entry.body_markdown }}</pre>
        </li>
      </ul>

      <p v-if="isReadOnlyAgent" role="status" class="warning">
        Agente en modo solo lectura ({{ currentAgent?.nexus_status === 'revoked' ? 'revocado' : 'ausente' }} en SIPI
        Nexus). Puedes consultar sus experiencias locales históricas, pero no registrar nuevas entradas.
      </p>

      <form name="private-experience-create" class="sub-box-form" @submit.prevent="createPrivateExperience">
        <h4>Registrar lógica propia de {{ currentAgent?.agent_name ?? selection.wikiId }}</h4>
        <label>
          Título
          <input v-model="privateTitle" name="private-title" required :disabled="busy || isReadOnlyAgent" />
        </label>
        <label>
          Lógica operativa / forma de trabajo
          <textarea
            v-model="privateBody"
            name="private-body"
            rows="3"
            required
            :disabled="busy || isReadOnlyAgent"
          />
        </label>
        <div class="field-grid">
          <label>
            Categoría epistémica
            <select v-model="privateEpistemic" name="private-epistemic" :disabled="busy || isReadOnlyAgent">
              <option value="decision">Decisión</option>
              <option value="verified_fact">Hecho verificado</option>
              <option value="assumption">Suposición</option>
            </select>
          </label>
          <label>
            Referencia de origen
            <input
              v-model="privateOriginRef"
              name="private-origin-ref"
              required
              :disabled="busy || isReadOnlyAgent"
            />
          </label>
        </div>
        <button type="submit" :disabled="busy || isReadOnlyAgent">
          {{ isReadOnlyAgent ? 'Solo lectura (agente inactivo)' : busy ? 'Guardando…' : 'Guardar en DepthWiki privado' }}
        </button>
      </form>
    </template>

    <!-- MODE 3: DepthWiki global -->
    <template v-else>
      <div class="inspector-header">
        <div>
          <h3 id="inspector-heading">DepthWiki global — Patrones aprobados y generalizados</h3>
          <p class="inspector-subtitle">
            Lógica reciclable en todo el flujo agéntico; sin datos privados ni referencias de empresa.
          </p>
          <p v-if="currentRule" class="inspector-rule">{{ currentRule.criteria_summary }}</p>
        </div>
        <form class="inline-search" @submit.prevent="loadGlobalPatterns">
          <input
            v-model="globalSearch"
            name="global-search"
            placeholder="Filtrar patrones aprobados…"
            :disabled="loading"
          />
          <button type="submit" :disabled="loading">Filtrar</button>
        </form>
      </div>

      <p v-if="error" role="alert" class="error">{{ error }}</p>
      <p v-if="notice" role="status" class="notice">{{ notice }}</p>

      <p v-if="loading" role="status">Cargando patrones globales aprobados…</p>
      <p v-else-if="globalPatterns.length === 0" role="status" class="empty-box">
        No hay patrones globales aprobados.
      </p>
      <ul v-else class="entry-list">
        <li v-for="pattern in globalPatterns" :key="pattern.id" class="entry-box entry-stack">
          <strong>{{ pattern.title }}</strong>
          <small>
            {{ pattern.id }} · Categoría: {{ pattern.epistemic_kind }} · Versión {{ pattern.version }} · Publicado {{ pattern.published_at }}
          </small>
          <pre class="entry-body">{{ pattern.body_markdown }}</pre>
        </li>
      </ul>

      <form name="inspector-global-candidate" class="sub-box-form" @submit.prevent="submitGlobalCandidate">
        <h4>Proponer patrón generalizado para aprobación global</h4>
        <label>
          Título del patrón
          <input v-model="candidateTitle" name="global-title" required :disabled="busy" />
        </label>
        <label>
          Contenido generalizado (sin datos privados ni de empresa)
          <textarea v-model="candidateBody" name="global-body" rows="3" required :disabled="busy" />
        </label>
        <div class="field-grid">
          <label>
            Categoría epistémica
            <select v-model="candidateEpistemic" name="global-epistemic" :disabled="busy">
              <option value="verified_fact">Hecho verificado</option>
              <option value="decision">Decisión</option>
              <option value="assumption">Suposición</option>
            </select>
          </label>
          <label>
            Nota de anonimización
            <input v-model="candidateSanitization" name="global-sanitization" required :disabled="busy" />
          </label>
        </div>
        <label class="checkbox-row">
          <input v-model="candidateNoPrivate" name="global-no-private" type="checkbox" :disabled="busy" />
          Confirmo que esta propuesta no contiene datos privados ni identificadores de empresa.
        </label>
        <button type="submit" :disabled="busy || !candidateNoPrivate">
          {{ busy ? 'Enviando…' : 'Enviar propuesta global' }}
        </button>
      </form>

      <section
        v-if="globalSummary.can_review_candidates"
        class="approver-box"
        aria-labelledby="global-review-heading"
      >
        <div class="section-bar">
          <h4 id="global-review-heading">Cola de aprobación global (aprobador designado)</h4>
          <button type="button" :disabled="busy" @click="loadGlobalCandidates">
            Cargar propuestas pendientes
          </button>
        </div>
        <p v-if="candidateError" role="alert" class="error">{{ candidateError }}</p>
        <p v-if="globalCandidates.length === 0" role="status" class="empty-box">
          No hay propuestas pendientes cargadas.
        </p>
        <article v-for="candidate in globalCandidates" :key="candidate.id" class="entry-box entry-stack">
          <strong>{{ candidate.title }}</strong>
          <small>
            Estado: {{ candidate.status }} · Enviado por {{ candidate.submitted_by }} · Nota: {{ candidate.sanitization_note }}
          </small>
          <pre class="entry-body">{{ candidate.generalized_body }}</pre>
          <form
            v-if="candidate.status === 'pending_approval'"
            :name="`inspector-decision-${candidate.id}`"
            class="decision-form"
            @submit.prevent="decideCandidate(candidate.id)"
          >
            <select v-model="ensureDecisionForm(candidate.id).decision" name="decision" :disabled="busy">
              <option value="approved">Aprobar y publicar</option>
              <option value="rejected">Rechazar</option>
            </select>
            <label class="checkbox-row">
              <input
                v-model="ensureDecisionForm(candidate.id).confirmed"
                name="confirmed_no_private_info"
                type="checkbox"
                :disabled="busy"
              />
              Confirmo ausencia de información privada o de empresa
            </label>
            <input
              v-model="ensureDecisionForm(candidate.id).reason"
              name="reason"
              required
              placeholder="Motivo de la decisión"
              :disabled="busy"
            />
            <button type="submit" :disabled="busy">Registrar decisión</button>
          </form>
        </article>
      </section>
    </template>
  </section>
</template>

<style scoped>
.inspector-box { border: 0; border-radius: 0; background: transparent; padding: 1.25rem 0 0; margin: 0; display: flex; flex-direction: column; gap: 1.25rem; }
.inspector-header { display: flex; flex-direction: column; align-items: flex-start; gap: 0.85rem; padding-bottom: 1.1rem; border-bottom: 1px solid var(--divider); }
.inspector-header h3 { margin: 0 6rem 0.35rem 0; font-size: 1.4rem; line-height: 1.9rem; letter-spacing: -0.015em; }
.inspector-subtitle,
.inspector-rule { margin: 0; font-size: 0.9rem; color: var(--muted); max-width: 70ch; }
.header-actions { display: flex; gap: 0.5rem; flex-wrap: wrap; }
.header-actions button { font-size: 0.875rem; }
h4 { margin: 0 0 0.6rem; font-size: 1rem; }
.company-boxes { display: flex; flex-wrap: wrap; gap: 0.5rem; }
.company-card { display: flex; flex-direction: column; align-items: flex-start; gap: 0.1rem; padding: 0.5rem 1rem; text-align: left; color: var(--ink); }
.company-card small { font-size: 0.78rem; }
.company-card.active,
.company-card[aria-pressed="true"],
.company-card.active:hover:not(:disabled) { background: var(--layer-company); border-color: var(--layer-company); color: #fff; }
.company-card.active small { color: #dbe3ff; }
.section-bar { display: flex; justify-content: space-between; align-items: center; gap: 0.75rem; flex-wrap: wrap; margin-bottom: 0.4rem; }
.section-bar h4 { margin: 0; }
.inline-search { display: flex; gap: 0.4rem; width: min(100%, 340px); }
.entry-list { list-style: none; padding: 0; margin: 0; }
.entry-box { display: flex; justify-content: space-between; align-items: center; gap: 1rem; padding: 0.85rem 0; border-top: 1px solid var(--divider); }
.inspector-header ~ .entry-list > .entry-box:first-child { border-top: 0; padding-top: 0; }
.entry-stack { flex-direction: column; align-items: stretch; gap: 0.35rem; }
.entry-main { display: flex; flex-direction: column; gap: 0.2rem; }
.entry-body { margin: 0.25rem 0 0; font-size: 0.9rem; max-height: 16rem; overflow: auto; }
.conflict-badge { width: fit-content; background: var(--warning-bg); color: var(--warning-ink); font-size: 0.8rem; font-weight: 600; padding: 0.1rem 0.5rem; border-radius: 6px; }
.empty-box { background: var(--canvas); border-radius: 8px; padding: 0.9rem 1rem; color: var(--muted); margin: 0; }
.sub-box-form,
.approver-box { display: flex; flex-direction: column; gap: 0.75rem; padding: 1.25rem 0 0; margin: 0; border: 0; border-top: 1px solid var(--divider); border-radius: 0; background: transparent; }
.sub-box-form h4 { margin: 0; }
.sub-box-form > button { align-self: flex-start; }
.field-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(180px, 1fr)); gap: 0.75rem; }
.checkbox-row { display: flex; align-items: center; gap: 0.55rem; font-weight: 400; }
.checkbox-row input { width: 1.05rem; height: 1.05rem; min-width: auto; min-height: auto; flex-shrink: 0; }
.decision-form { display: flex; flex-direction: column; gap: 0.5rem; }
.notice { background: var(--success-bg); color: var(--success-ink); margin: 0; }
</style>
