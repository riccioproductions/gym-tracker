// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest'

let serie
let prossimoId
let richieste
let rete
let c
let avviati
let chiamate

const risposta = (dati, status = 200) => ({ ok: status < 400, status, text: async () => (dati == null ? '' : JSON.stringify(dati)) })
const panca = (numero, rip = 8, car = 60) => ({ allenamentoId: 5, egId: 12, numero, lato: null, rip, car, nome: 'Panca' })
const viste = () => c.applicaSerie(serie, c.coda.value, 5)
const sulServer = () => serie.map(s => [s.numeroSerie, s.ripetizioniEffettuate])

function servi(percorso, o) {
  const corpo = o.body && JSON.parse(o.body)
  const url = new URL(percorso, 'http://x')
  chiamate.push(`${o.method} ${url.pathname.replace('/api/allenamenti', '')}`)
  if (url.pathname.includes('/avvia/')) {
    const codice = url.searchParams.get('codice')
    avviati[codice] ??= { id: 70 + Object.keys(avviati).length, giorno: { id: 3, nome: 'A' }, dataInizio: '2026-01-01T10:00:00', serieExtra: {} }
    return risposta(avviati[codice])
  }
  if (o.method === 'PUT') return risposta({})
  if (o.method === 'GET') return risposta(serie)
  if (o.method === 'DELETE') {
    const id = Number(percorso.split('/').pop())
    if (!serie.some(s => s.id === id)) return risposta({ messaggio: 'Serie non trovata' }, 400)
    serie = serie.filter(s => s.id !== id)
    return risposta(null)
  }
  let s = serie.find(x => x.numeroSerie === corpo.numeroSerie)
  if (!s) {
    s = { id: prossimoId++, esercizioGiorno: { id: corpo.esercizioGiornoId }, lato: corpo.lato, ...corpo }
    serie = [...serie, s]
  }
  return risposta(s)
}

async function apri() {
  vi.resetModules()
  c = await import('../src/composables/useCoda')
}

