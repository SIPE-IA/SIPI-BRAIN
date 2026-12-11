import { flushPromises, mount } from '@vue/test-utils'
import { expect, test, vi } from 'vitest'
import App from '../App.vue'
import { jsonResponse } from './setup'

const salud = { id: 'salud', name: 'Salud', is_new: false }
const logistics = { id: 's-1', name: 'Logística', is_new: true }

function overview(classifier = 'ready') {
  return {
    classifier,
    pending: 2,
    links_status: 'ready',
    links_pending: 0,
    links: [{ wiki_id: 'insight', a: 'r-1', b: 'r-2', score: 0.93, confirmed: true, kind: 'same_topic', reason: 'Ambos hablan de rutas.' }],
    relations_status: 'ready',
    relations_pending: 0,
    sectors: [logistics, salud],
    groups: [
      { sector: logistics, count: 1, records: [{ wiki_id: 'insight', record_id: 'r-1', title: 'Truck routes', company_id: 'acme', source: 'auto' }] },
      { sector: null, count: 1, records: [{ wiki_id: 'insight', record_id: 'r-2', title: 'Branch names', company_id: 'acme', source: 'manual' }] },
    ],
  }
}

async function open(role: string, handler: (url: string, init?: RequestInit) => Response | undefined) {
  vi.stubGlobal('fetch', vi.fn<typeof fetch>(async (input, init) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: { id: 'u', username: 'u', role }, csrf_token: 'fixture-csrf' })
    return handler(url, init) ?? jsonResponse({ items: [] })
  }))
  const app = mount(App)
  await flushPromises()
  await app.findAll('button').find(b => b.text() === 'Sectors')!.trigger('click')
  await flushPromises()
  return app
}

test('shows records grouped by sector and saves a correction once even if the refresh fails', async () => {
  let saved: unknown
  let writes = 0
  const app = await open('programmer', (url, init) => {
    if (url === '/api/sectors') return writes ? jsonResponse({ code: 'storage_busy' }, 503) : jsonResponse(overview())
    if (url === '/api/wikis/insight/records/r-1/sector' && init?.method === 'PUT') {
      writes += 1
      saved = JSON.parse(String(init.body))
      return new Response(null, { status: 204 })
    }
  })
  try {
    expect(app.text()).toContain('Logística')
    expect(app.text()).toContain('New')
    expect(app.text()).toContain('Truck routes')
    expect(app.text()).toContain('Unclassified')
    expect(app.text()).toContain('2 records waiting')
    expect(app.text()).not.toContain('Manage sectors')

    await app.get('select[name="sector-r-1"]').setValue('salud')
    await flushPromises()
    expect(saved).toEqual({ sector_id: 'salud' })
    expect(writes).toBe(1)
    expect(app.text()).toContain('Saved')
    expect(app.get('[role=alert]').text()).toContain('Storage is busy')
  } finally {
    app.unmount()
  }
})

test('tells an empty list, a load failure and a disabled classifier apart', async () => {
  const empty = await open('programmer', url => url === '/api/sectors'
    ? jsonResponse({ classifier: 'disabled', pending: 0, sectors: [], groups: [], links_status: 'disabled', links_pending: 0, links: [], relations_status: 'disabled', relations_pending: 0 }) : undefined)
  expect(empty.text()).toContain('No classified records yet.')
  expect(empty.text()).toContain('Automatic classification is turned off.')
  empty.unmount()

  const failed = await open('programmer', url => url === '/api/sectors' ? jsonResponse({}, 500) : undefined)
  expect(failed.find('[role=alert]').exists()).toBe(true)
  expect(failed.text()).not.toContain('No classified records yet.')
  failed.unmount()
})

test('an administrator can merge two sectors', async () => {
  let merged: unknown
  const app = await open('admin', (url, init) => {
    if (url === '/api/sectors') return jsonResponse(overview())
    if (url === '/api/admin/sectors/s-1/merge' && init?.method === 'POST') {
      merged = JSON.parse(String(init.body))
      return new Response(null, { status: 204 })
    }
  })
  try {
    expect(app.text()).toContain('Manage sectors')
    await app.get('select[name="manage-sector"]').setValue('s-1')
    await app.get('select[name="merge-into"]').setValue('salud')
    await app.get('form[name=sector-merge]').trigger('submit')
    await flushPromises()
    expect(merged).toEqual({ into: 'salud' })
  } finally {
    app.unmount()
  }
})

test('an administrator can change the sector of a whole company', async () => {
  let saved: unknown
  const app = await open('admin', (url, init) => {
    if (url === '/api/sectors') return jsonResponse(overview())
    if (url === '/api/admin/wikis/insight/companies/acme/sector' && init?.method === 'PUT') {
      saved = JSON.parse(String(init.body))
      return new Response(null, { status: 204 })
    }
  })
  try {
    // Both records belong to one company, so it is listed once.
    expect(app.get('select[name=company]').findAll('option')).toHaveLength(2)
    await app.get('select[name=company]').setValue('insight/acme')
    await app.get('select[name="company-sector"]').setValue('salud')
    await app.get('form[name=company-sector]').trigger('submit')
    await flushPromises()
    expect(saved).toEqual({ sector_id: 'salud' })
    expect(app.text()).toContain('Company sector saved.')
  } finally {
    app.unmount()
  }
})

