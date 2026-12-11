<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { ApiClient, errorMessage } from '../api'
import type { AgentMapColumn, CliPeople, CliPerson, CliPersonRecord, CliTool, User } from '../types'

const props = defineProps<{ api: ApiClient; user: User; registered: AgentMapColumn[] }>()

const data = ref<CliPeople | null>(null)
const error = ref('')
const busy = ref(false)
const search = ref('')
const openedId = ref<string | null>(null)
const body = ref<{ title: string; text: string } | null>(null)
const detail = ref<HTMLDialogElement | null>(null)
// The native modal brings Esc, focus trapping and the backdrop; test DOMs only know the attribute.
watch(detail, (dialog) => {
  if (!dialog) return
  if (dialog.showModal) dialog.showModal()
  else dialog.setAttribute('open', '')
})

const shown = computed(() => {
  const term = search.value.trim().toLowerCase()
  return (data.value?.people ?? []).filter(p => p.username.toLowerCase().includes(term))
})
const opened = computed(() => data.value?.people.find(p => p.user_id === openedId.value) ?? null)

const toolLabel = (tool: CliTool) =>
  tool.status === 'revoked' ? `${tool.name} (revocado)` : tool.status === 'absent' ? `${tool.name} (ausente)` : tool.name
const toolName = (person: CliPerson, id: string) => person.tools.find(t => t.agent_id === id)?.name ?? id
const companyCount = (person: CliPerson) =>
  person.companies.length === 0
    ? 'Todavía no hay contexto'
    : `${person.companies.length} ${person.companies.length === 1 ? 'empresa' : 'empresas'}`
const day = (value: string) => value.slice(0, 10)

async function load() {
  try {
    const response = await props.api.cliPeople()
    if (Array.isArray(response?.people)) {
      data.value = response
      error.value = ''
    }
  } catch (cause) {
    error.value = errorMessage(cause)
  }
}

