import { flushPromises, mount } from '@vue/test-utils'
import { beforeEach, expect, test, vi } from 'vitest'
import { ApiClient } from '../api'
import type { MemoryMapSnapshot, RecordDetail, User } from '../types'
import MemoryMapView from '../views/MemoryMapView.vue'
import { jsonResponse } from './setup'

const programmer: User = { id: 'one', username: 'dev-one', role: 'programmer' }

const snapshotFixture = (canReview: boolean): MemoryMapSnapshot => ({
  agents: [
    {
      wiki_id: 'wiki-a',
      agent_id: 'agent-a',
      agent_name: 'Agente A',
      port: 8101,
      companies: [
        { company_id: 'empresa-a', display_name: 'Empresa A', can_write: true },
        { company_id: 'empresa-vacia', display_name: 'Empresa Vacía', can_write: false },
      ],
    },
    {
      wiki_id: 'wiki-b',
      agent_id: 'agent-b',
      agent_name: 'Agente B',
      port: 8102,
      companies: [],
    },
  ],
  layer_rules: [
    {
      layer_key: 'llmwiki_company',
      title: 'LLMWiki por empresa',
      criteria_summary: 'Lógica privada por empresa.',
      examples_text: 'RFDs de clientes.',
      updated_by: null,
      updated_at: '2026-12-08T00:00:00Z',
    },
    {
      layer_key: 'depthwiki_private',
      title: 'DepthWiki privado',
      criteria_summary: 'Lógica operativa propia del agente.',
      examples_text: 'Flujos del agente.',
      updated_by: null,
      updated_at: '2026-12-08T00:00:00Z',
    },
    {
      layer_key: 'depthwiki_global',
      title: 'DepthWiki global',
      criteria_summary: 'Patrones aprobados y generalizados.',
      examples_text: 'Guías transversales.',
      updated_by: null,
      updated_at: '2026-12-08T00:00:00Z',
    },
  ],
  global_summary: { approved_count: 1, can_review_candidates: canReview },
  nexus_boundary: { mediation_mode: 'manual_pilot_approval', live_integration_enabled: false },
})

const conflictedDetail: RecordDetail = {
  id: 'rec-a-1',
  wiki_id: 'wiki-a',
  company_id: 'empresa-a',
  kind: 'decision',
  title: 'Política comercial Empresa A',
  project_id: 'proj-alfa',
  client_id: null,
  head_revision_id: 'rev-1',
  generation: 2,
  state: 'conflicted',
  revision: {
    id: 'rev-1',
    record_id: 'rec-a-1',
    parent_revision_id: null,
    body_markdown: 'Contenido privado de Empresa A <script>xss()</script>',
    author_id: 'one',
    created_at: '2026-12-08T00:00:00Z',
    epistemic_kind: 'decision',
  },
  sources: [],
  links: [],
  review: null,
}

const fetchMock = vi.fn<typeof fetch>()

beforeEach(() => {
  fetchMock.mockReset()
  vi.stubGlobal('fetch', fetchMock)
})