test('draws one node per record and opens its detail in a window', async () => {
  const app = await open('programmer', url => {
    if (url === '/api/sectors') return jsonResponse(overview())
    if (url === '/api/wikis/insight/records/r-1') return jsonResponse({ revision: { body_markdown: 'Trucks leave at dawn.' } })
  })
  try {
    expect(app.findAll('.network .record-node')).toHaveLength(2)
    await app.get('.record-node[aria-label^="Truck routes"]').trigger('click')
    await flushPromises()
    expect(app.get('dialog[open]').text()).toContain('Trucks leave at dawn.')
    await app.get('dialog .close-detail').trigger('click')
    expect(app.find('dialog').exists()).toBe(false)
  } finally {
    app.unmount()
  }
})

test('splits each sector by company, draws similarity lines and lists related records', async () => {
  const app = await open('programmer', url => {
    if (url === '/api/sectors') return jsonResponse(overview())
    if (url.startsWith('/api/wikis/insight/records/')) return jsonResponse({ revision: { body_markdown: 'Synthetic body' } })
  })
  try {
    const sections = app.findAll('.network .company-section')
    expect(sections.map(s => s.text())).toEqual(['acme', 'acme'])
    expect(app.findAll('.network .similar-link')).toHaveLength(1)
    expect(app.text()).toContain('Confirmed connection')

    await app.get('.record-node[aria-label^="Truck routes"]').trigger('click')
    await flushPromises()
    await app.get('dialog .related button').trigger('click')
    await flushPromises()
    expect(app.get('dialog h3').text()).toBe('Branch names')
    expect(app.get('dialog .related').text()).toContain('Truck routes')
  } finally {
    app.unmount()
  }
})

test.each([
  ['preparing', 3, '3 records are still being compared'],
  ['disabled', 0, 'Similarity lines are not available right now'],
])('explains why there are no similarity lines when %s', async (status, waiting, notice) => {
  const app = await open('programmer', url => url === '/api/sectors'
    ? jsonResponse({ ...overview(), links_status: status, links_pending: waiting, links: [] }) : undefined)
  try {
    expect(app.text()).toContain(notice)
    expect(app.findAll('.network .record-node')).toHaveLength(2)
    expect(app.find('select[name="sector-r-1"]').exists()).toBe(true)
  } finally {
    app.unmount()
  }
})

test.each([
  ['drifts the nodes and their lines', false, true],
  ['keeps still when the system asks for reduced motion', true, false],
])('%s', async (_name, reduce, moves) => {
  const frames: FrameRequestCallback[] = []
  vi.stubGlobal('matchMedia', () => ({ matches: reduce }))
  vi.stubGlobal('requestAnimationFrame', (frame: FrameRequestCallback) => frames.push(frame))
  vi.stubGlobal('cancelAnimationFrame', () => {})
  const app = await open('programmer', url => url === '/api/sectors' ? jsonResponse(overview()) : undefined)
  try {
    const where = () => [
      app.get('.network .record-node circle').attributes('cx'),
      app.get('.network .similar-link').attributes('d'),
    ]
    const before = where()
    frames.shift()?.(1000)
    frames.shift()?.(3000)
    await flushPromises()
    expect(where()[0] !== before[0]).toBe(moves)
    expect(where()[1] !== before[1]).toBe(moves)
  } finally {
    app.unmount()
    vi.unstubAllGlobals()
  }
})

test('explains a confirmed connection when its line is chosen', async () => {
  const app = await open('programmer', url => {
    if (url === '/api/sectors') return jsonResponse(overview())
    if (url.startsWith('/api/wikis/insight/records/')) return jsonResponse({ revision: { body_markdown: 'Synthetic body' } })
  })
  try {
    expect(app.find('.network .connection.unconfirmed').exists()).toBe(false)
    expect(app.get('.network .why').text()).toContain('Choose a line')
    await app.get('.network .connection').trigger('keydown', { key: 'Enter' })
    expect(app.get('.network .why').text()).toContain('Same topic')
    expect(app.get('.network .why').text()).toContain('Ambos hablan de rutas.')

    await app.get('.record-node[aria-label^="Truck routes"]').trigger('click')
    await flushPromises()
    expect(app.get('dialog .related').text()).toContain('Same topic: Ambos hablan de rutas.')
  } finally {
    app.unmount()
  }
})

test.each([
  ['ready', 2, '2 connections are still being reviewed.'],
  ['disabled', 1, 'AI review is not available. Dashed lines are not confirmed.'],
  ['unavailable', 1, 'AI review is not available. Dashed lines are not confirmed.'],
])('marks unconfirmed lines when the review is %s', async (status, waiting, notice) => {
  const app = await open('programmer', url => url === '/api/sectors'
    ? jsonResponse({ ...overview(), relations_status: status, relations_pending: waiting,
      links: [{ wiki_id: 'insight', a: 'r-1', b: 'r-2', score: 0.9, confirmed: false, kind: null, reason: null }] }) : undefined)
  try {
    expect(app.text()).toContain(notice)
    await app.get('.network .connection.unconfirmed').trigger('click')
    expect(app.get('.network .why').text()).toContain('Not confirmed')
  } finally {
    app.unmount()
  }
})
