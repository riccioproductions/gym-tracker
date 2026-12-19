<script setup>
import { ref, reactive, computed, watch, nextTick, onActivated, onDeactivated } from 'vue'
import { api } from '../api'
import { now } from '../composables/useNow'
import { ferma, avvia as avviaRecupero, autoAvvio, riallinea, notificaAttiva, durataUnilaterale, durata as recuperoPredefinito } from '../composables/useRestTimer'
import { attivaPush, assicuraPush, pushAttivo, recuperoSincronizzato } from '../composables/usePush'
import { avvFatte, avvConfermate, apriAvvicinamento, caricaAvvicinamento, cambiaAvvicinamento } from '../composables/useAvvicinamento'
import { coda, senzaRete, applicaSerie, applicaExtra, stessaSerie, registraSerie, annullaSerie, registraExtra, registraAvvio, registraFine, nuovoCodice, soloSulTelefono, svuotaCoda, ascoltaCoda, doppioTocco } from '../composables/useCoda'
import { K_COPIA, K_SCHEDE } from '../composables/useAuth'
import { toast, errore, conferma } from '../composables/useUi'
import { ls, hhmmss, dataIt, durataIt } from '../utils'
import { ordinati, trovaProssimo, settimana } from '../prossimo'
import { testoRecord } from '../record'
import { usaRange, incrementoKg, applicaSuggerimenti, durataObiettivo } from '../composables/useSettings'
import ExerciseCard from '../components/ExerciseCard.vue'
import RestPanel from '../components/RestPanel.vue'
import Modal from '../components/Modal.vue'

const caricamento = ref(true)
const occupato = ref(false)
const allenamento = ref(null)
const schede = ref([])
const giorni = computed(() => ordinati(schede.value.find(s => s.id === schedaId.value)?.giorni))
const schedaId = ref(ls.get('gt_scheda', ''))
const giornoId = ref('')
const esercizi = ref([])
const confermate = ref([])
const serie = computed(() => applicaSerie(confermate.value, coda.value, allenamento.value?.id))
const offline = ref(false)
const bozze = reactive({})
const extraConfermate = ref({})
const extra = computed(() => applicaExtra(extraConfermate.value, coda.value, allenamento.value?.id))
const sintesi = ref(null)
const sceltaManuale = ref(false)
const consigli = ref([])
const consigliPer = ref(null)
const SIMBOLI = { su: '▲', giu: '▼' }
let ripristinatoPer = null
let attiva = false

let versioneSerie = 0
let versioneExtra = 0

const lati = eg => (eg.unilaterale ? ['SX', 'DX'] : [null])
const chiave = (egId, n, lato) => `${egId}_${n}${lato ? '_' + lato : ''}`
const ultima = ref({})

const totaleSerie = eg => {
  const fatte = serie.value.filter(s => s.esercizioGiorno.id === eg.id).map(s => s.numeroSerie)
  return Math.max((eg.serie || 1) + (extra.value[eg.id] || 0), ...fatte)
}
const eCompleto = eg => serie.value.filter(s => s.esercizioGiorno.id === eg.id).length >= totaleSerie(eg) * lati(eg).length
const rimovibile = eg => (extra.value[eg.id] || 0) > 0
  && !serie.value.some(s => s.esercizioGiorno.id === eg.id && s.numeroSerie === totaleSerie(eg))

watch(schedaId, v => ls.set('gt_scheda', v))

const finiti = computed(() => coda.value.filter(op => op.tipo === 'termina' && op.riassunto).map(op => op.riassunto))
const ultimo = computed(() => [sintesi.value?.ultimo, ...finiti.value].filter(Boolean)
  .reduce((a, b) => (a && new Date(a.dataInizio) > new Date(b.dataInizio) ? a : b), null))
const oggi = computed(() => new Date(now.value).toDateString())
const questaSettimana = computed(() =>
  settimana([...(sintesi.value?.recenti ?? []), ...finiti.value.map(f => f.dataInizio)], oggi.value))
