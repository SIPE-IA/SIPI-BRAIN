<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { ApiClient, errorMessage } from '../api'
import type {
  ActiveSelection,
  AgentConnectionType,
  AgentMapColumn,
  LayerKey,
  MemoryMapSnapshot,
  NexusAgentStatus,
  User,
  Wiki,
} from '../types'
import LayerContributeForm from '../components/LayerContributeForm.vue'
import LayerGovernancePanel from '../components/LayerGovernancePanel.vue'
import LayerInspectorPanel from '../components/LayerInspectorPanel.vue'

const props = defineProps<{
  api: ApiClient
  user: User
  fallbackWikis?: Wiki[]
}>()

const emit = defineEmits<{ 'open-wiki': [wikiId: string] }>()

const snapshot = ref<MemoryMapSnapshot | null>(null)
const loading = ref(true)
const error = ref('')
const activeSelection = ref<ActiveSelection>(null)
const includeInactive = ref(false)
const showGovernance = ref(false)
const showContribute = ref(false)
const contributePreset = ref<{
  layer: LayerKey
  wikiId: string | null
  companyId: string | null
}>({
  layer: 'llmwiki_company',
  wikiId: null,
  companyId: null,
})

const defaultRules: MemoryMapSnapshot['layer_rules'] = [
  {
    layer_key: 'llmwiki_company',
    title: 'LLMWiki por empresa',
    criteria_summary: 'Lógica privada y conocimiento de trabajo específico de cada empresa.',
    examples_text: 'Reglas de negocio de empresa, RFDs y decisiones por proyecto.',
    updated_by: null,
    updated_at: '',
  },
  {
    layer_key: 'depthwiki_private',
    title: 'DepthWiki privado',
    criteria_summary: 'Lógica operativa y forma de trabajar propia de cada agente.',
    examples_text: 'Flujos de trabajo y aprendizajes locales del agente.',
    updated_by: null,
    updated_at: '',
  },
  {
    layer_key: 'depthwiki_global',
    title: 'DepthWiki global',
    criteria_summary: 'Patrones aprobados y generalizados reciclables en todo el flujo agéntico.',
    examples_text: 'Buenas prácticas transversales sin datos privados.',
    updated_by: null,
    updated_at: '',
  },
]

const agents = computed<AgentMapColumn[]>(() => {
  if (snapshot.value) return snapshot.value.agents
  return (props.fallbackWikis ?? []).map((wiki) => ({
    wiki_id: wiki.id,
    agent_id: wiki.agent_id,
    agent_name: wiki.name,
    port: wiki.port ?? null,
    connection_type: 'a2a',
    nexus_status: 'active',
    read_only: false,
    companies: [],
  }))
})

const rules = computed(() => snapshot.value?.layer_rules ?? defaultRules)

const globalSummary = computed(
  () =>
    snapshot.value?.global_summary ?? {
      approved_count: 0,
      can_review_candidates: false,
    },
)

function ruleSummary(layerKey: LayerKey): string {
  return rules.value.find((rule) => rule.layer_key === layerKey)?.criteria_summary ?? ''
}

function isMemoryMapSnapshot(value: unknown): value is MemoryMapSnapshot {
  if (!value || typeof value !== 'object') return false
  const record = value as Record<string, unknown>
  return (
    Array.isArray(record.agents) &&
    Array.isArray(record.layer_rules) &&
    typeof record.global_summary === 'object' &&
    record.global_summary !== null
  )
}

function connectionTypeLabel(type?: AgentConnectionType): string {
  switch (type) {
    case 'cli':
      return 'CLI de usuario (cli)'
    case 'foundry':
      return 'Foundry (foundry)'
    default:
      return 'Agente local (a2a)'
  }
}

function statusBadgeLabel(status?: NexusAgentStatus): string | null {
  switch (status) {
    case 'unavailable':
      return 'Conexión no disponible'
    case 'revoked':
      return 'Revocado — solo lectura'
    case 'absent':
      return 'Ausente — solo lectura'
    default:
      return null
  }
}

