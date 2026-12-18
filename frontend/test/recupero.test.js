import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const T0 = new Date('2026-12-18T18:00:00').getTime()
let rete
let recupero
let notificheLocali

const server = {
  avvia(ms, totale, endpoint) { recupero = { fine: Date.now() + ms, totale, endpoint } },
  rispondi(percorso, metodo, corpo) {
    if (percorso.endsWith('/stato')) {
      if (recupero === undefined) return { stato: 'sconosciuto' }
      if (recupero === null) return { stato: 'fermo' }
      const ms = recupero.fine - Date.now()
      if (ms <= 0) return { stato: 'scaduto', millisecondi: -ms }
      if (corpo.endpoint) recupero.endpoint = corpo.endpoint
      return { stato: 'attivo', millisecondi: ms, totale: recupero.totale }
    }
    if (metodo === 'DELETE') recupero = null
    else this.avvia(corpo.secondi * 1000, corpo.totale, corpo.endpoint)
    return null
  }
}

async function apriIstanza(nome, memoria = {}, { push = true } = {}) {
  if (push) Object.assign(memoria, { gt_push: 'true', gt_push_endpoint: JSON.stringify(nome) })
  const documento = { hidden: false, addEventListener() {}, createElement: () => ({}) }
  vi.stubGlobal('localStorage', {
    getItem: k => memoria[k] ?? null,
    setItem: (k, v) => { memoria[k] = v },
    removeItem: k => { delete memoria[k] }
  })
  vi.stubGlobal('document', documento)
  vi.resetModules()
  const timer = await import('../src/composables/useRestTimer')
  return { ...timer, documento, memoria }
}

const serieAlle = ms => [{ timestampCompletamento: new Date(ms).toISOString() }]
const passa = ms => vi.advanceTimersByTimeAsync(ms)
const richieste = metodo => rete.filter(r => r.metodo === metodo && r.percorso === '/api/push/recupero')

beforeEach(() => {
  vi.useFakeTimers({ now: T0 })
  rete = []
  recupero = undefined
  notificheLocali = 0
  const registrazione = { getNotifications: async () => [], showNotification: async () => { notificheLocali++ } }
  vi.stubGlobal('window', { PushManager: {}, Notification: {} })
  vi.stubGlobal('Notification', { permission: 'granted' })
  vi.stubGlobal('navigator', { userAgent: 'iPhone', serviceWorker: { getRegistration: async () => registrazione } })
  vi.stubGlobal('fetch', vi.fn(async (percorso, o) => {
    const corpo = JSON.parse(o.body)
    rete.push({ percorso, metodo: o.method, corpo, keepalive: o.keepalive })
    const dati = server.rispondi(percorso, o.method, corpo)
    return { ok: true, status: 200, text: async () => (dati ? JSON.stringify(dati) : '') }
  }))
})

afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

async function riduciAUnMinuto(app) {
  app.avvia(180)
  await passa(5000)
  for (let i = 0; i < 8; i++) app.regola(-15)
  await passa(0)
}

