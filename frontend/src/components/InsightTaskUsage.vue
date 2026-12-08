<script setup lang="ts">
import { ref } from 'vue'
import { ApiClient, errorMessage } from '../api'
import type { InsightTaskUsage } from '../types'

const props = defineProps<{
  api: ApiClient
  wikiId: string
}>()

const taskId = ref('')
const usage = ref<InsightTaskUsage | null>(null)
const loading = ref(false)
const error = ref('')

async function lookup() {
  const id = taskId.value.trim()
  if (!id || loading.value) return
  loading.value = true
  error.value = ''
  usage.value = null
  try {
    usage.value = await props.api.insightTaskUsage(props.wikiId, id)
  } catch (cause) {
    usage.value = null
    error.value = errorMessage(cause)
  } finally {
    loading.value = false
  }
}
</script>

<template>
  <section aria-labelledby="insight-task-usage-heading" :aria-busy="loading">
    <h3 id="insight-task-usage-heading">Registro de uso por tarea Insight</h3>
    <p>
      Consulta autorizada del alcance, los modelos efectivamente observados y el total verificable de tokens por tarea.
    </p>

    <form name="insight-task-usage-lookup" @submit.prevent="lookup">
      <label>
        ID de tarea Insight
        <input v-model="taskId" name="insight-task-id" required :disabled="loading" />
      </label>
      <button type="submit" :disabled="loading || !taskId.trim()">
        {{ loading ? 'Consultando…' : 'Consultar uso de tarea' }}
      </button>
    </form>

    <p v-if="error" role="alert" class="error">{{ error }}</p>

    <dl v-if="usage" class="metadata" aria-label="Detalle verificado de uso por tarea">
      <dt>Tarea</dt>
      <dd>{{ usage.task_id }}</dd>
      <dt>Cliente</dt>
      <dd>{{ usage.client_id }}</dd>
      <dt>Proyecto</dt>
      <dd>{{ usage.project_id }}</dd>
      <dt>Modelos observados</dt>
      <dd>{{ usage.observed_models.length > 0 ? usage.observed_models.join(', ') : 'No disponible' }}</dd>
      <dt>Total de tokens</dt>
      <dd>{{ usage.total_tokens !== null ? String(usage.total_tokens) : 'No disponible' }}</dd>
    </dl>
  </section>
</template>
