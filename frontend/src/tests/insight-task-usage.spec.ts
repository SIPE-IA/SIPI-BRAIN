import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, test, vi } from 'vitest'
import { ApiClient } from '../api'
import InsightTaskUsage from '../components/InsightTaskUsage.vue'
import WikiView from '../views/WikiView.vue'
import { jsonResponse } from './setup'

const fetchMock = vi.fn<typeof fetch>()

beforeEach(() => {
  fetchMock.mockReset()
  vi.stubGlobal('fetch', fetchMock)
})

test('renders verified task usage, distinguishes observed zero from unavailable null, and clears stale data on denial', async () => {
  fetchMock.mockImplementation(async (input) => {
    const url = String(input)
    if (url === '/api/wikis/insight/insight-tasks/task-complete/usage') {
      return jsonResponse({
        task_id: 'task-complete',
        wiki_id: 'insight',
        client_id: 'client-a',
        project_id: 'project-a',
        observed_models: ['qwen2.5-coder:1.5b', 'gpt-5.4'],
        total_tokens: 1840,
      })
    }
    if (url === '/api/wikis/insight/insight-tasks/task-zero/usage') {
      return jsonResponse({
        task_id: 'task-zero',
        wiki_id: 'insight',
        client_id: 'client-a',
        project_id: 'project-a',
        observed_models: ['qwen2.5-coder:1.5b'],
        total_tokens: 0,
      })
    }
    if (url === '/api/wikis/insight/insight-tasks/task-partial/usage') {
      return jsonResponse({
        task_id: 'task-partial',
        wiki_id: 'insight',
        client_id: 'client-a',
        project_id: 'project-a',
        observed_models: [],
        total_tokens: null,
      })
    }
    return jsonResponse({ code: 'not_found', message: 'Resource not found.' }, 404)
  })

  const api = new ApiClient()
  const wrapper = mount(InsightTaskUsage, { props: { api, wikiId: 'insight' } })

  // Complete usage
  await wrapper.get('input[name="insight-task-id"]').setValue('task-complete')
  await wrapper.get('form[name="insight-task-usage-lookup"]').trigger('submit')
  await flushPromises()
  expect(wrapper.text()).toContain('client-a')
  expect(wrapper.text()).toContain('project-a')
  expect(wrapper.text()).toContain('qwen2.5-coder:1.5b, gpt-5.4')
  expect(wrapper.text()).toContain('1840')

  // Observed complete zero is shown as 0, never "No disponible"
  await wrapper.get('input[name="insight-task-id"]').setValue('task-zero')
  await wrapper.get('form[name="insight-task-usage-lookup"]').trigger('submit')
  await flushPromises()
  const zeroDds = wrapper.findAll('dd').map((dd) => dd.text())
  expect(zeroDds[4]).toBe('0')

  // Missing / partial usage translates strictly to "No disponible"
  await wrapper.get('input[name="insight-task-id"]').setValue('task-partial')
  await wrapper.get('form[name="insight-task-usage-lookup"]').trigger('submit')
  await flushPromises()
  const partialDds = wrapper.findAll('dd').map((dd) => dd.text())
  expect(partialDds[3]).toBe('No disponible')
  expect(partialDds[4]).toBe('No disponible')

  // Unauthorized / missing task clears prior data and renders alert
  await wrapper.get('input[name="insight-task-id"]').setValue('task-denied')
  await wrapper.get('form[name="insight-task-usage-lookup"]').trigger('submit')
  await flushPromises()
  expect(wrapper.find('[role="alert"]').exists()).toBe(true)
  expect(wrapper.find('dl').exists()).toBe(false)
  wrapper.unmount()
})

test('WikiView integrates Task usage tab cleanly without breaking existing tabs', async () => {
  fetchMock.mockImplementation(async (input) => {
    const url = String(input)
    if (url.startsWith('/api/wikis/insight/records')) return jsonResponse({ items: [] })
    if (url === '/api/wikis/insight/insight-tasks/task-1/usage') {
      return jsonResponse({
        task_id: 'task-1',
        wiki_id: 'insight',
        client_id: 'client-a',
        project_id: 'project-a',
        observed_models: ['qwen2.5-coder:1.5b'],
        total_tokens: null,
      })
    }
    return jsonResponse({ items: [] })
  })

  const api = new ApiClient()
  const wrapper = mount(WikiView, {
    props: {
      api,
      wiki: { id: 'insight', agent_id: 'insight', name: 'SIPI Insight' },
      user: { id: 'one', username: 'dev-one', role: 'programmer' },
    },
  })
  await flushPromises()

  const usageTab = wrapper.findAll('nav button').find((b) => b.text() === 'Task usage')
  expect(usageTab?.exists()).toBe(true)
  await usageTab!.trigger('click')
  await flushPromises()

  await wrapper.get('input[name="insight-task-id"]').setValue('task-1')
  await wrapper.get('form[name="insight-task-usage-lookup"]').trigger('submit')
  await flushPromises()
  expect(wrapper.text()).toContain('qwen2.5-coder:1.5b')
  expect(wrapper.text()).toContain('No disponible')
  wrapper.unmount()
})