const descrizioneSettimana = computed(() => {
  const nomi = questaSettimana.value.giorni.filter(g => g.allenamenti).map(g => g.nome)
  return nomi.length ? `Allenamenti questa settimana: ${nomi.join(', ')}` : 'Nessun allenamento questa settimana'
})

const prossimo = computed(() => trovaProssimo(schede.value, ultimo.value?.giornoId, schedaId.value))
const dettagliProssimo = computed(() => {
  const { esercizi: elenco, id } = prossimo.value.giorno
  const minuti = sintesi.value?.durate?.[id]
  return [elenco.length === 1 ? '1 esercizio' : `${elenco.length} esercizi`, minuti && `circa ${durataIt(minuti)}`].filter(Boolean).join(' · ')
})
const ANTEPRIMA = 3
const elencoAperto = ref(false)
const eserciziProssimo = computed(() => ordinati(prossimo.value?.giorno.esercizi))
const elencoLungo = computed(() => eserciziProssimo.value.length > ANTEPRIMA + 1)
const eserciziVisibili = computed(() =>
  elencoLungo.value && !elencoAperto.value ? eserciziProssimo.value.slice(0, ANTEPRIMA) : eserciziProssimo.value)
watch(() => prossimo.value?.giorno.id, () => { elencoAperto.value = false })
const dettagliUltimo = computed(() => {
  const { minuti, serie: quante, record } = ultimo.value
  return [minuti > 0 && durataIt(minuti), quante === 1 ? '1 serie' : `${quante} serie`, record > 0 && `🏆 ${record} record`].filter(Boolean).join(' · ')
})

function scegliAltro() {
  schedaId.value = prossimo.value.schedaId
  giornoId.value = prossimo.value.giorno.id
  sceltaManuale.value = true
}

const daSpedire = computed(() => coda.value.filter(op => op.tipo === 'termina').length)
const daInviare = computed(() => coda.value.filter(op => op.allenamentoId === allenamento.value?.id).length)

const trascorso = computed(() => allenamento.value
  ? Math.max(0, Math.floor((now.value - new Date(allenamento.value.dataInizio)) / 1000)) : 0)
const serieTotali = computed(() => esercizi.value.reduce((t, eg) => t + totaleSerie(eg) * lati(eg).length, 0))
const percentuale = computed(() => serieTotali.value ? Math.min(100, (serie.value.length / serieTotali.value) * 100) : 0)

const ESECUZIONE_STIMATA = 45
const proiezione = computed(() => {
  const obiettivo = durataObiettivo.value
  if (!obiettivo || !allenamento.value) return null
  const fatte = serie.value.length
  const mancanti = serieTotali.value - fatte
  if (mancanti <= 0) return null
  const inizio = new Date(allenamento.value.dataInizio).getTime()
  const ultimoTs = serie.value.reduce((m, s) => Math.max(m, new Date(s.timestampCompletamento).getTime() || inizio), inizio)
  const ritmo = fatte >= 3 ? (ultimoTs - inizio) / fatte : (recuperoPredefinito.value + ESECUZIONE_STIMATA) * 1000
  const base = Math.max(ultimoTs, now.value - ritmo)
  const fine = base + mancanti * ritmo
  const scarto = Math.round((fine - (inizio + obiettivo * 60000)) / 60000)
  const ora = new Date(fine).toLocaleTimeString('it-IT', { hour: '2-digit', minute: '2-digit' })
  return {
    sfora: scarto > 0,
    testo: scarto > 0 ? `Fine prevista ${ora} · ${scarto} min oltre l'obiettivo` : `Fine prevista ${ora} · in linea con l'obiettivo`
  }
})

function avvicinamento(eg, indice) {
  if (cambiaAvvicinamento(allenamento.value.id, eg.id, indice) && autoAvvio.value) avviaRecupero()
}

function impostaExtra(mappa) {
  versioneExtra++
  extraConfermate.value = mappa || {}
}

