import { ref, computed, watch } from 'vue'
import { now } from './useNow'
import { ls } from '../utils'
import { pushAttivo, programmaRecupero, annullaRecupero } from './usePush'

const K_DURATA = 'gt_recupero_durata'
const K_FINE = 'gt_recupero_fine'
const K_AUTO = 'gt_recupero_auto'

export const PRESET = [90, 180, 300]
export const PASSO = 15

export const durata = ref(Number(ls.get(K_DURATA, 180)))
export const autoAvvio = ref(ls.get(K_AUTO, true))
export const fine = ref(null)
export const totale = ref(durata.value)
export const appenaFinito = ref(false)

export const inCorso = computed(() => fine.value !== null)
export const rimanenti = computed(() => (fine.value ? Math.max(0, Math.ceil((fine.value - now.value) / 1000)) : 0))
export const progresso = computed(() => (inCorso.value ? Math.min(1, 1 - rimanenti.value / Math.max(1, totale.value)) : 0))

watch(durata, v => ls.set(K_DURATA, v))
export const durataUnilaterale = ref(Number(ls.get('gt_recupero_durata_uni', 90)))
watch(durataUnilaterale, v => ls.set('gt_recupero_durata_uni', v))
export const allarmeAttivo = ref(ls.get('gt_allarme_app', true))
export const notificaAttiva = ref(ls.get('gt_notifica', true))

watch(autoAvvio, v => ls.set(K_AUTO, v))
watch(allarmeAttivo, v => ls.set('gt_allarme_app', v))
watch(notificaAttiva, v => ls.set('gt_notifica', v))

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
  totale.value = secondi
  fine.value = fineForzata ?? Date.now() + secondi * 1000
  appenaFinito.value = false
  ls.set(K_FINE, { fine: fine.value, totale: totale.value })
  sincronizzaPush()
}

export function ferma() {
  const eraAttivo = fine.value !== null
  fine.value = null
  ls.set(K_FINE, { fine: 0, stop: Date.now() })
  if (eraAttivo) sincronizzaPush()
}

export function regola(delta) {
  if (!inCorso.value) return
  const nuovaFine = fine.value + delta * 1000
  if (nuovaFine <= Date.now() + 1000) return ferma()
  fine.value = nuovaFine
  totale.value = Math.max(15, totale.value + delta)
  ls.set(K_FINE, { fine: fine.value, totale: totale.value })
  sincronizzaPush()
}

export function ripristina(serie) {
  const salvato = ls.get(K_FINE, null)
  let ripresa = salvato && salvato.fine > Date.now() ? salvato : null
  if (!ripresa && serie?.length) {
    const stop = salvato?.stop ?? 0
    const ultimaSerie = serie.reduce((a, b) => (new Date(b.timestampCompletamento) > new Date(a.timestampCompletamento) ? b : a))
    const ultima = new Date(ultimaSerie.timestampCompletamento).getTime()
    const dur = ultimaSerie.lato ? durataUnilaterale.value : durata.value
    const t = ultima + dur * 1000
    if (ultima > stop && t > Date.now()) ripresa = { fine: t, totale: dur }
  }
  if (ripresa) avvia(ripresa.totale, ripresa.fine)
}

export function chiudiFinito() { appenaFinito.value = false }

let audio = null
export function sbloccaAudio() {
  try {
    audio ??= new (window.AudioContext || window.webkitAudioContext)()
    if (audio.state !== 'running') audio.resume()
  } catch { /* audio non disponibile */ }
}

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

export function provaSuono() {
  sbloccaAudio()
  appenaFinito.value = true
}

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
  await reg.showNotification(titolo, { ...opz, renotify: !recente, data: { ts: Date.now() }, icon: '/icon-192.png', badge: '/icon-192.png' })
}

function finito() {
  const finita = fine.value
  const scadutoInBackground = Date.now() - finita > 5000
  ferma()
  if (scadutoInBackground && pushAttivo.value && notificaAttiva.value) return
  appenaFinito.value = true
  if (scadutoInBackground) return
  try {
    if (notificaAttiva.value && 'Notification' in window && Notification.permission === 'granted') {
      notificaLocale().catch(() => {})
    }
  } catch { /* ignora */ }
}

watch(now, n => { if (fine.value !== null && n >= fine.value) finito() })

document.addEventListener('visibilitychange', () => {
  if (document.hidden) return
  sbloccaAudio()
  navigator.serviceWorker?.getRegistration()
    .then(r => r?.getNotifications({ tag: 'recupero' }))
    .then(lista => lista?.forEach(n => n.close()))
    .catch(() => {})
  if (appenaFinito.value && allarmeAttivo.value) setTimeout(suona, 200)
})
