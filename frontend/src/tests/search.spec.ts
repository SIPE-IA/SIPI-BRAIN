import { flushPromises, mount } from '@vue/test-utils'
import { expect, test, vi } from 'vitest'
import { ApiClient } from '../api'
import WikiView from '../views/WikiView.vue'
import { jsonResponse } from './setup'

test('combines and clears filters and opens the same RFD without exposing another project', async () => {
  const wiki = { id: 'wiki-one', agent_id: 'agent-one', name: 'Wiki' }
  const categories = ['prompt', 'decision', 'note', 'rfd']
  const examples = ['project-a', 'project-b'].flatMap(project_id => categories.map(kind => ({
    id: project_id + '-' + kind, wiki_id: wiki.id, title: project_id + ' ' + kind, kind,
    project_id, client_id: 'shared', head_revision_id: 'rev', generation: 1, state: 'active',
  })))
  const rfd = examples[3]!
  const fetchMock = vi.fn<typeof fetch>(async input => {
    const url = new URL(String(input), 'http://localhost')
    if (url.pathname.endsWith('/records/' + rfd.id)) return jsonResponse({
      ...rfd, review: null, sources: [], links: [],
      revision: { id: 'rev', record_id: rfd.id, parent_revision_id: null, body_markdown: '<script>data</script>',
        author_id: 'user', created_at: '2026-12-01', epistemic_kind: 'assumption' },
    })
    const project = url.searchParams.get('project_id')
    if (project === 'unavailable') return jsonResponse({ code: 'not_found' }, 404)
    return jsonResponse({ items: examples.filter(item => !project || item.project_id === project) })
  })
  vi.stubGlobal('fetch', fetchMock)
  const wrapper = mount(WikiView, { props: {
    wiki, user: { id: 'user', username: 'user', role: 'programmer' }, api: new ApiClient(),
  } })
  await flushPromises()
  try {
    const form = wrapper.get('form[name=knowledge-search]')
    const project = form.get('input[name=project_id]')
    await project.setValue('project-a')
    await form.get('input[name=q]').setValue('shared')
    await form.get('input[name=agent_id]').setValue(wiki.agent_id)
    await form.get('input[name=client_id]').setValue('shared')
    await form.trigger('submit')
    await flushPromises()
    const query = new URL(String(fetchMock.mock.lastCall?.[0]), 'http://localhost').searchParams
    expect(Object.fromEntries(query)).toEqual({ offset: '0', limit: '50', q: 'shared', agent_id: wiki.agent_id, client_id: 'shared', project_id: 'project-a' })
    for (const kind of categories) {
      expect(wrapper.text()).toContain('project-a ' + kind)
      expect(wrapper.text()).not.toContain('project-b ' + kind)
    }
    const button = wrapper.findAll('button').find(button => button.text() === rfd.title)!
    await button.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('<script>data</script>')
    expect(wrapper.find('script').exists()).toBe(false)
    await wrapper.get('form[name=record-edit] textarea[name=record-body]').setValue('Unsaved proposal')
    await project.setValue('missing')
    await form.trigger('submit')
    await flushPromises()
    expect(wrapper.text()).toContain('No knowledge on this page.')
    expect(wrapper.text()).not.toContain('<script>data</script>')
    expect((wrapper.get('form[name=record-edit] textarea[name=record-body]').element as HTMLTextAreaElement).value).toBe('Unsaved proposal')
    await project.setValue('unavailable')
    await form.trigger('submit')
    await flushPromises()
    expect(wrapper.find('[role=alert]').exists()).toBe(true)
    await form.get('button[type=button]').trigger('click')
    await flushPromises()
    expect(String(fetchMock.mock.lastCall?.[0])).not.toContain('project_id')
    expect(wrapper.text()).toContain('project-b rfd')
  } finally {
    wrapper.unmount()
    vi.unstubAllGlobals()
  }
})