function creaBozze(e) {
  for (let n = 1; n <= totaleSerie(e); n++) {
    for (const lato of lati(e)) {
      const k = chiave(e.id, n, lato)
      if (bozze[k]) continue
      const prec = bozze[chiave(e.id, n - 1, lato)]
      bozze[k] = { rip: prec ? prec.rip : (e.ripetizioniTarget ?? null), car: prec ? prec.car : (e.carico ?? null), toccato: false }
    }
  }
}

function cambiaExtra(eg, quantita) {
  registraExtra({ allenamentoId: allenamento.value.id, egId: eg.id, quantita, nome: eg.esercizio.nome })
}

function aggiungiSerie(eg) {
  if (doppioTocco(`extra_${eg.id}`)) return
  cambiaExtra(eg, (extra.value[eg.id] || 0) + 1)
  creaBozze(eg)
}

function togliSerie(eg) {
  if (doppioTocco(`extra_${eg.id}`)) return
  const n = totaleSerie(eg)
  cambiaExtra(eg, extra.value[eg.id] - 1)
  for (const lato of lati(eg)) delete bozze[chiave(eg.id, n, lato)]
}

async function vaiAlCorrente() {
  if (!allenamento.value || !esercizi.value.length) return
  await nextTick()
  const indice = esercizi.value.findIndex(e => !eCompleto(e))
  requestAnimationFrame(() => {
    if (indice === 0) return window.scrollTo(0, 0)
    const el = document.getElementById(indice >= 0 ? `eg-${esercizi.value[indice].id}` : 'btn-termina')
    el?.scrollIntoView({ block: indice >= 0 ? 'start' : 'center' })
  })
}

const ATTESA_COPIA_MS = 2000
let copiaMostrata = false

watch([allenamento, esercizi, confermate, extraConfermate, avvConfermate, ultima], () => {
  if (!allenamento.value || !esercizi.value.length) return
  ls.set(K_COPIA, {
    allenamento: allenamento.value, esercizi: esercizi.value, serie: confermate.value,
    extra: extraConfermate.value, avvicinamento: avvConfermate.value, ultima: ultima.value
  })
}, { deep: true })

function ripristinaCopia() {
  if (allenamento.value && esercizi.value.length) return true
  const copia = ls.get(K_COPIA, null)
  if (!copia?.allenamento || (allenamento.value && allenamento.value.id !== copia.allenamento.id)) return false
  apriAvvicinamento(copia.allenamento.id, copia.avvicinamento)
  impostaExtra(copia.extra)
  confermate.value = copia.serie
  ultima.value = copia.ultima
  esercizi.value = copia.esercizi
  allenamento.value = copia.allenamento
  esercizi.value.forEach(creaBozze)
  caricamento.value = false
  copiaMostrata = true
  riallineaUnaVolta()
  vaiAlCorrente()
  return true
}

function riallineaUnaVolta() {
  if (ripristinatoPer === allenamento.value.id) return
  ripristinatoPer = allenamento.value.id
  riallinea(serie.value)
}

function chiudi() {
  allenamento.value = null
  esercizi.value = []
  confermate.value = []
  ultima.value = {}
  apriAvvicinamento(null)
  Object.keys(bozze).forEach(k => delete bozze[k])
  impostaExtra(null)
  ls.set(K_COPIA, null)
}

const senzaServer = () => Object.assign(new Error('Server non raggiungibile.'), { rete: true })
let richiesta = 0

async function cercaInCorso() {
  const inCorso = await api('/allenamenti/in-corso')
  const mio = [allenamento.value?.id, ls.get(K_COPIA, null)?.allenamento?.id].find(id => id && !soloSulTelefono(id))
  if (!inCorso || !mio || inCorso.id === mio) return inCorso
  try {
    const dettaglio = await api(`/allenamenti/${mio}`)
    return dettaglio.stato === 'IN_CORSO' ? dettaglio : inCorso
  } catch (e) {
    if (e.rete) throw e
    return inCorso
  }
}

