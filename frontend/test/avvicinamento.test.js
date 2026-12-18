import { afterEach, beforeEach, expect, it, vi } from 'vitest'

let server
let richieste

async function apriIstanza() {
  vi.resetModules()
  return import('../src/composables/useAvvicinamento')
}

const risposta = dati => ({ ok: true, status: 200, text: async () => (dati ? JSON.stringify(dati) : '') })

beforeEach(() => {
  server = new Set()
  richieste = []
  vi.stubGlobal('document', { createElement: () => ({}) })
  vi.stubGlobal('localStorage', { getItem: () => null, setItem() {}, removeItem() {} })
  vi.stubGlobal('fetch', vi.fn(async (percorso, o) => {
    richieste.push(`${o.method} ${percorso}`)
    const [, eg, indice] = percorso.match(/avvicinamento\/(\d+)\/(\d+)$/) ?? []
    if (o.method === 'PUT') server.add(`${eg}/${indice}`)
    if (o.method === 'DELETE') server.delete(`${eg}/${indice}`)
    if (o.method !== 'GET') return risposta(null)
    return risposta([...server].map(v => v.split('/').map(Number)).map(([esercizioGiornoId, i]) => ({ esercizioGiornoId, indice: i })))
  }))
})

afterEach(() => vi.unstubAllGlobals())

it("la spunta e il suo annullamento si vedono dall'altra istanza", async () => {
  const a = await apriIstanza()
  const b = await apriIstanza()
  await a.cambiaAvvicinamento(5, 12, 0)
  await a.cambiaAvvicinamento(5, 12, 1)
  await b.caricaAvvicinamento(5)
  expect({ ...b.avvFatte }).toEqual({ avv_12_0: true, avv_12_1: true })
  await b.cambiaAvvicinamento(5, 12, 0)
  await a.caricaAvvicinamento(5)
  expect({ ...a.avvFatte }).toEqual({ avv_12_1: true })
})

it('riprova una volta se cade la rete', async () => {
  const a = await apriIstanza()
  fetch.mockRejectedValueOnce(new Error('rete'))
  await a.cambiaAvvicinamento(5, 12, 0)
  expect(a.avvFatte.avv_12_0).toBe(true)
  expect(server.has('12/0')).toBe(true)
})

it('se il salvataggio non riesce la spunta torna com’era', async () => {
  const a = await apriIstanza()
  fetch.mockRejectedValue(new Error('offline'))
  await expect(a.cambiaAvvicinamento(5, 12, 0)).rejects.toThrow()
  expect({ ...a.avvFatte }).toEqual({})
})

it('un doppio tocco invia una sola richiesta', async () => {
  const a = await apriIstanza()
  await Promise.all([a.cambiaAvvicinamento(5, 12, 0), a.cambiaAvvicinamento(5, 12, 0)])
  expect(richieste).toEqual(['PUT /api/allenamenti/5/avvicinamento/12/0'])
})

it('una lettura vecchia non cancella una spunta appena messa', async () => {
  const a = await apriIstanza()
  let rispondi
  fetch.mockImplementationOnce(() => new Promise(r => { rispondi = () => r(risposta([])) }))
  const lettura = a.caricaAvvicinamento(5)
  await a.cambiaAvvicinamento(5, 12, 0)
  rispondi()
  await lettura
  expect(a.avvFatte.avv_12_0).toBe(true)
})
