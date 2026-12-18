// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { createApp } from 'vue'
import { createMemoryHistory, createRouter } from 'vue-router'

let app
let router

const titoli = () => [...document.querySelectorAll('.card h3')].map(e => e.textContent)

beforeEach(async () => {
  vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, status: 200, text: async () => '{}' })))
  window.scrollTo = vi.fn()
  vi.resetModules()
  document.body.innerHTML = '<div id="app"></div>'
  const { default: App } = await import('../src/App.vue')
  const { default: Vista } = await import('../src/views/ImpostazioniView.vue')
  router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/impostazioni/:sezione?', component: Vista }, { path: '/:altro(.*)', component: { render: () => null } }] })
  await router.push('/impostazioni')
  app = createApp(App).use(router)
  app.mount('#app')
  await router.isReady()
})

afterEach(() => {
  app.unmount()
  vi.unstubAllGlobals()
})

it('ogni voce del menu apre solo le sue impostazioni, senza perderne nessuna', async () => {
  const voci = [...document.querySelectorAll('.voce-menu')].map(a => a.getAttribute('href'))
  expect(voci).toHaveLength(5)
  expect(titoli()).toEqual([])
  const viste = []
  for (const v of voci) {
    await router.push(v)
    await vi.waitFor(() => expect(titoli().length).toBeGreaterThan(1))
    expect(document.querySelector('.nav .router-link-active').textContent.trim()).toBe('Impostazioni')
    viste.push(...titoli())
    await router.push('/impostazioni')
    await vi.waitFor(() => expect(titoli()).toEqual([]))
  }
  expect(new Set(viste).size).toBe(13)
  expect(viste).toHaveLength(13)
})

it('una sezione inesistente mostra il menu', async () => {
  await router.push('/impostazioni/constructor')
  await vi.waitFor(() => expect(document.querySelectorAll('.voce-menu')).toHaveLength(5))
})
