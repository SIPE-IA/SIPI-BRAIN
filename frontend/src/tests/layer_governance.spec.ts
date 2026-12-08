import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, test, vi } from 'vitest'
import { ApiClient } from '../api'
import type { AgentMapColumn, LayerGovernanceRule, User } from '../types'
import LayerContributeForm from '../components/LayerContributeForm.vue'
import LayerGovernancePanel from '../components/LayerGovernancePanel.vue'
import { jsonResponse } from './setup'

const adminUser: User = { id: 'admin', username: 'admin', role: 'admin' }
const programmerUser: User = { id: 'one', username: 'dev-one', role: 'programmer' }

const rules: LayerGovernanceRule[] = [
  {
    layer_key: 'llmwiki_company',
    title: 'LLMWiki por empresa',
    criteria_summary: 'Lógica privada por empresa.',
    examples_text: 'RFDs de Empresa A.',
    updated_by: null,
    updated_at: '2026-12-08T00:00:00Z',
  },
  {
    layer_key: 'depthwiki_private',
    title: 'DepthWiki privado',
    criteria_summary: 'Lógica operativa propia de cada agente.',
    examples_text: 'Guías de trabajo internas.',
    updated_by: null,
    updated_at: '2026-12-08T00:00:00Z',
  },
  {
    layer_key: 'depthwiki_global',
    title: 'DepthWiki global',
    criteria_summary: 'Patrones generalizados aprobados reciclables.',
    examples_text: 'Listas de verificación sin datos privados.',
    updated_by: null,
    updated_at: '2026-12-08T00:00:00Z',
  },
]

const agents: AgentMapColumn[] = [
  {
    wiki_id: 'wiki-a',
    agent_id: 'agent-a',
    agent_name: 'Agente A',
    port: 8101,
    companies: [
      { company_id: 'empresa-a', display_name: 'Empresa A', can_write: true },
      { company_id: 'empresa-ro', display_name: 'Empresa Solo Lectura', can_write: false },
    ],
  },
]

const fetchMock = vi.fn<typeof fetch>()

beforeEach(() => {
  fetchMock.mockReset()
  vi.stubGlobal('fetch', fetchMock)
})

test('LayerGovernancePanel shows rules read-only for programmer and editable only for admin', async () => {
  fetchMock.mockImplementation(async (input, init) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: adminUser, csrf_token: 'tok' })
    if (url === '/api/admin/layer-rules/llmwiki_company' && init?.method === 'POST') {
      const body = JSON.parse(String(init.body))
      return jsonResponse({
        ...rules[0],
        ...body,
        updated_by: 'admin',
        updated_at: '2026-12-08T01:00:00Z',
      })
    }
    return jsonResponse({ items: [] })
  })

  const api = new ApiClient()
  await api.session()

  // Programmer sees rules without edit forms.
  const progWrapper = mount(LayerGovernancePanel, {
    props: { api, user: programmerUser, rules },
  })
  expect(progWrapper.text()).toContain('Lógica privada por empresa.')
  expect(progWrapper.find('form').exists()).toBe(false)
  progWrapper.unmount()

  // Admin can edit and save criteria.
  const adminWrapper = mount(LayerGovernancePanel, {
    props: { api, user: adminUser, rules },
  })
  const form = adminWrapper.get('form[name="layer-rule-llmwiki_company"]')
  await form.get('textarea[name="criteria-llmwiki_company"]').setValue('Criterio actualizado por admin.')
  await form.get('textarea[name="examples-llmwiki_company"]').setValue('Ejemplo actualizado.')
  await form.trigger('submit')
  await flushPromises()

  expect(adminWrapper.text()).toContain('Regla actualizada para LLMWiki por empresa.')
  expect(adminWrapper.emitted('updated')).toHaveLength(1)
  adminWrapper.unmount()
})

