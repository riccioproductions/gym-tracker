// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { createApp, h, KeepAlive, nextTick } from 'vue'

let serieExtra
let rispostaDettaglio
let app

const ESERCIZIO = { id: 12, serie: 2, ripetizioniTarget: 8, carico: 50, unilaterale: false, esercizio: { id: 1, nome: 'Panca' } }
const allenamento = () => ({ id: 5, giorno: { id: 3, nome: 'A' }, dataInizio: new Date().toISOString(), stato: 'IN_CORSO', serieExtra })

function rispondi(percorso, metodo) {
  if (percorso === '/api/allenamenti/in-corso') return allenamento()
  if (percorso === '/api/allenamenti/5') return rispostaDettaglio()
  if (percorso === '/api/giorni/3/esercizi') return [ESERCIZIO]
  if (percorso === '/api/allenamenti/5/serie-extra/12') {
    serieExtra = { 12: (serieExtra[12] || 0) + (metodo === 'POST' ? 1 : -1) }
    return serieExtra
  }
  if (percorso.startsWith('/api/storico/ultima-volta')) return {}
  if (percorso === '/api/push/recupero/stato') return { stato: 'fermo' }
  return []
}

const righe = () => [...document.querySelectorAll('.serie-n')].map(e => e.textContent)
const attendiRighe = n => vi.waitFor(() => expect(righe()).toHaveLength(n))
const richieste = percorso => fetch.mock.calls.filter(([p]) => p === percorso).length

async function tornaInPrimoPiano() {
  const prima = richieste('/api/push/recupero/stato')
  document.dispatchEvent(new Event('visibilitychange'))
  await vi.waitFor(() => expect(richieste('/api/push/recupero/stato')).toBe(prima + 1))
  await nextTick()
}

beforeEach(async () => {
  serieExtra = {}
  rispostaDettaglio = allenamento
  vi.stubGlobal('fetch', vi.fn(async (percorso, o) => {
    const dati = await rispondi(percorso, o.method)
    return { ok: true, status: 200, text: async () => JSON.stringify(dati) }
  }))
  window.scrollTo = () => {}
  document.body.innerHTML = '<div id="app"></div>'
  vi.resetModules()
  const { default: Vista } = await import('../src/views/AllenamentoView.vue')
  app = createApp({ render: () => h(KeepAlive, null, [h(Vista)]) })
  app.component('RouterLink', { render: () => null })
  app.mount('#app')
  await attendiRighe(2)
})

afterEach(() => {
  app.unmount()
  vi.unstubAllGlobals()
})

it("mostra e toglie le serie aggiunte da un'altra istanza", async () => {
  serieExtra = { 12: 1 }
  await tornaInPrimoPiano()
  expect(righe()).toEqual(['Serie 1', 'Serie 2', 'Serie 3'])
  serieExtra = {}
  await tornaInPrimoPiano()
  expect(righe()).toEqual(['Serie 1', 'Serie 2'])
})

it('una lettura vecchia non toglie una serie appena aggiunta', async () => {
  let consegna
  rispostaDettaglio = () => new Promise(r => { consegna = () => r({ ...allenamento(), serieExtra: {} }) })
  document.dispatchEvent(new Event('visibilitychange'))
  await vi.waitFor(() => expect(consegna).toBeTypeOf('function'))
  const aggiungi = [...document.querySelectorAll('button')].find(b => b.textContent.includes('Aggiungi serie') || b.textContent.trim() === '+ Serie')
  aggiungi.click()
  await attendiRighe(3)
  const prima = richieste('/api/push/recupero/stato')
  consegna()
  await vi.waitFor(() => expect(richieste('/api/push/recupero/stato')).toBe(prima + 1))
  await nextTick()
  expect(righe()).toHaveLength(3)
})
