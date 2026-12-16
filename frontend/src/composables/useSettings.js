import { ref, watch, computed } from 'vue'
import { ls } from '../utils'

export const PASSI_PESO = [0.25, 0.5, 1, 2.5, 5]
export const ACCENTI = {
  blu: { nome: 'Blu', c: '#3d7bff', ink: '#ffffff' },
  verde: { nome: 'Verde', c: '#34b76b', ink: '#07210f' },
  arancione: { nome: 'Arancione', c: '#ff8a3d', ink: '#1f0d00' },
  viola: { nome: 'Viola', c: '#9b6bff', ink: '#ffffff' },
  rosso: { nome: 'Rosso', c: '#ff4757', ink: '#ffffff' },
  bianco: { nome: 'Bianco', c: '#f4f6f8', ink: '#0f172a' }
}

export const passoKg = ref(Number(ls.get('gt_passo_peso', 0.5)))
const salvato = ls.get('gt_accento', 'arancione')
export const accento = ref(ACCENTI[salvato] ? salvato : 'arancione')

watch(passoKg, v => ls.set('gt_passo_peso', v))
watch(accento, v => {
  ls.set('gt_accento', v)
  const a = ACCENTI[v] || ACCENTI.blu
  document.documentElement.style.setProperty('--accent', a.c)
  document.documentElement.style.setProperty('--accent-ink', a.ink)
}, { immediate: true })

// Effetto vetro (Liquid Glass): da spegnere sugli smartphone poco potenti.
// Come il colore, sta sull'account (vedi useSync.js): vale su ogni dispositivo.
export const vetro = ref(ls.get('gt_vetro', true))
watch(vetro, v => {
  ls.set('gt_vetro', v)
  document.documentElement.classList.toggle('senza-vetro', !v)
}, { immediate: true })

export const storicoSoloMinimo = ref(ls.get('gt_storico_min', true))
watch(storicoSoloMinimo, v => ls.set('gt_storico_min', v))

export const usaRange = ref(ls.get('gt_rep_range', false))
watch(usaRange, v => ls.set('gt_rep_range', v))

export const PASSI_INCREMENTO = [1, 2, 2.5, 5]
export const incrementoKg = ref(Number(ls.get('gt_incremento', 2)))
watch(incrementoKg, v => ls.set('gt_incremento', v))

export const applicaSuggerimenti = ref(ls.get('gt_applica_sugg', false))
watch(applicaSuggerimenti, v => ls.set('gt_applica_sugg', v))

export const durataObiettivo = ref(Number(ls.get('gt_obiettivo_min', 60)))
watch(durataObiettivo, v => ls.set('gt_obiettivo_min', v))

const numero = (chiave, predefinito) => {
  const r = ref(Number(ls.get(chiave, predefinito)))
  watch(r, v => ls.set(chiave, v))
  return r
}

export const MAX_AVVICINAMENTO = 10
const interoTra = (v, min, max) => Math.min(max, Math.max(min, Math.round(Number(v) || 0)))
const normalizzaAvv = lista => (Array.isArray(lista) ? lista : [])
  .slice(0, MAX_AVVICINAMENTO)
  .map(s => ({ perc: interoTra(s?.perc, 1, 100), rip: interoTra(s?.rip, 1, 99) }))

export const avvicinamentoAttivo = ref(ls.get('gt_avv_attivo', true))
watch(avvicinamentoAttivo, v => ls.set('gt_avv_attivo', v))

export const serieAvvicinamento = ref(normalizzaAvv(ls.get('gt_avv_serie', [{ perc: 50, rip: 8 }, { perc: 90, rip: 2 }])))
watch(serieAvvicinamento, v => ls.set('gt_avv_serie', v), { deep: true })

export const avvicinamentoTesto = computed({
  get: () => serieAvvicinamento.value.map(s => `${s.perc}:${s.rip}`).join(','),
  set: v => {
    serieAvvicinamento.value = normalizzaAvv(String(v).split(',').filter(Boolean).map(x => {
      const [perc, rip] = x.split(':')
      return { perc, rip }
    }))
  }
})

export function impostaAvvicinamento(i, campo, v) {
  const s = serieAvvicinamento.value[i]
  if (!s) return
  s[campo] = campo === 'perc' ? interoTra(v, 1, 100) : interoTra(v, 1, 99)
}
export function aggiungiAvvicinamento() {
  const lista = serieAvvicinamento.value
  if (lista.length >= MAX_AVVICINAMENTO) return
  const ultima = lista[lista.length - 1]
  lista.push({ perc: ultima ? Math.min(100, ultima.perc + 10) : 50, rip: ultima ? ultima.rip : 5 })
}
export function rimuoviAvvicinamento(i) {
  serieAvvicinamento.value.splice(i, 1)
}
