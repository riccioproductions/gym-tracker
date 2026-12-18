<script setup>
import { ref, reactive, computed, watch, nextTick, onActivated, onDeactivated } from 'vue'
import { api } from '../api'
import { now } from '../composables/useNow'
import { ferma, avvia as avviaRecupero, autoAvvio, riallinea, notificaAttiva, durataUnilaterale, durata as recuperoPredefinito } from '../composables/useRestTimer'
import { attivaPush, assicuraPush, pushAttivo } from '../composables/usePush'
import { avvFatte, chiaveAvvicinamento, caricaAvvicinamento, cambiaAvvicinamento, svuotaAvvicinamento } from '../composables/useAvvicinamento'
import { toast, errore, conferma } from '../composables/useUi'
import { ls, hhmmss, dataIt } from '../utils'
import { testoRecord } from '../record'
import { passoKg, usaRange, incrementoKg, applicaSuggerimenti, durataObiettivo } from '../composables/useSettings'
import ExerciseCard from '../components/ExerciseCard.vue'
import RestPanel from '../components/RestPanel.vue'
import Modal from '../components/Modal.vue'

const caricamento = ref(true)
const occupato = ref(false)
const allenamento = ref(null)
const schede = ref([])
const giorni = ref([])
const schedaId = ref(ls.get('gt_scheda', ''))
const giornoId = ref('')
const esercizi = ref([])
const serie = ref([])
const bozze = reactive({})
const extra = reactive({})
const ultimo = ref(null)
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
  return Math.max((eg.serie || 1) + (extra[eg.id] || 0), ...fatte)
}
const eCompleto = eg => serie.value.filter(s => s.esercizioGiorno.id === eg.id).length >= totaleSerie(eg) * lati(eg).length
const rimovibile = eg => (extra[eg.id] || 0) > 0
  && !serie.value.some(s => s.esercizioGiorno.id === eg.id && s.numeroSerie === totaleSerie(eg))

watch(schedaId, async v => {
  giornoId.value = ''
  ls.set('gt_scheda', v)
  await caricaGiorni()
})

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

async function avvicinamento(eg, indice) {
  const chiave = chiaveAvvicinamento(eg.id, indice)
  const prima = !!avvFatte[chiave]
  const salvataggio = cambiaAvvicinamento(allenamento.value.id, eg.id, indice)
  if (!prima && avvFatte[chiave] && autoAvvio.value) avviaRecupero()
  try { await salvataggio } catch (e) { errore(e) }
}

