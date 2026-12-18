import { ref } from 'vue'
import { api } from '../api'
import { ls } from '../utils'
import { token, chiaveCoda, K_COPIA } from './useAuth'
import { toast } from './useUi'

const CHIAVE = chiaveCoda()
const ATTESE_MS = [3000, 10000, 30000]
const DOPPIO_TOCCO_MS = 400

const leggi = () => {
  const salvata = ls.get(CHIAVE, [])
  return Array.isArray(salvata) ? salvata : []
}

export const coda = ref(leggi())
export const senzaRete = ref(false)

const ascoltatori = new Set()
export const ascoltaCoda = f => { ascoltatori.add(f) }
const avvisa = evento => ascoltatori.forEach(f => f(evento))

let invio = null
let timer = null
let tentativi = 0
let corrente = null

export const stessaSerie = (s, op) =>
  s.esercizioGiorno.id === op.egId && s.numeroSerie === op.numero && (s.lato || null) === (op.lato || null)
const stessoPosto = (a, b) =>
  a.allenamentoId === b.allenamentoId && a.egId === b.egId && a.numero === b.numero && (a.lato || null) === (b.lato || null)

export function applicaSerie(confermate, operazioni, allenamentoId) {
  let esito = confermate
  for (const op of operazioni) {
    if (op.allenamentoId !== allenamentoId) continue
    if (op.tipo === 'annulla') esito = esito.filter(s => !stessaSerie(s, op))
    if (op.tipo === 'serie' && !esito.some(s => stessaSerie(s, op))) {
      esito = [...esito, {
        id: `coda-${op.uid}`,
        esercizioGiorno: { id: op.egId },
        numeroSerie: op.numero,
        lato: op.lato,
        ripetizioniEffettuate: op.rip,
        caricoEffettivo: op.car,
        timestampCompletamento: new Date(op.quando).toISOString()
      }]
    }
  }
  return esito
}

export function applicaExtra(confermate, operazioni, allenamentoId) {
  const esito = { ...confermate }
  for (const op of operazioni) if (op.tipo === 'extra' && op.allenamentoId === allenamentoId) esito[op.egId] = op.quantita
  return esito
}

export const chiaveAvvicinamento = (egId, indice) => `avv_${egId}_${indice}`
export const soloSulTelefono = id => typeof id === 'string'
export const nuovoCodice = () => [Date.now(), Math.random(), Math.random()].map(n => n.toString(36).replace('0.', '')).join('-').slice(0, 40)

function imposta(operazioni) {
  coda.value = operazioni
  ls.set(CHIAVE, operazioni)
}

function aggiungi(operazioni, op) {
  const uid = `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`
  imposta([...operazioni, { ...op, uid, quando: Date.now() }])
  invia()
}

export function registraSerie({ allenamentoId, egId, numero, lato, rip, car, nome }) {
  aggiungi(coda.value, { tipo: 'serie', allenamentoId, egId, numero, lato, rip, car, nome })
}

export function annullaSerie(allenamentoId, s) {
  const posto = { allenamentoId, egId: s.esercizioGiorno.id, numero: s.numeroSerie, lato: s.lato || null }
  const sospesa = coda.value.findLast(op => op.tipo === 'serie' && stessoPosto(op, posto))
  const altre = coda.value.filter(op => op !== sospesa || op.uid === corrente)
  if (sospesa && !sospesa.tentata) return imposta(altre)
  aggiungi(altre, { ...posto, tipo: 'annulla', serieId: sospesa ? null : s.id })
}

function sostituisci(op, ...campi) {
  const uguale = x => campi.every(c => x[c] === op[c])
  aggiungi(coda.value.filter(x => x.uid === corrente || !uguale(x)), op)
}

export function segnaAvvicinamento({ allenamentoId, egId, indice, fatta }) {
  sostituisci({ tipo: 'avvicinamento', allenamentoId, egId, indice, fatta }, 'tipo', 'allenamentoId', 'egId', 'indice')
}

export function registraExtra({ allenamentoId, egId, quantita, nome }) {
  sostituisci({ tipo: 'extra', allenamentoId, egId, quantita, nome }, 'tipo', 'allenamentoId', 'egId')
}

export function registraAvvio(codice, giorno) {
  const allenamentoId = `tel-${codice}`
  aggiungi(coda.value, { tipo: 'avvia', allenamentoId, codice, giornoId: giorno.id, nome: giorno.nome })
  return allenamentoId
}

export function registraFine(allenamentoId, riassunto) {
  aggiungi(coda.value, { tipo: 'termina', allenamentoId, nome: riassunto.nome, riassunto })
}

const tocchi = new Map()
export function doppioTocco(chiave) {
  const prima = tocchi.get(chiave) ?? -Infinity
  const ora = performance.now()
  if (ora - prima < DOPPIO_TOCCO_MS) return true
  tocchi.set(chiave, ora)
  return false
}

const rispostaInattesa = () => Object.assign(new Error('Risposta inattesa dal server.'), { rete: true })

const secondiFa = op => Math.max(0, Math.round((Date.now() - op.quando) / 1000))

