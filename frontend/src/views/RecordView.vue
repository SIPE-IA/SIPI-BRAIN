<script setup lang="ts">
import type { RecordDetail } from '../types'

defineProps<{ record: RecordDetail }>()
const emit = defineEmits<{ open: [id: string] }>()
</script>

<template>
  <section aria-labelledby="detail-heading">
    <h3 id="detail-heading">{{ record.title }}</h3>
    <p v-if="record.state === 'conflicted'" class="warning"><strong>Pending conflict. No final winner.</strong> The following revision is an antecedent, not current final knowledge.</p>
    <dl class="metadata">
      <dt>Record / kind</dt><dd>{{ record.id }} / {{ record.kind }}</dd>
      <dt>Project / client</dt><dd>{{ record.project_id ?? 'No project' }} / {{ record.client_id ?? 'No external client' }}</dd>
      <dt>Author / date</dt><dd>{{ record.revision.author_id }} / {{ record.revision.created_at }}</dd>
      <dt>Revision / generation</dt><dd>{{ record.head_revision_id }} / {{ record.generation }}</dd>
      <dt>Knowledge category</dt><dd>{{ record.revision.epistemic_kind }}</dd>
    </dl>
    <pre>{{ record.revision.body_markdown }}</pre>
    <h4>Original source references</h4>
    <p v-if="record.sources.length === 0">No source references. Verify before reuse.</p>
    <article v-for="source in record.sources" :key="source.id" class="source">
      <strong>{{ source.id }}</strong><small>{{ source.origin_kind }} · {{ source.origin_ref }} · contributor {{ source.contributor_id }} · {{ source.received_at }}</small>
      <small>Project {{ source.project_id ?? 'not specified' }} · integrity hash {{ source.content_hash }}</small>
      <pre>{{ source.body }}</pre>
    </article>
    <small>Hashes detect content changes; they do not establish the truth or authority of a source.</small>
    <h4>Related knowledge in this wiki</h4>
    <p v-if="record.links.length === 0">No links.</p>
    <ul><li v-for="link in record.links" :key="`${link.target_record_id}:${link.relation}`"><button @click="emit('open', link.target_record_id)">{{ link.target_record_id }}</button> · {{ link.relation }}</li></ul>
    <slot />
  </section>
</template>
