import { reactive } from 'vue'
import { api } from '../api'

export const avvFatte = reactive({})
export const chiaveAvvicinamento = (egId, indice) => `avv_${egId}_${indice}`

const inAttesa = new Set()
let versione = 0
let allenamentoCaricato = null

export function svuotaAvvicinamento() {
  versione++
  Object.keys(avvFatte).forEach(k => delete avvFatte[k])
}

export async function caricaAvvicinamento(allenamentoId) {
  if (allenamentoCaricato !== allenamentoId) svuotaAvvicinamento()
  allenamentoCaricato = allenamentoId
  const iniziale = versione
  let fatte
  try { fatte = await api(`/allenamenti/${allenamentoId}/avvicinamento`) } catch { return }
  if (iniziale !== versione || inAttesa.size) return
  svuotaAvvicinamento()
  for (const f of fatte) avvFatte[chiaveAvvicinamento(f.esercizioGiornoId, f.indice)] = true
}

function imposta(chiave, fatta) {
  versione++
  if (fatta) avvFatte[chiave] = true
  else delete avvFatte[chiave]
}

async function salva(percorso, metodo) {
  try { await api(percorso, metodo, null, 6000) } catch (e) {
    if (!e.rete) throw e
    await api(percorso, metodo, null, 6000)
  }
}

export async function cambiaAvvicinamento(allenamentoId, egId, indice) {
  const chiave = chiaveAvvicinamento(egId, indice)
  if (inAttesa.has(chiave)) return
  const fatta = !avvFatte[chiave]
  inAttesa.add(chiave)
  imposta(chiave, fatta)
  try {
    await salva(`/allenamenti/${allenamentoId}/avvicinamento/${egId}/${indice}`, fatta ? 'PUT' : 'DELETE')
  } catch (e) {
    imposta(chiave, !fatta)
    throw e
  } finally { inAttesa.delete(chiave) }
}
