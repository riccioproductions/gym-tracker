import { computed, ref } from 'vue'
import { api } from '../api'
import { ascoltaCoda, chiaveAvvicinamento, coda, doppioTocco, segnaAvvicinamento, soloSulTelefono } from './useCoda'

export { chiaveAvvicinamento }

const allenamentoAperto = ref(null)
export const avvConfermate = ref({})
let versione = 0

export const avvFatte = computed(() => {
  const esito = { ...avvConfermate.value }
  for (const op of coda.value) {
    if (op.tipo !== 'avvicinamento' || op.allenamentoId !== allenamentoAperto.value) continue
    const chiave = chiaveAvvicinamento(op.egId, op.indice)
    if (op.fatta) esito[chiave] = true
    else delete esito[chiave]
  }
  return esito
})

export function apriAvvicinamento(allenamentoId, confermate = {}) {
  versione++
  allenamentoAperto.value = allenamentoId
  avvConfermate.value = confermate
}

export async function caricaAvvicinamento(allenamentoId) {
  if (allenamentoAperto.value !== allenamentoId) apriAvvicinamento(allenamentoId)
  if (soloSulTelefono(allenamentoId)) return
  for (;;) {
    const iniziale = versione
    let fatte
    try { fatte = await api(`/allenamenti/${allenamentoId}/avvicinamento`) } catch { return }
    if (allenamentoAperto.value !== allenamentoId) return
    if (iniziale !== versione) continue
    avvConfermate.value = Object.fromEntries(fatte.map(f => [chiaveAvvicinamento(f.esercizioGiornoId, f.indice), true]))
    return
  }
}

export function cambiaAvvicinamento(allenamentoId, egId, indice) {
  const chiave = chiaveAvvicinamento(egId, indice)
  if (doppioTocco(chiave)) return null
  if (allenamentoAperto.value !== allenamentoId) apriAvvicinamento(allenamentoId)
  const fatta = !avvFatte.value[chiave]
  segnaAvvicinamento({ allenamentoId, egId, indice, fatta })
  return fatta
}

ascoltaCoda(({ op, errore }) => {
  if (op?.tipo !== 'avvicinamento' || op.allenamentoId !== allenamentoAperto.value || errore) return
  versione++
  const { [chiaveAvvicinamento(op.egId, op.indice)]: _, ...altre } = avvConfermate.value
  avvConfermate.value = op.fatta ? { ...altre, [chiaveAvvicinamento(op.egId, op.indice)]: true } : altre
})