async function assign(email: string, userId: string | null) {
  busy.value = true
  error.value = ''
  try {
    await props.api.assignCliEmail(email, userId)
    await load()
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

function show(person: CliPerson) {
  openedId.value = person.user_id
  body.value = null
}

async function read(wikiId: string, record: CliPersonRecord) {
  body.value = { title: record.title, text: 'Cargando…' }
  try {
    const found = await props.api.record(wikiId, record.record_id)
    body.value = { title: record.title, text: found.revision.body_markdown }
  } catch (cause) {
    body.value = { title: record.title, text: errorMessage(cause) }
  }
}

onMounted(load)
// The map refreshes the registry from SIPI Nexus; follow it.
watch(() => props.registered, load)
</script>

<template>
  <section class="cli-people" aria-labelledby="cli-people-heading">
    <div class="cli-toolbar">
      <div>
        <h3 id="cli-people-heading">CLIs de usuarios</h3>
        <p>Cada persona reúne lo que guardó desde sus CLIs a través de SIPI Nexus.</p>
      </div>
      <label v-if="data && data.people.length > 0">Buscar persona<input v-model="search" name="person-search" type="search" /></label>
    </div>
    <p v-if="error" role="alert" class="error">{{ error }}</p>

    <template v-if="data">
      <div v-if="data.people.length === 0" role="status" class="empty">
        <p>Aún nadie ha guardado contexto desde un CLI.</p>
        <p v-if="registered.length">Registrados en SIPI Nexus: {{ registered.map(a => a.agent_name).join(', ') }}</p>
      </div>
      <p v-else-if="shown.length === 0" role="status">Ninguna persona coincide.</p>
      <div v-else class="people-grid">
        <button v-for="person in shown" :key="person.user_id" type="button" class="person-block" @click="show(person)">
          <strong>{{ person.username }}</strong>
          <span class="tools"><span v-for="tool in person.tools" :key="tool.agent_id" class="tool" :class="{ off: tool.status !== 'active' }">{{ toolLabel(tool) }}</span></span>
          <span class="summary">{{ companyCount(person) }}</span>
        </button>
      </div>

      <div v-if="data.unassigned.length" class="unassigned">
        <h4>Sin persona asignada</h4>
        <p>Estos correos intentaron guardar contexto. Hasta asignarlos no se les acepta nada.</p>
        <ul>
          <li v-for="item in data.unassigned" :key="item.email">
            <span><strong>{{ item.email }}</strong><small>{{ item.tools.join(', ') }}</small></span>
            <select :name="`assign-${item.email}`" :aria-label="`Persona de ${item.email}`" :disabled="busy" @change="assign(item.email, ($event.target as HTMLSelectElement).value)">
              <option value="" disabled selected>Elegir persona</option>
              <option v-for="account in data.users" :key="account.id" :value="account.id">{{ account.username }}</option>
            </select>
          </li>
        </ul>
      </div>
    </template>

    <dialog v-if="opened" ref="detail" aria-labelledby="person-heading" @close="openedId = null" @click.self="openedId = null">
      <div class="person-window">
        <div class="cli-toolbar">
          <div>
            <h3 id="person-heading">{{ opened.username }}</h3>
            <p>La identidad la declara cada CLI y no está verificada.</p>
          </div>
          <button type="button" class="close-person" @click="openedId = null">Cerrar</button>
        </div>
        <p v-if="error" role="alert" class="error">{{ error }}</p>
        <ul v-if="opened.emails.length" class="emails">
          <li v-for="email in opened.emails" :key="email">
            <span>{{ email }}</span>
            <button type="button" class="remove-email" :disabled="busy" @click="assign(email, null)">Quitar correo</button>
          </li>
        </ul>
        <p v-if="opened.companies.length === 0">Todavía no hay contexto que puedas ver.</p>
        <div v-for="company in opened.companies" :key="`${company.wiki_id}/${company.company_id}`" class="company">
          <h4>{{ company.company_id }}</h4>
          <ul>
            <li v-for="record in company.records" :key="record.record_id">
              <button type="button" class="person-record" @click="read(company.wiki_id, record)">{{ record.title }}</button>
              <small>{{ toolName(opened, record.tool) }}, {{ day(record.received_at) }}</small>
            </li>
          </ul>
        </div>
        <div v-if="body" class="body">
          <h4>{{ body.title }}</h4>
          <pre>{{ body.text }}</pre>
        </div>
      </div>
    </dialog>
  </section>
</template>

<style scoped>
.cli-people { display: flex; flex-direction: column; gap: 0.75rem; }
.cli-toolbar { display: flex; justify-content: space-between; align-items: flex-end; gap: 1rem; flex-wrap: wrap; }
h3 { margin: 0 0 0.25rem; font-size: 1.15rem; }
h4 { margin: 0 0 0.4rem; }
p { margin: 0; color: var(--muted); font-size: 0.9rem; }
.empty { border: 1px dashed #8fa5b8; border-radius: 14px; padding: 1.25rem; }
.people-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 0.75rem; }
.person-block { display: flex; flex-direction: column; align-items: flex-start; gap: 0.5rem; padding: 0.9rem 1rem; border: 1px solid var(--divider); border-top: 4px solid var(--layer-company); border-radius: 14px; background: var(--surface); color: var(--ink); text-align: left; font-weight: 400; }
.person-block:hover:not(:disabled) { background: #ebf0fd; }
.tools { display: flex; flex-wrap: wrap; gap: 0.35rem; }
.tool { background: var(--layer-company); color: #fff; border-radius: 6px; padding: 0.1rem 0.55rem; font-size: 0.8rem; font-weight: 500; }
.tool.off { background: var(--disabled-bg); color: var(--muted); }
.summary { font-size: 0.85rem; color: var(--muted); }
ul { list-style: none; margin: 0; padding: 0; }
li { display: flex; justify-content: space-between; align-items: center; gap: 1rem; flex-wrap: wrap; padding: 0.5rem 0; border-top: 1px solid var(--divider); }
.unassigned { border: 1px solid #c47a00; border-radius: 14px; padding: 1rem; }
.unassigned small { display: block; color: var(--muted); }
.unassigned select { max-width: 240px; }
dialog { width: min(720px, 94vw); max-height: 86vh; padding: 0; border: 0; border-top: 6px solid var(--layer-company); border-radius: 16px; background: var(--surface); color: var(--ink); box-shadow: 0 24px 70px rgb(10 20 45 / 35%); }
dialog::backdrop { background: rgb(14 24 48 / 55%); }
.person-window { display: flex; flex-direction: column; gap: 1rem; padding: 1.25rem 1.5rem 1.5rem; }
.person-record { text-align: left; }
pre { white-space: pre-wrap; margin: 0; padding: 0.75rem 1rem; border-radius: 8px; background: #f2f4f8; font: inherit; }
</style>