async function carica() {
  const mia = ++richiesta
  const attuale = () => mia === richiesta
  const attesa = setTimeout(() => { if (attuale() && !ripristinaCopia()) mostraSchedeSalvate() }, ATTESA_COPIA_MS)
  copiaMostrata = false
  try {
    if (!await svuotaCoda()) throw senzaServer()
    const versione = versioneExtra
    const inCorso = await cercaInCorso()
    if (!attuale()) return
    if (inCorso) {
      caricaAvvicinamento(inCorso.id)
      await caricaEsercizi(inCorso, versione, attuale)
      if (!attuale()) return
      caricaUltima()
      riallineaUnaVolta()
      assicuraPush()
      leggiSchede().catch(() => {})
    } else {
      if (allenamento.value || ls.get(K_COPIA, null)) chiudi()
      const lette = await leggiSchede()
      if (!attuale()) return
      mostraSchede(lette)
    }
    offline.value = false
  } catch (e) {
    if (!attuale()) return
    if (!e.rete) errore(e)
    else if (!ripristinaCopia()) mostraSchedeSalvate()
  } finally {
    clearTimeout(attesa)
    if (attuale()) caricamento.value = false
  }
  if (allenamento.value && !copiaMostrata) vaiAlCorrente()
}

async function leggiSchede() {
  const [elenco, letta] = await Promise.all([api('/schede'), api('/storico/sintesi').catch(() => null)])
  const prima = ls.get(K_SCHEDE, null)
  const lette = { schede: elenco, ultime: prima?.ultime ?? {}, sintesi: letta ?? prima?.sintesi ?? null }
  ls.set(K_SCHEDE, lette)
  api('/storico/ultime-volte').then(ultime => ls.set(K_SCHEDE, { ...lette, ultime })).catch(() => {})
  return lette
}

function mostraSchede(lette) {
  schede.value = lette?.schede ?? []
  sintesi.value = lette?.sintesi ?? null
  if (schede.value.length && !schede.value.some(s => s.id === schedaId.value)) schedaId.value = ''
  if (!giorni.value.some(g => g.id === giornoId.value)) giornoId.value = ''
}

function mostraSchedeSalvate() {
  offline.value = true
  caricamento.value = false
  mostraSchede(ls.get(K_SCHEDE, null))
}

function aggiungiAllaSintesi(riassunto) {
  const copia = ls.get(K_SCHEDE, null)
  const base = sintesi.value ?? copia?.sintesi ?? {}
  const nuova = { ...base, ultimo: riassunto, recenti: [riassunto.dataInizio, ...(base.recenti ?? [])] }
  sintesi.value = nuova
  if (copia) ls.set(K_SCHEDE, { ...copia, sintesi: nuova })
}

async function leggiSerie(id, insieme = null) {
  for (;;) {
    const versione = versioneSerie
    const [lette, altro] = await Promise.all([api(`/allenamenti/${id}/serie`), insieme])
    if (versione === versioneSerie) return [lette, altro]
  }
}

async function caricaEsercizi(corrente, versione = versioneExtra, attuale = () => true) {
  const [lette, elenco] = await leggiSerie(corrente.id, api(`/giorni/${corrente.giorno.id}/esercizi`))
  if (!attuale()) return
  if (allenamento.value?.id !== corrente.id) ultima.value = {}
  if (versione === versioneExtra) impostaExtra(corrente.serieExtra)
  confermate.value = lette
  esercizi.value = elenco
  allenamento.value = corrente
  elenco.forEach(creaBozze)
}

const testiUltima = mappa => Object.fromEntries(Object.entries(mappa ?? {}).map(([id, lista]) =>
  [id, lista.map(s => `${s.ripetizioniEffettuate}×${s.caricoEffettivo ?? '-'}`)]))

