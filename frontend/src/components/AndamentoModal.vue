<script setup>
import { ref, computed, watch } from 'vue'
import { api } from '../api'
import { errore } from '../composables/useUi'
import { dataIt } from '../utils'
import Modal from './Modal.vue'

const props = defineProps({ esercizioGiornoId: Number, nome: String })
const emit = defineEmits(['chiudi'])

const tutti = ref([])
const record = ref(null)
const modo = ref('carico')
const punti = computed(() => (modo.value === 'massimale' ? tutti.value.filter(p => p.massimale != null) : tutti.value))
const valore = p => (modo.value === 'massimale' ? p.massimale : p.caricoMassimo)
const haMassimale = computed(() => tutti.value.some(p => p.massimale != null))
const caricamento = ref(false)
const scelto = ref(null)

watch(() => props.esercizioGiornoId, async id => {
  tutti.value = []
  record.value = null
  modo.value = 'carico'
  scelto.value = null
  if (id == null) return
  caricamento.value = true
  try {
    const r = await api(`/storico/andamento/${id}`)
    tutti.value = r.punti
    record.value = r.record
    scelto.value = r.punti.length - 1
  } catch (e) { errore(e); emit('chiudi') } finally { caricamento.value = false }
})

watch(modo, () => { scelto.value = punti.value.length - 1 })

// Solo geometria del disegno: i valori arrivano già calcolati dal server
const W = 320, H = 190, L = 44, R = 14, T = 14, B = 28
const fmt = n => String(Math.round(n * 100) / 100).replace('.', ',')
const breve = iso => new Date(iso).toLocaleDateString('it-IT', { day: 'numeric', month: 'short' })

const scala = computed(() => {
  const v = punti.value.map(valore)
  if (!v.length) return null
  const min = Math.min(...v), max = Math.max(...v)
  const pad = min === max ? 1 : (max - min) * 0.15
  return { min, max, y0: Math.max(0, min - pad), y1: max + pad }
})
const x = i => punti.value.length === 1 ? (L + W - R) / 2 : L + i * (W - L - R) / (punti.value.length - 1)
const y = v => T + (1 - (v - scala.value.y0) / (scala.value.y1 - scala.value.y0)) * (H - T - B)
const linea = computed(() => punti.value.map((p, i) => `${x(i)},${y(valore(p))}`).join(' '))
const tacche = computed(() => (scala.value ? [...new Set([scala.value.min, scala.value.max])] : []))
const attivo = computed(() => (scelto.value != null ? punti.value[scelto.value] : null))
</script>

<template>
  <Modal :aperto="esercizioGiornoId != null" :titolo="nome ? `Andamento · ${nome}` : 'Andamento'" @chiudi="emit('chiudi')">
    <p v-if="caricamento" class="dim">Caricamento…</p>
    <p v-else-if="!punti.length" class="dim">Nessun dato di carico per questo esercizio.</p>
    <template v-else>
      <p v-if="record" class="spiegazione">
        🏆 Record: <strong class="num">{{ fmt(record.carico) }} kg × {{ record.ripetizioni }}</strong>
        <span class="dim"> · {{ dataIt(record.data) }}</span>
      </p>
      <div v-if="haMassimale" class="segmenti" role="group" aria-label="Dato del grafico" style="margin-bottom: 12px">
        <button :aria-pressed="modo === 'carico'" @click="modo = 'carico'">Carico</button>
        <button :aria-pressed="modo === 'massimale'" @click="modo = 'massimale'">Massimale stimato</button>
      </div>
      <svg :viewBox="`0 0 ${W} ${H}`" class="grafico" role="img" :aria-label="modo === 'massimale' ? 'Andamento del massimale stimato' : 'Andamento del carico massimo'">
        <g v-for="t in tacche" :key="t">
          <line :x1="L" :x2="W - R" :y1="y(t)" :y2="y(t)" class="g-griglia" />
          <text :x="L - 6" :y="y(t) + 4" class="g-testo" text-anchor="end">{{ fmt(t) }}</text>
        </g>
        <polyline v-if="punti.length > 1" :points="linea" class="g-linea" />
        <g v-for="(p, i) in punti" :key="i" @click="scelto = i">
          <circle :cx="x(i)" :cy="y(valore(p))" r="16" fill="transparent" />
          <circle :cx="x(i)" :cy="y(valore(p))" :r="i === scelto ? 6 : 4" class="g-punto" :class="{ attivo: i === scelto }" />
        </g>
        <text :x="x(0)" :y="H - 8" class="g-testo" :text-anchor="punti.length > 1 ? 'start' : 'middle'">{{ breve(punti[0].data) }}</text>
        <text v-if="punti.length > 1" :x="x(punti.length - 1)" :y="H - 8" class="g-testo" text-anchor="end">{{ breve(punti[punti.length - 1].data) }}</text>
      </svg>
      <p v-if="attivo" class="grafico-dettaglio">
        <strong class="num">{{ fmt(valore(attivo)) }} kg</strong>
        <span class="dim">{{ dataIt(attivo.data) }} · {{ attivo.ripetizioni }} rip totali</span>
      </p>
      <p v-if="modo === 'massimale'" class="dim spiegazione">Peso stimato per una sola ripetizione, calcolato dalle serie fino a 12 ripetizioni. È un'indicazione, non un carico da provare.</p>
      <p v-else class="dim spiegazione">Carico massimo per sessione (negli unilaterali conta il lato più debole). Tocca un punto per i dettagli.</p>
    </template>
  </Modal>
</template>

<style scoped>
.grafico { width: 100%; height: auto; display: block; }
.g-griglia { stroke: var(--line); stroke-dasharray: 3 4; }
.g-testo { fill: var(--chalk-faint); font-size: 11px; }
.g-linea { fill: none; stroke: var(--accent); stroke-width: 2.5; stroke-linejoin: round; stroke-linecap: round; }
.g-punto { fill: var(--iron); stroke: var(--accent); stroke-width: 2.5; cursor: pointer; }
.g-punto.attivo { fill: var(--accent); }
.grafico-dettaglio { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px 10px; margin: 8px 0 4px; }
.grafico-dettaglio strong { font-size: 1.5rem; color: var(--accent-text); }
</style>
