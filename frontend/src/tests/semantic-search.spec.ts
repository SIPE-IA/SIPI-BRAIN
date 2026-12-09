import { flushPromises, mount } from '@vue/test-utils'
import { expect, test, vi } from 'vitest'
import { ApiClient } from '../api'
import WikiView from '../views/WikiView.vue'
import { jsonResponse } from './setup'

test('semantic search renders accessible results, opens authorized record and source, and degrades cleanly on 503', async () => {
  const wiki = { id: 'wiki-one', agent_id: 'agent-one', name: 'Wiki' }
  const existingRecord = {
    id: 'rec-auth-01',
    wiki_id: wiki.id,
    title: 'Argon2id credential hardening',
    kind: 'decision',
    project_id: 'project-a',
    client_id: 'client-a',
    head_revision_id: 'rev-1',
    generation: 1,
    state: 'active',
  }
  const fetchMock = vi.fn<typeof fetch>(async (input, init) => {
    const url = new URL(String(input), 'http://localhost')
    if (url.pathname.endsWith('/semantic-search')) {
      const payload = JSON.parse(String(init?.body ?? '{}'))
      if (payload.query === 'unavailable-probe') {
        return jsonResponse({ code: 'service_unavailable' }, 503)
      }
      if (payload.query === 'empty-probe') {
        return jsonResponse({ results: [] }, 200)
      }
      return jsonResponse({
        results: [
          {
            record_id: existingRecord.id,
            revision_id: existingRecord.head_revision_id,
            title: existingRecord.title,
            source_ids: ['src-auth-1'],
          },
        ],
      })
    }
    if (url.pathname.endsWith('/records/' + existingRecord.id)) {
      return jsonResponse({
        ...existingRecord,
        review: null,
        sources: [],
        links: [],
        revision: {
          id: 'rev-1',
          record_id: existingRecord.id,
          parent_revision_id: null,
          body_markdown: 'Passwords use Argon2id.',
          author_id: 'user',
          created_at: '2026-12-01',
          epistemic_kind: 'decision',
        },
      })
    }
    if (url.pathname.endsWith('/sources/src-auth-1')) {
      return jsonResponse({
        id: 'src-auth-1',
        wiki_id: wiki.id,
        body: 'Immutable auth security note.',
        content_hash: 'abc123',
        origin_kind: 'selected_text',
        origin_ref: 'fixture',
        project_id: 'project-a',
        contributor_id: 'user',
        received_at: '2026-12-01',
      })
    }
    return jsonResponse({ items: [existingRecord] })
  })

  vi.stubGlobal('fetch', fetchMock)
  const wrapper = mount(WikiView, {
    props: {
      wiki,
      user: { id: 'user', username: 'user', role: 'programmer' },
      api: new ApiClient(),
    },
  })
  await flushPromises()

  try {
    const semanticForm = wrapper.get('form[name=semantic-search]')
    const input = semanticForm.get('input[name=semantic-query]')

    // 1. Successful semantic query announces status and exposes authorized record + cited source buttons.
    await input.setValue('como proteger el login y contrasenas')
    await semanticForm.trigger('submit')
    await flushPromises()

    const status = wrapper.get('.semantic-status')
    expect(status.attributes('aria-live')).toBe('polite')
    expect(status.attributes('role')).toBe('status')
    expect(status.text()).toContain('1 semantic result(s) found.')

    const resultList = wrapper.get('ul[aria-label="Semantic search results"]')
    const hitButtons = resultList.findAll('button')
    expect(hitButtons[0]!.text()).toBe(existingRecord.title)
    expect(hitButtons[1]!.text()).toBe('src-auth-1')

    // Opening the hit navigates to the authorized record view.
    await hitButtons[0]!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('Passwords use Argon2id.')

    // Clicking the cited source opens the authorized immutable source view.
    await hitButtons[1]!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('Immutable auth security note.')

    // 2. Empty semantic result announces empty state without faking matches.
    await input.setValue('empty-probe')
    await semanticForm.trigger('submit')
    await flushPromises()
    expect(wrapper.get('.semantic-status').text()).toContain('No semantic matches')
    expect(wrapper.find('ul[aria-label="Semantic search results"]').exists()).toBe(false)

    // 3. 503 unavailable announces alert and preserves the standard record listing intact.
    await input.setValue('unavailable-probe')
    await semanticForm.trigger('submit')
    await flushPromises()
    const alert = wrapper.get('.semantic-status')
    expect(alert.attributes('role')).toBe('alert')
    expect(alert.text()).toContain('currently unavailable')
    expect(wrapper.find('ul[aria-label="Semantic search results"]').exists()).toBe(false)
    // Standard search listing still shows the existing record!
    expect(wrapper.text()).toContain(existingRecord.title)
  } finally {
    wrapper.unmount()
    vi.unstubAllGlobals()
  }
})
