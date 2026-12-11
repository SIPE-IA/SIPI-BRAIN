<script setup lang="ts">
import { computed } from 'vue'
import type { SectorLink, SectorOverview, SectorRecord } from '../types'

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
        return { record, x: cx + 135 * Math.cos(angle), y: cy + 100 * Math.sin(angle) }
      })
      return { company, x, y, width, cx, cy, nodes }
    })
    const height = TITLE_HEIGHT + Math.ceil(names.length / 2) * SECTION_HEIGHT + 8
    top += height + 12
    return { key: group.sector?.id ?? 'none', name: group.sector?.name ?? 'Unclassified', unclassified: !group.sector, count: group.count, y: start, height, sections }
  })
  return { sectors, height: Math.max(top - 12, 0) }
})

const positions = computed(() => new Map(layout.value.sectors.flatMap(s => s.sections.flatMap(c =>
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
  return [{ id: `${link.a}-${link.b}`, d: `M ${a.x} ${a.y} Q ${mx} ${my} ${b.x} ${b.y}`, title: `${a.record.title} and ${b.record.title}` }]
}))

const short = (title: string) => title.length > 26 ? `${title.slice(0, 25)}…` : title
</script>

<template>
  <div class="network">
    <ul class="legend" aria-label="Legend">
      <li><span class="key member"></span>Belongs to the company in this sector</li>
      <li><span class="key similar"></span>Similar content</li>
    </ul>
    <div class="scroll">
      <svg :viewBox="`0 0 ${WIDTH} ${layout.height}`" role="group" aria-label="Records by sector and company">
        <g v-for="sector in layout.sectors" :key="sector.key" :class="{ unclassified: sector.unclassified }">
          <rect class="sector-box" x="1" :y="sector.y + 1" :width="WIDTH - 2" :height="sector.height - 2" rx="10" />
          <text class="sector-name" x="16" :y="sector.y + 28">{{ sector.name }} ({{ sector.count }})</text>
          <g v-for="section in sector.sections" :key="section.company">
            <rect class="section-box" :x="section.x" :y="section.y" :width="section.width" :height="SECTION_HEIGHT - 8" rx="8" />
            <line v-for="node in section.nodes" :key="node.record.record_id" class="member-link" :x1="section.cx" :y1="section.cy" :x2="node.x" :y2="node.y" />
            <circle :cx="section.cx" :cy="section.cy" r="44" :fill="color(section.company)" />
            <text class="company-section" :x="section.cx" :y="section.cy + 5">{{ section.company }}</text>
          </g>
        </g>
        <path v-for="curve in curves" :key="curve.id" class="similar-link" :d="curve.d"><title>Similar: {{ curve.title }}</title></path>
        <template v-for="sector in layout.sectors" :key="sector.key">
          <template v-for="section in sector.sections" :key="section.company">
            <g
              v-for="node in section.nodes" :key="node.record.record_id" class="record-node" role="button" tabindex="0"
              :aria-label="`${node.record.title}, ${node.record.company_id}`"
              @click="emit('open', node.record)" @keydown.enter="emit('open', node.record)" @keydown.space.prevent="emit('open', node.record)"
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
.legend { display: flex; flex-wrap: wrap; gap: 20px; list-style: none; margin: 0 0 8px; padding: 0; color: var(--muted); font-size: 14px; }
.legend li { display: flex; align-items: center; gap: 8px; }
.key { width: 28px; border-top: 2px solid #a9b6d3; }
.key.similar { border-top: 4px solid #d9480f; }
.scroll { overflow-x: auto; }
svg { display: block; width: 100%; min-width: 700px; }
.sector-box { fill: #f8f9fc; stroke: var(--layer-global); stroke-width: 1.5; }
.section-box { fill: var(--surface); stroke: var(--divider); }
.unclassified .sector-box { stroke: #c47a00; stroke-dasharray: 6 5; }
.member-link { stroke: #a9b6d3; stroke-width: 2; }
.similar-link { fill: none; stroke: #d9480f; stroke-width: 4; stroke-linecap: round; opacity: 0.85; }
text { text-anchor: middle; font-size: 14px; fill: var(--ink); }
.sector-name { text-anchor: start; font-size: 17px; font-weight: 600; }
.company-section { fill: #fff; font-weight: 600; }
.record-node { cursor: pointer; }
.record-node circle { stroke: #fff; stroke-width: 3; }
.record-node:hover circle, .record-node:focus-visible circle { stroke: var(--ink); }
.record-node:focus-visible { outline: none; }
.record-node text { paint-order: stroke; stroke: #fff; stroke-width: 4; }
.record-node:hover text, .record-node:focus-visible text { font-weight: 600; text-decoration: underline; }
</style>