test('LayerContributeForm enforces fixed validations per layer including source capture, company requirement, and global review queue', async () => {
  const captured: {
    source?: Record<string, unknown>
    record?: Record<string, unknown>
    privateEntry?: Record<string, unknown>
    globalCandidate?: Record<string, unknown>
  } = {}

  fetchMock.mockImplementation(async (input, init) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: programmerUser, csrf_token: 'tok' })
    if (url === '/api/wikis/wiki-a/sources' && init?.method === 'POST') {
      captured.source = JSON.parse(String(init.body)) as Record<string, unknown>
      return jsonResponse(
        {
          id: 'src-new-1',
          wiki_id: 'wiki-a',
          body: captured.source.body,
          content_hash: 'hash-1',
          origin_kind: 'manual',
          origin_ref: 'aporte-mapa-capas',
          project_id: null,
          contributor_id: 'one',
          received_at: '2026-12-08T01:00:00Z',
        },
        201,
      )
    }
    if (url === '/api/wikis/wiki-a/companies/empresa-a/records' && init?.method === 'POST') {
      captured.record = JSON.parse(String(init.body)) as Record<string, unknown>
      return jsonResponse({ id: 'rec-new-1', wiki_id: 'wiki-a', company_id: 'empresa-a' }, 201)
    }
    if (url === '/api/wikis/wiki-a/private-experiences' && init?.method === 'POST') {
      captured.privateEntry = JSON.parse(String(init.body)) as Record<string, unknown>
      return jsonResponse({ id: 'pe-new-1', owner_agent_id: 'agent-a', company_id: null }, 201)
    }
    if (url === '/api/global-patterns/candidates' && init?.method === 'POST') {
      captured.globalCandidate = JSON.parse(String(init.body)) as Record<string, unknown>
      return jsonResponse({ id: 'cand-new-1', status: 'pending_approval' }, 201)
    }
    return jsonResponse({ items: [] })
  })

  const api = new ApiClient()
  await api.session()
  const wrapper = mount(LayerContributeForm, { props: { api, agents, rules } })
  await flushPromises()

  // 1. LLMWiki destination lists ONLY writable companies (excludes Empresa Solo Lectura) and attaches created original source + submission_id.
  const companyOptions = wrapper.findAll('select[name="target-company"] option').map((o) => o.text())
  expect(companyOptions.some((t) => t.includes('Empresa A'))).toBe(true)
  expect(companyOptions.some((t) => t.includes('Empresa Solo Lectura'))).toBe(false)

  await wrapper.get('select[name="record-kind"]').setValue('decision')
  await wrapper.get('input[name="entry-title"]').setValue('Decisión privada Empresa A')
  await wrapper.get('textarea[name="entry-body"]').setValue('Regla aprobada de Empresa A.')
  await wrapper.get('select[name="entry-epistemic-kind"]').setValue('decision')
  await wrapper.get('textarea[name="source-body"]').setValue('Acta original de Empresa A')
  await wrapper.get('form[name="layer-contribute-form"]').trigger('submit')
  await flushPromises()

  expect(captured.source).toMatchObject({ body: 'Acta original de Empresa A' })
  expect(captured.record).toMatchObject({
    kind: 'decision',
    epistemic_kind: 'decision',
    source_ids: ['src-new-1'],
  })
  expect(typeof captured.record?.submission_id).toBe('string')

  // 2. DepthWiki privado destination does NOT require company.
  await wrapper.get('select[name="target-layer"]').setValue('depthwiki_private')
  await flushPromises()
  expect(wrapper.find('select[name="target-company"]').exists()).toBe(false)
  await wrapper.get('input[name="entry-title"]').setValue('Forma de trabajo del agente')
  await wrapper.get('textarea[name="entry-body"]').setValue('Siempre validar supuestos primero.')
  await wrapper.get('form[name="layer-contribute-form"]').trigger('submit')
  await flushPromises()
  expect(captured.privateEntry).toMatchObject({
    title: 'Forma de trabajo del agente',
    body_markdown: 'Siempre validar supuestos primero.',
  })

  // 3. DepthWiki global requires confirming no private info before enabling submit.
  await wrapper.get('select[name="target-layer"]').setValue('depthwiki_global')
  await flushPromises()
  const submitBtn = wrapper.get('button[type="submit"]')
  expect(submitBtn.attributes('disabled')).toBeDefined()

  await wrapper.get('input[name="entry-title"]').setValue('Patrón transversal limpio')
  await wrapper.get('textarea[name="entry-body"]').setValue('Usar transacciones cortas.')
  await wrapper.get('input[name="global-sanitization-note"]').setValue('Anonimizado por completo')
  await wrapper.get('input[name="confirm-no-private-info"]').setValue(true)
  await flushPromises()
  expect(submitBtn.attributes('disabled')).toBeUndefined()
  await wrapper.get('form[name="layer-contribute-form"]').trigger('submit')
  await flushPromises()

  expect(captured.globalCandidate).toMatchObject({
    title: 'Patrón transversal limpio',
    contains_private_or_company_info: false,
    sanitization_note: 'Anonimizado por completo',
  })
  expect(wrapper.text()).toContain('pendiente de revisión por un aprobador designado')
  wrapper.unmount()
})
