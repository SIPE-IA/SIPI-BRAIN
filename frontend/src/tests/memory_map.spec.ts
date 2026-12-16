import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, test, vi } from 'vitest'
import { ApiClient } from '../api'
import type { MemoryMapSnapshot, User } from '../types'
import MemoryMapView from '../views/MemoryMapView.vue'
import { jsonResponse } from './setup'

const programmer: User = { id: 'one', username: 'dev-one', role: 'programmer' }

const baseRules: MemoryMapSnapshot['layer_rules'] = [
  {
    layer_key: 'llmwiki_company',
    title: 'LLMWiki por empresa',
    criteria_summary: 'Lógica privada y conocimiento de trabajo de cada empresa.',
    examples_text: 'RFDs y reglas de negocio por cliente.',
    updated_by: null,
    updated_at: '2026-12-08T00:00:00Z',
  },
  {
    layer_key: 'depthwiki_private',
    title: 'DepthWiki privado',
    criteria_summary: 'Lógica operativa propia de cada agente.',
    examples_text: 'Flujos de trabajo internos del agente.',
    updated_by: null,
    updated_at: '2026-12-08T00:00:00Z',
  },
  {
    layer_key: 'depthwiki_global',
    title: 'DepthWiki global',
    criteria_summary: 'Patrones aprobados y generalizados reciclables en todo el flujo agéntico.',
    examples_text: 'Buenas prácticas anonimizadas.',
    updated_by: null,
    updated_at: '2026-12-08T00:00:00Z',
  },
]

const fetchMock = vi.fn<typeof fetch>()

beforeEach(() => {
  fetchMock.mockReset()
  vi.stubGlobal('fetch', fetchMock)
})

test('renders N agent columns as clean boxes in Spanish with port states, global bar, and Nexus caption', async () => {
  const snapshot: MemoryMapSnapshot = {
    agents: [
      {
        wiki_id: 'w-a',
        agent_id: 'agent-a',
        agent_name: 'Agente A',
        port: 8101,
        companies: [
          { company_id: 'empresa-a', display_name: 'Empresa A', can_write: true },
          { company_id: 'empresa-b', display_name: 'Empresa B', can_write: false },
        ],
      },
      {
        wiki_id: 'w-b',
        agent_id: 'agent-b',
        agent_name: 'Agente B',
        port: null,
        companies: [],
      },
      {
        wiki_id: 'w-c',
        agent_id: 'agent-c',
        agent_name: 'Agente C',
        port: 8103,
        companies: [{ company_id: 'empresa-c', display_name: 'Empresa C', can_write: true }],
      },
      {
        wiki_id: 'w-d',
        agent_id: 'agent-d',
        agent_name: 'Agente D',
        port: 8104,
        companies: [],
      },
    ],
    layer_rules: baseRules,
    global_summary: { approved_count: 2, can_review_candidates: false },
    nexus_boundary: { mediation_mode: 'manual_pilot_approval', live_integration_enabled: false },
  }

  fetchMock.mockImplementation(async (input) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: programmer, csrf_token: 'tok' })
    if (url === '/api/memory-map') return jsonResponse(snapshot)
    return jsonResponse({ items: [] })
  })

  const api = new ApiClient()
  await api.session()
  const wrapper = mount(MemoryMapView, { props: { api, user: programmer } })
  await flushPromises()

  expect(wrapper.findAll('.agent-column')).toHaveLength(4)
  expect(wrapper.text()).toContain('Mapa de capas de memoria')
  expect(wrapper.text()).toContain('Agente A')
  expect(wrapper.text()).toContain('Puerto 8101')
  expect(wrapper.text()).toContain('Sin puerto configurado')
  expect(wrapper.text()).toContain('LLMWiki')
  expect(wrapper.text()).toContain('2 empresas autorizadas')
  expect(wrapper.text()).toContain('DepthWiki privado')
  expect(wrapper.text()).toContain('Experiencias locales')
  expect(wrapper.text()).toContain('DepthWiki global')
  expect(wrapper.text()).toContain('Patrones aprobados y generalizados; sin datos privados · 2 aprobados')
  expect(wrapper.text()).toContain('SIPI Nexus controla el registro y la aprobación')
  expect(wrapper.find('script').exists()).toBe(false)
  wrapper.unmount()
})