function impostaExtra(mappa) {
  versioneExtra++
  Object.keys(extra).forEach(k => delete extra[k])
  Object.assign(extra, mappa || {})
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

async function aggiungiSerie(eg) {
  versioneExtra++
  occupato.value = true
  try {
    impostaExtra(await api(`/allenamenti/${allenamento.value.id}/serie-extra/${eg.id}`, 'POST'))
    creaBozze(eg)
  } catch (e) { errore(e) } finally { occupato.value = false }
}
async function togliSerie(eg) {
  versioneExtra++
  const n = totaleSerie(eg)
  try {
    impostaExtra(await api(`/allenamenti/${allenamento.value.id}/serie-extra/${eg.id}`, 'DELETE'))
    for (const lato of lati(eg)) delete bozze[chiave(eg.id, n, lato)]
  } catch (e) { errore(e) }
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

async function carica() {
  try {
    const inCorso = await api('/allenamenti/in-corso')
    if (inCorso) {
      allenamento.value = inCorso
      impostaExtra(inCorso.serieExtra)
      caricaAvvicinamento(inCorso.id)
      await caricaEsercizi()
      caricaUltima()
      if (ripristinatoPer !== inCorso.id) { riallinea(serie.value); ripristinatoPer = inCorso.id }
      assicuraPush()
    } else {
      allenamento.value = null
      await caricaSchede()
      caricaUltimo()
    }
  } catch (e) { errore(e) } finally { caricamento.value = false }
  if (allenamento.value) vaiAlCorrente()
}

async function caricaSchede() {
  schede.value = await api('/schede')
  if (!schede.value.some(s => s.id === schedaId.value)) schedaId.value = ''
  await caricaGiorni()
}
async function caricaGiorni() {
  try { giorni.value = schedaId.value ? await api(`/schede/${schedaId.value}/giorni`) : [] } catch (e) { errore(e) }
}

async function caricaUltimo() {
  try { ultimo.value = (await api('/allenamenti/recenti?limite=1'))[0] ?? null } catch { ultimo.value = null }
}

async function caricaEsercizi() {
  const versione = versioneSerie
  const [eg, se] = await Promise.all([
    api(`/giorni/${allenamento.value.giorno.id}/esercizi`),
    api(`/allenamenti/${allenamento.value.id}/serie`)
  ])
  esercizi.value = eg
  if (versione === versioneSerie) serie.value = se
  eg.forEach(creaBozze)
}

async function caricaUltima() {
  ultima.value = {}
  try {
    const r = await api(`/storico/ultima-volta/${allenamento.value.id}`)
    ultima.value = Object.fromEntries(Object.entries(r).map(([id, lista]) =>
      [id, lista.map(s => `${s.ripetizioniEffettuate}×${s.caricoEffettivo ?? '-'}`)]))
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
  if (!allenamento.value) return
  const versione = versioneSerie
  try {
    const se = await api(`/allenamenti/${allenamento.value.id}/serie`)
    if (versione === versioneSerie) serie.value = se
  } catch { /* resta lo stato attuale */ }
}

async function risincronizzaExtra() {
  if (!allenamento.value) return
  const versione = versioneExtra
  try {
    const { serieExtra } = await api(`/allenamenti/${allenamento.value.id}`)
    if (versione !== versioneExtra) return
    impostaExtra(serieExtra)
    esercizi.value.forEach(creaBozze)
  } catch { return }
}

async function avvia() {
  if (!giornoId.value) return toast('Seleziona prima una scheda e un giorno.', 'errore')
  occupato.value = true
  if (notificaAttiva.value && !pushAttivo.value) attivaPush()
  try {
    allenamento.value = await api(`/allenamenti/avvia/${giornoId.value}`, 'POST')
    Object.keys(bozze).forEach(k => delete bozze[k])
    impostaExtra(allenamento.value.serieExtra)
    svuotaAvvicinamento()
    ferma()
    ripristinatoPer = allenamento.value.id
    caricaUltima()
    await caricaEsercizi()
  } catch (e) { errore(e) } finally { occupato.value = false }
}

async function inviaSerie(corpo) {
  for (let tentativo = 1; ; tentativo++) {
    try { return await api(`/allenamenti/${allenamento.value.id}/serie`, 'POST', corpo, 6000) }
    catch (e) { if (!e.rete || tentativo >= 2) throw e }
  }
}

async function spunta(eg, n, lato = null) {
  const b = bozze[chiave(eg.id, n, lato)]
  if (!b) return
  if (b.rip === null || b.rip === '') return toast('Inserisci le ripetizioni effettuate.', 'errore')
  versioneSerie++
  occupato.value = true
  try {
    const nuova = await inviaSerie({
      esercizioGiornoId: eg.id, numeroSerie: n, ripetizioniEffettuate: b.rip, caricoEffettivo: b.car, lato
    })
    versioneSerie++
    if (!serie.value.some(s => s.id === nuova.id)) serie.value.push(nuova)
    if (nuova.record) toast(testoRecord(eg.esercizio.nome, nuova.record), 'info', 6000)
    for (let k = n + 1; k <= totaleSerie(eg); k++) {
      const nb = bozze[chiave(eg.id, k, lato)]
      if (nb && !nb.toccato) { nb.rip = b.rip; nb.car = b.car }
    }
    if (lato === 'SX') {
      const dx = bozze[chiave(eg.id, n, 'DX')]
      if (dx && !dx.toccato) dx.car = b.car
    }
    if (esercizi.value.every(eCompleto)) ferma()
    else if (autoAvvio.value) avviaRecupero(eg.unilaterale ? durataUnilaterale.value : undefined)
    vaiAlProssimo(eg)
  } catch (e) {
    errore(e)
    risincronizzaSerie()
  } finally { occupato.value = false }
}

async function annulla(s) {
  versioneSerie++
  occupato.value = true
  try {
    await api(`/allenamenti/${allenamento.value.id}/serie/${s.id}`, 'DELETE')
    versioneSerie++
    const eraUltima = serie.value.every(x => new Date(x.timestampCompletamento) <= new Date(s.timestampCompletamento))
    serie.value = serie.value.filter(x => x.id !== s.id)
    const b = bozze[chiave(s.esercizioGiorno.id, s.numeroSerie, s.lato || null)]
    if (b) { b.rip = s.ripetizioniEffettuate; b.car = s.caricoEffettivo; b.toccato = true }
    if (eraUltima) ferma()
  } catch (e) {
    errore(e)
    risincronizzaSerie()
  } finally { occupato.value = false }
}

async function termina() {
  const mancano = Math.max(0, serieTotali.value - serie.value.length)
  const testo = mancano
    ? (mancano === 1 ? 'Manca 1 serie' : 'Mancano ' + mancano + ' serie') + ". Terminare comunque l'allenamento?"
    : "Confermi di voler terminare l'allenamento?"
  if (!await conferma(testo, { etichetta: 'Termina', pericolo: false })) return
  const id = allenamento.value.id
  try {
    await api(`/allenamenti/${id}/termina`, 'PUT')
    ferma()
    allenamento.value = null
    esercizi.value = []; serie.value = []
    svuotaAvvicinamento()
    Object.keys(bozze).forEach(k => delete bozze[k])
    Object.keys(extra).forEach(k => delete extra[k])
    await caricaSchede()
    caricaUltimo()
    if (usaRange.value) caricaConsigli(id)
  } catch (e) { errore(e) }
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
      <p v-if="ultimo" class="dim spiegazione">
        Ultimo allenamento eseguito: <strong>{{ ultimo.giorno.nome }}</strong> · {{ dataIt(ultimo.dataInizio) }}
      </p>
      <div v-if="!schede.length" class="card vuoto">
        Non hai ancora nessuna scheda. <RouterLink to="/schede">Crea la prima scheda</RouterLink>
      </div>
      <div v-else class="card">
        <label class="campo">
          <span>Scheda</span>
          <select v-model="schedaId">
            <option value="">Seleziona scheda…</option>
            <option v-for="s in schede" :key="s.id" :value="s.id">{{ s.nome }}</option>
          </select>
        </label>
        <div v-if="schedaId" class="elenco-scelte">
          <p v-if="!giorni.length" class="dim">Questa scheda non ha ancora giorni.</p>
          <button v-for="g in giorni" :key="g.id" class="scelta" :aria-pressed="giornoId === g.id" @click="giornoId = g.id">{{ g.nome }}</button>
        </div>
        <button class="btn btn-fatto btn-blocco" :disabled="!giornoId || occupato" @click="avvia">Avvia allenamento</button>
      </div>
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
      <p v-if="proiezione" class="conteggio proiezione" :class="{ 'proiezione-sfora': proiezione.sfora }">{{ proiezione.testo }}</p>

      <RestPanel />

      <p v-if="!esercizi.length" class="card vuoto">Questo giorno non ha esercizi. Aggiungili da Schede.</p>
      <ExerciseCard v-for="eg in esercizi" :key="eg.id" :eg="eg" :serie="serie" :bozze="bozze" :avv-fatte="avvFatte" :ultima="ultima[eg.id]"
                    :passo-kg="passoKg" :occupato="occupato" :totale="totaleSerie(eg)" :rimovibile="rimovibile(eg)"
                    @spunta="spunta" @annulla="annulla" @aggiungi="aggiungiSerie" @togli="togliSerie" @avvicinamento="avvicinamento" />

      <button id="btn-termina" class="btn btn-pericolo btn-blocco termina" @click="termina">Termina allenamento</button>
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
