<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { linkSummary, type SectorLink, type SectorOverview, type SectorRecord } from '../types'

const props = defineProps<{ groups: SectorOverview['groups']; links: SectorLink[] }>()
const emit = defineEmits<{ open: [record: SectorRecord] }>()

const WIDTH = 1000
const TITLE_HEIGHT = 44
const SECTION_HEIGHT = 330
const palette = ['#2b50c8', '#0f766e', '#9d3c72', '#7a5c00', '#5b3fb5', '#a23b2a']

const companies = computed(() => [...new Set(props.groups.flatMap(g => g.records.map(r => r.company_id)))].sort())
const color = (company: string) => palette[companies.value.indexOf(company) % palette.length]
const key = (wiki: string, record: string) => `${wiki}/${record}`

// Sectors stacked top to bottom; inside each, one section per company, two per row.
const layout = computed(() => {
  let top = 0
  let seed = 0
  const sectors = props.groups.map(group => {
    const names = [...new Set(group.records.map(r => r.company_id))].sort()
    const start = top
    const sections = names.map((company, index) => {
      const width = names.length === 1 ? WIDTH - 24 : WIDTH / 2 - 18
      const x = 12 + (index % 2) * (WIDTH / 2 - 6)
      const y = start + TITLE_HEIGHT + Math.floor(index / 2) * SECTION_HEIGHT
      const cx = x + width / 2
      const cy = y + SECTION_HEIGHT / 2
      const records = group.records.filter(r => r.company_id === company)
      const nodes = records.map((record, i) => {
        const angle = (2 * Math.PI * i) / records.length - (records.length === 2 ? 0 : Math.PI / 2)
        const x = cx + 135 * Math.cos(angle)
        const y = cy + 100 * Math.sin(angle)
        // fromX/fromY: where the node starts its entrance, towards the company hub.
        return { record, x, y, seed: seed++, order: Math.min(i, 6), fromX: (cx - x) * 0.7, fromY: (cy - y) * 0.7 }
      })
      return { company, x, y, width, cx, cy, nodes }
    })
    const height = TITLE_HEIGHT + Math.ceil(names.length / 2) * SECTION_HEIGHT + 8
    top += height + 12
    return { key: group.sector?.id ?? 'none', name: group.sector?.name ?? 'Unclassified', unclassified: !group.sector, count: group.count, y: start, height, sections }
  })
  return { sectors, height: Math.max(top - 12, 0) }
})

// Nodes float a few pixels and their lines follow. Time stops while one is
// hovered or focused, so the target stays still.
// shortcut: every frame re-renders the whole SVG; stop the drift if a screen ever shows hundreds of records.
const active = ref<string | null>(null)
const clock = ref(0)
let frame = 0
let last: number | null = null
function tick(now: number) {
  if (last !== null && !active.value) clock.value += now - last
  last = now
  frame = requestAnimationFrame(tick)
}
onMounted(() => {
  if (window.matchMedia && !window.matchMedia('(prefers-reduced-motion: reduce)').matches) frame = requestAnimationFrame(tick)
})
onBeforeUnmount(() => { if (frame) cancelAnimationFrame(frame) })

const drift = (seed: number, period: number) => 7 * (Math.sin(clock.value / period + seed * 1.7) - Math.sin(seed * 1.7))
const live = computed(() => ({
  ...layout.value,
  sectors: layout.value.sectors.map(sector => ({
    ...sector,
    sections: sector.sections.map(section => ({
      ...section,
      nodes: section.nodes.map(node => ({ ...node, x: node.x + drift(node.seed, 1100), y: node.y + drift(node.seed + 3, 1400) })),
    })),
  })),
}))

const positions = computed(() => new Map(live.value.sectors.flatMap(s => s.sections.flatMap(c =>
  c.nodes.map(n => [key(n.record.wiki_id, n.record.record_id), n] as const)))))

// Bowed so a line between opposite nodes does not run through the company hub.
const curves = computed(() => props.links.flatMap(link => {
  const a = positions.value.get(key(link.wiki_id, link.a))
  const b = positions.value.get(key(link.wiki_id, link.b))
  if (!a || !b) return []
  const length = Math.hypot(b.x - a.x, b.y - a.y) || 1
  const bend = 70
  const mx = (a.x + b.x) / 2 - ((b.y - a.y) / length) * bend
  const my = (a.y + b.y) / 2 + ((b.x - a.x) / length) * bend
  const ends = [key(link.wiki_id, link.a), key(link.wiki_id, link.b)]
  return [{ id: `${link.a}-${link.b}`, link, ends, d: `M ${a.x} ${a.y} Q ${mx} ${my} ${b.x} ${b.y}`, title: `${a.record.title} and ${b.record.title}` }]
}))

