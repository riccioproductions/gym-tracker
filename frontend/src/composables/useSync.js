import { watch, nextTick } from 'vue'
import { api } from '../api'
import { token } from './useAuth'
import { passoKg, accento, temaChiaro, accentoValido, vetro, storicoSoloMinimo, usaRange, incrementoKg, applicaSuggerimenti, durataObiettivo, avvicinamentoAttivo, avvicinamentoTesto } from './useSettings'
import { durata, durataUnilaterale, autoAvvio, allarmeAttivo } from './useRestTimer'

// Impostazioni salvate sull'account: valgono su ogni dispositivo. Restano fuori quelle legate al dispositivo
// (notifica di sistema, scheda scelta). Ogni valore resta anche in localStorage, così l'app funziona offline.
const CAMPI = {
  passoKg,
  accento,
  temaChiaro,
  vetro,
  storicoSoloMinimo,
  usaRange,
  incrementoKg,
  applicaSuggerimenti,
  durataObiettivo,
  recuperoDurata: durata,
  recuperoUnilaterale: durataUnilaterale,
  recuperoAuto: autoAvvio,
  allarmeApp: allarmeAttivo,
  avvicinamentoAttivo,
  avvicinamentoSerie: avvicinamentoTesto
}

const istantanea = () => Object.fromEntries(Object.entries(CAMPI).map(([k, r]) => [k, r.value]))

let pronto = false // finché è false, i cambi (anche quelli arrivati dal server) non vengono rispediti
let timer = null

watch(Object.values(CAMPI), () => {
  if (!pronto || !token.value) return
  clearTimeout(timer)
  timer = setTimeout(() => api('/impostazioni', 'PUT', istantanea()).catch(() => {}), 800)
})

/** Il server è la fonte di verità. Se non ha ancora nulla (primo avvio), ci carica le impostazioni di questo dispositivo. */
export async function sincronizzaImpostazioni() {
  if (!token.value) return
  pronto = false
  try {
    const remote = await api('/impostazioni')
    if (remote && Object.keys(remote).length) {
      for (const [k, r] of Object.entries(CAMPI)) {
        const v = remote[k]
        if (v === undefined || typeof v !== typeof r.value) continue
        if (k === 'accento' && !accentoValido(v)) continue
        r.value = v
      }
    } else {
      await api('/impostazioni', 'PUT', istantanea())
    }
  } catch { /* offline: restano i valori locali */ }
  await nextTick() // i watch partono dopo: così i valori appena ricevuti non vengono rispediti
  pronto = true
}

// Al ritorno in primo piano si riallinea con quanto cambiato da un altro dispositivo
document.addEventListener('visibilitychange', () => { if (!document.hidden) sincronizzaImpostazioni() })
