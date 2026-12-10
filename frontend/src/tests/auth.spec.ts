import { mount, flushPromises } from '@vue/test-utils'
import { beforeEach, expect, test, vi } from 'vitest'
import App from '../App.vue'
import { ApiClient } from '../api'
import { jsonResponse } from './setup'

const anonymous = { user: null, csrf_token: 'prelogin-token' }
const authenticated = {
  user: { id: 'user-one', username: 'dev-one', role: 'programmer' },
  csrf_token: 'rotated-token',
}
const fetchMock = vi.fn<typeof fetch>()

beforeEach(() => {
  fetchMock.mockReset()
  vi.stubGlobal('fetch', fetchMock)
})

test('loads the prelogin session and CSRF token using same-origin cookies', async () => {
  fetchMock.mockResolvedValue(jsonResponse(anonymous))
  const api = new ApiClient()
  expect(await api.session()).toEqual(anonymous)
  expect(fetchMock).toHaveBeenCalledWith('/api/session', expect.objectContaining({ credentials: 'same-origin' }))
})

test('login and logout send the current token and accept the rotated session state', async () => {
  fetchMock
    .mockResolvedValueOnce(jsonResponse(anonymous))
    .mockResolvedValueOnce(jsonResponse(authenticated))
    .mockResolvedValueOnce(jsonResponse({ user: null, csrf_token: 'logout-token' }))
  const api = new ApiClient()
  await api.session()
  expect(await api.login({ username: 'dev-one', password: 'synthetic-password' })).toEqual(authenticated)
  const loginRequest = fetchMock.mock.calls[1]?.[1]
  expect(loginRequest).toMatchObject({ method: 'POST', credentials: 'same-origin' })
  expect(new Headers(loginRequest?.headers).get('X-CSRF-Token')).toBe('prelogin-token')
  expect(JSON.parse(String(loginRequest?.body))).toEqual({ username: 'dev-one', password: 'synthetic-password' })
  expect(await api.logout()).toEqual({ user: null, csrf_token: 'logout-token' })
  expect(new Headers(fetchMock.mock.calls[2]?.[1]?.headers).get('X-CSRF-Token')).toBe('rotated-token')
})

test('failed login uses a fixed safe message rather than reflecting server content or the password', async () => {
  fetchMock
    .mockResolvedValueOnce(jsonResponse(anonymous))
    .mockResolvedValueOnce(jsonResponse({ code: 'unauthenticated', message: '<script>synthetic-password</script>' }, 401))
  const api = new ApiClient()
  await api.session()
  await expect(api.login({ username: 'dev-one', password: 'synthetic-password' })).rejects.toThrow('Sign in failed.')
})

test('shows the accessible sign-in form for an anonymous session', async () => {
  fetchMock.mockResolvedValue(jsonResponse(anonymous))
  const wrapper = mount(App)
  await flushPromises()
  expect(wrapper.find('input[autocomplete="username"]').exists()).toBe(true)
  expect(wrapper.find('input[type="password"]').exists()).toBe(true)
  wrapper.unmount()
})

test('sign-in and sign-out update visible state and clear the password', async () => {
  fetchMock.mockImplementation(async (path) => {
    if (path === '/api/login') return jsonResponse(authenticated)
    if (path === '/api/wikis') return jsonResponse({ items: [{ id: 'wiki-one', agent_id: 'agent-one', name: 'Insight' }] })
    return jsonResponse(anonymous)
  })
  const wrapper = mount(App)
  await flushPromises()
  expect(wrapper.find('form').exists()).toBe(true)
  await wrapper.get('input[autocomplete="username"]').setValue('dev-one')
  await wrapper.get('input[type="password"]').setValue('synthetic-password')
  await wrapper.get('form').trigger('submit')
  await flushPromises()
  expect(wrapper.text()).toContain('dev-one')
  expect(wrapper.text()).toContain('Insight')
  expect(wrapper.find('input[type="password"]').exists()).toBe(false)
  expect(wrapper.text()).not.toContain('Manage assignments')
  const signOut = wrapper.findAll('button').find(button => button.text() === 'Sign out')
  expect(signOut?.exists()).toBe(true)
  await signOut?.trigger('click')
  await flushPromises()
  expect(wrapper.get<HTMLInputElement>('input[type="password"]').element.value).toBe('')
  wrapper.unmount()
})