const chosenId = ref<string | null>(null)
const chosen = computed(() => curves.value.find(c => c.id === chosenId.value))

// The hovered record and the ones it is linked to.
const lit = computed(() => new Set(curves.value.filter(c => active.value && c.ends.includes(active.value)).flatMap(c => c.ends)))

const short = (title: string) => title.length > 26 ? `${title.slice(0, 25)}…` : title
</script>

<template>
  <div class="network">
    <ul class="legend" aria-label="Legend">
      <li><span class="key member"></span>Belongs to the company in this sector</li>
      <li><span class="key similar"></span>Confirmed connection</li>
      <li><span class="key maybe"></span>Similar content, not confirmed</li>
    </ul>
    <p v-if="curves.length" class="why" role="status">
      <template v-if="chosen"><strong>{{ chosen.title }}.</strong> {{ linkSummary(chosen.link) }}</template>
      <template v-else>Choose a line to see why two records are connected.</template>
    </p>
    <div class="scroll">
      <svg :viewBox="`0 0 ${WIDTH} ${live.height}`" role="group" aria-label="Records by sector and company">
        <g v-for="(sector, s) in live.sectors" :key="sector.key" :class="{ unclassified: sector.unclassified }" :style="{ '--delay': `${s * 90}ms` }">
          <rect class="sector-box" x="1" :y="sector.y + 1" :width="WIDTH - 2" :height="sector.height - 2" rx="10" />
          <text class="sector-name" x="16" :y="sector.y + 28">{{ sector.name }} ({{ sector.count }})</text>
          <g v-for="section in sector.sections" :key="section.company">
            <rect class="section-box" :x="section.x" :y="section.y" :width="section.width" :height="SECTION_HEIGHT - 8" rx="8" />
            <line v-for="node in section.nodes" :key="node.record.record_id" class="member-link" pathLength="1" :x1="section.cx" :y1="section.cy" :x2="node.x" :y2="node.y" />
            <circle class="halo" :cx="section.cx" :cy="section.cy" r="44" :stroke="color(section.company)" />
            <circle :cx="section.cx" :cy="section.cy" r="44" :fill="color(section.company)" />
            <text class="company-section" :x="section.cx" :y="section.cy + 5">{{ section.company }}</text>
          </g>
        </g>
        <g
          v-for="curve in curves" :key="curve.id" class="connection" role="button" tabindex="0"
          :class="{ unconfirmed: !curve.link.confirmed, chosen: curve.id === chosenId, lit: active && curve.ends.includes(active) }"
          :aria-label="`Connection between ${curve.title}`"
          @click="chosenId = curve.id" @keydown.enter="chosenId = curve.id" @keydown.space.prevent="chosenId = curve.id"
        >
          <path class="similar-link" :pathLength="curve.link.confirmed ? 1 : undefined" :d="curve.d"><title>{{ curve.title }}. {{ linkSummary(curve.link) }}</title></path>
          <path v-if="curve.link.confirmed" class="similar-flow" :d="curve.d" aria-hidden="true" />
          <path class="hit" :d="curve.d" />
        </g>
        <template v-for="(sector, s) in live.sectors" :key="sector.key">
          <template v-for="section in sector.sections" :key="section.company">
            <g
              v-for="node in section.nodes" :key="node.record.record_id" class="record-node" role="button" tabindex="0"
              :class="{ lit: lit.has(key(node.record.wiki_id, node.record.record_id)) }"
              :style="{ '--delay': `${s * 90 + 150 + node.order * 60}ms`, '--from-x': `${node.fromX}px`, '--from-y': `${node.fromY}px` }"
              :aria-label="`${node.record.title}, ${node.record.company_id}`"
              @click="emit('open', node.record)" @keydown.enter="emit('open', node.record)" @keydown.space.prevent="emit('open', node.record)"
              @mouseenter="active = key(node.record.wiki_id, node.record.record_id)" @mouseleave="active = null"
              @focus="active = key(node.record.wiki_id, node.record.record_id)" @blur="active = null"
            >
              <title>{{ node.record.title }}</title>
              <circle :cx="node.x" :cy="node.y" r="14" :fill="color(node.record.company_id)" />
              <!-- shortcut: labels collide past 12 records per section, so only the tooltip stays; add zoom when companies grow. -->
              <text v-if="section.nodes.length <= 12" :x="node.x" :y="node.y + 32">{{ short(node.record.title) }}</text>
            </g>
          </template>
        </template>
      </svg>
    </div>
  </div>