describe('riapertura', () => {
  it.each([
    ['la stessa icona', a => a.memoria],
    ['la stessa icona, con memoria non salvata da iOS', () => ({})],
    ["un'altra icona", () => ({})]
  ])('dopo una riduzione già scaduta non riparte: %s', async (_, memoria) => {
    const a = await apriIstanza('a')
    await riduciAUnMinuto(a)
    await passa(65000)
    rete = []
    const b = await apriIstanza('b', memoria(a))
    await b.riallinea(serieAlle(T0))
    expect(b.inCorso.value).toBe(false)
    expect(b.scadutoDa.value).toBe(T0 + 60000)
    expect(richieste('POST')).toEqual([])
  })

  it("non riparte nemmeno con l'orologio del server avanti", async () => {
    const a = await apriIstanza('a')
    await riduciAUnMinuto(a)
    await passa(65000)
    rete = []
    const b = await apriIstanza('a', a.memoria)
    await b.riallinea(serieAlle(T0 + 30000))
    expect(b.inCorso.value).toBe(false)
    expect(richieste('POST')).toEqual([])
  })

  it("un'altra icona riprende il tempo ridotto e la notifica, senza programmarne una seconda", async () => {
    const a = await apriIstanza('a')
    await riduciAUnMinuto(a)
    await passa(15000)
    rete = []
    const b = await apriIstanza('b')
    await b.riallinea(serieAlle(T0))
    expect(b.rimanenti.value).toBe(40)
    expect(b.totale.value).toBe(60)
    expect(recupero.endpoint).toBe('b')
    expect(richieste('POST')).toEqual([])
  })

  it('un recupero saltato altrove sparisce anche qui', async () => {
    const a = await apriIstanza('a')
    a.avvia(180)
    await passa(10000)
    recupero = null
    await a.riallinea(serieAlle(T0))
    expect(a.inCorso.value).toBe(false)
  })

  it('se il server si è riavviato riparte dallo stato locale e lo ricomunica', async () => {
    const a = await apriIstanza('a')
    await riduciAUnMinuto(a)
    await passa(15000)
    recupero = undefined
    const b = await apriIstanza('a', a.memoria)
    await b.riallinea(serieAlle(T0))
    await passa(0)
    expect(b.rimanenti.value).toBe(40)
    expect(recupero).toMatchObject({ totale: 60, endpoint: 'a' })
  })

  it('una serie già registrata dopo la scadenza azzera il ritardo', async () => {
    recupero = { fine: T0 - 20000, totale: 60 }
    const a = await apriIstanza('a')
    await a.riallinea(serieAlle(T0 - 5000))
    expect(a.scadutoDa.value).toBe(null)
  })
})

describe('fine del recupero', () => {
  it('in primo piano suona, ma la notifica la manda solo il server', async () => {
    const a = await apriIstanza('a')
    a.avvia(60)
    await passa(61000)
    expect(a.appenaFinito.value).toBe(true)
    expect(notificheLocali).toBe(0)
    expect(richieste('DELETE')).toEqual([])
  })

  it('senza push resta la notifica locale', async () => {
    const a = await apriIstanza('a', {}, { push: false })
    a.avvia(60)
    await passa(61000)
    expect(notificheLocali).toBe(1)
  })

  it('in secondo piano avvisa solo il server', async () => {
    const a = await apriIstanza('a')
    a.avvia(60)
    await passa(0)
    a.documento.hidden = true
    await passa(61000)
    expect(a.appenaFinito.value).toBe(false)
    expect(notificheLocali).toBe(0)
  })

  it('se il server non è mai stato raggiunto avvisa il dispositivo', async () => {
    fetch.mockRejectedValue(new Error('offline'))
    const a = await apriIstanza('a')
    a.avvia(60)
    await passa(61000)
    expect(a.appenaFinito.value).toBe(true)
    expect(notificheLocali).toBe(1)
  })
})

describe('invio al server', () => {
  it('numera le richieste e le completa anche se si chiude l’app', async () => {
    const a = await apriIstanza('a')
    await riduciAUnMinuto(a)
    const numeri = richieste('POST').map(r => r.corpo.numero)
    expect(numeri).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9])
    expect(new Set(richieste('POST').map(r => r.corpo.istanza)).size).toBe(1)
    expect(richieste('POST').every(r => r.keepalive)).toBe(true)
    expect(richieste('POST').at(-1).corpo).toMatchObject({ secondi: 55, totale: 60 })
  })

  it('riprova dopo un errore di rete con il tempo aggiornato', async () => {
    fetch.mockRejectedValueOnce(new Error('rete'))
    const a = await apriIstanza('a')
    a.avvia(60)
    await passa(1500)
    expect(richieste('POST').map(r => r.corpo)).toMatchObject([{ secondi: 59, numero: 1 }])
  })

  it('una modifica non ancora arrivata non viene sovrascritta dal server', async () => {
    const a = await apriIstanza('a')
    a.avvia(180)
    await passa(1000)
    fetch.mockRejectedValue(new Error('offline'))
    a.ferma()
    await passa(10000)
    await a.riallinea(serieAlle(T0))
    expect(a.inCorso.value).toBe(false)
  })
})