test('expands LLMWiki company boxes, shows conflicted record detail, empty company state, and atomically replaces context across layers', async () => {
  const privateItems = [
    {
      id: 'pe-1',
      owner_agent_id: 'agent-a',
      company_id: null,
      project_id: null,
      title: 'Checklist operativo Agente A',
      body_markdown: 'Revisar supuestos antes de estimar.',
      epistemic_kind: 'decision',
      origin_kind: 'ui_contribution',
      origin_ref: 'guia-agente-a',
      author_id: 'one',
      created_at: '2026-12-08T00:00:00Z',
      state: 'active',
      review_status: 'unreviewed',
    },
  ]

  fetchMock.mockImplementation(async (input, init) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: programmer, csrf_token: 'tok' })
    if (url === '/api/memory-map') return jsonResponse(snapshotFixture(false))
    if (url.startsWith('/api/wikis/wiki-a/companies/empresa-a/records')) {
      return jsonResponse({ items: [conflictedDetail] })
    }
    if (url.startsWith('/api/wikis/wiki-a/companies/empresa-vacia/records')) {
      return jsonResponse({ items: [] })
    }
    if (url === '/api/wikis/wiki-a/records/rec-a-1') {
      return jsonResponse(conflictedDetail)
    }
    if (url.startsWith('/api/wikis/wiki-a/private-experiences') && (!init?.method || init.method === 'GET')) {
      return jsonResponse({ items: privateItems })
    }
    if (url === '/api/wikis/wiki-a/private-experiences' && init?.method === 'POST') {
      const body = JSON.parse(String(init.body))
      const created = {
        id: 'pe-2',
        owner_agent_id: 'agent-a',
        company_id: null,
        project_id: null,
        ...body,
        origin_kind: 'ui_contribution',
        author_id: 'one',
        created_at: '2026-12-08T00:10:00Z',
        state: 'active',
        review_status: 'unreviewed',
      }
      privateItems.push(created)
      return jsonResponse(created, 201)
    }
    if (url.startsWith('/api/wikis/wiki-b/private-experiences')) {
      return jsonResponse({ items: [] })
    }
    if (url.startsWith('/api/global-patterns')) {
      return jsonResponse({
        items: [
          {
            id: 'gp-1',
            title: 'Patrón transversal de idempotencia',
            body_markdown: 'Usar claves de envío atómicas.',
            epistemic_kind: 'verified_fact',
            published_at: '2026-12-08T00:00:00Z',
            version: 1,
            status: 'approved',
          },
        ],
      })
    }
    return jsonResponse({ items: [] })
  })

  const api = new ApiClient()
  await api.session()
  const wrapper = mount(MemoryMapView, { props: { api, user: programmer } })
  await flushPromises()

  // 1. Expand LLMWiki of Agente A -> shows company boxes and conflicted record in Empresa A.
  await wrapper.findAll('.box-llmwiki')[0].trigger('click')
  await flushPromises()
  expect(wrapper.find('.diagram-frame').exists()).toBe(true)
  // The detail floats over the map and can be closed.
  expect(wrapper.find('dialog[open] .inspector-box').exists()).toBe(true)
  await wrapper.get('dialog .close-inspector').trigger('click')
  expect(wrapper.find('dialog').exists()).toBe(false)
  await wrapper.findAll('.box-llmwiki')[0].trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('Empresas autorizadas')
  expect(wrapper.text()).toContain('Política comercial Empresa A')
  expect(wrapper.text()).toContain('Conflicto pendiente')

  // Open detail and verify escaped rendering (no <script> DOM tag).
  const detailBtn = wrapper.findAll('button').find((b) => b.text() === 'Ver detalle')
  await detailBtn!.trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('Contenido privado de Empresa A <script>xss()</script>')
  expect(wrapper.find('script').exists()).toBe(false)

  // Switch to Empresa Vacía -> shows explicit empty state and removes Empresa A's record.
  const emptyCompanyBtn = wrapper
    .findAll('.company-card')
    .find((b) => b.text().includes('Empresa Vacía'))
  await emptyCompanyBtn!.trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('No hay registros en esta empresa.')
  expect(wrapper.text()).not.toContain('Política comercial Empresa A')

  // Switch to LLMWiki of Agente B (no authorized companies) -> explicit empty companies state.
  await wrapper.findAll('.box-llmwiki')[1].trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('No hay empresas autorizadas en este agente.')

  // 2. Switch to DepthWiki privado of Agente A -> replaces LLMWiki inspector cleanly + allows creating agent logic without company.
  await wrapper.findAll('.box-private')[0].trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('Checklist operativo Agente A')
  expect(wrapper.text()).not.toContain('No hay empresas autorizadas en este agente.')

  const privForm = wrapper.get('form[name="private-experience-create"]')
  await privForm.get('input[name="private-title"]').setValue('Nueva regla operativa A')
  await privForm.get('textarea[name="private-body"]').setValue('Paso 1: comprobar dependencias.')
  await privForm.trigger('submit')
  await flushPromises()
  expect(wrapper.text()).toContain('Nueva regla operativa A')

  // Empty state on Agente B DepthWiki privado.
  await wrapper.findAll('.box-private')[1].trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('No hay experiencias privadas registradas para este agente.')

  // 3. Switch to DepthWiki global -> replaces private inspector, shows approved pattern, hides approver queue for non-approver.
  await wrapper.get('.box-global').trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('Patrón transversal de idempotencia')
  expect(wrapper.text()).not.toContain('Cola de aprobación global')
  expect(wrapper.text()).not.toContain('Checklist operativo Agente A')
  wrapper.unmount()
})