</template>

<style scoped>
.network { --ease-out: cubic-bezier(0.23, 1, 0.32, 1); }
.legend { display: flex; flex-wrap: wrap; gap: 20px; list-style: none; margin: 0 0 8px; padding: 0; color: var(--muted); font-size: 14px; }
.legend li { display: flex; align-items: center; gap: 8px; }
.key { width: 28px; border-top: 2px solid #a9b6d3; }
.key.similar { border-top: 4px solid #d9480f; }
.key.maybe { border-top: 3px dashed #d9480f; }
.why { margin: 0 0 8px; font-size: 14px; }
.connection { cursor: pointer; }
.hit { fill: none; stroke: transparent; stroke-width: 18; pointer-events: stroke; }
.unconfirmed .similar-link { stroke-width: 3; opacity: 0.6; stroke-dasharray: 8 8; animation: appear 300ms ease 600ms both; }
.connection:focus-visible { outline: none; }
.connection.chosen .similar-link, .connection:focus-visible .similar-link { stroke-width: 7; opacity: 1; }
.scroll { overflow-x: auto; }
svg { display: block; width: 100%; min-width: 700px; }
.sector-box { fill: #f8f9fc; stroke: var(--layer-global); stroke-width: 1.5; }
.section-box { fill: var(--surface); stroke: var(--divider); }
.unclassified .sector-box { stroke: #c47a00; stroke-dasharray: 6 5; animation: march 1.6s linear infinite; }
.member-link { stroke: #a9b6d3; stroke-width: 2; stroke-dasharray: 1; animation: draw 450ms var(--ease-out) var(--delay) both; }
.halo { fill: none; stroke-width: 3; pointer-events: none; transform-box: fill-box; transform-origin: center; animation: pulse 3s var(--ease-out) infinite; }
.similar-link { fill: none; stroke: #d9480f; stroke-width: 4; stroke-linecap: round; opacity: 0.85; stroke-dasharray: 1; animation: draw 600ms var(--ease-out) 600ms both; transition: stroke-width 160ms ease; }
.similar-flow { fill: none; stroke: #fff; stroke-width: 3; stroke-linecap: round; stroke-dasharray: 1 17; pointer-events: none; animation: flow 900ms linear infinite, appear 300ms ease 1.2s both; }
.lit .similar-link { stroke-width: 7; opacity: 1; }
text { text-anchor: middle; font-size: 14px; fill: var(--ink); }
.sector-name { text-anchor: start; font-size: 17px; font-weight: 600; }
.company-section { fill: #fff; font-weight: 600; }
.record-node { cursor: pointer; transform-box: fill-box; transform-origin: center; animation: arrive 450ms var(--ease-out) var(--delay) both; }
.record-node circle { stroke: #fff; stroke-width: 3; transform-box: fill-box; transform-origin: center; transition: transform 160ms var(--ease-out), stroke 160ms ease; }
.record-node.lit circle { stroke: #d9480f; transform: scale(1.25); }
.record-node:focus-visible circle { stroke: var(--ink); transform: scale(1.35); }
@media (hover: hover) and (pointer: fine) {
  .record-node:hover circle { stroke: var(--ink); transform: scale(1.35); }
}
.record-node:focus-visible { outline: none; }
.record-node text { paint-order: stroke; stroke: #fff; stroke-width: 4; }
.record-node:hover text, .record-node:focus-visible text { font-weight: 600; text-decoration: underline; }
@keyframes arrive { from { opacity: 0; transform: translate(var(--from-x), var(--from-y)) scale(0.9); } }
@keyframes draw { from { stroke-dashoffset: 1; opacity: 0; } }
@keyframes flow { to { stroke-dashoffset: -18; } }
@keyframes march { to { stroke-dashoffset: -11; } }
@keyframes appear { from { opacity: 0; } }
@keyframes pulse { 0% { opacity: 0.5; transform: scale(1); } 70%, 100% { opacity: 0; transform: scale(1.4); } }
@media (prefers-reduced-motion: reduce) {
  .record-node, .member-link, .similar-link, .unconfirmed .similar-link { animation: appear 300ms ease both; }
  .unclassified .sector-box { animation: none; }
  .halo, .similar-flow { display: none; }
  .record-node circle, .similar-link { transition: none; }
}
</style>
