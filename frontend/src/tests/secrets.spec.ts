import { flushPromises, mount } from '@vue/test-utils'
import { expect, test, vi } from 'vitest'
import App from '../App.vue'
import { jsonResponse } from './setup'

test('clears the fictitious value on every submission and never echoes it', async () => {
  const canary = 'SIPI-SYNTHETIC-CANARY-NOT-A-REAL-SECRET'
  const spies = (['log', 'error', 'warn', 'info', 'debug'] as const).map(method => vi.spyOn(console, method))
  let unavailable = false
  const fetchMock = vi.fn<typeof fetch>(async (input, init) => {
    if (String(input) === '/api/session') return jsonResponse({
      user: { id: 'creator', username: 'creator', role: 'programmer' }, csrf_token: 'fixture-csrf',
    })
    if (String(input) === '/api/secrets') {
      expect(new Headers(init?.headers).get('X-CSRF-Token')).toBe('fixture-csrf')
      expect(JSON.parse(String(init?.body))).toEqual({ name: 'fictitious', value: canary })
      return unavailable
        ? jsonResponse({ code: 'local_vault_unavailable', message: canary }, 503)
        : jsonResponse({ name: 'fictitious', state: 'created' }, 201)
    }
    return jsonResponse({items: []})
  })
  vi.stubGlobal('fetch',fetchMock)
  const app = mount(App)
  try {
    await flushPromises()
    await app.findAll('button').find(button => button.text() === 'Create local secret')!.trigger('click')
    const form=app.get('form[name=secret-create]')
    const value=form.get('input[type=password]')
    const field=value.element as HTMLInputElement
    await value.setValue(canary)
    ;(form.element as HTMLFormElement).requestSubmit()
    expect(field.value).toBe('')
    await form.get('input[name=name]').setValue('fictitious')
    for (const failure of [false,true]) {
      unavailable=failure
      await value.setValue(canary)
      await form.trigger('submit')
      expect(field.value).toBe('')
      await flushPromises()
      expect(app.text()).toContain(failure ? 'Windows vault is unavailable.' : 'Secret created locally.')
      expect(app.text()).not.toContain(canary)
    }
    expect(JSON.stringify({...localStorage,...sessionStorage})).not.toContain(canary)
    for (const spy of spies) expect(JSON.stringify(spy.mock.calls)).not.toContain(canary)
  } finally {
    app.unmount()
    for (const spy of spies) spy.mockRestore()
  }
})