test('shows global candidate review queue inside DepthWiki global box ONLY for designated approvers', async () => {
  fetchMock.mockImplementation(async (input) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: programmer, csrf_token: 'tok' })
    if (url === '/api/memory-map') return jsonResponse(snapshotFixture(true))
    if (url.startsWith('/api/global-patterns/candidates')) {
      return jsonResponse({
        items: [
          {
            id: 'cand-1',
            title: 'Candidato pendiente',
            generalized_body: 'Cuerpo generalizado.',
            epistemic_kind: 'decision',
            submitted_by: 'one',
            submitted_at: '2026-12-08T00:00:00Z',
            contains_private_or_company_info: false,
            status: 'pending_approval',
            sanitization_note: 'Sin datos privados.',
          },
        ],
      })
    }
    if (url.startsWith('/api/global-patterns')) return jsonResponse({ items: [] })
    return jsonResponse({ items: [] })
  })

  const api = new ApiClient()
  await api.session()
  const wrapper = mount(MemoryMapView, { props: { api, user: programmer } })
  await flushPromises()

  await wrapper.get('.box-global').trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('No hay patrones globales aprobados.')
  expect(wrapper.text()).toContain('Cola de aprobación global (aprobador designado)')

  const loadCandidatesBtn = wrapper
    .findAll('button')
    .find((b) => b.text() === 'Cargar propuestas pendientes')
  await loadCandidatesBtn!.trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('Candidato pendiente')
  wrapper.unmount()
})

test('allows historical consultation on read-only inactive agents while disabling inspector write forms and excluding them from contribute form', async () => {
  const mixedSnapshot: MemoryMapSnapshot = {
    ...snapshotFixture(false),
    agents: [
      {
        wiki_id: 'wiki-active',
        agent_id: 'agent-active',
        agent_name: 'Agente Activo',
        port: 8105,
        connection_type: 'a2a',
        nexus_status: 'active',
        read_only: false,
        companies: [{ company_id: 'empresa-a', display_name: 'Empresa A', can_write: true }],
      },
      {
        wiki_id: 'wiki-revoked',
        agent_id: 'agent-revoked',
        agent_name: 'Agente Revocado',
        port: null,
        connection_type: 'cli',
        nexus_status: 'revoked',
        read_only: true,
        companies: [{ company_id: 'empresa-a', display_name: 'Empresa A', can_write: false }],
      },
    ],
    nexus_sync_warning: null,
    has_inactive_agents: true,
  }

  fetchMock.mockImplementation(async (input) => {
    const url = String(input)
    if (url === '/api/session') return jsonResponse({ user: programmer, csrf_token: 'tok' })
    if (url.startsWith('/api/memory-map')) return jsonResponse(mixedSnapshot)
    if (url.startsWith('/api/wikis/wiki-revoked/private-experiences')) {
      return jsonResponse({
        items: [
          {
            id: 'pe-hist-1',
            owner_agent_id: 'agent-revoked',
            company_id: null,
            project_id: null,
            title: 'Experiencia histórica preservada',
            body_markdown: 'Sigue visible tras revocación.',
            epistemic_kind: 'verified_fact',
            origin_kind: 'ui_contribution',
            origin_ref: 'hist-01',
            author_id: 'one',
            created_at: '2026-12-08T00:00:00Z',
            state: 'active',
            review_status: 'unreviewed',
          },
        ],
      })
    }
    return jsonResponse({ items: [] })
  })

  const api = new ApiClient()
  await api.session()
  const wrapper = mount(MemoryMapView, { props: { api, user: programmer } })
  await flushPromises()

  // Open DepthWiki privado of the revoked read-only agent
  await wrapper.findAll('.box-private')[1].trigger('click')
  await flushPromises()
  expect(wrapper.text()).toContain('Experiencia histórica preservada')
  expect(wrapper.text()).toContain('Agente en modo solo lectura')

  const titleInput = wrapper.get<HTMLInputElement>('form[name="private-experience-create"] input[name="private-title"]')
  const submitBtn = wrapper.get<HTMLButtonElement>('form[name="private-experience-create"] button[type="submit"]')
  expect(titleInput.element.disabled).toBe(true)
  expect(submitBtn.element.disabled).toBe(true)

  // Open Aportar conocimiento -> read-only agent MUST be excluded from selectable agents
  const contributeBtn = wrapper.findAll('button').find((b) => b.text() === 'Aportar conocimiento')
  await contributeBtn!.trigger('click')
  await flushPromises()

  const targetOptions = wrapper.findAll('select[name="target-wiki"] option').map((o) => o.text())
  expect(targetOptions.some((label) => label.includes('Agente Activo'))).toBe(true)
  expect(targetOptions.some((label) => label.includes('Agente Revocado'))).toBe(false)
  wrapper.unmount()
})
