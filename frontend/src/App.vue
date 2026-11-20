<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ApiClient, errorMessage } from './api'
import type { LoginInput, SessionState, Wiki } from './types'
import AssignmentsView from './views/AssignmentsView.vue'
import LoginView from './views/LoginView.vue'
import WikiAdminActivityView from './views/WikiAdminActivityView.vue'
import WikiAdminCreateView from './views/WikiAdminCreateView.vue'
import WikiView from './views/WikiView.vue'

const api = new ApiClient()
const state = ref<SessionState | null>(null)
const wikis = ref<Wiki[]>([])
const loading = ref(true)
const busy = ref(false)
const error = ref('')
const panel = ref<'assignments' | 'create' | 'activity' | null>(null)
const selectedWiki = ref<Wiki | null>(null)

async function loadWikis() {
  wikis.value = state.value?.user ? (await api.wikis()).items : []
  if (selectedWiki.value && !wikis.value.some(wiki => wiki.id === selectedWiki.value?.id)) selectedWiki.value = null
}

async function initialize() {
  loading.value = true
  error.value = ''
  try {
    state.value = await api.session()
    await loadWikis()
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    loading.value = false
  }
}

async function login(input: LoginInput) {
  busy.value = true
  error.value = ''
  try {
    state.value = await api.login(input)
    await loadWikis()
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

async function logout() {
  busy.value = true
  error.value = ''
  try {
    state.value = await api.logout()
    wikis.value = []
    panel.value = null
    selectedWiki.value = null
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

onMounted(initialize)
</script>

<template>
  <div class="shell">
    <header>
      <div>
        <p class="eyebrow">SIPECOM · Local synthetic pilot</p>
        <h1 class="brand">SIPI-brain</h1>
        <p>Persistent knowledge, one wiki per agent.</p>
      </div>
      <div v-if="state?.user" class="account">
        <span>{{ state.user.username }} · {{ state.user.role }}</span>
        <button :disabled="busy" @click="logout">Sign out</button>
      </div>
    </header>
    <main>
      <p v-if="loading" role="status">Loading your session…</p>
      <template v-else>
        <p v-if="error" role="alert" class="error">{{ error }}</p>
        <button v-if="!state" @click="initialize">Retry connection</button>
        <LoginView v-else-if="!state.user" :busy="busy" @submit="login" />
        <template v-else>
          <nav class="workspace-nav" aria-label="Workspace">
            <button :aria-pressed="!panel && !selectedWiki" @click="panel = null; selectedWiki = null; loadWikis().catch(cause => error = errorMessage(cause))">My wikis</button>
            <template v-if="state.user.role === 'admin'">
              <button :aria-pressed="panel === 'assignments'" @click="panel = 'assignments'">Manage assignments</button>
              <button :aria-pressed="panel === 'create'" aria-controls="wiki-admin-create" @click="panel = 'create'">Manage wikis</button>
              <button :aria-pressed="panel === 'activity'" aria-controls="wiki-admin-activity" @click="panel = 'activity'">Wiki activity</button>
            </template>
          </nav>
          <AssignmentsView v-if="panel === 'assignments' && state.user.role === 'admin'" :api="api" />
          <WikiAdminCreateView v-else-if="panel === 'create' && state.user.role === 'admin'" :api="api" />
          <WikiAdminActivityView v-else-if="panel === 'activity' && state.user.role === 'admin'" :api="api" />
          <WikiView v-else-if="selectedWiki" :key="selectedWiki.id" :api="api" :wiki="selectedWiki" :user="state.user" />
          <section v-else aria-labelledby="wiki-heading">
            <h2 id="wiki-heading" class="view-title">Assigned wikis</h2>
            <p>You can consult and contribute only to wikis assigned by an administrator.</p>
            <p v-if="wikis.length === 0" role="status">No wikis assigned.</p>
            <ul v-else class="wiki-list assigned-list">
              <li v-for="wiki in wikis" :key="wiki.id"><button @click="selectedWiki = wiki">{{ wiki.name }}</button><small>{{ wiki.id }}</small></li>
            </ul>
          </section>
        </template>
      </template>
    </main>
    <footer>Knowledge is context, not authority. Do not enter real data or secrets in this pilot.</footer>
  </div>
</template>

<style scoped>
.shell { max-width: 1100px; margin: auto; padding: 32px; }
header {
  display: flex; justify-content: space-between; align-items: flex-start; gap: 16px;
  padding-bottom: 16px; border-bottom: 1px solid var(--divider);
}
header p { margin: 0; color: var(--muted); }
header .brand { margin: 0; color: var(--ink); font-size: 20px; line-height: 28px; font-weight: 600; }
.eyebrow, .account { color: var(--muted); font-size: 14px; line-height: 20px; }
.account { display: flex; align-items: center; gap: 8px; overflow-wrap: anywhere; }
.account button { flex: 0 0 auto; }
main { padding: 16px 0; min-height: 350px; }
.workspace-nav { flex-wrap: wrap; gap: 8px; margin-bottom: 16px; }
.workspace-nav button[aria-pressed="true"] {
  font-weight: 600; text-decoration: underline; text-underline-offset: 4px;
}
.assigned-list li { min-width: 0; padding: 8px; }
.assigned-list button { width: 100%; text-align: left; }
.assigned-list small { margin: 4px 12px 0; }
footer { border-top: 1px solid var(--divider); padding-top: 16px; }
@media (max-width: 650px) {
  .shell { padding: 16px; }
  header { flex-direction: column; gap: 8px; }
  .account { flex-wrap: wrap; }
}
</style>
