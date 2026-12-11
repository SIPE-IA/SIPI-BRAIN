<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { ApiClient, errorMessage } from '../api'
import { linkSummary, type SectorOverview, type SectorRecord, type User } from '../types'
import SectorNetwork from '../components/SectorNetwork.vue'

const props = defineProps<{ api: ApiClient; user: User }>()
const overview = ref<SectorOverview | null>(null)
const busy = ref(false)
const error = ref('')
const notice = ref('')
const newName = ref('')
const managed = ref('')
const renameTo = ref('')
const mergeInto = ref('')
const company = ref('')
const companySector = ref('')
// Companies of the visible records, as "wiki/company"; neither id can contain a slash.
const companies = computed(() => [...new Set(
  (overview.value?.groups ?? []).flatMap(group => group.records.map(record => `${record.wiki_id}/${record.company_id}`)),
)].sort())

const view = ref<'network' | 'list'>('network')
const opened = ref<SectorRecord | null>(null)
const body = ref('')
const bodyError = ref('')
const detail = ref<HTMLDialogElement | null>(null)
// The native modal brings Esc, focus trapping and the backdrop; test DOMs only know the attribute.
watch(detail, (dialog) => {
  if (!dialog) return
  if (dialog.showModal) dialog.showModal()
  else dialog.setAttribute('open', '')
})
const openedSector = computed(() => overview.value?.groups.find(group =>
  group.records.some(record => record.wiki_id === opened.value?.wiki_id && record.record_id === opened.value?.record_id),
)?.sector?.id ?? '')

// Records linked to the open one, closest first.
const related = computed(() => {
  const current = opened.value
  if (!current || !overview.value) return []
  const records = overview.value.groups.flatMap(group => group.records)
  return overview.value.links
    .filter(link => link.wiki_id === current.wiki_id && (link.a === current.record_id || link.b === current.record_id))
    .sort((x, y) => y.score - x.score)
    .flatMap(link => {
      const other = link.a === current.record_id ? link.b : link.a
      return records.filter(r => r.wiki_id === link.wiki_id && r.record_id === other)
        .map(record => ({ record, why: linkSummary(link) }))
    })
})

async function openRecord(record: SectorRecord) {
  opened.value = record
  body.value = ''
  bodyError.value = ''
  try {
    const text = (await props.api.record(record.wiki_id, record.record_id)).revision.body_markdown
    if (opened.value === record) body.value = text
  } catch (cause) {
    if (opened.value === record) bodyError.value = errorMessage(cause)
  }
}

function saveCompanySector() {
  const [wikiId, companyId] = company.value.split('/')
  return save(() => props.api.setCompanySector(wikiId!, companyId!, companySector.value), 'Company sector saved.')
}

