import { ref, computed, watch } from 'vue'
import { now } from './useNow'
import { ls } from '../utils'
import { pushAttivo, programmaRecupero, annullaRecupero } from './usePush'

const K_DURATA = 'gt_recupero_durata'
const K_FINE = 'gt_recupero_fine'
const K_AUTO = 'gt_recupero_auto'
const K_SCADUTO = 'gt_recupero_scaduto'

export const PRESET = [90, 180, 300]
export const PASSO = 15

export const durata = ref(Number(ls.get(K_DURATA, 180)))   // durata predefinita (default 3:00)
export const autoAvvio = ref(ls.get(K_AUTO, true))         // parte da solo dopo ogni serie
export const fine = ref(null)                              // orario assoluto di fine (ms)
export const totale = ref(durata.value)
export const appenaFinito = ref(false)

// Ritardo: dopo la fine del recupero conta in avanti finché non registri la serie successiva
const FINESTRA_RITARDO = 30 * 60 * 1000 // oltre 30 min il dato è considerato vecchio
export const TOLLERANZA = 30 // secondi concessi dopo la fine del recupero per iniziare la serie
const salvatoScaduto = ls.get(K_SCADUTO, null)
export const scadutoDa = ref(salvatoScaduto && Date.now() - salvatoScaduto < FINESTRA_RITARDO ? salvatoScaduto : null)
export const inRitardo = computed(() => scadutoDa.value !== null && fine.value === null && now.value - scadutoDa.value > TOLLERANZA * 1000)
export const ritardo = computed(() => (scadutoDa.value ? Math.max(0, Math.floor((now.value - scadutoDa.value) / 1000) - TOLLERANZA) : 0))
function impostaScaduto(v) { scadutoDa.value = v; ls.set(K_SCADUTO, v) }
export const azzeraRitardo = () => impostaScaduto(null)

export const inCorso = computed(() => fine.value !== null)
export const rimanenti = computed(() => (fine.value ? Math.max(0, Math.ceil((fine.value - now.value) / 1000)) : 0))
export const progresso = computed(() => (inCorso.value ? Math.min(1, 1 - rimanenti.value / Math.max(1, totale.value)) : 0))

watch(durata, v => ls.set(K_DURATA, v))
export const durataUnilaterale = ref(Number(ls.get('gt_recupero_durata_uni', 90))) // recupero dopo ogni sottoserie SX/DX
watch(durataUnilaterale, v => ls.set('gt_recupero_durata_uni', v))
export const allarmeAttivo = ref(ls.get('gt_allarme_app', true))   // suono + vibrazione in app
export const notificaAttiva = ref(ls.get('gt_notifica', true))     // notifica di sistema

watch(autoAvvio, v => ls.set(K_AUTO, v))
watch(allarmeAttivo, v => ls.set('gt_allarme_app', v))
watch(notificaAttiva, v => ls.set('gt_notifica', v))

// Notifica push dal server (arriva anche a schermo spento): va riallineata a ogni cambio del recupero
function sincronizzaPush() {
  if (!pushAttivo.value || !notificaAttiva.value) return
  if (fine.value === null) return annullaRecupero()
  programmaRecupero(Math.max(1, Math.round((fine.value - Date.now()) / 1000)))
}

export function imposta(secondi) {
  durata.value = Math.min(900, Math.max(15, secondi))
}

export function impostaUnilaterale(secondi) {
  durataUnilaterale.value = Math.min(900, Math.max(15, secondi))
}

export function avvia(secondi = durata.value, fineForzata = null) {
  impostaScaduto(null)
  totale.value = secondi
  fine.value = fineForzata ?? Date.now() + secondi * 1000
  appenaFinito.value = false
  ls.set(K_FINE, { fine: fine.value, totale: totale.value })
  sincronizzaPush()
}

export function ferma() {
  impostaScaduto(null)
  const eraAttivo = fine.value !== null
  fine.value = null
  ls.set(K_FINE, { fine: 0, stop: Date.now() })
  if (eraAttivo) sincronizzaPush() // annulla l'invio programmato
}

/** Aggiusta il recupero in corso (+/- scaglioni da 15s). */
export function regola(delta) {
  if (!inCorso.value) return
  const nuovaFine = fine.value + delta * 1000
  if (nuovaFine <= Date.now() + 1000) return ferma()
  fine.value = nuovaFine
  totale.value = Math.max(15, totale.value + delta)
  ls.set(K_FINE, { fine: fine.value, totale: totale.value })
  sincronizzaPush()
}

/** Dopo un refresh/riapertura: riprende il recupero ancora attivo o il ritardo in corso. */
export function ripristina(serie, completo = false) {
  const salvato = ls.get(K_FINE, null)
  let ripresa = salvato && salvato.fine > Date.now() ? salvato : null
  if (completo) impostaScaduto(null)
  if (!ripresa && serie?.length) {
    const stop = salvato?.stop ?? 0
    const ultimaSerie = serie.reduce((a, b) => (new Date(b.timestampCompletamento) > new Date(a.timestampCompletamento) ? b : a))
    const ultima = new Date(ultimaSerie.timestampCompletamento).getTime()
    const dur = ultimaSerie.lato ? durataUnilaterale.value : durata.value
    const t = ultima + dur * 1000
    if (scadutoDa.value && ultima > scadutoDa.value) impostaScaduto(null) // serie già registrata dopo la fine del recupero
    const inizioSalvato = salvato?.fine > 0 ? salvato.fine - (salvato.totale || 0) * 1000 : 0
    const scadutoSalvato = salvato?.fine > 0 && inizioSalvato >= ultima - 2000
    if (scadutoSalvato) {
      if (!completo && scadutoDa.value === null && Date.now() - salvato.fine < FINESTRA_RITARDO) impostaScaduto(salvato.fine)
    } else if (ultima > stop && t > Date.now()) ripresa = { fine: t, totale: dur }
    else if (!completo && ultima > stop && scadutoDa.value === null && Date.now() - t < FINESTRA_RITARDO) impostaScaduto(t)
  }
  if (ripresa) avvia(ripresa.totale, ripresa.fine)
}

