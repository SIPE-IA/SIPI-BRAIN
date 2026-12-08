import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, test, vi } from 'vitest'
import App from '../App.vue'
import { ApiClient } from '../api'
import type { NexusDetectionState, User } from '../types'
import NexusDetectionView from '../views/NexusDetectionView.vue'
import { jsonResponse } from './setup'

const adminUser: User = { id: 'admin', username: 'admin', role: 'admin' }
const programmerUser: User = { id: 'one', username: 'dev-one', role: 'programmer' }

const populatedState: NexusDetectionState = {
  configured: true,
  nexus_root_path: 'C:\\synthetic\\sipe-sipi-nexus',
  nexus_data_dir: null,
  last_detected_at: '2026-12-08T12:40:00Z',
  last_status: 'ok',
  last_error_message: null,
  summary: {
    added: 3,
    updated: 0,
    revoked_or_absent: 0,
    total: 3,
  },
  agents: [
    {
      agent_id: 'agent-a2a',
      wiki_id: 'agent-a2a',
      name: 'Agente Local A2A',
      connection_type: 'a2a',
      port: 8123,
      nexus_status: 'active',
      read_only: false,
      last_detected_at: '2026-12-08T12:40:00Z',
    },
    {
      agent_id: 'cli-dev',
      wiki_id: 'cli-dev',
      name: 'CLI Programador',
      connection_type: 'cli',
      port: null,
      nexus_status: 'active',
      read_only: false,
      last_detected_at: '2026-12-08T12:40:00Z',
    },
    {
      agent_id: 'foundry-cloud',
      wiki_id: 'foundry-cloud',
      name: 'Agente Foundry',
      connection_type: 'foundry',
      port: null,
      nexus_status: 'unavailable',
      read_only: false,
      last_detected_at: '2026-12-08T12:40:00Z',
    },
  ],
}

const fetchMock = vi.fn<typeof fetch>()

beforeEach(() => {
  fetchMock.mockReset()
  vi.stubGlobal('fetch', fetchMock)
})

test('App replaces Manage assignments with Detectar en SIPI Nexus', async () => {
  fetchMock.mockImplementation(async (input) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: adminUser, csrf_token: 'adm-tok' })
    if (url === '/api/wikis') return jsonResponse({ items: [] })
    if (url === '/api/nexus-detection') return jsonResponse(populatedState)
    if (url.startsWith('/api/memory-map')) {
      return jsonResponse({
        agents: [],
        layer_rules: [],
        global_summary: { approved_count: 0, can_review_candidates: false },
        nexus_boundary: { mediation_mode: 'manual_pilot_approval', live_integration_enabled: false },
        nexus_sync_warning: null,
        has_inactive_agents: false,
      })
    }
    return jsonResponse({ items: [] })
  })

  const wrapper = mount(App)
  await flushPromises()

  expect(wrapper.text()).not.toContain('Manage assignments')
  const detectNav = wrapper.findAll('nav button').find((b) => b.text() === 'Detectar en SIPI Nexus')
  expect(detectNav?.exists()).toBe(true)

  await detectNav!.trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('Configuración local de SIPI Nexus')
  expect(wrapper.text()).toContain('Agente local (a2a)')
  expect(wrapper.text()).toContain('CLI de usuario (cli)')
  expect(wrapper.text()).toContain('Foundry (foundry)')
  wrapper.unmount()
})

test('admin configures SIPI Nexus, views all three connection types in Spanish, handles zero agents and error diagnosis', async () => {
  const zeroState: NexusDetectionState = {
    configured: true,
    nexus_root_path: 'C:\\synthetic\\empty-nexus',
    nexus_data_dir: null,
    last_detected_at: '2026-12-08T12:35:00Z',
    last_status: 'ok',
    last_error_message: null,
    summary: { added: 0, updated: 0, revoked_or_absent: 0, total: 0 },
    agents: [],
  }

  let current = zeroState
  fetchMock.mockImplementation(async (input, init) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: adminUser, csrf_token: 'adm-tok' })
    if (url === '/api/nexus-detection') return jsonResponse(current)
    if (url === '/api/admin/nexus-detection/config' && init?.method === 'POST') {
      const body = JSON.parse(String(init.body))
      if (body.nexus_root_path === '\\\\bad\\unc') {
        return jsonResponse({ code: 'invalid_input', message: 'Invalid input.' }, 400)
      }
      current = populatedState
      return jsonResponse(populatedState)
    }
    if (url === '/api/admin/nexus-detection/detect' && init?.method === 'POST') {
      return jsonResponse(populatedState)
    }
    return jsonResponse({})
  })

  const api = new ApiClient()
  await api.session()
  const wrapper = mount(NexusDetectionView, { props: { api, user: adminUser } })
  await flushPromises()

  // Explicit 0-agents state
  expect(wrapper.text()).toContain('No hay agentes registrados en SIPI Nexus en este momento.')

  // Invalid path shows clear error alert
  await wrapper.get('input[name="nexus-root-path"]').setValue('\\\\bad\\unc')
  await wrapper.get('form[name="nexus-detection-config"]').trigger('submit')
  await flushPromises()
  expect(wrapper.find('[role="alert"]').exists()).toBe(true)

  // Valid path saves and renders all 3 connection types + ports + statuses
  await wrapper.get('input[name="nexus-root-path"]').setValue('C:\\synthetic\\sipe-sipi-nexus')
  await wrapper.get('form[name="nexus-detection-config"]').trigger('submit')
  await flushPromises()

  expect(wrapper.text()).toContain('Agente local (a2a)')
  expect(wrapper.text()).toContain('Puerto 8123')
  expect(wrapper.text()).toContain('CLI de usuario (cli)')
  expect(wrapper.text()).toContain('Sin puerto configurado')
  expect(wrapper.text()).toContain('Foundry (foundry)')
  expect(wrapper.text()).toContain('Conexión no disponible')
  expect(wrapper.emitted('detected')).toHaveLength(1)
  wrapper.unmount()
})

test('programmer sees read-only Nexus detection status without configuration form or internal paths', async () => {
  const programmerState: NexusDetectionState = {
    ...populatedState,
    nexus_root_path: null,
    nexus_data_dir: null,
  }

  fetchMock.mockImplementation(async (input) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: programmerUser, csrf_token: 'dev-tok' })
    if (url === '/api/nexus-detection') return jsonResponse(programmerState)
    return jsonResponse({})
  })

  const api = new ApiClient()
  await api.session()
  const wrapper = mount(NexusDetectionView, { props: { api, user: programmerUser } })
  await flushPromises()

  expect(wrapper.find('form[name="nexus-detection-config"]').exists()).toBe(false)
  expect(wrapper.text()).toContain('Vista de solo lectura')
  expect(wrapper.text()).toContain('Agente local (a2a)')
  expect(wrapper.text()).not.toContain('C:\\synthetic\\sipe-sipi-nexus')
  wrapper.unmount()
})