async function loadMap() {
  loading.value = true
  error.value = ''
  try {
    const response = await props.api.memoryMap(includeInactive.value)
    if (isMemoryMapSnapshot(response)) {
      snapshot.value = response
      // Clear stale selection if authorization changed.
      const sel = activeSelection.value
      if (sel && sel.kind !== 'global') {
        const stillVisible = response.agents.some((agent) => agent.wiki_id === sel.wikiId)
        if (!stillVisible) activeSelection.value = null
      }
    } else {
      snapshot.value = null
    }
  } catch (cause) {
    if (!props.fallbackWikis || props.fallbackWikis.length === 0) {
      error.value = errorMessage(cause)
    }
  } finally {
    loading.value = false
  }
}

function selectLlmWiki(wikiId: string) {
  const agent = agents.value.find((a) => a.wiki_id === wikiId)
  const firstCompany = agent?.companies[0]?.company_id ?? null
  activeSelection.value = { kind: 'llmwiki', wikiId, companyId: firstCompany }
}

function selectCompany(wikiId: string, companyId: string) {
  activeSelection.value = { kind: 'llmwiki', wikiId, companyId }
}

function selectPrivate(wikiId: string) {
  activeSelection.value = { kind: 'private', wikiId }
}

function selectGlobal() {
  activeSelection.value = { kind: 'global' }
}

function openContribute(layer: LayerKey, wikiId?: string, companyId?: string) {
  contributePreset.value = {
    layer,
    wikiId: wikiId ?? agents.value[0]?.wiki_id ?? null,
    companyId: companyId ?? null,
  }
  showContribute.value = true
  showGovernance.value = false
}

async function handleRuleUpdated() {
  await loadMap()
}

async function handleContributed() {
  await loadMap()
}

onMounted(loadMap)
</script>