async function caricaUltima() {
  const id = allenamento.value.id
  if (soloSulTelefono(id)) return
  try {
    const lette = testiUltima(await api(`/storico/ultima-volta/${id}`))
    if (allenamento.value?.id === id) ultima.value = lette
  } catch { /* non bloccante */ }
}

async function vaiAlProssimo(eg) {
  if (!eCompleto(eg)) return
  const i = esercizi.value.findIndex(e => e.id === eg.id)
  const prossimo = esercizi.value.slice(i + 1).find(e => !eCompleto(e)) ?? esercizi.value.find(e => !eCompleto(e))
  await nextTick()
  const el = document.getElementById(prossimo ? `eg-${prossimo.id}` : 'btn-termina')
  el?.scrollIntoView({ behavior: 'smooth', block: prossimo ? 'start' : 'center' })
}

async function risincronizzaSerie() {
  const id = allenamento.value?.id
  if (!id || soloSulTelefono(id)) return
  try {
    const [lette] = await leggiSerie(id)
    if (allenamento.value?.id === id) confermate.value = lette
  } catch { /* resta lo stato attuale */ }
}

async function risincronizzaExtra() {
  const id = allenamento.value?.id
  if (!id || soloSulTelefono(id)) return
  const versione = versioneExtra
  try {
    const { serieExtra } = await api(`/allenamenti/${id}`)
    if (versione !== versioneExtra || allenamento.value?.id !== id) return
    impostaExtra(serieExtra)
    esercizi.value.forEach(creaBozze)
  } catch { return }
}

async function avviaSulServer(giorno, codice) {
  if (offline.value || !await svuotaCoda()) return null
  try { return await api(`/allenamenti/avvia/${giorno.id}?codice=${codice}`, 'POST', null, 6000) } catch (e) {
    if (e.rete) return null
    throw e
  }
}

async function avvia(giorno) {
  if (!giorno) return toast('Seleziona prima una scheda e un giorno.', 'errore')
  richiesta++
  occupato.value = true
  if (notificaAttiva.value && !pushAttivo.value) attivaPush()
  try {
    const codice = nuovoCodice()
    const creato = await avviaSulServer(giorno, codice)
    chiudi()
    ferma()
    sceltaManuale.value = false
    const nuovo = creato ?? {
      id: registraAvvio(codice, giorno), giorno: { id: giorno.id, nome: giorno.nome },
      dataInizio: new Date().toISOString(), stato: 'IN_CORSO', serieExtra: {}
    }
    apriAvvicinamento(nuovo.id)
    ripristinatoPer = nuovo.id
    ultima.value = testiUltima(ls.get(K_SCHEDE, null)?.ultime?.[giorno.id])
    esercizi.value = ordinati(giorno.esercizi)
    allenamento.value = nuovo
    esercizi.value.forEach(creaBozze)
    window.scrollTo(0, 0)
    if (!creato) return
    await caricaEsercizi(nuovo)
    caricaUltima()
  } catch (e) { if (!e.rete) errore(e) } finally { occupato.value = false }
}

function spunta(eg, n, lato = null) {
  const k = chiave(eg.id, n, lato)
  const b = bozze[k]
  if (!b) return
  if (b.rip === null || b.rip === '') return toast('Inserisci le ripetizioni effettuate.', 'errore')
  if (doppioTocco(k)) return
  registraSerie({ allenamentoId: allenamento.value.id, egId: eg.id, numero: n, lato, rip: b.rip, car: b.car, nome: eg.esercizio.nome })
  for (let i = n + 1; i <= totaleSerie(eg); i++) {
    const nb = bozze[chiave(eg.id, i, lato)]
    if (nb && !nb.toccato) { nb.rip = b.rip; nb.car = b.car }
  }
  if (lato === 'SX') {
    const dx = bozze[chiave(eg.id, n, 'DX')]
    if (dx && !dx.toccato) dx.car = b.car
  }
  if (esercizi.value.every(eCompleto)) ferma()
  else if (autoAvvio.value) avviaRecupero(eg.unilaterale ? durataUnilaterale.value : undefined)
  vaiAlProssimo(eg)
}