beforeEach(async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance', 'Date'] })
  localStorage.clear()
  localStorage.setItem('gt_token', '"t"')
  localStorage.setItem('gt_utente', '"anna"')
  serie = []
  avviati = {}
  chiamate = []
  prossimoId = 1
  richieste = []
  rete = 'ok'
  vi.stubGlobal('fetch', vi.fn(async (percorso, o) => {
    richieste.push(o.method)
    if (rete === 'assente') throw new Error('offline')
    const r = servi(percorso, o)
    if (rete === 'risposta persa') throw new Error('interrotta')
    return r
  }))
  await apri()
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

it("le serie fatte senza rete sopravvivono alla chiusura e partono in ordine con l'età giusta", async () => {
  rete = 'assente'
  c.registraSerie(panca(1))
  await c.svuotaCoda()
  vi.advanceTimersByTime(60000)
  c.registraSerie(panca(2, 7))
  await c.svuotaCoda()
  expect(viste()).toHaveLength(2)
  expect(c.senzaRete.value).toBe(true)
  await apri()
  expect(viste().map(s => s.numeroSerie)).toEqual([1, 2])
  rete = 'ok'
  expect(await c.svuotaCoda()).toBe(true)
  expect(sulServer()).toEqual([[1, 8], [2, 7]])
  expect(serie.map(s => s.secondiFa)).toEqual([60, 0])
})

it('se si perde solo la risposta la serie non si duplica', async () => {
  rete = 'risposta persa'
  c.registraSerie(panca(1))
  await c.svuotaCoda()
  expect(serie).toHaveLength(1)
  rete = 'ok'
  expect(await c.svuotaCoda()).toBe(true)
  expect(serie).toHaveLength(1)
})

it('correggere una serie di cui si era persa la risposta salva il valore nuovo', async () => {
  rete = 'risposta persa'
  c.registraSerie(panca(1, 8))
  await c.svuotaCoda()
  c.annullaSerie(5, viste()[0])
  c.registraSerie(panca(1, 10))
  rete = 'ok'
  expect(await c.svuotaCoda()).toBe(true)
  expect(sulServer()).toEqual([[1, 10]])
})

it("annullare durante l'invio toglie la serie dal server", async () => {
  let consegna
  fetch.mockImplementationOnce((p, o) => new Promise(r => { consegna = () => r(servi(p, o)) }))
  c.registraSerie(panca(1))
  c.annullaSerie(5, viste()[0])
  expect(viste()).toEqual([])
  consegna()
  expect(await c.svuotaCoda()).toBe(true)
  expect(serie).toEqual([])
})

it('una serie mai inviata si annulla senza contattare il server', async () => {
  rete = 'assente'
  c.registraSerie(panca(1))
  c.registraSerie(panca(2))
  await c.svuotaCoda()
  const prima = richieste.length
  c.annullaSerie(5, viste()[1])
  expect(richieste).toHaveLength(prima)
  expect(viste().map(s => s.numeroSerie)).toEqual([1])
})

it('annullare due volte la stessa serie del server non blocca la coda', async () => {
  rete = 'risposta persa'
  serie = [{ id: 9, esercizioGiorno: { id: 12 }, numeroSerie: 1, lato: null }]
  c.annullaSerie(5, serie[0])
  await c.svuotaCoda()
  rete = 'ok'
  expect(await c.svuotaCoda()).toBe(true)
  expect(serie).toEqual([])
})

it('un rifiuto del server scarta solo quella serie, una pagina di errore intermedia no', async () => {
  fetch.mockResolvedValueOnce(risposta({ messaggio: 'Allenamento non trovato' }, 400))
  c.registraSerie(panca(1))
  c.registraSerie(panca(2))
  expect(await c.svuotaCoda()).toBe(true)
  expect(sulServer()).toEqual([[2, 8]])
  fetch.mockResolvedValueOnce({ ok: false, status: 403, text: async () => '<html>' })
  c.registraSerie(panca(3))
  await Promise.resolve()
  await vi.advanceTimersByTimeAsync(3100)
  expect(sulServer()).toEqual([[2, 8], [3, 8]])
})

it('se la sessione scade la coda resta per lo stesso utente e non passa ad altri', async () => {
  fetch.mockResolvedValueOnce(risposta({ messaggio: 'Sessione scaduta' }, 401))
  c.registraSerie(panca(1))
  expect(await c.svuotaCoda()).toBe(false)
  localStorage.setItem('gt_token', '"t2"')
  localStorage.setItem('gt_utente', '"bruno"')
  await apri()
  expect(c.coda.value).toEqual([])
  localStorage.setItem('gt_utente', '"anna"')
  await apri()
  expect(c.coda.value).toHaveLength(1)
})

it('un allenamento intero fatto a server spento arriva completo, una volta sola e in ordine', async () => {
  rete = 'assente'
  const id = c.registraAvvio(c.nuovoCodice(), { id: 3, nome: 'A' })
  localStorage.setItem('gt_allenamento', JSON.stringify({ allenamento: { id }, serie: [], extra: {}, avvicinamento: {} }))
  c.registraSerie({ ...panca(1), allenamentoId: id })
  c.registraExtra({ allenamentoId: id, egId: 12, quantita: 1 })
  c.registraExtra({ allenamentoId: id, egId: 12, quantita: 2 })
  c.segnaAvvicinamento({ allenamentoId: id, egId: 12, indice: 0, fatta: true })
  await c.svuotaCoda()
  expect(c.applicaExtra({}, c.coda.value, id)).toEqual({ 12: 2 })
  rete = 'risposta persa'
  await c.svuotaCoda()
  expect(Object.keys(avviati)).toHaveLength(1)
  await apri()
  rete = 'ok'
  expect(await c.svuotaCoda()).toBe(true)
  expect(JSON.parse(localStorage.getItem('gt_allenamento'))).toMatchObject({ allenamento: { id: 70 }, serie: [{ numeroSerie: 1 }], avvicinamento: { avv_12_0: true } })
  c.registraFine(70, 'A')
  expect(await c.svuotaCoda()).toBe(true)
  expect(Object.keys(avviati)).toHaveLength(1)
  expect(chiamate.slice(-5)).toEqual(['POST /avvia/3', 'POST /70/serie', 'PUT /70/serie-extra/12', 'PUT /70/avvicinamento/12/0', 'PUT /70/termina'])
})

it('due allenamenti in attesa non si mescolano', async () => {
  rete = 'assente'
  for (const n of [1, 2]) {
    const id = c.registraAvvio(c.nuovoCodice(), { id: 3, nome: 'A' })
    c.registraSerie({ ...panca(n), allenamentoId: id })
    c.registraFine(id, 'A')
  }
  await c.svuotaCoda()
  rete = 'ok'
  expect(await c.svuotaCoda()).toBe(true)
  expect(chiamate).toEqual(['POST /avvia/3', 'POST /70/serie', 'PUT /70/termina', 'POST /avvia/3', 'POST /71/serie', 'PUT /71/termina'])
})

it('gli errori del server non fanno mai perdere i dati, un avvio rifiutato toglie solo il suo allenamento', async () => {
  const guasto = () => Promise.resolve(risposta({ messaggio: 'Errore interno. Riprova più tardi.' }, 500))
  const normale = fetch.getMockImplementation()
  fetch.mockImplementation(guasto)
  const id = c.registraAvvio(c.nuovoCodice(), { id: 3, nome: 'A' })
  c.registraSerie({ ...panca(1), allenamentoId: id })
  c.registraSerie(panca(2))
  for (let i = 0; i < 12; i++) await c.svuotaCoda()
  expect(c.coda.value).toHaveLength(3)
  fetch.mockImplementation(normale)
  fetch.mockResolvedValueOnce(risposta({ messaggio: 'Giorno non trovato' }, 400))
  expect(await c.svuotaCoda()).toBe(true)
  expect(sulServer()).toEqual([[2, 8]])
})
