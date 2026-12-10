<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ApiClient, errorMessage } from './api'
import type { LoginInput, SessionState, Wiki } from './types'
import GlobalPatternsView from './views/GlobalPatternsView.vue'
import LoginView from './views/LoginView.vue'
import MemoryMapView from './views/MemoryMapView.vue'
import NexusDetectionView from './views/NexusDetectionView.vue'
import SecretCreateView from './views/SecretCreateView.vue'
import SectorsView from './views/SectorsView.vue'
import WikiAdminActivityView from './views/WikiAdminActivityView.vue'
import WikiAdminCreateView from './views/WikiAdminCreateView.vue'
import WikiView from './views/WikiView.vue'

const api = new ApiClient()
const state = ref<SessionState | null>(null)
const wikis = ref<Wiki[]>([])
const loading = ref(true)
const busy = ref(false)
const error = ref('')
const panel = ref<'nexus' | 'global' | 'sectors' | 'secrets' | 'create' | 'activity' | null>(null)
const selectedWiki = ref<Wiki | null>(null)
const mapRefreshKey = ref(0)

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

async function openWikiById(wikiId: string) {
  let found = wikis.value.find(wiki => wiki.id === wikiId)
  if (!found && state.value?.user) {
    try {
      await loadWikis()
      found = wikis.value.find(wiki => wiki.id === wikiId)
    } catch (cause) {
      error.value = errorMessage(cause)
      return
    }
  }
  if (found) {
    selectedWiki.value = found
    panel.value = null
  }
}

async function handleNexusDetected() {
  mapRefreshKey.value += 1
  try {
    await loadWikis()
  } catch (cause) {
    error.value = errorMessage(cause)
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
            <button :aria-pressed="panel === 'global'" @click="panel = 'global'; selectedWiki = null">Global patterns</button>
            <button :aria-pressed="panel === 'sectors'" @click="panel = 'sectors'; selectedWiki = null">Sectors</button>
            <button :aria-pressed="panel === 'nexus'" @click="panel = 'nexus'; selectedWiki = null">Detectar en SIPI Nexus</button>
            <button v-if="state.user.role === 'programmer'" :aria-pressed="panel === 'secrets'" @click="panel = 'secrets'; selectedWiki = null">Create local secret</button>
            <template v-if="state.user.role === 'admin'">
              <button :aria-pressed="panel === 'create'" aria-controls="wiki-admin-create" @click="panel = 'create'; selectedWiki = null">Manage wikis</button>
              <button :aria-pressed="panel === 'activity'" aria-controls="wiki-admin-activity" @click="panel = 'activity'; selectedWiki = null">Wiki activity</button>
            </template>
          </nav>
          <NexusDetectionView
            v-if="panel === 'nexus'"
            :api="api"
            :user="state.user"
            @detected="handleNexusDetected"
          />
          <SecretCreateView v-else-if="panel === 'secrets' && state.user.role === 'programmer'" :api="api" />
          <GlobalPatternsView v-else-if="panel === 'global'" :api="api" />
          <SectorsView v-else-if="panel === 'sectors'" :api="api" :user="state.user" />
          <WikiAdminCreateView v-else-if="panel === 'create' && state.user.role === 'admin'" :api="api" />
          <WikiAdminActivityView v-else-if="panel === 'activity' && state.user.role === 'admin'" :api="api" />
          <WikiView v-else-if="selectedWiki" :key="selectedWiki.id" :api="api" :wiki="selectedWiki" :user="state.user" />
          <MemoryMapView
            v-else
            :key="mapRefreshKey"
            :api="api"
            :user="state.user"
            :fallback-wikis="wikis"
            @open-wiki="openWikiById"
          />
        </template>
      </template>
    </main>
    <footer>Knowledge is context, not authority. Do not enter real data or secrets in this pilot.</footer>
  </div>
</template>

<style scoped>
.shell { max-width: 1120px; margin: auto; padding: 24px 32px; }
header {
  display: flex; justify-content: space-between; align-items: flex-start; gap: 16px;
  padding-bottom: 8px;
}
header p { margin: 0; color: var(--muted); }
header .brand { margin: 0; color: var(--ink); font-size: 26px; line-height: 32px; font-weight: 600; letter-spacing: -0.02em; }
.eyebrow, .account { color: var(--muted); font-size: 14px; line-height: 20px; }
.account { display: flex; align-items: center; gap: 8px; overflow-wrap: anywhere; }
.account button { flex: 0 0 auto; }
main { padding: 8px 0 16px; min-height: 350px; }
.workspace-nav { flex-wrap: wrap; gap: 4px; margin-bottom: 20px; border-bottom: 1px solid var(--divider); }
.workspace-nav button {
  border: 0; border-bottom: 3px solid transparent; border-radius: 0; margin-bottom: -1px;
  background: transparent; color: var(--muted);
}
.workspace-nav button:hover:not(:disabled) { background: transparent; color: var(--ink); }
.workspace-nav button[aria-pressed="true"] {
  background: transparent; color: var(--ink); font-weight: 600; border-bottom-color: var(--accent);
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
