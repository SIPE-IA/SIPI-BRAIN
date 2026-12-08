<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ApiClient, errorMessage } from '../api'
import type {
  AgentMapColumn,
  EpistemicKind,
  LayerGovernanceRule,
  LayerKey,
  RecordKind,
} from '../types'

const props = defineProps<{
  api: ApiClient
  agents: AgentMapColumn[]
  rules: LayerGovernanceRule[]
  initialLayer?: LayerKey
  initialWikiId?: string | null
  initialCompanyId?: string | null
}>()

const emit = defineEmits<{ contributed: [layer: LayerKey] }>()

const writableAgents = computed(() =>
  props.agents.filter((agent) => !agent.read_only),
)

const selectedLayer = ref<LayerKey>(props.initialLayer ?? 'llmwiki_company')
const selectedWikiId = ref(
  props.initialWikiId && !props.agents.find((a) => a.wiki_id === props.initialWikiId)?.read_only
    ? props.initialWikiId
    : writableAgents.value[0]?.wiki_id ?? '',
)
const selectedCompanyId = ref(props.initialCompanyId ?? '')

// Shared fields
const title = ref('')
const bodyMarkdown = ref('')
const epistemicKind = ref<EpistemicKind>('decision')

// LLMWiki company record fields (Constitution Principle 2: original source separation)
const recordKind = ref<RecordKind>('decision')
const projectId = ref('')
const clientId = ref('')
const sourceBody = ref('')
const sourceOriginKind = ref('manual')
const sourceOriginRef = ref('aporte-mapa-capas')
const existingSourceIds = ref('')
const submissionId = ref(crypto.randomUUID())

// DepthWiki private fields
const privateOriginRef = ref('logica-operativa-agente')

// DepthWiki global candidate fields
const sanitizationNote = ref('')
const confirmedNoPrivateInfo = ref(false)

const busy = ref(false)
const error = ref('')
const notice = ref('')

const activeRule = computed(() =>
  props.rules.find((rule) => rule.layer_key === selectedLayer.value) ?? null,
)

const selectedAgent = computed(
  () => writableAgents.value.find((agent) => agent.wiki_id === selectedWikiId.value) ?? null,
)

const writableCompanies = computed(() =>
  (selectedAgent.value?.companies ?? []).filter((company) => company.can_write),
)

watch(
  () => [writableAgents.value, selectedWikiId.value] as const,
  () => {
    if (!selectedAgent.value) {
      selectedWikiId.value = writableAgents.value[0]?.wiki_id ?? ''
    }
    const valid = writableCompanies.value.some((c) => c.company_id === selectedCompanyId.value)
    if (!valid) {
      selectedCompanyId.value = writableCompanies.value[0]?.company_id ?? ''
    }
  },
  { immediate: true, deep: true },
)

const canSubmit = computed(() => {
  if (busy.value) return false
  if (selectedLayer.value === 'llmwiki_company') {
    return Boolean(selectedWikiId.value && selectedCompanyId.value)
  }
  if (selectedLayer.value === 'depthwiki_private') {
    return Boolean(selectedWikiId.value)
  }
  return confirmedNoPrivateInfo.value
})

