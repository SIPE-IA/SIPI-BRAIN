import { flushPromises, mount } from '@vue/test-utils'
import { expect, test, vi } from 'vitest'
import { spawn, spawnSync } from 'node:child_process'
import { once } from 'node:events'
import { existsSync, mkdtempSync, readFileSync, rmSync, rmdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { ApiClient } from '../api'
import WikiAdminCreateView from '../views/WikiAdminCreateView.vue'
import { jsonResponse } from './setup'

test('fixture revocation recovers when a competing revoke process is forcibly killed', async () => {
  const root = mkdtempSync(join(tmpdir(), 'sipibrain-revoke-'))
  const catalog = join(root, 'catalog.json')
  const marker = join(root, 'entered')
  const preload = join(root, 'pause.cjs')
  const script = resolve('../scripts/local-connection-fixture.cjs')
  const initial = JSON.stringify({ version: 1, destinations: [{ id: 'first' }, { id: 'second' }] })
  const args = (id: string) => [script, 'revoke', '--catalog', catalog, '--destination', id]
  const revoke = (id: string) => spawnSync(process.execPath, args(id), { timeout: 2000, windowsHide: true })
  writeFileSync(catalog, initial)
  writeFileSync(preload, `
    const fs = require('node:fs')
    const read = fs.readFileSync
    fs.readFileSync = function (file, ...args) {
      if (file === ${JSON.stringify(catalog)}) {
        fs.writeFileSync(${JSON.stringify(marker)}, '')
        Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0)
      }
      return read.call(this, file, ...args)
    }
  `)
  const holder = spawn(process.execPath, ['--require', preload, ...args('first')], {
    stdio: 'ignore', windowsHide: true,
  })
  const closed = once(holder, 'close')
  try {
    await vi.waitFor(() => expect(existsSync(marker)).toBe(true))
    expect(revoke('first').status).not.toBe(0)
    expect(readFileSync(catalog, 'utf8')).toBe(initial)
    expect(holder.kill('SIGKILL')).toBe(true)
    await closed
    expect(readFileSync(catalog, 'utf8')).toBe(initial)
    expect(revoke('first').status).toBe(0)
    expect(revoke('second').status).toBe(0)
    expect(JSON.parse(readFileSync(catalog, 'utf8'))).toEqual({ version: 3, destinations: [] })
  } finally {
    if (holder.exitCode === null && holder.signalCode === null) holder.kill('SIGKILL')
    await closed
    for (const file of [catalog, catalog + '.lock', marker, preload]) rmSync(file, { force: true })
    rmdirSync(root)
  }
})

test('uses a saved approved destination and discards a reply after configuration changes', async () => {
  let revision = 'r1'
  let resolveTest!: (response: Response) => void
  const firstTest = new Promise<Response>(resolve => { resolveTest = resolve })
  let status = ''
  let finishSave!: () => void
  const deferredSave = new Promise<void>(resolve => { finishSave = resolve })
  const fetchMock = vi.fn<typeof fetch>(async (path, init) => {
    if (path === '/api/session') return jsonResponse({ user: null, csrf_token: 'token' })
    if (path === '/api/admin/wikis') return jsonResponse({ items: [], eligible_agents: [] })
    if (path === '/api/admin/agents') return jsonResponse({ items: [
      { id: 'a', name: 'Agent', active: true, connection: { destination_id: 'fixture', expected_identity: 'first', revision } },
    ] })
    if (path === '/api/admin/connection-destinations') return jsonResponse({ items: [{ id: 'fixture', label: 'Approved local fixture', port: 18081 }] })
    if (path === '/api/admin/agents/a/connection') {
      expect(init?.method).toBe('PUT')
      expect(JSON.parse(String(init?.body))).toEqual({ destination_id: 'fixture', expected_identity: 'second' })
      await deferredSave
      revision = 'r2'
      return jsonResponse({ destination_id: 'fixture', expected_identity: 'second', revision })
    }
    if (path === '/api/admin/agents/a/connection/test') {
      expect(JSON.parse(String(init?.body))).toEqual({ revision })
      return revision === 'r1' ? firstTest : jsonResponse({ revision, status })
    }
    throw new Error('Unexpected request')
  })
  vi.stubGlobal('fetch', fetchMock)
  const view = mount(WikiAdminCreateView, { props: { api: new ApiClient() } })
  await flushPromises()
  const trigger = (label: string) => {
    const button = view.findAll('button').find(item => item.text() === label)
    expect(button).toBeDefined()
    return button!.trigger('click')
  }
  await trigger('Configure connections')
  await flushPromises()
  await view.get('select[name="connection-agent"]').setValue('a')
  expect(view.get('select[name="connection-destination"]').text()).toContain('Approved local fixture')
  expect(fetchMock.mock.calls.some(([path]) => String(path).endsWith('/test'))).toBe(false)
  await trigger('Test connection')
  expect(view.text()).toContain('Testing connection…')
  await view.get('input[name="expected-identity"]').setValue('second')
  await view.get('#agent-connection-form').trigger('submit')
  await view.get('#agent-connection-form').trigger('submit')
  await flushPromises()
  expect(view.text()).toContain('Saving connection…')
  expect(view.text()).not.toContain('Connection settings saved.')
  expect(fetchMock.mock.calls.filter(([, init]) => init?.method === 'PUT')).toHaveLength(1)
  finishSave()
  await flushPromises()
  expect(view.text()).toContain('Connection settings saved.')
  resolveTest(jsonResponse({ revision: 'r1', status: 'verified' }))
  await flushPromises()
  expect(view.text()).not.toContain('Connection verified.')
  for (const [code, copy] of [
    ['verified', 'Connection verified.'],
    ['unreachable', 'Destination did not respond.'],
    ['identity_unverified', 'Agent identity could not be verified.'],
    ['not_testable', 'Connection cannot be tested.'],
  ]) {
    status = code!
    await trigger('Test connection')
    await flushPromises()
    expect(view.text()).toContain(copy)
  }
  view.unmount()
})

test('distinguishes a failed catalog request from a successfully loaded empty catalog', async () => {
  const api = new ApiClient()
  vi.spyOn(api, 'adminWikis').mockResolvedValue({ items: [], eligible_agents: [] })
  vi.spyOn(api, 'adminAgents').mockResolvedValue({ items: [] })
  vi.spyOn(api, 'connectionDestinations')
    .mockRejectedValueOnce(new Error('Catalog unavailable'))
    .mockResolvedValueOnce({ items: [] })
  const view = mount(WikiAdminCreateView, { props: { api } })
  await view.get('[aria-controls="agent-connections"]').trigger('click')
  await flushPromises()
  const panel = view.get('#agent-connections')
  expect(panel.text()).not.toContain('No approved destinations.')
  expect(panel.get('[role="alert"]').text()).not.toBe('')
  await panel.get('button').trigger('click')
  await flushPromises()
  expect(panel.text()).toContain('No approved destinations.')
  expect(panel.findAll('[role="alert"]').every(alert => !alert.text())).toBe(true)
  view.unmount()
})

test('refresh displays the active port and drops earlier results for the same destination', async () => {
  let port = 18081
  let failRefresh = false
  let attempts = 0
  let writes = 0
  let finishEarlier!: (response: Response) => void
  const earlier = new Promise<Response>(resolve => { finishEarlier = resolve })
  const verified = () => jsonResponse({ revision: 'r1', status: 'verified' })
  vi.stubGlobal('fetch', vi.fn<typeof fetch>(async (path, init) => {
    if (path === '/api/session') return jsonResponse({ user: null, csrf_token: 'token' })
    if (path === '/api/admin/wikis') return jsonResponse({ items: [], eligible_agents: [] })
    if (path === '/api/admin/agents') return jsonResponse({ items: [
      { id: 'a', name: 'SIPI Insight', active: true,
        connection: { destination_id: 'approved', expected_identity: 'insight', revision: 'r1' } },
    ] })
    if (path === '/api/admin/connection-destinations') {
      return failRefresh ? jsonResponse({}, 500) : jsonResponse({ items: [{ id: 'approved', label: 'SIPI Insight', port }] })
    }
    if (init?.method === 'PUT') writes++
    if (path === '/api/admin/agents/a/connection/test') {
      expect(JSON.parse(String(init?.body))).toEqual({ revision: 'r1' })
      return ++attempts === 2 ? earlier : verified()
    }
    throw new Error('Unexpected request')
  }))
  const view = mount(WikiAdminCreateView, { props: { api: new ApiClient() } })
  const click = (name: string) => view.findAll('button').find(button => button.text() === name)!.trigger('click')
  await click('Configure connections')
  await flushPromises()
  await view.get('select[name="connection-agent"]').setValue('a')
  const destination = () => view.get<HTMLSelectElement>('select[name="connection-destination"]')
  const identity = () => view.get<HTMLInputElement>('input[name="expected-identity"]')
  expect(destination().get('option[value="approved"]').text()).toContain('18081')
  await click('Test connection')
  await flushPromises()
  expect(view.text()).toContain('Connection verified.')
  port = 18082
  await click('Refresh connections')
  await flushPromises()
  expect(view.text()).not.toContain('Connection verified.')
  expect(destination().get('option[value="approved"]').text()).toContain('18082')
  expect(destination().element.value).toBe('approved')
  expect(identity().element.value).toBe('insight')
  expect([attempts, writes]).toEqual([1, 0])

  await click('Test connection')
  await flushPromises()
  port = 18081
  await click('Refresh connections')
  await flushPromises()
  finishEarlier(verified())
  await flushPromises()
  expect(view.text()).not.toContain('Connection verified.')
  expect([attempts, writes]).toEqual([2, 0])
  failRefresh = true
  await click('Refresh connections')
  await flushPromises()
  expect(destination().find('option[value="approved"]:not([disabled])').exists()).toBe(false)
  expect(view.find('[role="alert"]').exists()).toBe(true)
  expect(view.text()).not.toContain('Connection verified.')
  view.unmount()
})