async function esegui(op) {
  if (op.tipo === 'avvia') {
    const creato = await api(`/allenamenti/avvia/${op.giornoId}?codice=${op.codice}&offline=true&secondiFa=${secondiFa(op)}`, 'POST', null, 6000)
    if (creato?.id == null) throw rispostaInattesa()
    return creato
  }
  const base = `/allenamenti/${op.allenamentoId}`
  if (op.tipo === 'termina') return api(`${base}/termina?secondiFa=${secondiFa(op)}`, 'PUT', null, 6000)
  if (op.tipo === 'extra') return api(`${base}/serie-extra/${op.egId}?quantita=${op.quantita}`, 'PUT', null, 6000)
  if (op.tipo === 'avvicinamento') {
    return api(`${base}/avvicinamento/${op.egId}/${op.indice}`, op.fatta ? 'PUT' : 'DELETE', null, 6000)
  }
  if (op.tipo === 'annulla') {
    let id = op.serieId
    if (id == null) {
      const registrate = await api(`${base}/serie`)
      if (!Array.isArray(registrate)) throw rispostaInattesa()
      id = registrate.find(s => stessaSerie(s, op))?.id
    }
    return id == null ? null : api(`${base}/serie/${id}`, 'DELETE', null, 6000)
  }
  const nuova = await api(`${base}/serie`, 'POST', {
    esercizioGiornoId: op.egId, numeroSerie: op.numero, ripetizioniEffettuate: op.rip, caricoEffettivo: op.car,
    lato: op.lato, secondiFa: secondiFa(op)
  }, 6000)
  if (nuova?.id == null) throw rispostaInattesa()
  return nuova
}

function modifica(uid, campi) {
  imposta(coda.value.map(op => (op.uid === uid ? { ...op, ...campi } : op)))
}

function aggiornaCopia(op, esito, errore) {
  const copia = ls.get(K_COPIA, null)
  if (copia?.allenamento?.id !== op.allenamentoId) return
  if (op.tipo === 'avvia') {
    if (errore) return ls.set(K_COPIA, null)
    copia.allenamento = { ...copia.allenamento, ...esito }
  }
  if (errore) return
  if (op.tipo === 'serie' && !copia.serie.some(s => s.id === esito.id)) copia.serie.push(esito)
  if (op.tipo === 'annulla') copia.serie = copia.serie.filter(s => !stessaSerie(s, op))
  if (op.tipo === 'extra') copia.extra = esito
  if (op.tipo === 'avvicinamento') {
    delete copia.avvicinamento[chiaveAvvicinamento(op.egId, op.indice)]
    if (op.fatta) copia.avvicinamento[chiaveAvvicinamento(op.egId, op.indice)] = true
  }
  ls.set(K_COPIA, copia)
}

const NON_SALVATO = {
  avvia: op => `Allenamento "${op.nome}" non salvato`,
  termina: op => `Allenamento "${op.nome}" non terminato`,
  serie: op => `${op.nome}, serie ${op.numero} non salvata`,
  extra: op => `${op.nome}, serie aggiuntiva non salvata`,
  avvicinamento: () => 'Avvicinamento non salvato'
}

function concludi(op, esito, errore = null) {
  aggiornaCopia(op, esito, errore)
  const altre = coda.value.filter(x => x.uid !== op.uid)
  if (op.tipo !== 'avvia') imposta(altre)
  else if (errore) imposta(altre.filter(x => x.allenamentoId !== op.allenamentoId))
  else imposta(altre.map(x => (x.allenamentoId === op.allenamentoId ? { ...x, allenamentoId: esito.id } : x)))
  if (errore && NON_SALVATO[op.tipo]) toast(`${NON_SALVATO[op.tipo](op)}: ${errore.message}`, 'errore', 10000)
  avvisa({ op, esito, errore })
}

function programma() {
  clearTimeout(timer)
  const attesa = ATTESE_MS[Math.min(tentativi++, ATTESE_MS.length - 1)]
  timer = setTimeout(invia, attesa)
}

const daRiprovare = e => !e.dalServer || e.stato >= 500

async function ciclo() {
  while (coda.value.length && token.value) {
    const op = coda.value[0]
    corrente = op.uid
    if (!op.tentata) modifica(op.uid, { tentata: true })
    try {
      const esito = await esegui(op)
      tentativi = 0
      senzaRete.value = false
      concludi(op, esito)
    } catch (e) {
      if (!token.value) return false
      if (daRiprovare(e)) {
        senzaRete.value = true
        programma()
        return false
      }
      concludi(op, null, e)
    } finally { corrente = null }
  }
  return !coda.value.length
}

async function conBlocco() {
  if (!navigator.locks) return ciclo()
  return navigator.locks.request('gt_coda', { ifAvailable: true }, blocco => {
    if (blocco) return ciclo()
    programma()
    return false
  })
}

export function invia() {
  if (invio) return invio
  if (!coda.value.length || !token.value) return Promise.resolve(!coda.value.length)
  clearTimeout(timer)
  timer = null
  invio = conBlocco().finally(() => {
    invio = null
    if (coda.value.length && timer === null) invia()
  })
  return invio
}

export async function svuotaCoda() {
  if (invio) await invio
  return coda.value.length ? invia() : true
}

export function avviaCoda() {
  window.addEventListener('online', invia)
  document.addEventListener('visibilitychange', () => { if (!document.hidden) invia() })
  window.addEventListener('storage', e => {
    if (e.key !== CHIAVE) return
    coda.value = leggi()
    avvisa({ esterna: true })
  })
  invia()
}
