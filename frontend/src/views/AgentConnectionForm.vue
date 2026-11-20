<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { type ApiClient, errorMessage } from '../api'
import type { AgentOnboardingItem, ConnectionDestination, ConnectionResult } from '../types'

const { api } = defineProps<{ api: ApiClient }>()
const agents = ref<AgentOnboardingItem[]>([])
const destinations = ref<ConnectionDestination[]>([])
const selected = ref('')
const destination = ref('')
const identity = ref('')
const loading = ref(true)
const catalogReady = ref(false)
const saving = ref(false)
const settingsSaved = ref(false)
const checking = ref(false)
const error = ref('')
const result = ref<ConnectionResult['status']>()
let request = 0
const current = computed(() => agents.value.find(agent => agent.id === selected.value))
const saved = computed(() => current.value?.connection)
const allowed = computed(() => destinations.value.some(item => item.id === destination.value))
const canTest = computed(() => allowed.value && saved.value?.destination_id === destination.value
  && saved.value.expected_identity === identity.value.trim())
const messages: Record<ConnectionResult['status'], string> = {
  verified: 'Connection verified.',
  unreachable: 'Destination did not respond.',
  identity_unverified: 'Agent identity could not be verified.',
  not_testable: 'Connection cannot be tested.',
}

function invalidate() {
  request++
  checking.value = false
  result.value = undefined
}
watch([destination, identity], () => {
  settingsSaved.value = false
  invalidate()
}, { flush: 'sync' })
watch(selected, () => {
  destination.value = saved.value?.destination_id ?? ''
  identity.value = saved.value?.expected_identity ?? ''
  error.value = ''
  settingsSaved.value = false
  invalidate()
}, { flush: 'sync' })

async function load() {
  loading.value = true
  catalogReady.value = false
  settingsSaved.value = false
  error.value = ''
  invalidate()
  try {
    const [list, approvals] = await Promise.all([api.adminAgents(), api.connectionDestinations()])
    agents.value = list.items
    destinations.value = approvals.items
    destination.value = saved.value?.destination_id ?? ''
    identity.value = saved.value?.expected_identity ?? ''
    catalogReady.value = true
  } catch (cause) {
    destinations.value = []
    error.value = errorMessage(cause)
  } finally {
    loading.value = false
  }
}

async function save() {
  const agent = current.value
  if (!agent || loading.value || saving.value || !allowed.value || !identity.value.trim()) return
  saving.value = true
  settingsSaved.value = false
  error.value = ''
  invalidate()
  try {
    agent.connection = await api.saveConnection(agent.id, { destination_id: destination.value, expected_identity: identity.value.trim() })
    settingsSaved.value = true
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    saving.value = false
  }
}

async function test() {
  const revision = saved.value?.revision
  if (!revision || !canTest.value || checking.value || saving.value || loading.value) return
  const tag = ++request
  checking.value = true
  result.value = undefined
  error.value = ''
  try {
    const reply = await api.testConnection(selected.value, revision)
    if (tag === request && reply.revision === saved.value?.revision) result.value = reply.status
  } catch (cause) {
    if (tag === request) error.value = errorMessage(cause)
  } finally {
    if (tag === request) checking.value = false
  }
}

onMounted(load)
</script>

<template>
  <section id="agent-connections" aria-labelledby="agent-connections-title" class="connection-panel">
    <h3 id="agent-connections-title" class="task-title">Configure connections</h3>
    <button type="button" :disabled="loading || saving" @click="load">Refresh connections</button>
    <label>Connection agent
      <select v-model="selected" name="connection-agent" :disabled="loading || saving">
        <option value="">Select an agent</option>
        <option v-for="agent in agents" :key="agent.id" :value="agent.id">{{ agent.name }}</option>
      </select>
    </label>
    <div class="feedback">
      <p role="status">
        <span v-if="loading" class="notice">Loading connections…</span>
        <span v-else-if="catalogReady && !destinations.length" class="warning">No approved destinations.</span>
      </p>
      <p role="alert"><span v-if="error" class="error">{{ error }}</span></p>
    </div>
    <form v-if="current" id="agent-connection-form" aria-labelledby="connection-settings-title" @submit.prevent="save">
      <h4 id="connection-settings-title" class="task-title">Connection settings</h4>
      <label>Approved destination
        <select v-model="destination" name="connection-destination" :disabled="loading || saving">
          <option value="">Select a destination</option>
          <option v-if="destination && !allowed" :value="destination" disabled>Saved destination unavailable</option>
          <option v-for="item in destinations" :key="item.id" :value="item.id">{{ item.label }} ({{ item.port }})</option>
        </select>
      </label>
      <label>Expected identity <input v-model="identity" name="expected-identity" required :disabled="loading || saving"></label>
      <button type="submit" :disabled="loading || saving || !allowed || !identity.trim()">Save connection</button>
      <button type="button" :disabled="loading || saving || checking || !canTest" @click="test">Test connection</button>
      <div class="feedback">
        <p role="status">
          <span v-if="saving" class="notice">Saving connection…</span>
          <span v-else-if="settingsSaved" class="notice success">Connection settings saved.</span>
        </p>
        <p role="status">
          <span v-if="checking" class="notice">Testing connection…</span>
          <span v-else-if="result" :class="result === 'verified' ? 'notice success' : 'warning'">{{ messages[result] }}</span>
          <span v-else-if="catalogReady && saved && !allowed" class="warning">Connection cannot be tested.</span>
        </p>
      </div>
    </form>
  </section>
</template>

<style scoped>
.connection-panel { display: grid; gap: 8px; margin: 0; padding: 16px; }
.connection-panel form { margin-top: 8px; }
.connection-panel button { justify-self: start; }
</style>
