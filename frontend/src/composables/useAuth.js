import { ref } from 'vue'
import { ls } from '../utils'

const K_TOKEN = 'gt_token'
const K_UTENTE = 'gt_utente'
export const K_COPIA = 'gt_allenamento'
export const K_SCHEDE = 'gt_schede'
// Dati legati all'utente: vanno tolti all'uscita, così il prossimo che entra da questo dispositivo non li eredita
// (comprese le impostazioni: al nuovo accesso arrivano dal server)
const K_DA_PULIRE = [
  K_TOKEN, K_UTENTE, K_COPIA, K_SCHEDE, 'gt_recupero_fine', 'gt_recupero_scaduto', 'gt_scheda', 'gt_extra', 'gt_push', 'gt_push_endpoint',
  'gt_passo_peso', 'gt_accento', 'gt_accento_personale', 'gt_tema_chiaro', 'gt_vetro', 'gt_storico_min', 'gt_rep_range', 'gt_incremento', 'gt_applica_sugg',
  'gt_obiettivo_min', 'gt_recupero_durata', 'gt_recupero_durata_uni', 'gt_recupero_auto', 'gt_allarme_app'
]

export const token = ref(ls.get(K_TOKEN, null))
export const nomeUtente = ref(ls.get(K_UTENTE, ''))
export const chiaveCoda = () => `gt_coda:${nomeUtente.value}`

// Dopo l'accesso si ricarica la pagina: nessuno stato dell'utente precedente resta in memoria (viste, timer, bozze)
export function entra(t, username) {
  ls.set(K_TOKEN, t)
  ls.set(K_UTENTE, username)
  token.value = t
  nomeUtente.value = username
  location.hash = '#/allenamento'
  location.reload()
}

export function esci({ scartaCoda = false } = {}) {
  if (scartaCoda) { try { localStorage.removeItem(chiaveCoda()) } catch {} }
  // Il dispositivo smette di ricevere le notifiche di questo utente (keepalive: la richiesta parte anche col reload)
  try {
    const endpoint = ls.get('gt_push_endpoint', null)
    if (endpoint && token.value) {
      fetch((import.meta.env.VITE_API_BASE || '/api') + '/push/sottoscrizione', {
        method: 'DELETE', keepalive: true,
        headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${token.value}` },
        body: JSON.stringify({ endpoint })
      }).catch(() => {})
    }
  } catch { /* non bloccante */ }
  for (const k of K_DA_PULIRE) { try { localStorage.removeItem(k) } catch { /* storage non disponibile */ } }
  token.value = null
  nomeUtente.value = ''
  location.hash = '#/login'
  location.reload()
}
