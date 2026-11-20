import { flushPromises, mount } from '@vue/test-utils'
import { expect, test, vi } from 'vitest'
import App from '../App.vue'
import { ApiClient } from '../api'
import WikiAdminCreateView from '../views/WikiAdminCreateView.vue'
import { jsonResponse } from './setup'

test('distinguishes an empty inventory and names its administration forms', async () => {
  const api = new ApiClient()
  const agent = { id: 'eligible', name: 'Eligible agent' }
  let finish!: (index: Awaited<ReturnType<ApiClient['adminWikis']>>) => void
  vi.spyOn(api, 'adminWikis')
    .mockImplementationOnce(() => new Promise(resolve => { finish = resolve }))
    .mockRejectedValueOnce(new Error('Inventory unavailable'))
  vi.spyOn(api, 'adminAgents').mockResolvedValue({ items: [] })
  const save = vi.spyOn(api, 'createWiki')
  const view = mount(WikiAdminCreateView, { props: { api } })
  await flushPromises()
  expect(view.text()).toContain('Loading wikis')
  expect(view.text()).not.toContain('No wikis yet.')
  finish({ items: [], eligible_agents: [agent] })
  await flushPromises()
  expect(view.text()).toContain('No wikis yet.')
  expect(view.get('[aria-controls="agent-connections"]').text()).toBe('Configure connections')
  for (const [id, title] of [['wiki-create-form', 'Create wiki'], ['agent-register-form', 'Register agent']]) {
    const trigger = view.get(`[aria-controls="${id}"]`)
    expect(trigger.text()).toBe(title)
    await trigger.trigger('click')
    await flushPromises()
    const form = view.get(`form#${id}`)
    const heading = form.get(`[id="${form.attributes('aria-labelledby')}"]`)
    expect(heading.text()).toBe(title)
    expect(heading.element.tagName).toBe('H3')
  }
  const wikiForm = view.get('#wiki-create-form')
  expect(wikiForm.get('label:has(input[name="wiki-name"])').text()).toBe('Wiki name')
  expect(wikiForm.get('button[type="submit"]').attributes()).toHaveProperty('disabled')
  await wikiForm.trigger('submit')
  expect(save).not.toHaveBeenCalled()
  view.unmount()

  const failed = mount(WikiAdminCreateView, { props: { api } })
  await flushPromises()
  expect(failed.find('[role="alert"]').exists()).toBe(true)
  expect(failed.text()).not.toContain('No wikis yet.')
  failed.unmount()
})

test('creation is administrator-only and confirms only a saved wiki', async () => {
  const agent = { id: 'eligible', name: 'Eligible agent' }
  const wiki = { id: 'wiki', name: 'New Wiki', agent }
  let role = 'programmer'
  let failSave = true
  let failRefresh = false
  let saved = false
  let finishSave!: () => void
  const deferredSave = new Promise<void>(resolve => { finishSave = resolve })
  const fetchMock = vi.fn<typeof fetch>(async (path, init) => {
    if (path === '/api/session') return jsonResponse({ user: { id: 'u', username: 'user', role }, csrf_token: 'token' })
    if (path === '/api/wikis') return jsonResponse({ items: [] })
    if (path !== '/api/admin/wikis') throw new Error('Unexpected request')
    if (init?.method !== 'POST') return failRefresh ? jsonResponse({}, 500)
      : jsonResponse({ items: saved ? [wiki] : [], eligible_agents: saved ? [] : [agent] })
    if (failSave) return jsonResponse({ code: 'wiki_already_exists' }, 409)
    await deferredSave
    expect(JSON.parse(String(init.body))).toEqual({ name: 'New Wiki', agent_id: 'eligible' })
    failRefresh = true
    saved = true
    return jsonResponse(wiki, 201)
  })
  vi.stubGlobal('fetch', fetchMock)

  const programmer = mount(App)
  await flushPromises()
  expect(programmer.text()).not.toContain('Manage wikis')
  programmer.unmount()

  role = 'admin'
  const admin = mount(App)
  await flushPromises()
  await admin.get('button[aria-controls="wiki-admin-create"]').trigger('click')
  await flushPromises()
  await admin.get('button[aria-controls="wiki-create-form"]').trigger('click')
  await admin.get('input[name="wiki-name"]').setValue('New Wiki')
  await admin.get('select[name="wiki-agent"]').setValue('eligible')
  await admin.get('#wiki-create-form').trigger('submit')
  await flushPromises()
  expect(admin.text()).toContain('already has a wiki')
  expect(admin.text()).not.toContain('Wiki created.')
  expect(admin.find('#wiki-admin-create li').exists()).toBe(false)

  failSave = false
  await admin.get('#wiki-create-form').trigger('submit')
  await admin.get('#wiki-create-form').trigger('submit')
  await flushPromises()
  expect(admin.text()).toContain('Saving wiki…')
  expect(admin.text()).not.toContain('Wiki created.')
  const saveCount = () => fetchMock.mock.calls.filter(([path, init]) => path === '/api/admin/wikis' && init?.method === 'POST').length
  expect(saveCount()).toBe(2)
  finishSave()
  await flushPromises()
  expect(admin.text()).toContain('Wiki created.')
  expect(admin.text()).toContain('could not refresh')
  expect(admin.get('#wiki-admin-create li').text()).toContain('New Wiki')
  failRefresh = false
  await admin.findAll('button').find(button => button.text() === 'Retry list')!.trigger('click')
  await flushPromises()
  expect(saveCount()).toBe(2)
  expect(admin.text()).not.toContain('could not refresh')
  admin.unmount()

  failRefresh = false
  const reloaded = mount(App)
  await flushPromises()
  await reloaded.get('button[aria-controls="wiki-admin-create"]').trigger('click')
  await flushPromises()
  expect(reloaded.get('#wiki-admin-create li').text()).toContain('New Wiki Eligible agent')
  reloaded.unmount()
})
