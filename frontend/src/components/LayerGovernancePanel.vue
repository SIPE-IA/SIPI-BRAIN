<script setup lang="ts">
import { reactive, ref, watch } from 'vue'
import { ApiClient, errorMessage } from '../api'
import type { LayerGovernanceRule, LayerKey, User } from '../types'

const props = defineProps<{
  api: ApiClient
  user: User
  rules: LayerGovernanceRule[]
}>()

const emit = defineEmits<{ updated: [rule: LayerGovernanceRule] }>()

const drafts = reactive<Record<LayerKey, { criteria_summary: string; examples_text: string }>>({
  llmwiki_company: { criteria_summary: '', examples_text: '' },
  depthwiki_private: { criteria_summary: '', examples_text: '' },
  depthwiki_global: { criteria_summary: '', examples_text: '' },
})

const savingKey = ref<LayerKey | null>(null)
const error = ref('')
const notice = ref('')

watch(
  () => props.rules,
  (nextRules) => {
    for (const rule of nextRules) {
      drafts[rule.layer_key] = {
        criteria_summary: rule.criteria_summary,
        examples_text: rule.examples_text,
      }
    }
  },
  { immediate: true, deep: true },
)

async function saveRule(layerKey: LayerKey) {
  if (props.user.role !== 'admin' || savingKey.value) return
  savingKey.value = layerKey
  error.value = ''
  notice.value = ''
  try {
    const updated = await props.api.updateLayerRule(layerKey, {
      criteria_summary: drafts[layerKey].criteria_summary,
      examples_text: drafts[layerKey].examples_text,
    })
    notice.value = `Regla actualizada para ${updated.title}.`
    emit('updated', updated)
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    savingKey.value = null
  }
}
</script>

<template>
  <section class="box-panel" aria-labelledby="layer-rules-heading">
    <div class="box-panel-header">
      <div>
        <h3 id="layer-rules-heading">Reglas de destino por capa</h3>
        <p class="box-subtitle">
          Criterios guía sobre qué conocimiento corresponde a cada capa. Las fronteras de empresa, aislamiento por agente y aprobación global siempre las aplica el sistema.
        </p>
      </div>
    </div>

    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <p v-if="notice" role="status" class="notice">{{ notice }}</p>

    <div class="rules-grid">
      <article v-for="rule in rules" :key="rule.layer_key" class="rule-box">
        <h4>{{ rule.title }}</h4>
        <p v-if="user.role !== 'admin'" class="rule-copy">{{ rule.criteria_summary }}</p>
        <p v-if="user.role !== 'admin'" class="rule-examples">
          <strong>Ejemplos:</strong> {{ rule.examples_text }}
        </p>

        <form
          v-else
          :name="`layer-rule-${rule.layer_key}`"
          class="rule-form"
          @submit.prevent="saveRule(rule.layer_key)"
        >
          <label>
            Criterio de qué va en esta capa
            <textarea
              v-model="drafts[rule.layer_key].criteria_summary"
              :name="`criteria-${rule.layer_key}`"
              rows="3"
              maxlength="1000"
              required
              :disabled="savingKey !== null"
            />
          </label>
          <label>
            Ejemplos concretos
            <textarea
              v-model="drafts[rule.layer_key].examples_text"
              :name="`examples-${rule.layer_key}`"
              rows="2"
              maxlength="1000"
              required
              :disabled="savingKey !== null"
            />
          </label>
          <button type="submit" :disabled="savingKey !== null">
            {{ savingKey === rule.layer_key ? 'Guardando…' : 'Guardar regla' }}
          </button>
        </form>

        <small class="rule-meta">
          Última actualización: {{ rule.updated_at }}
          <template v-if="rule.updated_by"> · por {{ rule.updated_by }}</template>
        </small>
      </article>
    </div>
  </section>
</template>

<style scoped>
.box-panel {
  border: 2px solid #2b4c65;
  border-radius: 10px;
  background: #ffffff;
  padding: 1rem;
}
.box-panel-header h3 {
  margin: 0 0 0.25rem;
}
.box-subtitle {
  margin: 0 0 0.75rem;
  font-size: 0.9rem;
  color: #425a6c;
}
.rules-grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
  gap: 0.75rem;
}
.rule-box {
  border: 1.5px solid #9ab3c7;
  border-radius: 8px;
  background: #f8fbfd;
  padding: 0.85rem;
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}
.rule-box h4 {
  margin: 0;
  color: #172b37;
}
.rule-copy,
.rule-examples {
  margin: 0;
  font-size: 0.9rem;
}
.rule-form {
  display: flex;
  flex-direction: column;
  gap: 0.5rem;
}
.rule-meta {
  color: #546c7d;
  font-size: 0.8rem;
}
.notice {
  background: #e6f4ee;
  border: 1px solid #2c7a5b;
  padding: 0.5rem 0.75rem;
  border-radius: 6px;
}
</style>