function annulla(s) {
  const k = chiave(s.esercizioGiorno.id, s.numeroSerie, s.lato || null)
  if (doppioTocco(k)) return
  const eraUltima = serie.value.every(x => new Date(x.timestampCompletamento) <= new Date(s.timestampCompletamento))
  annullaSerie(allenamento.value.id, s)
  bozze[k] = { rip: s.ripetizioniEffettuate, car: s.caricoEffettivo, toccato: true }
  if (eraUltima) ferma()
}

function adottaNumero(creato) {
  if (ripristinatoPer === allenamento.value.id) ripristinatoPer = creato.id
  apriAvvicinamento(creato.id)
  allenamento.value = { ...allenamento.value, ...creato }
}

ascoltaCoda(({ op, esito, errore: rifiuto, esterna }) => {
  if (esterna) {
    if (attiva && !coda.value.length) carica()
    return
  }
  if (op.tipo === 'avvicinamento') return
  versioneSerie++
  if (op.tipo === 'extra') versioneExtra++
  if (op.tipo === 'termina' && esito && op.riassunto) aggiungiAllaSintesi(op.riassunto)
  if (op.tipo === 'termina' && esito && !allenamento.value && usaRange.value) caricaConsigli(op.allenamentoId)
  if (op.allenamentoId !== allenamento.value?.id) return
  if (op.tipo === 'avvia') return rifiuto ? (chiudi(), carica()) : adottaNumero(esito)
  if (op.tipo === 'extra') return rifiuto ? risincronizzaExtra() : impostaExtra(esito)
  if (op.tipo === 'annulla') confermate.value = confermate.value.filter(s => !stessaSerie(s, op))
  else if (esito && !confermate.value.some(s => s.id === esito.id)) confermate.value = [...confermate.value, esito]
  if (rifiuto) return risincronizzaSerie()
  if (esito?.record && serie.value.some(s => s.id === esito.id)) toast(testoRecord(op.nome, esito.record), 'info', 6000)
})

function riallineaRecupero() {
  if (allenamento.value && !recuperoSincronizzato()) riallinea(serie.value)
}
watch(senzaRete, assente => {
  if (assente) return
  riallineaRecupero()
  if (offline.value && attiva && !allenamento.value) carica()
})
window.addEventListener('online', () => {
  riallineaRecupero()
  if (offline.value && attiva) carica()
})

async function termina() {
  const mancano = Math.max(0, serieTotali.value - serie.value.length)
  const testo = mancano
    ? (mancano === 1 ? 'Manca 1 serie' : 'Mancano ' + mancano + ' serie') + ". Terminare comunque l'allenamento?"
    : "Confermi di voler terminare l'allenamento?"
  if (!await conferma(testo, { etichetta: 'Termina', pericolo: false })) return
  const { id, giorno, dataInizio } = allenamento.value
  registraFine(id, {
    giornoId: giorno.id, nome: giorno.nome, dataInizio,
    minuti: Math.floor(trascorso.value / 60),
    serie: new Set(serie.value.map(s => `${s.esercizioGiorno.id}_${s.numeroSerie}`)).size,
    record: 0
  })
  ferma()
  chiudi()
  await carica()
}

async function caricaConsigli(id) {
  try {
    consigli.value = await api(`/suggerimenti/${id}?incremento=${incrementoKg.value}`)
    consigliPer.value = id
  } catch { consigli.value = [] }
}

const puoApplicare = computed(() => applicaSuggerimenti.value && consigli.value.some(c => c.nuovoCarico != null))

async function applicaConsigli() {
  occupato.value = true
  try {
    const r = await api(`/suggerimenti/${consigliPer.value}/applica?incremento=${incrementoKg.value}`, 'POST')
    toast(r.aggiornati === 1 ? 'Carico aggiornato nella scheda.' : `Carichi aggiornati nella scheda (${r.aggiornati} esercizi).`)
    consigli.value = []
  } catch (e) { errore(e) } finally { occupato.value = false }
}

