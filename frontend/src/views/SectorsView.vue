<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ApiClient, errorMessage } from '../api'
import type { SectorOverview, SectorRecord, User } from '../types'

const props = defineProps<{ api: ApiClient; user: User }>()
const overview = ref<SectorOverview | null>(null)
const busy = ref(false)
const error = ref('')
const notice = ref('')
const newName = ref('')
const managed = ref('')
const renameTo = ref('')
const mergeInto = ref('')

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
    <h2 id="sectors-heading">Sectors</h2>
    <p>Company records grouped by business sector. You only see records you are allowed to read.</p>
    <button type="button" :disabled="busy" @click="load">Refresh</button>
    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <p v-if="notice" role="status">{{ notice }}</p>

    <template v-if="overview">
      <p v-if="overview.classifier === 'disabled'" role="status">Automatic classification is turned off.</p>
      <p v-if="overview.classifier === 'unavailable'" role="status">The classification model is not answering. Records will be classified later.</p>
      <p v-if="overview.pending" role="status">{{ overview.pending }} records waiting to be classified.</p>
      <p v-if="overview.groups.length === 0">No classified records yet.</p>

      <section v-for="group in overview.groups" :key="group.sector?.id ?? 'none'">
        <h3>{{ group.sector?.name ?? 'Unclassified' }} ({{ group.count }}) <small v-if="group.sector?.is_new">New</small></h3>
        <ul class="record-list">
          <li v-for="record in group.records" :key="record.record_id">
            <strong>{{ record.title }}</strong>
            <small>{{ record.company_id }} · {{ record.source === 'manual' ? 'set by a person' : 'automatic' }}</small>
            <label>Sector
              <select :name="`sector-${record.record_id}`" :value="group.sector?.id ?? ''" :disabled="busy" @change="correct(record, $event)">
                <option value="">Unclassified</option>
                <option v-for="sector in overview.sectors" :key="sector.id" :value="sector.id">{{ sector.name }}</option>
              </select>
            </label>
          </li>
        </ul>
      </section>

      <section v-if="user.role === 'admin'" aria-labelledby="manage-sectors-heading">
        <h3 id="manage-sectors-heading">Manage sectors</h3>
        <form name="sector-create" @submit.prevent="save(async () => { await api.createSector(newName); newName = '' }, 'Sector created.')">
          <label>New sector name<input v-model="newName" name="name" required minlength="3" maxlength="40" :disabled="busy" /></label>
          <button type="submit" :disabled="busy">Create sector</button>
        </form>
        <label>Sector to change
          <select v-model="managed" name="manage-sector" :disabled="busy">
            <option value="">Choose a sector</option>
            <option v-for="sector in overview.sectors" :key="sector.id" :value="sector.id">{{ sector.name }}</option>
          </select>
        </label>
        <form name="sector-rename" @submit.prevent="save(async () => { await api.renameSector(managed, renameTo); renameTo = '' }, 'Sector renamed.')">
          <label>Rename to<input v-model="renameTo" name="rename" required minlength="3" maxlength="40" :disabled="busy" /></label>
          <button type="submit" :disabled="busy || !managed">Rename</button>
        </form>
        <form name="sector-merge" @submit.prevent="save(async () => { await api.mergeSector(managed, mergeInto); managed = ''; mergeInto = '' }, 'Sectors merged.')">
          <label>Merge into
            <select v-model="mergeInto" name="merge-into" required :disabled="busy">
              <option value="">Choose a sector</option>
              <option v-for="sector in overview.sectors.filter(s => s.id !== managed)" :key="sector.id" :value="sector.id">{{ sector.name }}</option>
            </select>
          </label>
          <button type="submit" :disabled="busy || !managed || !mergeInto">Merge</button>
        </form>
      </section>
    </template>
  </section>
</template>
