<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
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
import CliPeople from '../components/CliPeople.vue'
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
const inspector = ref<HTMLDialogElement | null>(null)
// The native modal brings Esc, focus trapping and the backdrop; test DOMs only know the attribute.
watch(inspector, (dialog) => {
  if (!dialog) return
  if (dialog.showModal) dialog.showModal()
  else dialog.setAttribute('open', '')
})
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

const allAgents = computed<AgentMapColumn[]>(() => {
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

// CLIs are shown per person, apart from the agents.
const agents = computed(() => allAgents.value.filter(a => a.connection_type !== 'cli'))
const cliAgents = computed(() => allAgents.value.filter(a => a.connection_type === 'cli'))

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
  const agent = allAgents.value.find((a) => a.wiki_id === wikiId)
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
  // The form lives on the page, behind the floating window.
  activeSelection.value = null
  contributePreset.value = {
    layer,
    wikiId: wikiId ?? allAgents.value[0]?.wiki_id ?? null,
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
      :agents="allAgents"
      :rules="rules"
      :initial-layer="contributePreset.layer"
      :initial-wiki-id="contributePreset.wikiId"
      :initial-company-id="contributePreset.companyId"
      @contributed="handleContributed"
    />

    <h3 class="zone-heading">Agentes</h3>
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
        <!-- Each layer is explained once here instead of inside every box. -->
        <div class="layer-legend">
          <div><strong>Agente</strong></div>
          <div class="legend-company"><strong>LLMWiki</strong><small>{{ ruleSummary('llmwiki_company') }}</small></div>
          <div class="legend-private"><strong>DepthWiki privado</strong><small>{{ ruleSummary('depthwiki_private') }}</small></div>
        </div>
        <div
          v-for="agent in agents"
          :key="agent.wiki_id"
          class="agent-column"
          :class="{ 'is-readonly': agent.read_only }"
        >
          <!-- Row 1: Agent Identity + Connection Type + Port Box -->
          <div class="box-agent">
            <strong class="box-title">{{ agent.agent_name }}</strong>
            <span class="box-caption" :title="agent.agent_id">
              {{ connectionTypeLabel(agent.connection_type) }},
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
          </button>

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
          </button>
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
        SIPI Nexus controla el registro y la aprobación de lo que pasa a la capa global.
      </p>
    </div>

    <CliPeople v-if="snapshot" :api="api" :user="user" :registered="cliAgents" />

    <!-- Each tool keeps its own wiki: folded away, but still reachable. -->
    <details v-if="cliAgents.length" class="tool-memory">
      <summary>Memoria propia de cada herramienta</summary>
      <ul>
        <li v-for="agent in cliAgents" :key="agent.wiki_id">
          <span>
            <strong>{{ agent.agent_name }}</strong>
            <small>{{ connectionTypeLabel(agent.connection_type) }}<template v-if="statusBadgeLabel(agent.nexus_status)">, {{ statusBadgeLabel(agent.nexus_status) }}</template></small>
          </span>
          <button type="button" class="box-llmwiki" @click="selectLlmWiki(agent.wiki_id)">LLMWiki</button>
          <button type="button" class="box-private" @click="selectPrivate(agent.wiki_id)">DepthWiki privado</button>
        </li>
      </ul>
    </details>

    <!-- Floating window with the detail of the box that was clicked -->
    <dialog
      v-if="activeSelection"
      ref="inspector"
      class="inspector-dialog"
      :data-kind="activeSelection.kind"
      aria-label="Detalle del cuadro seleccionado"
      @close="activeSelection = null"
      @click.self="activeSelection = null"
    >
      <div class="inspector-window">
        <div class="window-bar">
          <button type="button" class="close-inspector" @click="activeSelection = null">Cerrar</button>
        </div>
        <LayerInspectorPanel
          :api="api"
          :selection="activeSelection"
          :agents="allAgents"
          :rules="rules"
          :global-summary="globalSummary"
          @select-company="selectCompany"
          @open-wiki="wikiId => emit('open-wiki', wikiId)"
          @request-contribute="openContribute"
          @refresh-map="loadMap"
        />
      </div>
    </dialog>
  </section>
</template>

<style scoped>
.memory-map-workspace { display: flex; flex-direction: column; gap: 1.25rem; }
.zone-heading { margin: 0 0 -0.5rem; font-size: 1.15rem; }
.tool-memory summary { cursor: pointer; font-size: 0.9rem; color: var(--muted); }
.tool-memory ul { list-style: none; margin: 0.5rem 0 0; padding: 0; }
.tool-memory li { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; padding: 0.4rem 0; border-top: 1px solid var(--divider); }
.tool-memory li span { flex: 1; min-width: 12rem; }
.tool-memory small { display: block; color: var(--muted); }
.tool-memory button { min-height: 36px; font-size: 0.875rem; }
.map-toolbar { display: flex; justify-content: space-between; align-items: flex-end; gap: 1rem; flex-wrap: wrap; }
.map-toolbar h2 { margin: 0 0 0.25rem; font-size: 1.5rem; line-height: 2rem; letter-spacing: -0.015em; }
.map-lead { margin: 0; color: var(--muted); font-size: 0.9rem; max-width: 52ch; }
.toolbar-actions { display: flex; gap: 0.5rem; flex-wrap: wrap; align-items: center; }
.toolbar-actions button { font-size: 0.875rem; min-height: 38px; }
.inactive-toggle { display: inline-flex; align-items: center; gap: 0.45rem; font-weight: 400; font-size: 0.875rem; color: var(--muted); margin-right: 0.5rem; }
.inactive-toggle input { width: 1.05rem; height: 1.05rem; min-width: auto; min-height: auto; }

.diagram-frame { display: flex; flex-direction: column; }
.agents-grid { border: 1px solid var(--divider); border-bottom: 0; border-radius: 14px 14px 0 0; overflow: hidden; }
.agent-column,
.layer-legend { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.5fr) minmax(0, 1fr); }
.layer-legend { align-items: stretch; background: #f8f9fb; }
.layer-legend div { display: flex; flex-direction: column; gap: 0.2rem; padding: 0.8rem 1rem; border-top: 4px solid transparent; }
.layer-legend .legend-company { border-top-color: var(--layer-company); }
.layer-legend .legend-private { border-top-color: var(--layer-private); }
.layer-legend strong { font-size: 0.95rem; }
.layer-legend small { font-size: 0.78rem; line-height: 1.4; }
.agent-column { border-top: 1px solid var(--divider); }

.box-agent,
.diagram-frame .box-llmwiki,
.diagram-frame .box-private { display: flex; flex-direction: column; justify-content: center; align-items: flex-start; gap: 0.15rem; padding: 0.65rem 1rem; min-height: 62px; text-align: left; line-height: 1.35; }
.diagram-frame .box-llmwiki,
.diagram-frame .box-private { border: 0; border-left: 1px solid var(--divider); border-radius: 0; background: transparent; color: var(--ink); width: 100%; font-weight: 400; transition: background-color 120ms; }
.diagram-frame .box-llmwiki:hover:not(:disabled),
.diagram-frame .box-llmwiki.active,
.diagram-frame .box-llmwiki[aria-pressed="true"] { background: #ebf0fd; }
.diagram-frame .box-private:hover:not(:disabled),
.diagram-frame .box-private.active,
.diagram-frame .box-private[aria-pressed="true"] { background: #e6f4f1; }
.diagram-frame .box-llmwiki:focus-visible,
.diagram-frame .box-private:focus-visible { outline: 2px solid var(--accent); outline-offset: -3px; }
.box-title { font-size: 0.95rem; }
.box-caption { font-size: 0.8rem; color: var(--muted); }
/* The column header already names the layer; the cell keeps the text for screen readers. */
.diagram-frame .box-llmwiki .box-title,
.diagram-frame .box-private .box-title { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
.diagram-frame .box-llmwiki,
.diagram-frame .box-private { position: relative; }
.company-slots { display: flex; flex-wrap: wrap; gap: 0.35rem; margin-top: 0.2rem; }
.company-slot { background: var(--layer-company); color: #fff; border-radius: 6px; padding: 0.1rem 0.55rem; font-size: 0.8rem; font-weight: 500; }

.agent-column.is-readonly .box-agent { background: #f2f4f6; color: var(--muted); }
.status-badge { display: inline-block; margin-top: 0.2rem; padding: 0.05rem 0.5rem; border-radius: 999px; font-size: 0.75rem; font-weight: 600; }
.badge-unavailable { background: var(--warning-bg); color: var(--warning-ink); }
.badge-readonly { background: var(--disabled-bg); color: var(--muted); }

.box-global { display: flex; flex-direction: column; align-items: flex-start; gap: 0.25rem; width: 100%; padding: 1.2rem 1rem 1.3rem; border: 0; border-radius: 0 0 14px 14px; background: var(--layer-global); color: #fff; text-align: left; font-weight: 400; }
.box-global:hover:not(:disabled),
.box-global[aria-pressed="true"] { background: #213461; }
.box-global .box-title { font-size: 1.15rem; }
.box-global .box-caption { color: #fff; font-size: 0.875rem; }
.box-global .box-rule { color: #b9c5e0; font-size: 0.8rem; max-width: 80ch; }
.nexus-caption { margin: 0.75rem 0 0; font-size: 0.8rem; color: var(--muted); }
.empty-agents-box { border: 1px dashed #8fa5b8; border-radius: 14px 14px 0 0; padding: 1.25rem; color: var(--muted); margin: 0; }

.inspector-dialog { --layer: var(--layer-company); width: min(820px, 94vw); max-height: 86vh; padding: 0; border: 0; border-top: 6px solid var(--layer); border-radius: 16px; background: var(--surface); color: var(--ink); box-shadow: 0 24px 70px rgb(10 20 45 / 35%); }
.inspector-dialog[data-kind="private"] { --layer: var(--layer-private); }
.inspector-dialog[data-kind="global"] { --layer: var(--layer-global); }
.inspector-dialog::backdrop { background: rgb(14 24 48 / 55%); backdrop-filter: blur(3px); }
.inspector-dialog[open] { animation: window-in 160ms ease-out; }
@keyframes window-in { from { opacity: 0; transform: translateY(10px) scale(0.985); } }
@media (prefers-reduced-motion: reduce) { .inspector-dialog[open] { animation: none; } }
.inspector-window { padding: 0 1.75rem 1.75rem; }
.window-bar { position: sticky; top: 0; z-index: 1; display: flex; justify-content: flex-end; height: 0; }
.inspector-window :deep(button) { white-space: nowrap; flex-shrink: 0; }
.close-inspector { margin-top: 0.9rem; height: 36px; min-height: 36px; font-size: 0.875rem; background: var(--surface); }

@media (max-width: 650px) {
  .agent-column,
  .layer-legend { grid-template-columns: minmax(0, 1fr); }
  .layer-legend > div:first-child { display: none; }
  .diagram-frame .box-llmwiki,
  .diagram-frame .box-private { border-left: 4px solid var(--layer-company); }
  .diagram-frame .box-private { border-left-color: var(--layer-private); }
  .diagram-frame .box-llmwiki .box-title,
  .diagram-frame .box-private .box-title { position: static; width: auto; height: auto; clip-path: none; }
  .agent-column { border-top-width: 6px; }
  .inspector-window { padding: 0 1rem 1rem; }
}
</style>
