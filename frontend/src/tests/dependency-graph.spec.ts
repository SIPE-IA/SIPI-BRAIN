import { flushPromises, mount } from '@vue/test-utils'
import { expect, test, vi } from 'vitest'
import { ApiClient } from '../api'
import WikiView from '../views/WikiView.vue'
import { jsonResponse } from './setup'

test('dependencies tab renders catalog, impact with disputes, opens record/source, and degrades hybrid search cleanly on 503', async () => {
  const wiki = { id: 'wiki-one', agent_id: 'agent-one', name: 'Wiki' }
  const existingRecord = {
    id: 'rec-billing-01',
    wiki_id: wiki.id,
    title: 'Electronic invoice tax calculation and SRI rules',
    kind: 'decision',
    project_id: 'project-a',
    client_id: 'client-a',
    head_revision_id: 'rev-1',
    generation: 1,
    state: 'active',
  }

  const billingEntity = {
    id: 'ent-svc-billing',
    wiki_id: wiki.id,
    entity_type: 'service',
    canonical_key: 'svc/billing-api',
    name: 'Electronic Billing API',
    description: 'Issues IVA electronic invoices',
    client_id: null,
    project_id: null,
    company_id: null,
    epistemic_kind: 'verified_fact',
    state: 'active',
    source_ids: ['src-arch-1'],
    created_at: '2026-12-09T00:00:00Z',
    updated_at: '2026-12-09T00:00:00Z',
  }

  const fetchMock = vi.fn<typeof fetch>(async (input, init) => {
    const url = new URL(String(input), 'http://localhost')
    if (url.pathname.endsWith('/graph/entities') && (!init?.method || init.method === 'GET')) {
      return jsonResponse({ items: [billingEntity] })
    }
    if (url.pathname.endsWith('/graph/entities/ent-svc-billing')) {
      return jsonResponse({
        entity: billingEntity,
        outgoing_edges: [],
        incoming_edges: [],
        disputes: [],
        linked_records: [],
      })
    }
    if (url.pathname.endsWith('/graph/entities/ent-svc-billing/impact')) {
      return jsonResponse({
        root_entity_id: 'ent-svc-billing',
        direction: 'both',
        max_hops: 2,
        entities: [
          {
            entity_id: 'ent-sap-fi',
            entity_type: 'sap_integration',
            canonical_key: 'sap/fi-bapi-post',
            name: 'SAP FI BAPI Accounting',
            hop_distance: 2,
            source_ids: ['src-arch-1'],
          },
        ],
        edges: [
          {
            edge_id: 'edge-02',
            source_entity_id: 'ent-svc-billing',
            target_entity_id: 'ent-sap-fi',
            relation_type: 'integrates_with',
            hop_distance: 1,
            state: 'active',
            source_ids: ['src-arch-1'],
          },
        ],
        disputes: [
          {
            dispute_id: 'disp-1',
            edge_id: 'edge-02',
            proposed_target_entity_id: 'ent-sap-odata',
            note: 'Audit suggests SAP FI migrated to OData v2',
            original_source_ids: ['src-arch-1'],
            contradicting_source_ids: ['src-audit-2'],
            state: 'open',
            created_at: '2026-12-09T00:00:00Z',
          },
        ],
        linked_records: [
          {
            record_id: existingRecord.id,
            revision_id: existingRecord.head_revision_id,
            title: existingRecord.title,
            entity_id: 'ent-svc-billing',
            link_kind: 'documents',
            hop_distance: 0,
            source_ids: ['src-arch-1'],
          },
        ],
      })
    }
    if (url.pathname.endsWith('/hybrid-context')) {
      const payload = JSON.parse(String(init?.body ?? '{}'))
      if (payload.query === 'semantic-off') {
        return jsonResponse({ code: 'service_unavailable' }, 503)
      }
      return jsonResponse({
        semantic_status: 'enabled',
        records: [
          {
            record_id: existingRecord.id,
            revision_id: existingRecord.head_revision_id,
            title: existingRecord.title,
            origin: 'semantic',
            hop_distance: 0,
            source_ids: ['src-arch-1'],
          },
        ],
        entities: [
          {
            entity_id: 'ent-sap-fi',
            entity_type: 'sap_integration',
            canonical_key: 'sap/fi-bapi-post',
            name: 'SAP FI BAPI Accounting',
            hop_distance: 2,
            source_ids: ['src-arch-1'],
          },
        ],
        edges: [],
        disputes: [],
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
          body_markdown: 'Electronic billing computes IVA withholdings.',
          author_id: 'user',
          created_at: '2026-12-09',
          epistemic_kind: 'verified_fact',
        },
      })
    }
    if (url.pathname.endsWith('/sources/src-arch-1')) {
      return jsonResponse({
        id: 'src-arch-1',
        wiki_id: wiki.id,
        body: 'Immutable billing architecture source text.',
        content_hash: 'abc123',
        origin_kind: 'selected_text',
        origin_ref: 'fixture',
        project_id: 'project-a',
        contributor_id: 'user',
        received_at: '2026-12-09',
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
    // 1. Open Dependencies tab
    const navButtons = wrapper.findAll('nav[aria-label="Wiki tools"] button')
    const depsTab = navButtons.find(b => b.text() === 'Dependencies')
    expect(depsTab).toBeDefined()
    await depsTab!.trigger('click')
    await flushPromises()

    // 2. Catalog renders entity and selecting it runs impact analysis
    const entityList = wrapper.get('ul[aria-label="Technical entities"]')
    const billingBtn = entityList.findAll('button').find(b => b.text() === 'Electronic Billing API')
    expect(billingBtn).toBeDefined()
    await billingBtn!.trigger('click')
    await flushPromises()

    expect(wrapper.text()).toContain('SAP FI BAPI Accounting')
    // Open dispute rendered distinctly with both original and contradicting sources
    const disputeBox = wrapper.get('div[aria-label="Open dependency disputes"]')
    expect(disputeBox.text()).toContain('src-arch-1')
    expect(disputeBox.text()).toContain('src-audit-2')

    // 3. Hybrid context enabled path
    const hybridForm = wrapper.get('form[name=hybrid-context-form]')
    const hybridInput = hybridForm.get('input[name=hybrid-query]')
    await hybridInput.setValue('factura electronica IVA')
    await hybridForm.trigger('submit')
    await flushPromises()

    expect(wrapper.get('ul[aria-label="Hybrid context records"]').text()).toContain(existingRecord.title)
    expect(wrapper.get('ul[aria-label="Hybrid context entities"]').text()).toContain('SAP FI BAPI Accounting')

    // 4. Hybrid context 503 degradation announces alert while keeping structural catalog & impact visible
    await hybridInput.setValue('semantic-off')
    await hybridForm.trigger('submit')
    await flushPromises()
    const alert = wrapper.find('[role="alert"]')
    expect(alert.exists()).toBe(true)
    expect(alert.text()).toContain('Structural dependency catalog and impact analysis remain fully operational')
    expect(wrapper.get('ul[aria-label="Technical entities"]').text()).toContain('Electronic Billing API')

    // 5. Clicking a linked record navigates to Knowledge tab and opens the authorized record
    const linkedList = wrapper.get('ul[aria-label="Linked records"]')
    const openRecBtn = linkedList.findAll('button').find(b => b.text() === existingRecord.title)
    expect(openRecBtn).toBeDefined()
    await openRecBtn!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('Electronic billing computes IVA withholdings.')

    // 6. Switch back to Dependencies and click cited source -> opens immutable source
    await wrapper.findAll('nav[aria-label="Wiki tools"] button').find(b => b.text() === 'Dependencies')!.trigger('click')
    await flushPromises()
    const srcBtn = wrapper.get('ul[aria-label="Technical entities"]').findAll('button').find(b => b.text() === 'src-arch-1')
    expect(srcBtn).toBeDefined()
    await srcBtn!.trigger('click')
    await flushPromises()
    expect(wrapper.text()).toContain('Immutable billing architecture source text.')
  } finally {
    wrapper.unmount()
    vi.unstubAllGlobals()
  }
})
