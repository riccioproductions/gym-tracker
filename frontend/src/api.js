import { token, esci } from './composables/useAuth'

const BASE = import.meta.env.VITE_API_BASE || '/api'
const TIMEOUT_MS = 15000
const PING_MS = 20000

async function richiesta(percorso, metodo, corpo, timeoutMs) {
  let risposta
  let testo
  const ctrl = new AbortController()
  const timer = setTimeout(() => ctrl.abort(), timeoutMs)
  try {
    risposta = await fetch(BASE + percorso, {
      method: metodo,
      signal: ctrl.signal,
      headers: {
        'Content-Type': 'application/json',
        ...(token.value ? { Authorization: `Bearer ${token.value}` } : {})
      },
      body: corpo ? JSON.stringify(corpo) : undefined
    })
    testo = await risposta.text()
  } catch {
    const err = new Error('Server non raggiungibile. Controlla la connessione.')
    err.rete = true
    throw err
  } finally {
    clearTimeout(timer)
  }
  let dati = null
  if (testo) { try { dati = JSON.parse(testo) } catch { dati = testo } }
  if (risposta.status === 401 && token.value) {
    esci()
    throw new Error('Sessione scaduta: accedi di nuovo.')
  }
  if (!risposta.ok) throw new Error((dati && dati.messaggio) || `Errore ${risposta.status} su ${percorso}`)
  return dati
}

export async function api(percorso, metodo = 'GET', corpo = null, timeoutMs = TIMEOUT_MS) {
  const tentativi = metodo === 'GET' ? 2 : 1
  for (let i = 1; ; i++) {
    try {
      return await richiesta(percorso, metodo, corpo, i === 1 && tentativi > 1 ? 6000 : timeoutMs)
    } catch (e) {
      if (!e.rete || i >= tentativi) throw e
    }
  }
}

setInterval(() => {
  if (token.value && !document.hidden) richiesta('/auth/io', 'GET', null, 6000).catch(() => {})
}, PING_MS)