<template>
  <section class="memory-map-workspace" aria-labelledby="memory-map-heading">
    <div class="map-toolbar">
      <div>
        <h2 id="memory-map-heading">Mapa de capas de memoria</h2>
        <p class="map-lead">
          Toca cualquier cuadro para desplegar empresas, experiencias locales del agente o patrones globales aprobados.
        </p>
      </div>
      <div class="toolbar-actions">
        <label class="inactive-toggle">
          <input
            v-model="includeInactive"
            name="include-inactive"
            type="checkbox"
            :disabled="loading"
            @change="loadMap"
          />
          Mostrar revocados/inactivos
        </label>
        <button
          type="button"
          :aria-pressed="showGovernance"
          @click="showGovernance = !showGovernance; if (showGovernance) showContribute = false"
        >
          Reglas por capa
        </button>
        <button
          type="button"
          :aria-pressed="showContribute"
          @click="showContribute = !showContribute; if (showContribute) showGovernance = false"
        >
          Aportar conocimiento
        </button>
        <button type="button" :disabled="loading" @click="loadMap">
          Actualizar mapa
        </button>
      </div>
    </div>

    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <p v-if="snapshot?.nexus_sync_warning" role="status" class="warning">
      {{ snapshot.nexus_sync_warning }}
    </p>
    <p v-if="loading && !snapshot && agents.length === 0" role="status">
      Cargando mapa de memoria…
    </p>

    <LayerGovernancePanel
      v-if="showGovernance"
      :api="api"
      :user="user"
      :rules="rules"
      @updated="handleRuleUpdated"
    />

    <LayerContributeForm
      v-if="showContribute"
      :api="api"
      :agents="agents"
      :rules="rules"
      :initial-layer="contributePreset.layer"
      :initial-wiki-id="contributePreset.wikiId"
      :initial-company-id="contributePreset.companyId"
      @contributed="handleContributed"
    />

    <!-- Fixed Top Box Architecture Diagram -->
    <div class="diagram-frame" aria-label="Esquema por cuadros de capas de memoria">
      <p v-if="!loading && agents.length === 0" role="status" class="empty-agents-box">
        {{
          snapshot?.has_inactive_agents && !includeInactive
            ? 'No hay agentes activos en este momento. Activa «Mostrar revocados/inactivos» para consultar el historial en modo solo lectura.'
            : 'No tienes agentes disponibles en este momento.'
        }}
      </p>

      <div v-else class="agents-grid">
        <div
          v-for="agent in agents"
          :key="agent.wiki_id"
          class="agent-column"
          :class="{ 'is-readonly': agent.read_only }"
        >
          <!-- Row 1: Agent Identity + Connection Type + Port Box -->
          <div class="box-agent">
            <strong class="box-title">{{ agent.agent_name }}</strong>
            <span class="box-caption">
              {{ connectionTypeLabel(agent.connection_type) }} · {{ agent.agent_id }} ·
              {{ agent.port !== null ? `Puerto ${agent.port}` : 'Sin puerto configurado' }}
            </span>
            <span
              v-if="statusBadgeLabel(agent.nexus_status)"
              class="status-badge"
              :class="agent.nexus_status === 'unavailable' ? 'badge-unavailable' : 'badge-readonly'"
            >
              {{ statusBadgeLabel(agent.nexus_status) }}
            </span>
          </div>

          <div class="connector-solid" aria-hidden="true">↓</div>

          <!-- Row 2: LLMWiki Box with company compartments -->
          <button
            type="button"
            class="box-llmwiki"
            :class="{ active: activeSelection?.kind === 'llmwiki' && activeSelection.wikiId === agent.wiki_id }"
            :aria-pressed="activeSelection?.kind === 'llmwiki' && activeSelection.wikiId === agent.wiki_id"
            :aria-expanded="activeSelection?.kind === 'llmwiki' && activeSelection.wikiId === agent.wiki_id"
            @click="selectLlmWiki(agent.wiki_id)"
          >
            <strong class="box-title">LLMWiki</strong>
            <span class="box-caption">
              {{
                agent.companies.length > 0
                  ? `${agent.companies.length} ${agent.companies.length === 1 ? 'empresa autorizada' : 'empresas autorizadas'}`
                  : 'Sin empresas autorizadas'
              }}
            </span>
            <span v-if="agent.companies.length > 0" class="company-slots">
              <span
                v-for="company in agent.companies"
                :key="company.company_id"
                class="company-slot"
              >
                {{ company.display_name }}
              </span>
            </span>
            <small class="box-rule">{{ ruleSummary('llmwiki_company') }}</small>
          </button>

          <div class="connector-solid" aria-hidden="true">↓</div>

          <!-- Row 3: DepthWiki privado Box -->
          <button
            type="button"
            class="box-private"
            :class="{ active: activeSelection?.kind === 'private' && activeSelection.wikiId === agent.wiki_id }"
            :aria-pressed="activeSelection?.kind === 'private' && activeSelection.wikiId === agent.wiki_id"
            :aria-expanded="activeSelection?.kind === 'private' && activeSelection.wikiId === agent.wiki_id"
            @click="selectPrivate(agent.wiki_id)"
          >
            <strong class="box-title">DepthWiki privado</strong>
            <span class="box-caption">Experiencias locales</span>
            <small class="box-rule">{{ ruleSummary('depthwiki_private') }}</small>
          </button>

          <div class="connector-dashed" aria-hidden="true">↕</div>
        </div>
      </div>

      <!-- Row 4: Spanning Global DepthWiki Box -->
      <button
        type="button"
        class="box-global"
        :class="{ active: activeSelection?.kind === 'global' }"
        :aria-pressed="activeSelection?.kind === 'global'"
        :aria-expanded="activeSelection?.kind === 'global'"
        @click="selectGlobal"
      >
        <strong class="box-title">DepthWiki global</strong>
        <span class="box-caption">
          Patrones aprobados y generalizados; sin datos privados · {{ globalSummary.approved_count }} aprobados
        </span>
        <small class="box-rule">{{ ruleSummary('depthwiki_global') }}</small>
      </button>

      <p class="nexus-caption">
        SIPI Nexus controla el registro y la aprobación; las flechas discontinuas representan transferencia autorizada.
      </p>
    </div>

    <!-- Single Contextual Inspection Box below the fixed map -->
    <LayerInspectorPanel
      v-if="activeSelection"
      :api="api"
      :selection="activeSelection"
      :agents="agents"
      :rules="rules"
      :global-summary="globalSummary"
      @select-company="selectCompany"
      @open-wiki="wikiId => emit('open-wiki', wikiId)"
      @request-contribute="openContribute"
      @refresh-map="loadMap"
    />
  </section>
