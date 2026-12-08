import { flushPromises, mount } from '@vue/test-utils'
import { expect, test, vi } from 'vitest'
import App from '../App.vue'
import { jsonResponse } from './setup'

test('lists approved global patterns with escaped text, submits candidate, and handles designated approver flow', async () => {
  const approvedPatterns = [
    {
      id: 'gp-001',
      title: 'Idempotency keys before commit',
      body_markdown: 'Always persist submission_id atomically <script>alert("xss")</script>.',
      epistemic_kind: 'verified_fact',
      published_at: '2026-12-07T00:00:00Z',
      version: 1,
      status: 'approved',
    },
  ]
  const candidates = [
    {
      id: 'cand-pending-1',
      title: 'Pending generalized pattern',
      generalized_body: 'Pending generalized body',
      epistemic_kind: 'decision',
      submitted_by: 'one',
      submitted_at: '2026-12-07T00:00:00Z',
      contains_private_or_company_info: false,
      status: 'pending_approval',
      sanitization_note: 'Reviewed manually; no client data.',
    },
  ]
  let approverAllowed = false

  const fetchMock = vi.fn<typeof fetch>(async (input, init) => {
    const url = String(input)
    if (url === '/api/session') {
      return jsonResponse({
        user: { id: 'one', username: 'one', role: 'programmer' },
        csrf_token: 'fixture-csrf',
      })
    }
    if (url === '/api/wikis') return jsonResponse({ items: [] })
    if (url.startsWith('/api/global-patterns/candidates') && (!init?.method || init.method === 'GET')) {
      return approverAllowed
        ? jsonResponse({ items: candidates })
        : jsonResponse({ code: 'forbidden', message: 'Operation not permitted.' }, 403)
    }
    if (url === '/api/global-patterns/candidates' && init?.method === 'POST') {
      expect(new Headers(init.headers).get('X-CSRF-Token')).toBe('fixture-csrf')
      const body = JSON.parse(String(init.body))
      expect(body.title).toBe('New generalized candidate')
      expect(body.contains_private_or_company_info).toBe(false)
      return jsonResponse({
        id: 'cand-created-1',
        ...body,
        submitted_by: 'one',
        submitted_at: '2026-12-07T00:01:00Z',
        status: 'pending_approval',
      }, 201)
    }
    if (url === '/api/global-patterns/candidates/cand-pending-1/decision' && init?.method === 'POST') {
      expect(new Headers(init.headers).get('X-CSRF-Token')).toBe('fixture-csrf')
      const body = JSON.parse(String(init.body))
      expect(body.decision).toBe('approved')
      expect(body.confirmed_no_private_info).toBe(true)
      approvedPatterns.push({
        id: 'gp-002',
        title: 'Pending generalized pattern',
        body_markdown: 'Pending generalized body',
        epistemic_kind: 'decision',
        published_at: '2026-12-07T00:02:00Z',
        version: 1,
        status: 'approved',
      })
      return jsonResponse({ decision: 'approved', pattern_id: 'gp-002' }, 200)
    }
    if (url.startsWith('/api/global-patterns')) {
      return jsonResponse({ items: approvedPatterns })
    }
    return jsonResponse({ items: [] })
  })

  vi.stubGlobal('fetch', fetchMock)
  const app = mount(App)
  try {
    await flushPromises()
    const navBtn = app.findAll('button').find(b => b.text() === 'Global patterns')
    expect(navBtn).toBeDefined()
    await navBtn!.trigger('click')
    await flushPromises()

    // Approved pattern renders with escaped HTML (zero script tags).
    expect(app.text()).toContain('Idempotency keys before commit')
    expect(app.text()).toContain('<script>alert("xss")</script>')
    expect(app.find('script').exists()).toBe(false)

    // Non-approver sees generic notice and NO private/pending candidate list.
    expect(app.text()).not.toContain('Pending generalized body')

    // Submit a new candidate via CSRF-protected form.
    const form = app.get('form[name=global-candidate-create]')
    await form.get('input[name=title]').setValue('New generalized candidate')
    await form.get('textarea[name=generalized_body]').setValue('Generalized safe checklist')
    await form.get('input[name=sanitization_note]').setValue('No company or private data')
    await form.get('input[name=contains_private_or_company_info]').setValue(false)
    await form.trigger('submit')
    await flushPromises()
    expect(app.text()).toContain('Candidate submitted for global publication review.')

    // Switch to designated approver and load candidates for approval.
    approverAllowed = true
    const loadBtn = app.findAll('button').find(b => b.text() === 'Load pending candidates')
    expect(loadBtn).toBeDefined()
    await loadBtn!.trigger('click')
    await flushPromises()
    expect(app.text()).toContain('Pending generalized pattern')

    const approveForm = app.get('form[name=candidate-decision-cand-pending-1]')
    await approveForm.get('input[name=confirmed_no_private_info]').setValue(true)
    await approveForm.get('input[name=reason]').setValue('Verified generalized and clean')
    await approveForm.trigger('submit')
    await flushPromises()

    expect(app.text()).toContain('gp-002')
  } finally {
    app.unmount()
  }
})