test('a programmer can open the wiki workspace from the memory map without administrative navigation', async () => {
  const wiki = { id: 'assigned-wiki', agent_id: 'assigned-agent', name: 'Long assigned wiki name' }
  fetchMock.mockImplementation(async path => {
    if (path === '/api/session') return jsonResponse(authenticated)
    if (path === '/api/wikis') return jsonResponse({ items: [wiki] })
    if (String(path).startsWith('/api/memory-map')) {
      return jsonResponse({
        agents: [{
          wiki_id: wiki.id,
          agent_id: wiki.agent_id,
          agent_name: wiki.name,
          port: null,
          connection_type: 'cli',
          nexus_status: 'active',
          read_only: false,
          companies: [],
        }],
        layer_rules: [],
        global_summary: { approved_count: 0, can_review_candidates: false },
        nexus_boundary: { mediation_mode: 'manual_pilot_approval', live_integration_enabled: false },
        nexus_sync_warning: null,
        has_inactive_agents: false,
      })
    }
    if (String(path).startsWith('/api/wikis/assigned-wiki/records?')) return jsonResponse({ items: [] })
    throw new Error('Unexpected request')
  })
  const wrapper = mount(App)
  await flushPromises()
  const nav = wrapper.get('nav[aria-label="Workspace"]')
  const navLabels = nav.findAll('button').map(button => button.text())
  expect(navLabels).toEqual(['My wikis', 'Global patterns', 'Sectors', 'Detectar en SIPI Nexus', 'Create local secret'])
  expect(navLabels).not.toContain('Manage wikis')
  expect(navLabels).not.toContain('Wiki activity')
  expect(navLabels).not.toContain('Manage assignments')
  await wrapper.get('.box-llmwiki').trigger('click')
  await flushPromises()
  const openFullBtn = wrapper.findAll('button').find(button => button.text() === 'Abrir vista completa de wiki y conflictos')
  expect(openFullBtn?.exists()).toBe(true)
  await openFullBtn!.trigger('click')
  await flushPromises()
  expect(wrapper.get('.wiki-workspace h2').text()).toBe(wiki.name)
  wrapper.unmount()
})

test('administrator accesses Detectar en SIPI Nexus instead of Manage assignments without loading wiki records', async () => {
  const admin = { user: { id: 'admin', username: 'admin', role: 'admin' }, csrf_token: 'admin-token' }
  const nexusState = {
    configured: false,
    nexus_root_path: null,
    nexus_data_dir: null,
    last_detected_at: null,
    last_status: 'unconfigured',
    last_error_message: null,
    summary: { added: 0, updated: 0, revoked_or_absent: 0, total: 0 },
    agents: [],
  }
  fetchMock.mockImplementation(async (path) => {
    if (path === '/api/session') return jsonResponse(admin)
    if (path === '/api/wikis') return jsonResponse({ items: [] })
    if (path === '/api/nexus-detection') return jsonResponse(nexusState)
    if (String(path).startsWith('/api/memory-map')) {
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
  expect(wrapper.findAll('button').some(button => button.text() === 'Manage wikis')).toBe(true)
  expect(wrapper.findAll('button').some(button => button.text() === 'Wiki activity')).toBe(true)
  const detectBtn = wrapper.findAll('button').find(button => button.text() === 'Detectar en SIPI Nexus')
  expect(detectBtn?.exists()).toBe(true)
  await detectBtn?.trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('Configuración local de SIPI Nexus')
  expect(fetchMock.mock.calls.some(([path]) => path === '/api/nexus-detection')).toBe(true)
  expect(fetchMock.mock.calls.every(([path]) => !String(path).includes('/records'))).toBe(true)
  wrapper.unmount()
})