async function submit() {
  if (!canSubmit.value) return
  busy.value = true
  error.value = ''
  notice.value = ''

  try {
    if (selectedLayer.value === 'llmwiki_company') {
      const sourceIds = existingSourceIds.value
        .split(/[\s,]+/)
        .map((s) => s.trim())
        .filter(Boolean)

      if (sourceBody.value.trim()) {
        const createdSource = await props.api.createSource(selectedWikiId.value, {
          body: sourceBody.value,
          origin_kind: sourceOriginKind.value.trim() || 'manual',
          origin_ref: sourceOriginRef.value.trim() || 'aporte-mapa-capas',
          project_id: projectId.value.trim() || null,
        })
        sourceIds.push(createdSource.id)
      }

      await props.api.createCompanyRecord(selectedWikiId.value, selectedCompanyId.value, {
        submission_id: submissionId.value,
        kind: recordKind.value,
        title: title.value,
        body_markdown: bodyMarkdown.value,
        project_id: projectId.value.trim() || null,
        client_id: clientId.value.trim() || null,
        epistemic_kind: epistemicKind.value,
        source_ids: sourceIds,
      })

      title.value = ''
      bodyMarkdown.value = ''
      sourceBody.value = ''
      existingSourceIds.value = ''
      submissionId.value = crypto.randomUUID()
      notice.value = 'Registro guardado en el compartimento de empresa seleccionado.'
      emit('contributed', 'llmwiki_company')
    } else if (selectedLayer.value === 'depthwiki_private') {
      await props.api.createPrivateExperience(selectedWikiId.value, {
        title: title.value,
        body_markdown: bodyMarkdown.value,
        epistemic_kind: epistemicKind.value,
        origin_ref: privateOriginRef.value,
      })
      title.value = ''
      bodyMarkdown.value = ''
      notice.value = 'Lógica operativa guardada en DepthWiki privado del agente.'
      emit('contributed', 'depthwiki_private')
    } else {
      await props.api.submitGlobalCandidate({
        title: title.value,
        generalized_body: bodyMarkdown.value,
        epistemic_kind: epistemicKind.value,
        contains_private_or_company_info: !confirmedNoPrivateInfo.value,
        sanitization_note: sanitizationNote.value,
      })
      title.value = ''
      bodyMarkdown.value = ''
      sanitizationNote.value = ''
      confirmedNoPrivateInfo.value = false
      notice.value =
        'Propuesta enviada a DepthWiki global. Queda pendiente de revisión por un aprobador designado.'
      emit('contributed', 'depthwiki_global')
    }
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <section class="box-panel" aria-labelledby="contribute-layer-heading" :aria-busy="busy">
    <h3 id="contribute-layer-heading">Aportar conocimiento eligiendo capa destino</h3>
    <p class="box-subtitle">
      Selecciona la capa adecuada para este nuevo aporte. No ingreses secretos ni datos reales en el piloto.
    </p>

    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <p v-if="notice" role="status" class="notice">{{ notice }}</p>

    <form name="layer-contribute-form" class="contribute-form" @submit.prevent="submit">
      <label>
        Capa destino
        <select v-model="selectedLayer" name="target-layer" :disabled="busy">
          <option value="llmwiki_company">LLMWiki por empresa (lógica privada de empresa)</option>
          <option value="depthwiki_private">DepthWiki privado (lógica propia del agente)</option>
          <option value="depthwiki_global">Propuesta para DepthWiki global (lógica reciclable aprobada)</option>
        </select>
      </label>

      <aside v-if="activeRule" class="guidance-box" aria-label="Regla guía de la capa seleccionada">
        <strong>Guía vigente — {{ activeRule.title }}</strong>
        <p>{{ activeRule.criteria_summary }}</p>
        <small><strong>Ejemplos:</strong> {{ activeRule.examples_text }}</small>
      </aside>

      <template v-if="selectedLayer === 'llmwiki_company' || selectedLayer === 'depthwiki_private'">
        <label>
          Agente disponible
          <select
            v-model="selectedWikiId"
            name="target-wiki"
            required
            :disabled="busy || writableAgents.length === 0"
          >
            <option v-if="writableAgents.length === 0" value="">
              Sin agentes activos disponibles para escritura
            </option>
            <option v-for="agent in writableAgents" :key="agent.wiki_id" :value="agent.wiki_id">
              {{ agent.agent_name }} ({{ agent.agent_id }})
            </option>
          </select>
        </label>
      </template>

      <template v-if="selectedLayer === 'llmwiki_company'">
        <label>
          Compartimento de empresa (obligatorio)
          <select
            v-model="selectedCompanyId"
            name="target-company"
            required
            :disabled="busy || writableCompanies.length === 0"
          >
            <option v-if="writableCompanies.length === 0" value="">
              Sin empresas con permiso de escritura en este agente
            </option>
            <option
              v-for="company in writableCompanies"
              :key="company.company_id"
              :value="company.company_id"
            >
              {{ company.display_name }} ({{ company.company_id }})
            </option>
          </select>
        </label>

        <div class="field-grid">
          <label>
            Tipo de registro
            <select v-model="recordKind" name="record-kind" :disabled="busy">
              <option value="decision">Decisión</option>
              <option value="prompt">Prompt</option>
              <option value="note">Nota</option>
              <option value="rfd">RFD — Requerimiento funcional</option>
            </select>
          </label>
          <label>
            Proyecto (obligatorio para RFD)
            <input
              v-model="projectId"
              name="record-project"
              :required="recordKind === 'rfd'"
              :disabled="busy"
              placeholder="project-alfa"
            />
          </label>
          <label>
            Cliente externo (opcional)
            <input v-model="clientId" name="record-client" :disabled="busy" placeholder="client-alfa" />
          </label>
        </div>
      </template>

      <label>
        Título
        <input v-model="title" name="entry-title" required :disabled="busy" />
      </label>

      <label>
        Contenido
        <textarea v-model="bodyMarkdown" name="entry-body" rows="5" required :disabled="busy" />
      </label>

      <label>
        Categoría epistémica
        <select v-model="epistemicKind" name="entry-epistemic-kind" :disabled="busy">
          <option value="decision">Decisión</option>
          <option value="verified_fact">Hecho verificado</option>
          <option value="assumption">Suposición</option>
        </select>
      </label>

      <template v-if="selectedLayer === 'llmwiki_company'">
        <fieldset class="source-box">
          <legend>Fuente original (preservada sin modificar)</legend>
          <label>
            Texto de nueva fuente original (opcional)
            <textarea v-model="sourceBody" name="source-body" rows="3" :disabled="busy" />
          </label>
          <div class="field-grid">
            <label>
              Tipo de origen
              <input v-model="sourceOriginKind" name="source-origin-kind" :disabled="busy" />
            </label>
            <label>
              Referencia de origen
              <input v-model="sourceOriginRef" name="source-origin-ref" :disabled="busy" />
            </label>
            <label>
              IDs de fuentes existentes (separados por coma)
              <input v-model="existingSourceIds" name="source-ids" :disabled="busy" />
            </label>
          </div>
          <small>Envío idempotente: {{ submissionId }}</small>
        </fieldset>
      </template>

      <template v-else-if="selectedLayer === 'depthwiki_private'">
        <label>
          Referencia de origen operativo
          <input v-model="privateOriginRef" name="private-origin-ref" required :disabled="busy" />
        </label>
      </template>

      <template v-else>
        <label>
          Nota de anonimización / generalización
          <input
            v-model="sanitizationNote"
            name="global-sanitization-note"
            required
            :disabled="busy"
            placeholder="Sin nombres de empresa ni datos privados"
          />
        </label>
        <label class="checkbox-row">
          <input
            v-model="confirmedNoPrivateInfo"
            name="confirm-no-private-info"
            type="checkbox"
            :disabled="busy"
          />
          Confirmo que esta propuesta está generalizada y NO contiene datos privados ni identificadores de empresa.
        </label>
      </template>

      <button type="submit" :disabled="!canSubmit">
        {{
          busy
            ? 'Guardando…'
            : selectedLayer === 'depthwiki_global'
              ? 'Enviar propuesta a revisión global'
              : 'Guardar en capa seleccionada'
        }}
      </button>
    </form>
  </section>
</template>

<style scoped>
.box-panel {
  border: 2px solid #2b4c65;
  border-radius: 10px;
  background: #ffffff;
  padding: 1rem;
}
.box-panel h3 {
  margin: 0 0 0.25rem;
}
.box-subtitle {
  margin: 0 0 0.75rem;
  font-size: 0.9rem;
  color: #425a6c;
}
.contribute-form {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}
.guidance-box {
  border: 1.5px solid #2e7d67;
  border-radius: 8px;
  background: #eef8f4;
  padding: 0.75rem;
}
.guidance-box p {
  margin: 0.25rem 0;
  font-size: 0.9rem;
}
.field-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(180px, 1fr));
  gap: 0.6rem;
}
.source-box {
  border: 1px dashed #6b879c;
  border-radius: 8px;
  padding: 0.75rem;
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}
.checkbox-row {
  display: flex;
  align-items: center;
  gap: 0.5rem;
}
.notice {
  background: #e6f4ee;
  border: 1px solid #2c7a5b;
  padding: 0.5rem 0.75rem;
  border-radius: 6px;
}
</style>
