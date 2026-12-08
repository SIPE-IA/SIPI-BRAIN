<script setup lang="ts">
import { ref } from 'vue'
import { ApiClient, ApiError, errorMessage } from '../api'

const props = defineProps<{ api: ApiClient }>()
const name = ref('')
const secret = ref<HTMLInputElement>()
const busy = ref(false)
const error = ref('')
const confirmed = ref(false)

function clearValue() {
  if (secret.value) secret.value.value = ''
}

async function create() {
  if (!secret.value) return
  const value = secret.value.value
  clearValue()
  if (busy.value) return

  busy.value = true
  error.value = ''
  confirmed.value = false
  try {
    const result = await props.api.createSecret(name.value, value)
    if (result.state !== 'created') throw new ApiError('creation_indeterminate', 503)
    confirmed.value = true
  } catch (cause) {
    if (!(cause instanceof ApiError) || ['network_error', 'invalid_response', 'request_failed'].includes(cause.code)) {
      error.value = 'Creation could not be confirmed. Do not retry this name.'
    } else if (cause.code === 'storage_busy') {
      error.value = 'Storage is busy. No creation was confirmed.'
    } else {
      error.value = errorMessage(cause)
    }
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <section aria-labelledby="secret-create-heading">
    <h2 id="secret-create-heading">Create local secret</h2>
    <p>Use fictitious values in this pilot. Values are not shown after submission.</p>
    <form name="secret-create" autocomplete="off" :aria-busy="busy" @submit.prevent="create" @invalid.capture="clearValue">
      <label>Name<input v-model="name" name="name" required maxlength="128" :disabled="busy" /></label>
      <label>Value<input ref="secret" type="password" name="value" autocomplete="new-password" required :disabled="busy" /></label>
      <button type="submit" :disabled="busy">Create</button>
    </form>
    <p v-if="error" role="alert" class="error">{{ error }}</p>
    <p v-if="confirmed" role="status">Secret created locally.</p>
  </section>
</template>
