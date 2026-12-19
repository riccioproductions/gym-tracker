// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest'
import { createApp, h, KeepAlive, nextTick } from 'vue'

let serieExtra
let rispostaDettaglio
let app
let senzaRete

const ESERCIZIO = { id: 12, serie: 2, ripetizioniTarget: 8, carico: 50, unilaterale: false, esercizio: { id: 1, nome: 'Panca' } }
const allenamento = () => ({ id: 5, giorno: { id: 3, nome: 'A' }, dataInizio: new Date().toISOString(), stato: 'IN_CORSO', serieExtra })

function rispondi(url, metodo) {
  const [percorso, parametri] = url.split('?')
  if (percorso === '/api/allenamenti/in-corso') return allenamento()
  if (percorso === '/api/allenamenti/5') return rispostaDettaglio()
  if (percorso === '/api/giorni/3/esercizi') return [ESERCIZIO]
  if (percorso === '/api/allenamenti/5/serie-extra/12') {
    serieExtra = { 12: Number(new URLSearchParams(parametri).get('quantita')) }
    return serieExtra
  }
  if (percorso.startsWith('/api/storico/ultima-volta')) return {}
  if (percorso === '/api/allenamenti/5/serie' && metodo === 'POST') return { id: 1, esercizioGiorno: { id: 12 }, numeroSerie: 1, lato: null }
  if (percorso === '/api/push/recupero/stato') return { stato: 'fermo' }
  return []
}

const righe = () => [...document.querySelectorAll('.serie-n')].map(e => e.textContent)
const attendiRighe = n => vi.waitFor(() => expect(righe()).toHaveLength(n))
const richieste = percorso => fetch.mock.calls.filter(([p]) => p.split('?')[0] === percorso).length

async function monta() {
  document.body.innerHTML = '<div id="app"></div>'
  vi.resetModules()
  const { default: Vista } = await import('../src/views/AllenamentoView.vue')
  const { avviaCoda } = await import('../src/composables/useCoda')
  avviaCoda()
  app = createApp({ render: () => h(KeepAlive, null, [h(Vista)]) })
  app.component('RouterLink', { render: () => null })
  app.mount('#app')
}

async function tornaInPrimoPiano() {
  const prima = richieste('/api/push/recupero/stato')
  document.dispatchEvent(new Event('visibilitychange'))
  await vi.waitFor(() => expect(richieste('/api/push/recupero/stato')).toBe(prima + 1))
  await nextTick()
}

