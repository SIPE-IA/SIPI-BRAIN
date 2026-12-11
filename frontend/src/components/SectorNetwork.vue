<script setup lang="ts">
import { computed } from 'vue'
import type { SectorOverview, SectorRecord } from '../types'

const props = defineProps<{ groups: SectorOverview['groups'] }>()
const emit = defineEmits<{ open: [record: SectorRecord] }>()

const WIDTH = 1000
const CELL_HEIGHT = 400
const palette = ['#2b50c8', '#0f766e', '#9d3c72', '#7a5c00', '#5b3fb5', '#a23b2a']

const companies = computed(() => [...new Set(props.groups.flatMap(g => g.records.map(r => r.company_id)))].sort())
const color = (company: string) => palette[companies.value.indexOf(company) % palette.length]

// One cluster per sector, two per row; records sit evenly on an ellipse around their sector.
const clusters = computed(() => props.groups.map((group, index) => {
  const alone = index === props.groups.length - 1 && index % 2 === 0
  const x = alone ? WIDTH / 2 : WIDTH / 4 + (index % 2) * (WIDTH / 2)
  const y = CELL_HEIGHT / 2 + Math.floor(index / 2) * CELL_HEIGHT
  const nodes = group.records.map((record, i) => {
    const angle = (2 * Math.PI * i) / group.records.length - (group.records.length === 2 ? 0 : Math.PI / 2)
    return { record, x: x + 135 * Math.cos(angle), y: y + 130 * Math.sin(angle) }
  })
  return { key: group.sector?.id ?? 'none', name: group.sector?.name ?? 'Unclassified', unclassified: !group.sector, count: group.count, x, y, nodes }
}))
const height = computed(() => Math.ceil(props.groups.length / 2) * CELL_HEIGHT)
const short = (title: string) => title.length > 26 ? `${title.slice(0, 25)}…` : title
</script>

<template>
  <div class="network">
    <ul class="legend" aria-label="Companies">
      <li v-for="company in companies" :key="company"><span :style="{ background: color(company) }"></span>{{ company }}</li>
    </ul>
    <div class="scroll">
      <svg :viewBox="`0 0 ${WIDTH} ${height}`" role="group" aria-label="Records connected to their sector">
        <g v-for="cluster in clusters" :key="cluster.key" :class="{ unclassified: cluster.unclassified }">
          <line v-for="node in cluster.nodes" :key="node.record.record_id" :x1="cluster.x" :y1="cluster.y" :x2="node.x" :y2="node.y" />
          <circle class="hub" :cx="cluster.x" :cy="cluster.y" r="52" />
          <text class="hub-name" :x="cluster.x" :y="cluster.y - 2">{{ cluster.name }}</text>
          <text class="hub-count" :x="cluster.x" :y="cluster.y + 18">{{ cluster.count }}</text>
          <g
            v-for="node in cluster.nodes" :key="node.record.record_id" class="record-node" role="button" tabindex="0"
            :aria-label="`${node.record.title}, ${node.record.company_id}`"
            @click="emit('open', node.record)" @keydown.enter="emit('open', node.record)" @keydown.space.prevent="emit('open', node.record)"
          >
            <title>{{ node.record.title }}</title>
            <circle :cx="node.x" :cy="node.y" r="14" :fill="color(node.record.company_id)" />
            <!-- shortcut: labels collide past 12 records per sector, so only the tooltip stays; add zoom when sectors grow. -->
            <text v-if="cluster.nodes.length <= 12" :x="node.x" :y="node.y + 32">{{ short(node.record.title) }}</text>
          </g>
        </g>
      </svg>
    </div>
  </div>
</template>

<style scoped>
.legend { display: flex; flex-wrap: wrap; gap: 16px; list-style: none; margin: 0 0 8px; padding: 0; color: var(--muted); font-size: 14px; }
.legend li { display: flex; align-items: center; gap: 6px; }
.legend span { width: 12px; height: 12px; border-radius: 50%; }
.scroll { overflow-x: auto; border: 1px solid var(--divider); border-radius: var(--control-radius); background: #f8f9fc; }
svg { display: block; width: 100%; min-width: 700px; }
line { stroke: #a9b6d3; stroke-width: 2; }
.hub { fill: var(--layer-global); }
.unclassified .hub { fill: #c47a00; }
.unclassified line { stroke-dasharray: 6 5; }
text { text-anchor: middle; font-size: 14px; fill: var(--ink); }
.hub-name, .hub-count { fill: #fff; font-weight: 600; }
.hub-count { font-weight: 400; }
.record-node { cursor: pointer; }
.record-node circle { stroke: #fff; stroke-width: 3; }
.record-node:hover circle, .record-node:focus-visible circle { stroke: var(--ink); }
.record-node:focus-visible { outline: none; }
.record-node:hover text, .record-node:focus-visible text { font-weight: 600; text-decoration: underline; }
</style>