export function chiudiFinito() { appenaFinito.value = false }

// ---- Avviso di fine recupero: suono + vibrazione + notifica + banner (niente alert bloccante) ----
let audio = null
export function sbloccaAudio() {
  try {
    audio ??= new (window.AudioContext || window.webkitAudioContext)()
    if (audio.state !== 'running') audio.resume() // su iOS lo stato può essere anche 'interrupted'
  } catch { /* audio non disponibile */ }
}

// Suono tipo sveglia: 3 raffiche da 3 beep acuti ad onda quadra (molto più penetrante di un tono dolce)
async function suona() {
  if (!audio) return
  if (audio.state !== 'running') { try { await audio.resume() } catch { /* ignora */ } }
  if (audio.state !== 'running') return
  const inizio = audio.currentTime + 0.03
  for (let raffica = 0; raffica < 3; raffica++) {
    for (let beep = 0; beep < 3; beep++) {
      const t = inizio + raffica * 0.9 + beep * 0.2
      const o = audio.createOscillator()
      const g = audio.createGain()
      o.type = 'square'
      o.frequency.value = beep % 2 ? 2400 : 1800
      g.gain.setValueAtTime(0.0001, t)
      g.gain.exponentialRampToValueAtTime(0.45, t + 0.01)
      g.gain.setValueAtTime(0.45, t + 0.11)
      g.gain.exponentialRampToValueAtTime(0.0001, t + 0.14)
      o.connect(g); g.connect(audio.destination)
      o.start(t); o.stop(t + 0.15)
    }
  }
}

// Anteprima dell'avviso completo (suono + vibrazione + popup) senza aspettare il timer
export function provaSuono() {
  sbloccaAudio()
  appenaFinito.value = true
}

// L'avviso si ripete ogni 4 secondi finché non tocchi lo schermo (chiudiFinito) o non parte un nuovo recupero
let ripetizione = null
watch(appenaFinito, attivo => {
  clearInterval(ripetizione)
  ripetizione = null
  if (!attivo) return
  const avviso = () => {
    if (allarmeAttivo.value) suona()
    try { if (allarmeAttivo.value) navigator.vibrate?.([400, 150, 400, 150, 400, 150, 700]) } catch { /* ignora */ }
  }
  avviso()
  ripetizione = setInterval(avviso, 4000)
})

export function chiediNotifiche() {
  try { if ('Notification' in window && Notification.permission === 'default') Notification.requestPermission() } catch { /* ignora */ }
}

// Notifica di sistema locale. Usa lo stesso tag della push: se ne esiste già una recente (la push del server
// arrivata quasi insieme) la sostituisce in silenzio, così non si sente due volte.
async function notificaLocale() {
  const titolo = 'Recupero terminato'
  const opz = { body: 'Puoi iniziare la serie successiva.', tag: 'recupero' }
  const reg = await (navigator.serviceWorker?.getRegistration() ?? Promise.resolve())
  if (!reg) { new Notification(titolo, opz); return }
  let recente = false
  try {
    const esistenti = await reg.getNotifications({ tag: 'recupero' })
    recente = esistenti.some(n => Date.now() - (n.data?.ts || 0) < 30000)
  } catch { /* si mostra normalmente */ }
  await reg.showNotification(titolo, { ...opz, renotify: !recente, data: { ts: Date.now() }, icon: '/icon-192.png', badge: '/badge-96.png' })
}

function finito() {
  const finita = fine.value // orario reale di fine, anche se il tab era sospeso
  const scadutoInBackground = Date.now() - finita > 5000 // l'app era sospesa: scopre la scadenza solo alla riapertura
  const nascosta = document.hidden // schermo bloccato o app in secondo piano proprio ora
  ferma()
  impostaScaduto(finita)
  // Con la push attiva, se l'app non è in primo piano l'avviso lo dà solo la push del server:
  // niente popup/suono/notifica locale, altrimenti alla riapertura l'avviso si ripete.
  if ((scadutoInBackground || nascosta) && pushAttivo.value && notificaAttiva.value) return
  appenaFinito.value = true
  if (scadutoInBackground) return // niente notifica locale: l'utente sta già guardando l'app
  try {
    // Notifica di sistema sempre, anche con l'app in primo piano (oltre al popup)
    if (notificaAttiva.value && 'Notification' in window && Notification.permission === 'granted') {
      notificaLocale().catch(() => {})
    }
  } catch { /* ignora */ }
}

watch(now, n => { if (fine.value !== null && n >= fine.value) finito() })

// Al ritorno in primo piano: riattiva l'audio (iOS lo sospende) e, se l'allarme è già scattato, riparte il suono
document.addEventListener('visibilitychange', () => {
  if (document.hidden) return
  sbloccaAudio()
  // Riaperta l'app, la notifica di recupero già mostrata non serve più: si toglie dal centro notifiche
  navigator.serviceWorker?.getRegistration()
    .then(r => r?.getNotifications({ tag: 'recupero' }))
    .then(lista => lista?.forEach(n => n.close()))
    .catch(() => {})
  if (appenaFinito.value && allarmeAttivo.value) setTimeout(suona, 200)
})