beforeEach(async () => {
  localStorage.clear()
  localStorage.setItem('gt_token', '"t"')
  senzaRete = false
  serieExtra = {}
  rispostaDettaglio = allenamento
  vi.stubGlobal('fetch', vi.fn(async (percorso, o) => {
    if (senzaRete === 'nas spento') return { ok: false, status: 530, text: async () => 'error code: 1033' }
    if (senzaRete) throw new Error('offline')
    const dati = await rispondi(percorso, o.method)
    return { ok: true, status: 200, text: async () => JSON.stringify(dati) }
  }))
  window.scrollTo = () => {}
  await monta()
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

it.each([true, 'nas spento'])("senza server (%s) l'allenamento si riapre dalla copia con le serie già spuntate", async caso => {
  senzaRete = caso
  document.querySelector('[aria-label="Segna come fatta"]').click()
  await attendiRighe(1)
  app.unmount()
  await monta()
  await attendiRighe(1)
  expect(righe()).toEqual(['Serie 2'])
  expect(document.body.textContent).toContain('1 di 2 serie')
  await vi.waitFor(() => expect(document.body.textContent).toContain('1 modifica salvata sul telefono'), { timeout: 3000 })
})

it('senza rete e senza allenamento in corso spiega cosa serve', async () => {
  app.unmount()
  localStorage.removeItem('gt_allenamento')
  senzaRete = true
  await monta()
  await vi.waitFor(() => expect(document.body.textContent).toContain('non c\'è ancora una copia delle schede'))
})

it("terminare con il recupero in corso ne cancella la notifica", async () => {
  document.querySelector('[aria-label="Segna come fatta"]').click()
  await vi.waitFor(() => expect(fetch.mock.calls.some(([p, o]) => p === '/api/push/recupero' && o.method === 'POST')).toBe(true))
  document.querySelector('#btn-termina').click()
  const { chiudiConferma } = await import('../src/composables/useUi')
  chiudiConferma(true)
  await vi.waitFor(() => expect(fetch.mock.calls.filter(([p]) => p === '/api/push/recupero').at(-1)[1].method).toBe('DELETE'))
  await vi.waitFor(() => expect(richieste('/api/allenamenti/5/termina')).toBe(1))
})

it('con il server spento si avvia, si aggiunge una serie e si termina', async () => {
  app.unmount()
  localStorage.removeItem('gt_allenamento')
  localStorage.setItem('gt_scheda', '7')
  localStorage.setItem('gt_schede', JSON.stringify({
    schede: [{ id: 7, nome: 'Forza', giorni: [{ id: 4, nome: 'B', ordine: 2, esercizi: [] }, { id: 3, nome: 'A', ordine: 1, esercizi: [ESERCIZIO] }] }],
    ultime: { 3: { 12: [{ ripetizioniEffettuate: 8, caricoEffettivo: 50 }] } }
  }))
  senzaRete = 'nas spento'
  await monta()
  await vi.waitFor(() => expect(document.querySelector('.prossimo h2')?.textContent).toBe('A'))
  const premi = testo => [...document.querySelectorAll('button')].find(b => b.textContent.trim() === testo).click()
  premi('Cambia scheda o giorno')
  await nextTick()
  expect([...document.querySelectorAll('.scelta')].map(b => b.textContent)).toEqual(['A', 'B'])
  premi('Avvia allenamento')
  await attendiRighe(2)
  expect(document.body.textContent).toContain('Ultima volta: 8×50 kg')
  premi('+ Serie')
  await attendiRighe(3)
  document.querySelector('[aria-label="Segna come fatta"]').click()
  await attendiRighe(2)
  document.querySelector('#btn-termina').click()
  const { chiudiConferma } = await import('../src/composables/useUi')
  chiudiConferma(true)
  await vi.waitFor(() => expect(document.body.textContent).toContain('1 allenamento salvato sul telefono'))
  expect(document.body.textContent).toContain('Questa settimana')
  expect(document.querySelector('.settimana .fatto.oggi')).not.toBe(null)
  const { coda } = await import('../src/composables/useCoda')
  expect(coda.value.map(op => op.tipo)).toEqual(['avvia', 'extra', 'serie', 'termina'])
  expect(new Set(coda.value.map(op => op.allenamentoId)).size).toBe(1)
})

it("l'anteprima mostra i carichi e si allunga a richiesta", async () => {
  app.unmount()
  localStorage.removeItem('gt_allenamento')
  const esercizi = [50, 22.5, null, 0, 80].map((carico, i) => ({ ...ESERCIZIO, id: 20 + i, ordine: i, carico, esercizio: { id: i, nome: `E${i}` } }))
  localStorage.setItem('gt_schede', JSON.stringify({ schede: [{ id: 7, nome: 'Forza', giorni: [{ id: 3, nome: 'A', ordine: 1, esercizi }] }], ultime: {} }))
  senzaRete = true
  await monta()
  const voci = () => [...document.querySelectorAll('.anteprima li')].map(li => [...li.querySelectorAll('span')].map(s => s.textContent).join(' '))
  await vi.waitFor(() => expect(voci()).toEqual(['E0 50 kg', 'E1 22.5 kg', 'E2']))
  const pulsante = document.querySelector('.espandi')
  expect(pulsante.textContent.trim()).toBe('Mostra tutti (5)')
  pulsante.click()
  await nextTick()
  expect(voci()).toEqual(['E0 50 kg', 'E1 22.5 kg', 'E2', 'E3 0 kg', 'E4 80 kg'])
  expect(pulsante.textContent.trim()).toBe('Mostra meno')
  pulsante.click()
  await nextTick()
  expect(voci()).toHaveLength(3)
})