test('shows explicit empty state when user has no assigned agents while keeping global box accessible', async () => {
  const emptySnapshot: MemoryMapSnapshot = {
    agents: [],
    layer_rules: baseRules,
    global_summary: { approved_count: 0, can_review_candidates: false },
    nexus_boundary: { mediation_mode: 'manual_pilot_approval', live_integration_enabled: false },
  }

  fetchMock.mockImplementation(async (input) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: programmer, csrf_token: 'tok' })
    if (url === '/api/memory-map') return jsonResponse(emptySnapshot)
    return jsonResponse({ items: [] })
  })

  const api = new ApiClient()
  await api.session()
  const wrapper = mount(MemoryMapView, { props: { api, user: programmer } })
  await flushPromises()

  expect(wrapper.text()).toContain('No tienes agentes disponibles en este momento.')
  expect(wrapper.find('.box-global').exists()).toBe(true)
  wrapper.unmount()
})

test('renders all three SIPI Nexus connection types, Foundry unavailable badge, sync warning, and inactive toggle', async () => {
  const activeOnlySnapshot: MemoryMapSnapshot = {
    agents: [
      {
        wiki_id: 'a2a-1',
        agent_id: 'a2a-1',
        agent_name: 'SIPI Local',
        port: 8120,
        connection_type: 'a2a',
        nexus_status: 'active',
        read_only: false,
        companies: [],
      },
      {
        wiki_id: 'cli-1',
        agent_id: 'cli-1',
        agent_name: 'SIPI CLI',
        port: null,
        connection_type: 'cli',
        nexus_status: 'active',
        read_only: false,
        companies: [],
      },
      {
        wiki_id: 'foundry-1',
        agent_id: 'foundry-1',
        agent_name: 'SIPI Foundry',
        port: null,
        connection_type: 'foundry',
        nexus_status: 'unavailable',
        read_only: false,
        companies: [],
      },
    ],
    layer_rules: baseRules,
    global_summary: { approved_count: 1, can_review_candidates: false },
    nexus_boundary: { mediation_mode: 'manual_pilot_approval', live_integration_enabled: false },
    nexus_sync_warning: 'No se pudo leer el registro de agentes de SIPI Nexus en modo solo lectura.',
    has_inactive_agents: true,
  }

  const withInactiveSnapshot: MemoryMapSnapshot = {
    ...activeOnlySnapshot,
    nexus_sync_warning: null,
    agents: [
      ...activeOnlySnapshot.agents,
      {
        wiki_id: 'cli-revoked',
        agent_id: 'cli-revoked',
        agent_name: 'CLI Revocado',
        port: null,
        connection_type: 'cli',
        nexus_status: 'revoked',
        read_only: true,
        companies: [],
      },
      {
        wiki_id: 'a2a-absent',
        agent_id: 'a2a-absent',
        agent_name: 'Agente Ausente',
        port: 8199,
        connection_type: 'a2a',
        nexus_status: 'absent',
        read_only: true,
        companies: [],
      },
    ],
  }

  fetchMock.mockImplementation(async (input) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: programmer, csrf_token: 'tok' })
    if (url === '/api/memory-map?include_inactive=true') return jsonResponse(withInactiveSnapshot)
    if (url === '/api/memory-map') return jsonResponse(activeOnlySnapshot)
    return jsonResponse({ items: [] })
  })

  const api = new ApiClient()
  await api.session()
  const wrapper = mount(MemoryMapView, { props: { api, user: programmer } })
  await flushPromises()

  expect(wrapper.findAll('.agent-column')).toHaveLength(2)
  expect(wrapper.text()).toContain('Agente local (a2a)')
  expect(wrapper.text()).toContain('Puerto 8120')
  expect(wrapper.get('.tool-memory').text()).toContain('CLI de usuario (cli)')
  expect(wrapper.text()).toContain('Foundry (foundry)')
  expect(wrapper.text()).toContain('Conexión no disponible')
  expect(wrapper.text()).toContain('No se pudo leer el registro de agentes de SIPI Nexus')
  expect(wrapper.text()).not.toContain('CLI Revocado')

  await wrapper.get('input[name="include-inactive"]').setValue(true)
  await flushPromises()

  expect(wrapper.findAll('.agent-column')).toHaveLength(3)
  expect(wrapper.text()).toContain('CLI Revocado')
  expect(wrapper.text()).toContain('Revocado — solo lectura')
  expect(wrapper.text()).toContain('Agente Ausente')
  expect(wrapper.text()).toContain('Ausente — solo lectura')
  wrapper.unmount()
})
