// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest'

let server
let richieste
let senzaRete

const risposta = (dati, status = 200) => ({ ok: status < 400, status, text: async () => (dati ? JSON.stringify(dati) : '') })

async function apriIstanza() {
  vi.resetModules()
  localStorage.clear()
  localStorage.setItem('gt_token', '"t"')
  const a = await import('../src/composables/useAvvicinamento')
  const c = await import('../src/composables/useCoda')
  return {
    ...a, ...c,
    tocca: async (eg, i) => { vi.advanceTimersByTime(500); a.cambiaAvvicinamento(5, eg, i); await c.svuotaCoda() },
    fatte: () => a.avvFatte.value
  }
}

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance', 'Date'] })
  server = new Set()
  richieste = []
  senzaRete = false
  vi.stubGlobal('fetch', vi.fn(async (percorso, o) => {
    if (senzaRete) throw new Error('offline')
    richieste.push(`${o.method} ${percorso}`)
    const [, eg, indice] = percorso.match(/avvicinamento\/(\d+)\/(\d+)$/) ?? []
    if (o.method === 'PUT') server.add(`${eg}/${indice}`)
    if (o.method === 'DELETE') server.delete(`${eg}/${indice}`)
    if (o.method !== 'GET') return risposta(null)
    return risposta([...server].map(v => v.split('/').map(Number)).map(([esercizioGiornoId, i]) => ({ esercizioGiornoId, indice: i })))
  }))
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

it("la spunta e il suo annullamento si vedono dall'altra istanza", async () => {
  const a = await apriIstanza()
  const b = await apriIstanza()
  await a.tocca(12, 0)
  await a.tocca(12, 1)
  await b.caricaAvvicinamento(5)
  expect(b.fatte()).toEqual({ avv_12_0: true, avv_12_1: true })
  await b.tocca(12, 0)
  await a.caricaAvvicinamento(5)
  expect(a.fatte()).toEqual({ avv_12_1: true })
})

it('senza rete la spunta resta e parte quando la rete torna', async () => {
  const a = await apriIstanza()
  senzaRete = true
  await a.tocca(12, 0)
  expect(a.fatte()).toEqual({ avv_12_0: true })
  expect(server.size).toBe(0)
  senzaRete = false
  await vi.advanceTimersByTimeAsync(10100)
  expect(server.has('12/0')).toBe(true)
  expect(a.fatte()).toEqual({ avv_12_0: true })
  expect(a.coda.value).toEqual([])
})

it('se il server rifiuta la spunta torna com’era', async () => {
  const a = await apriIstanza()
  fetch.mockResolvedValueOnce(risposta({ messaggio: 'Non valida.' }, 400))
  await a.tocca(12, 0)
  expect(a.fatte()).toEqual({})
  expect(a.coda.value).toEqual([])
})

it('un doppio tocco invia una sola richiesta', async () => {
  const a = await apriIstanza()
  a.cambiaAvvicinamento(5, 12, 0)
  a.cambiaAvvicinamento(5, 12, 0)
  await a.svuotaCoda()
  expect(richieste).toEqual(['PUT /api/allenamenti/5/avvicinamento/12/0'])
})

it('una lettura vecchia non cancella una spunta appena messa', async () => {
  const a = await apriIstanza()
  let rispondi
  fetch.mockImplementationOnce(() => new Promise(r => { rispondi = () => r(risposta([])) }))
  const lettura = a.caricaAvvicinamento(5)
  await a.tocca(12, 0)
  rispondi()
  await lettura
  expect(a.fatte()).toEqual({ avv_12_0: true })
})