async function load() {
  busy.value = true
  error.value = ''
  try {
    overview.value = await props.api.sectors()
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

// The refresh is separate: a failed reload must not look like a failed save.
async function save(action: () => Promise<unknown>, done: string) {
  busy.value = true
  error.value = ''
  notice.value = ''
  try {
    await action()
  } catch (cause) {
    error.value = errorMessage(cause)
    busy.value = false
    return
  }
  notice.value = done
  await load()
}

function correct(record: SectorRecord, event: Event) {
  const value = (event.target as HTMLSelectElement).value
  return save(() => props.api.setRecordSector(record.wiki_id, record.record_id, value || null), 'Saved.')
}

onMounted(load)
</script>

<template>
  <section aria-labelledby="sectors-heading">
    <div class="heading">
      <div>
        <h2 id="sectors-heading">Sectors</h2>
        <p>Each record is assigned a business sector. Open a record to read it or move it to another sector.</p>
      </div>
      <button type="button" :disabled="busy" @click="load">Refresh</button>
    </div>
    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <p v-if="notice" role="status" class="notice">{{ notice }}</p>

    <template v-if="overview">
      <p v-if="overview.classifier === 'disabled'" role="status" class="warning">Automatic classification is turned off.</p>
      <p v-if="overview.classifier === 'unavailable'" role="status" class="warning">The classification model is not answering. Records will be classified later.</p>
      <p v-if="overview.pending" role="status" class="notice">{{ overview.pending }} records waiting to be classified.</p>
      <p v-if="overview.groups.length === 0">No classified records yet.</p>

      <template v-else>
        <div class="actions" role="group" aria-label="View">
          <button type="button" :aria-pressed="view === 'network'" @click="view = 'network'">Network</button>
          <button type="button" :aria-pressed="view === 'list'" @click="view = 'list'">List</button>
        </div>
        <p v-if="overview.links_status === 'preparing'" role="status" class="notice">{{ overview.links_pending }} records are still being compared. Similarity lines appear when it finishes.</p>
        <p v-if="overview.links_status === 'disabled'" role="status" class="notice">Similarity lines are not available right now.</p>
        <p v-if="overview.relations_status === 'ready' && overview.relations_pending" role="status" class="notice">{{ overview.relations_pending }} connections are still being reviewed.</p>
        <p v-if="overview.relations_status !== 'ready' && overview.links.some(link => !link.confirmed)" role="status" class="notice">AI review is not available. Dashed lines are not confirmed.</p>
        <SectorNetwork v-show="view === 'network'" class="graph" :groups="overview.groups" :links="overview.links" @open="openRecord" />
      </template>

      <div v-for="group in overview.groups" v-show="view === 'list'" :key="group.sector?.id ?? 'none'" class="group" :class="{ unclassified: !group.sector }">
        <h3>
          {{ group.sector?.name ?? 'Unclassified' }}
          <span class="count">{{ group.count }} {{ group.count === 1 ? 'record' : 'records' }}</span>
          <span v-if="group.sector?.is_new" class="badge">New</span>
        </h3>
        <ul>
          <li v-for="record in group.records" :key="record.record_id">
            <div>
              <strong>{{ record.title }}</strong>
              <small>Company: {{ record.company_id }}. {{ record.source === 'manual' ? 'Sector set by a person.' : 'Sector set automatically.' }}</small>
            </div>
            <select :name="`sector-${record.record_id}`" :aria-label="`Sector of ${record.title}`" :value="group.sector?.id ?? ''" :disabled="busy" @change="correct(record, $event)">
              <option value="">Unclassified</option>
              <option v-for="sector in overview.sectors" :key="sector.id" :value="sector.id">{{ sector.name }}</option>
            </select>
          </li>
        </ul>
      </div>

      <dialog v-if="opened" ref="detail" aria-labelledby="record-detail-heading" @close="opened = null" @click.self="opened = null">
        <div class="window">
          <div class="heading">
            <h3 id="record-detail-heading">{{ opened.title }}</h3>
            <button type="button" class="close-detail" @click="opened = null">Close</button>
          </div>
          <small>Company: {{ opened.company_id }}</small>
          <p v-if="bodyError" role="alert" class="error">{{ bodyError }}</p>
          <pre v-else>{{ body || 'Loading…' }}</pre>
          <div v-if="related.length" class="related">
            <h4>Similar records</h4>
            <ul>
              <li v-for="item in related" :key="item.record.record_id">
                <button type="button" @click="openRecord(item.record)">{{ item.record.title }}</button>
                <small>{{ item.why }}</small>
              </li>
            </ul>
          </div>
          <label>Sector
            <select name="detail-sector" :value="openedSector" :disabled="busy" @change="correct(opened, $event)">
              <option value="">Unclassified</option>
              <option v-for="sector in overview.sectors" :key="sector.id" :value="sector.id">{{ sector.name }}</option>
            </select>
          </label>
          <p v-if="error" role="alert" class="error">{{ error }}</p>
          <p v-if="notice" role="status" class="notice">{{ notice }}</p>
        </div>
      </dialog>

      <details v-if="user.role === 'admin'">
        <summary>Manage sectors</summary>
        <div class="task">
          <h4>Set the sector of a whole company</h4>
          <p>Records corrected one by one keep their own sector.</p>
          <form name="company-sector" class="inline" @submit.prevent="saveCompanySector">
            <label>Company
              <select v-model="company" name="company" required :disabled="busy">
                <option value="">Choose a company</option>
                <option v-for="item in companies" :key="item" :value="item">{{ item.split('/')[1] }} ({{ item.split('/')[0] }})</option>
              </select>
            </label>
            <label>Company sector
              <select v-model="companySector" name="company-sector" required :disabled="busy">
                <option value="">Choose a sector</option>
                <option v-for="sector in overview.sectors" :key="sector.id" :value="sector.id">{{ sector.name }}</option>
              </select>
            </label>
            <button type="submit" :disabled="busy || !company || !companySector">Save company sector</button>
          </form>
        </div>
        <div class="task">
          <h4>Add a sector</h4>
          <form name="sector-create" class="inline" @submit.prevent="save(async () => { await api.createSector(newName); newName = '' }, 'Sector created.')">
            <label>New sector name<input v-model="newName" name="name" required minlength="3" maxlength="40" :disabled="busy" /></label>
            <button type="submit" :disabled="busy">Create sector</button>
          </form>
        </div>
        <div class="task">
          <h4>Rename or merge a sector</h4>
          <label class="pick">Sector to change
            <select v-model="managed" name="manage-sector" :disabled="busy">
              <option value="">Choose a sector</option>
              <option v-for="sector in overview.sectors" :key="sector.id" :value="sector.id">{{ sector.name }}</option>
            </select>
          </label>
          <form name="sector-rename" class="inline" @submit.prevent="save(async () => { await api.renameSector(managed, renameTo); renameTo = '' }, 'Sector renamed.')">
            <label>Rename to<input v-model="renameTo" name="rename" required minlength="3" maxlength="40" :disabled="busy" /></label>
            <button type="submit" :disabled="busy || !managed">Rename</button>
          </form>
          <form name="sector-merge" class="inline" @submit.prevent="save(async () => { await api.mergeSector(managed, mergeInto); managed = ''; mergeInto = '' }, 'Sectors merged.')">
            <label>Merge into
              <select v-model="mergeInto" name="merge-into" required :disabled="busy">
                <option value="">Choose a sector</option>
                <option v-for="sector in overview.sectors.filter(s => s.id !== managed)" :key="sector.id" :value="sector.id">{{ sector.name }}</option>
              </select>
            </label>
            <button type="submit" :disabled="busy || !managed || !mergeInto">Merge</button>
          </form>
        </div>
      </details>
    </template>
  </section>
</template>

<style scoped>
.graph { margin-top: 12px; }
dialog[open] { animation: rise 220ms cubic-bezier(0.23, 1, 0.32, 1); }
dialog[open]::backdrop { animation: appear 220ms ease; }
.group { animation: rise 260ms cubic-bezier(0.23, 1, 0.32, 1) both; }
@keyframes rise { from { opacity: 0; transform: translateY(8px) scale(0.97); } }
@keyframes appear { from { opacity: 0; } }
dialog { width: min(640px, calc(100vw - 32px)); max-height: calc(100vh - 64px); padding: 0; border: 0; border-radius: var(--panel-radius); color: var(--ink); box-shadow: 0 24px 64px #14213d59; }
dialog::backdrop { background: #14213d73; }
.window { padding: 20px 24px; }
.window h3 { padding: 0; }
.related { margin-bottom: 16px; }
.related li { display: block; padding: 4px 0; border: 0; }
.related button { width: 100%; text-align: left; }
.heading { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
.heading p { margin: 0 0 16px; color: var(--muted); }
.group { margin-top: 24px; border: 1px solid var(--divider); border-top: 4px solid var(--layer-company); border-radius: var(--control-radius); }
.group.unclassified { border-top-color: #c47a00; }
h3 { display: flex; align-items: baseline; gap: 12px; margin: 0; padding: 12px 16px; }
.count { color: var(--muted); font-size: 14px; font-weight: 400; }
.badge { padding: 0 8px; border-radius: var(--control-radius); background: var(--success-bg); color: var(--success-ink); font-size: 14px; font-weight: 500; }
ul { list-style: none; margin: 0; padding: 0; }
li { display: grid; grid-template-columns: 1fr 200px; align-items: center; gap: 16px; padding: 12px 16px; border-top: 1px solid var(--divider); }
details { margin-top: 32px; border-top: 1px solid var(--divider); padding-top: 12px; }
summary { cursor: pointer; font-weight: 600; min-height: 32px; }
.task { padding: 16px 0; border-bottom: 1px solid var(--divider); }
.task:last-child { border-bottom: 0; }
h4 { margin: 0 0 8px; }
.task p { margin: 0 0 8px; color: var(--muted); }
.inline { display: flex; flex-wrap: wrap; align-items: flex-end; gap: 12px; margin: 0; padding: 0; border: 0; }
.inline label { flex: 1 1 220px; }
.inline button { flex: 0 0 auto; }
.pick { max-width: 360px; margin-bottom: 12px; }
.inline + .inline { margin-top: 12px; }
@media (prefers-reduced-motion: reduce) {
  dialog[open], .group { animation: appear 220ms ease; }
}
@media (max-width: 650px) {
  li { grid-template-columns: 1fr; gap: 8px; }
}
</style>