onActivated(() => { attiva = true; carica() })
onDeactivated(() => { attiva = false })

const SOGLIA_ASSENZA_MS = 15000
let nascostaDa = null

document.addEventListener('visibilitychange', async () => {
  if (document.hidden) {
    nascostaDa = Date.now()
    return
  }
  const assente = nascostaDa ? Date.now() - nascostaDa : 0
  nascostaDa = null
  if (!allenamento.value && offline.value && attiva) return carica()
  if (!allenamento.value || occupato.value) return
  await Promise.all([risincronizzaSerie(), risincronizzaExtra(), caricaAvvicinamento(allenamento.value.id)])
  riallinea(serie.value)
  if (attiva && assente > SOGLIA_ASSENZA_MS) vaiAlCorrente()
})
</script>

<template>
  <section>
    <p v-if="caricamento" class="vuoto">Caricamento…</p>

    <template v-else-if="!allenamento">
      <header class="titolo-pagina"><h1>Allenamento</h1></header>
      <p v-if="(offline || senzaRete) && daSpedire" class="conteggio in-coda" role="status">
        {{ daSpedire === 1 ? '1 allenamento salvato' : `${daSpedire} allenamenti salvati` }} sul telefono: l'invio partirà da solo quando il server torna.
      </p>
      <div v-if="offline" class="card vuoto">
        <p>{{ schede.length ? "Il server non risponde ma puoi allenarti lo stesso: i dati verranno inviati appena tornerà online."
                            : "Il server non risponde e su questo telefono non c'è ancora una copia delle schede." }}</p>
        <button class="btn btn-ghost" @click="carica">Riprova</button>
      </div>
      <div v-if="!schede.length && !offline" class="card vuoto">
        Non hai ancora nessuna scheda. <RouterLink to="/schede">Crea la prima scheda</RouterLink>
      </div>
      <div v-else-if="prossimo && !sceltaManuale" class="card prossimo">
        <p class="etichetta">Prossimo allenamento</p>
        <h2>{{ prossimo.giorno.nome }}</h2>
        <p class="dim">{{ dettagliProssimo }}</p>
        <ul id="anteprima" class="anteprima">
          <li v-for="e in eserciziVisibili" :key="e.id">
            <span>{{ e.esercizio.nome }}</span>
            <span v-if="e.carico != null" class="num">{{ e.carico }} kg</span>
          </li>
        </ul>
        <button v-if="elencoLungo" type="button" class="espandi" aria-controls="anteprima" :aria-expanded="elencoAperto" @click="elencoAperto = !elencoAperto">
          {{ elencoAperto ? 'Mostra meno' : `Mostra tutti (${eserciziProssimo.length})` }}
        </button>
        <button class="btn btn-fatto btn-blocco" :disabled="occupato" @click="avvia(prossimo.giorno)">Avvia allenamento</button>
        <button class="btn btn-ghost btn-blocco" :disabled="occupato" @click="scegliAltro">Cambia scheda o giorno</button>
      </div>
      <div v-else-if="schede.length" class="card">
        <label class="campo">
          <span>Scheda</span>
          <select v-model="schedaId" @change="giornoId = ''">
            <option value="">Seleziona scheda…</option>
            <option v-for="s in schede" :key="s.id" :value="s.id">{{ s.nome }}</option>
          </select>
        </label>
        <div v-if="schedaId" class="elenco-scelte">
          <p v-if="!giorni.length" class="dim">Questa scheda non ha ancora giorni.</p>
          <button v-for="g in giorni" :key="g.id" class="scelta" :aria-pressed="giornoId === g.id" @click="giornoId = g.id">{{ g.nome }}</button>
        </div>
        <button class="btn btn-fatto btn-blocco" :disabled="!giornoId || occupato" @click="avvia(giorni.find(g => g.id === giornoId))">Avvia allenamento</button>
        <button v-if="prossimo" class="btn btn-ghost btn-blocco torna-proposta" @click="sceltaManuale = false">Torna indietro</button>
      </div>

      <div v-if="schede.length" class="card">
        <p class="etichetta">Questa settimana</p>
        <div class="settimana" role="img" :aria-label="descrizioneSettimana">
          <span v-for="(g, i) in questaSettimana.giorni" :key="i" :class="{ fatto: g.allenamenti, oggi: g.oggi }">{{ g.lettera }}</span>
        </div>
        <p class="dim">{{ questaSettimana.totale === 1 ? '1 allenamento' : questaSettimana.totale ? `${questaSettimana.totale} allenamenti` : 'Ancora nessun allenamento' }}</p>
      </div>

      <RouterLink v-if="ultimo" to="/storico" class="card ultimo">
        <span class="riga-testo">
          <span class="etichetta">Ultimo allenamento</span>
          <strong>{{ ultimo.nome }} · {{ dataIt(ultimo.dataInizio) }}</strong>
          <span class="dim">{{ dettagliUltimo }}</span>
        </span>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m9 18 6-6-6-6"/></svg>
      </RouterLink>
    </template>

    <template v-else>
      <header class="titolo-pagina">
        <h1>{{ allenamento.giorno.nome }}</h1>
        <div class="cronometro num" aria-label="Tempo trascorso">{{ hhmmss(trascorso) }}</div>
      </header>
      <div class="avanzamento" role="progressbar" :aria-valuenow="Math.round(percentuale)" aria-valuemin="0" aria-valuemax="100">
        <span :style="{ width: percentuale + '%' }" :class="{ completo: percentuale >= 100 }"></span>
      </div>
      <p class="dim conteggio">{{ serie.length }} di {{ serieTotali }} serie</p>
      <p v-if="senzaRete && daInviare" class="conteggio in-coda" role="status">Senza connessione · {{ daInviare === 1 ? '1 modifica salvata' : `${daInviare} modifiche salvate` }} sul telefono</p>
      <p v-if="proiezione" class="conteggio proiezione" :class="{ 'proiezione-sfora': proiezione.sfora }">{{ proiezione.testo }}</p>

      <RestPanel />

      <p v-if="!esercizi.length" class="card vuoto">Questo giorno non ha esercizi. Aggiungili da Schede.</p>
      <ExerciseCard v-for="eg in esercizi" :key="eg.id" :eg="eg" :serie="serie" :bozze="bozze" :avv-fatte="avvFatte" :ultima="ultima[eg.id]"
                    :occupato="occupato" :totale="totaleSerie(eg)" :rimovibile="rimovibile(eg)"
                    @spunta="spunta" @annulla="annulla" @aggiungi="aggiungiSerie" @togli="togliSerie" @avvicinamento="avvicinamento" />

      <button id="btn-termina" class="btn btn-pericolo btn-blocco termina" :disabled="occupato" @click="termina">Termina allenamento</button>
    </template>
    <Modal :aperto="consigli.length > 0" titolo="Consigli per la prossima sessione" @chiudi="consigli = []">
      <ul class="righe">
        <li v-for="c in consigli" :key="c.esercizioGiornoId" class="riga">
          <div class="riga-testo">
            <strong><span :class="'trend-' + c.tipo">{{ SIMBOLI[c.tipo] }}</span> {{ c.nome }}</strong>
            <span class="dim">{{ c.testo }}</span>
          </div>
        </li>
      </ul>
      <p v-if="puoApplicare" class="testo-conferma">Applicare le modifiche suggerite alla scheda?</p>
      <template #piede>
        <template v-if="puoApplicare">
          <button class="btn btn-ghost" @click="consigli = []">Non ora</button>
          <button class="btn btn-primario" :disabled="occupato" @click="applicaConsigli">Applica alla scheda</button>
        </template>
        <button v-else class="btn btn-primario" @click="consigli = []">Ok</button>
      </template>
    </Modal>
  </section>
</template>