</template>

<style scoped>
.memory-map-workspace {
  display: flex;
  flex-direction: column;
  gap: 1rem;
}
.map-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: flex-start;
  gap: 1rem;
  flex-wrap: wrap;
}
.map-toolbar h2 {
  margin: 0 0 0.2rem;
}
.map-lead {
  margin: 0;
  color: #425a6c;
  font-size: 0.92rem;
}
.toolbar-actions {
  display: flex;
  gap: 0.5rem;
  flex-wrap: wrap;
  align-items: center;
}
.inactive-toggle {
  display: inline-flex;
  align-items: center;
  gap: 0.45rem;
  font-weight: 600;
  font-size: 0.9rem;
  color: #294554;
  padding: 0.35rem 0.6rem;
  border: 1px solid #cbd6dd;
  border-radius: 6px;
  background: #f8fafb;
}
.inactive-toggle input {
  width: auto;
}
.agent-column.is-readonly .box-agent {
  background: #f2f4f6;
  border-style: dashed;
}
.status-badge {
  display: inline-block;
  margin-top: 0.3rem;
  padding: 0.15rem 0.5rem;
  border-radius: 999px;
  font-size: 0.75rem;
  font-weight: 700;
}
.badge-unavailable {
  background: #fff3d6;
  color: #7c5407;
}
.badge-readonly {
  background: #e9eef2;
  color: #465864;
}
.diagram-frame {
  border: 2px solid #c3d3e0;
  border-radius: 12px;
  background: #ffffff;
  padding: 1rem;
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}
.agents-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
  gap: 1rem;
  align-items: stretch;
}
.agent-column {
  display: flex;
  flex-direction: column;
  align-items: stretch;
}
.box-agent,
.box-llmwiki,
.box-private,
.box-global {
  border-radius: 10px;
  padding: 0.85rem 0.9rem;
  display: flex;
  flex-direction: column;
  gap: 0.3rem;
  text-align: center;
  width: 100%;
  font: inherit;
}
.box-agent {
  border: 2px solid #5c7285;
  background: #f5f8fa;
  color: #172b37;
}
.box-llmwiki {
  border: 2px solid #3c79b0;
  background: #edf5fc;
  color: #123352;
  cursor: pointer;
}
.box-private {
  border: 2px solid #2e846b;
  background: #ecf8f3;
  color: #124234;
  cursor: pointer;
}
.box-global {
  border: 2px solid #247864;
  background: #e9f6f2;
  color: #103d32;
  cursor: pointer;
}
.box-llmwiki:hover,
.box-private:hover,
.box-global:hover {
  filter: brightness(0.97);
}
.box-llmwiki:focus-visible,
.box-private:focus-visible,
.box-global:focus-visible {
  outline: 3px solid #133b56;
  outline-offset: 2px;
}
.box-llmwiki.active,
.box-private.active,
.box-global.active {
  box-shadow: 0 0 0 3px #133b56;
}
.box-title {
  font-size: 1rem;
}
.box-caption {
  font-size: 0.85rem;
  color: #365061;
}
.box-rule {
  font-size: 0.78rem;
  color: #466071;
}
.company-slots {
  display: flex;
  flex-direction: column;
  gap: 0.25rem;
  margin-top: 0.25rem;
}
.company-slot {
  border-top: 1px solid #96b9d8;
  padding-top: 0.2rem;
  font-size: 0.84rem;
  font-weight: 600;
}
.connector-solid {
  text-align: center;
  color: #5c7285;
  font-weight: 700;
  line-height: 1.1;
  padding: 0.15rem 0;
}
.connector-dashed {
  text-align: center;
  color: #247864;
  font-weight: 700;
  border-left: 2px dashed #247864;
  width: 0;
  margin: 0.15rem auto 0;
  padding-left: 0.35rem;
  line-height: 1.2;
}
.nexus-caption {
  margin: 0.25rem 0 0;
  text-align: center;
  font-size: 0.82rem;
  color: #486070;
}
.empty-agents-box {
  border: 1.5px dashed #8fa5b8;
  border-radius: 8px;
  padding: 0.9rem;
  text-align: center;
  color: #465f70;
  margin: 0;
}
</style>
