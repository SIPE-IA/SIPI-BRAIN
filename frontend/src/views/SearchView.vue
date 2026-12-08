<script setup lang="ts">
import { reactive, watch } from 'vue'
import type { RecordQuery, RecordSummary } from '../types'

const props = defineProps<{ records: RecordSummary[]; loading: boolean; offset: number; filters: RecordQuery }>()
const emit = defineEmits<{
  search: [filters: RecordQuery]; page: [offset: number]; open: [id: string]; create: []
}>()
const fields = [
  { key: 'q', label: 'Knowledge text' },
  { key: 'agent_id', label: 'Agent ID' },
  { key: 'client_id', label: 'Client ID' },
  { key: 'project_id', label: 'Project ID' },
] as const
const draft = reactive({ q: '', agent_id: '', client_id: '', project_id: '' })
watch(() => props.filters, value => {
  for (const { key } of fields) draft[key] = value[key] ?? ''
}, { immediate: true })

function search() {
  const filters: RecordQuery = {}
  for (const { key } of fields) {
    const value = draft[key].trim()
    if (value) filters[key] = value
  }
  emit('search', filters)
}
</script>

<template>
  <section aria-labelledby="index-heading" :aria-busy="loading">
    <h3 id="index-heading">Knowledge index</h3>
    <form name="knowledge-search" @submit.prevent="search">
      <div class="field-grid">
        <label v-for="{ key, label } in fields" :key="key">{{ label }}<input v-model="draft[key]" :name="key" :disabled="loading" /></label>
      </div>
      <button type="submit" :disabled="loading">Search</button>
      <button type="button" :disabled="loading" @click="emit('search', {})">Clear filters</button>
    </form>
    <p v-if="loading" role="status">Loading knowledge…</p>
    <p v-else-if="records.length === 0">No knowledge on this page.</p>
    <ul class="record-list">
      <li v-for="record in records" :key="record.id">
        <button :disabled="loading" @click="emit('open', record.id)">{{ record.title }}</button>
        <small>{{ record.kind }} · {{ record.project_id ?? 'No project' }} · {{ record.state }}</small>
      </li>
    </ul>
    <div class="actions">
      <button :disabled="loading || offset === 0" @click="emit('page', Math.max(0, offset - 50))">Previous page</button>
      <button :disabled="loading || records.length < 50" @click="emit('page', offset + 50)">Next page</button>
      <button :disabled="loading" @click="emit('page', offset)">Refresh index</button>
      <button :disabled="loading" @click="emit('create')">New record</button>
    </div>
  </section>
</template>
