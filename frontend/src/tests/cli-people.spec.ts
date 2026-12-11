import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, test, vi } from 'vitest'
import { ApiClient } from '../api'
import type { CliPeople, MemoryMapSnapshot, User } from '../types'
import MemoryMapView from '../views/MemoryMapView.vue'
import { jsonResponse } from './setup'

const admin: User = { id: 'admin', username: 'admin', role: 'admin' }

const column = (id: string, name: string, type: 'a2a' | 'cli') => ({
  wiki_id: id, agent_id: id, agent_name: name, port: null, connection_type: type,
  nexus_status: 'active' as const, read_only: false, companies: [],
})

const snapshot: MemoryMapSnapshot = {
  agents: [column('insight', 'SIPI Insight', 'a2a'), column('claude-code', 'Claude Code', 'cli'), column('codex', 'Codex', 'cli')],
  layer_rules: [],
  global_summary: { approved_count: 0, can_review_candidates: false },
  nexus_boundary: { mediation_mode: 'manual_pilot_approval', live_integration_enabled: false },
  nexus_sync_warning: null,
  has_inactive_agents: false,
}

const data = (): CliPeople => ({
  people: [
    {
      user_id: 'u-1', username: 'vanessa', emails: ['vane@example.test'],
      tools: [
        { agent_id: 'claude-code', name: 'Claude Code', status: 'active', last_seen_at: '2026-12-11T10:00:00Z' },
        { agent_id: 'codex', name: 'Codex', status: 'revoked', last_seen_at: '2026-12-10T10:00:00Z' },
      ],
      companies: [{ wiki_id: 'insight', company_id: 'fresenius', records: [{ record_id: 'r-1', title: 'Stock rule', tool: 'claude-code', received_at: '2026-12-11T10:00:00Z' }] }],
    },
    { user_id: 'u-2', username: 'kevin', emails: [], tools: [], companies: [] },
  ],
  unassigned: [{ email: 'new@example.test', tools: ['codex'], last_seen_at: '2026-12-11T10:00:00Z' }],
  users: [{ id: 'u-1', username: 'vanessa' }, { id: 'u-2', username: 'kevin' }],
})

const fetchMock = vi.fn<typeof fetch>()
let people: CliPeople
let saveStatus = 204

beforeEach(() => {
  people = data()
  saveStatus = 204
  fetchMock.mockReset()
  fetchMock.mockImplementation(async (input, init) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: admin, csrf_token: 't' })
    if (url.startsWith('/api/memory-map')) return jsonResponse(snapshot)
    if (url === '/api/cli-people') return jsonResponse(people)
    if (url === '/api/cli-emails' && init?.method === 'PUT')
      return saveStatus === 204 ? new Response(null, { status: 204 }) : jsonResponse({ error: { code: 'internal' } }, saveStatus)
    if (url === '/api/wikis/insight/records/r-1') return jsonResponse({ revision: { body_markdown: 'Synthetic body' } })
    return jsonResponse({}, 404)
  })
  vi.stubGlobal('fetch', fetchMock)
})

async function open() {
  const api = new ApiClient()
  const view = mount(MemoryMapView, { props: { api, user: admin } })
  await flushPromises()
  return view
}

test('separates agents from user CLIs with one block per person', async () => {
  const view = await open()
  expect(view.findAll('.agent-column').map(c => c.get('.box-title').text())).toEqual(['SIPI Insight'])
  expect(view.text()).toContain('Agentes')
  expect(view.text()).toContain('CLIs de usuarios')
  const blocks = view.findAll('.person-block')
  expect(blocks).toHaveLength(2)
  expect(blocks[0].text()).toContain('vanessa')
  expect(blocks[0].text()).toContain('Claude Code')
  expect(blocks[0].text()).toContain('Codex (revocado)')
  expect(blocks[1].text()).toContain('Todavía no hay contexto')

  await view.get('input[name="person-search"]').setValue('kev')
  expect(view.findAll('.person-block')).toHaveLength(1)
  view.unmount()
})

test('says which CLIs SIPI Nexus has when nobody has saved anything yet', async () => {
  people = { people: [], unassigned: [], users: [] }
  const view = await open()
  expect(view.text()).toContain('Registrados en SIPI Nexus: Claude Code, Codex')
  expect(view.text()).not.toContain('Sin persona asignada')
  view.unmount()
})

test('lets an administrator assign a waiting email and keeps the list if saving fails', async () => {
  const view = await open()
  expect(view.text()).toContain('Sin persona asignada')
  await view.get('select[name="assign-new@example.test"]').setValue('u-2')
  await flushPromises()
  const sent = fetchMock.mock.calls.find(([url]) => String(url) === '/api/cli-emails')
  expect(JSON.parse(String(sent?.[1]?.body))).toEqual({ email: 'new@example.test', user_id: 'u-2' })

  saveStatus = 500
  await view.get('select[name="assign-new@example.test"]').setValue('u-1')
  await flushPromises()
  expect(view.find('.cli-people [role="alert"]').exists()).toBe(true)
  expect(view.text()).toContain('new@example.test')
  view.unmount()
})

test('opens a person with their companies, records and tool, and removes an email', async () => {
  const view = await open()
  await view.findAll('.person-block')[0].trigger('click')
  const window = view.get('.person-window')
  expect(window.text()).toContain('fresenius')
  expect(window.text()).toContain('Stock rule')
  expect(window.text()).toContain('Claude Code')
  expect(window.text()).toContain('no está verificada')
  await window.get('.person-record').trigger('click')
  await flushPromises()
  expect(view.get('.person-window').text()).toContain('Synthetic body')

  await view.get('.remove-email').trigger('click')
  await flushPromises()
  const sent = fetchMock.mock.calls.find(([url]) => String(url) === '/api/cli-emails')
  expect(JSON.parse(String(sent?.[1]?.body))).toEqual({ email: 'vane@example.test', user_id: null })
  view.unmount()
})
