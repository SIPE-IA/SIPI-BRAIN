<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { ApiClient, errorMessage } from '../api'
import type { EpistemicKind, GlobalDecisionKind, GlobalPattern, GlobalPatternCandidate } from '../types'

const props = defineProps<{ api: ApiClient }>()
const patterns = ref<GlobalPattern[]>([])
const candidates = ref<GlobalPatternCandidate[]>([])
const query = ref('')
const busy = ref(false)
const error = ref('')
const notice = ref('')
const candidateError = ref('')

const title = ref('')
const generalizedBody = ref('')
const epistemicKind = ref<EpistemicKind>('verified_fact')
const containsPrivateInfo = ref(true)
const sanitizationNote = ref('')

const decisionForms = reactive<Record<string, { decision: GlobalDecisionKind; confirmed: boolean; reason: string }>>({})

function ensureDecisionForm(id: string) {
  if (!decisionForms[id]) {
    decisionForms[id] = { decision: 'approved', confirmed: false, reason: '' }
  }
  return decisionForms[id]
}

async function loadPatterns() {
  busy.value = true
  error.value = ''
  try {
    patterns.value = (await props.api.globalPatterns(query.value)).items
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

async function submitCandidate() {
  busy.value = true
  error.value = ''
  notice.value = ''
  try {
    await props.api.submitGlobalCandidate({
      title: title.value,
      generalized_body: generalizedBody.value,
      epistemic_kind: epistemicKind.value,
      contains_private_or_company_info: containsPrivateInfo.value,
      sanitization_note: sanitizationNote.value,
    })
    title.value = ''
    generalizedBody.value = ''
    containsPrivateInfo.value = true
    sanitizationNote.value = ''
    notice.value = 'Candidate submitted for global publication review.'
  } catch (cause) {
    error.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

async function loadCandidates() {
  busy.value = true
  candidateError.value = ''
  try {
    candidates.value = (await props.api.globalCandidates()).items
    for (const candidate of candidates.value) {
      ensureDecisionForm(candidate.id)
    }
  } catch (cause) {
    candidates.value = []
    candidateError.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

async function decide(candidateId: string) {
  const form = ensureDecisionForm(candidateId)
  busy.value = true
  candidateError.value = ''
  notice.value = ''
  try {
    const result = await props.api.decideGlobalCandidate(candidateId, {
      decision: form.decision,
      confirmed_no_private_info: form.confirmed,
      reason: form.reason,
    })
    notice.value = result.pattern_id
      ? `Publication recorded (${result.decision}: ${result.pattern_id}).`
      : `Publication decision recorded (${result.decision}).`
    await loadPatterns()
    await loadCandidates()
  } catch (cause) {
    candidateError.value = errorMessage(cause)
  } finally {
    busy.value = false
  }
}

onMounted(loadPatterns)
</script>

<template>
  <section aria-labelledby="global-patterns-heading">
    <h2 id="global-patterns-heading">Global patterns (DepthWiki global)</h2>
    <p>Only generalized patterns approved by a designated publication approver appear here. Consulting global patterns grants no access to company compartments or private agent memory.</p>

    <form name="global-pattern-search" @submit.prevent="loadPatterns">
      <label>Filter approved patterns<input v-model="query" name="q" :disabled="busy" /></label>
      <div class="actions">
        <button type="submit" :disabled="busy">Search</button>
        <button type="button" :disabled="busy" @click="query = ''; loadPatterns()">Clear</button>
      </div>
    </form>

    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <p v-if="notice" role="status">{{ notice }}</p>

    <p v-if="patterns.length === 0" role="status">No approved global patterns available.</p>
    <ul v-else class="record-list">
      <li v-for="pattern in patterns" :key="pattern.id">
        <strong>{{ pattern.title }}</strong>
        <small>{{ pattern.id }} · {{ pattern.epistemic_kind }} · v{{ pattern.version }} · {{ pattern.published_at }}</small>
        <pre>{{ pattern.body_markdown }}</pre>
      </li>
    </ul>
  </section>

  <section aria-labelledby="global-candidate-heading">
    <h3 id="global-candidate-heading">Submit generalized candidate</h3>
    <form name="global-candidate-create" @submit.prevent="submitCandidate">
      <label>Title<input v-model="title" name="title" required :disabled="busy" /></label>
      <label>Generalized body<textarea v-model="generalizedBody" name="generalized_body" rows="4" required :disabled="busy" /></label>
      <label>Epistemic kind
        <select v-model="epistemicKind" name="epistemic_kind" :disabled="busy">
          <option value="verified_fact">verified_fact</option>
          <option value="decision">decision</option>
          <option value="assumption">assumption</option>
        </select>
      </label>
      <label>Sanitization note<input v-model="sanitizationNote" name="sanitization_note" required :disabled="busy" /></label>
      <label class="checkbox">
        <input v-model="containsPrivateInfo" type="checkbox" name="contains_private_or_company_info" :disabled="busy" />
        Contains private or company-specific information (cannot be approved while checked)
      </label>
      <button type="submit" :disabled="busy">Submit candidate</button>
    </form>
  </section>

  <section aria-labelledby="global-approver-heading">
    <h3 id="global-approver-heading">Designated approver review</h3>
    <button type="button" :disabled="busy" @click="loadCandidates">Load pending candidates</button>
    <p v-if="candidateError" role="alert" class="error">{{ candidateError }}</p>
    <div v-for="candidate in candidates" :key="candidate.id" class="candidate">
      <h4>{{ candidate.title }}</h4>
      <small>{{ candidate.id }} · {{ candidate.status }} · private flag: {{ candidate.contains_private_or_company_info }}</small>
      <pre>{{ candidate.generalized_body }}</pre>
      <p>{{ candidate.sanitization_note }}</p>
      <form :name="`candidate-decision-${candidate.id}`" @submit.prevent="decide(candidate.id)">
        <label>Decision
          <select v-model="ensureDecisionForm(candidate.id).decision" name="decision" :disabled="busy">
            <option value="approved">approved</option>
            <option value="rejected">rejected</option>
            <option value="revoked">revoked</option>
          </select>
        </label>
        <label class="checkbox">
          <input v-model="ensureDecisionForm(candidate.id).confirmed" type="checkbox" name="confirmed_no_private_info" :disabled="busy" />
          Confirmed free of private or company-identifying information
        </label>
        <label>Reason<input v-model="ensureDecisionForm(candidate.id).reason" name="reason" required :disabled="busy" /></label>
        <button type="submit" :disabled="busy">Record decision</button>
      </form>
    </div>
  </section>
</template>
