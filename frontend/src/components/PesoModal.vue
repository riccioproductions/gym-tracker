<script setup>
import { ref, computed, watch } from 'vue'
import { api } from '../api'
import { errore, conferma, toast } from '../composables/useUi'
import { dataIt } from '../utils'
import Modal from './Modal.vue'
import Stepper from './Stepper.vue'

const props = defineProps({ aperto: Boolean })
const emit = defineEmits(['chiudi'])

const oggi = () => new Date().toLocaleDateString('sv-SE') // AAAA-MM-GG nel fuso del dispositivo
const punti = ref([])        // dalla misurazione più vecchia alla più recente
const caricamento = ref(false)
const occupato = ref(false)
const data = ref(oggi())
const kg = ref(null)
const scelto = ref(null)

async function carica() {
  caricamento.value = true
  try {
    punti.value = await api('/peso')
    scelto.value = punti.value.length ? punti.value.length - 1 : null
    if (kg.value === null && punti.value.length) kg.value = punti.value[punti.value.length - 1].kg
  } catch (e) { errore(e); emit('chiudi') } finally { caricamento.value = false }
}
watch(() => props.aperto, a => { if (a) { data.value = oggi(); carica() } })

async function salva() {
  if (!data.value) return errore(new Error('Scegli la data.'))
  if (kg.value === null || !(kg.value > 0)) return errore(new Error('Inserisci il peso.'))
  occupato.value = true
  try {
    await api('/peso', 'POST', { data: data.value, kg: kg.value })
    await carica()
    toast('Peso salvato.')
  } catch (e) { errore(e) } finally { occupato.value = false }
}

async function elimina(p) {
  if (!await conferma(`Confermi l'eliminazione della misurazione del ${dataIt(p.data)}?`)) return
  try { await api(`/peso/${p.id}`, 'DELETE'); await carica() } catch (e) { errore(e) }
}

// ---- Grafico: solo geometria, l'asse X è proporzionale al tempo trascorso tra le misurazioni ----
const W = 320, H = 190, L = 44, R = 14, T = 14, B = 28
const fmt = n => String(Math.round(n * 100) / 100).replace('.', ',')
const breve = iso => new Date(iso).toLocaleDateString('it-IT', { day: 'numeric', month: 'short' })
const tempo = p => new Date(p.data).getTime()

const scala = computed(() => {
  const v = punti.value.map(p => p.kg)
  if (!v.length) return null
  const min = Math.min(...v), max = Math.max(...v)
  const pad = min === max ? 1 : (max - min) * 0.15
  return { min, max, y0: min - pad, y1: max + pad }
})
const t0 = computed(() => (punti.value.length ? tempo(punti.value[0]) : 0))
const t1 = computed(() => (punti.value.length ? tempo(punti.value[punti.value.length - 1]) : 0))
const x = p => (t1.value === t0.value ? (L + W - R) / 2 : L + ((tempo(p) - t0.value) / (t1.value - t0.value)) * (W - L - R))
const y = v => T + (1 - (v - scala.value.y0) / (scala.value.y1 - scala.value.y0)) * (H - T - B)
const linea = computed(() => punti.value.map(p => `${x(p)},${y(p.kg)}`).join(' '))
const tacche = computed(() => (scala.value ? [...new Set([scala.value.min, scala.value.max])] : []))

const attivo = computed(() => (scelto.value != null ? punti.value[scelto.value] : null))
// Differenza rispetto alla misurazione precedente
const variazione = computed(() => {
  if (scelto.value == null || scelto.value < 1) return null
  const d = Math.round((attivo.value.kg - punti.value[scelto.value - 1].kg) * 100) / 100
  return { testo: (d > 0 ? '+' : '') + fmt(d) + ' kg', classe: d > 0 ? 'su' : d < 0 ? 'giu' : 'uguale' }
})
const recenti = computed(() => [...punti.value].reverse().slice(0, 10))
</script>

<template>
  <Modal :aperto="aperto" titolo="Peso corporeo" @chiudi="emit('chiudi')">
    <!-- Nuova misurazione -->
    <label class="campo">
      <span>Data</span>
      <input v-model="data" type="date" :max="oggi()">
    </label>
    <Stepper v-model="kg" etichetta="Peso (kg)" :step="0.1" :min="20" :max="500" decimale />
    <button class="btn btn-primario btn-blocco" style="margin: 12px 0 18px" :disabled="occupato" @click="salva">Salva peso</button>
    <p class="dim spiegazione" style="margin-top: -8px">Una sola misurazione per giorno: salvando sulla stessa data, il valore viene aggiornato.</p>

    <!-- Grafico -->
    <p v-if="caricamento" class="dim">Caricamento…</p>
    <p v-else-if="!punti.length" class="dim">Nessuna misurazione ancora. Aggiungi la prima.</p>
    <template v-else>
      <svg :viewBox="`0 0 ${W} ${H}`" class="grafico" role="img" aria-label="Andamento del peso corporeo">
        <g v-for="t in tacche" :key="t">
          <line :x1="L" :x2="W - R" :y1="y(t)" :y2="y(t)" class="g-griglia" />
          <text :x="L - 6" :y="y(t) + 4" class="g-testo" text-anchor="end">{{ fmt(t) }}</text>
        </g>
        <polyline v-if="punti.length > 1" :points="linea" class="g-linea" />
        <g v-for="(p, i) in punti" :key="p.id" @click="scelto = i">
          <circle :cx="x(p)" :cy="y(p.kg)" r="16" fill="transparent" />
          <circle :cx="x(p)" :cy="y(p.kg)" :r="i === scelto ? 6 : 4" class="g-punto" :class="{ attivo: i === scelto }" />
        </g>
        <text :x="x(punti[0])" :y="H - 8" class="g-testo" :text-anchor="punti.length > 1 ? 'start' : 'middle'">{{ breve(punti[0].data) }}</text>
        <text v-if="punti.length > 1" :x="x(punti[punti.length - 1])" :y="H - 8" class="g-testo" text-anchor="end">{{ breve(punti[punti.length - 1].data) }}</text>
      </svg>
      <p v-if="attivo" class="grafico-dettaglio">
        <strong class="num">{{ fmt(attivo.kg) }} kg</strong>
        <span v-if="variazione" class="num" :class="'trend-' + variazione.classe">{{ variazione.testo }}</span>
        <span class="dim">{{ dataIt(attivo.data) }}</span>
      </p>
      <p class="dim spiegazione">Tocca un punto per i dettagli.</p>

      <!-- Ultime misurazioni -->
      <h3 style="margin-top: 8px">Ultime misurazioni</h3>
      <ul class="righe">
        <li v-for="p in recenti" :key="p.id" class="riga">
          <div class="riga-testo">
            <strong class="num">{{ fmt(p.kg) }} kg</strong>
            <span class="dim">{{ dataIt(p.data) }}</span>
          </div>
          <button class="btn btn-pericolo btn-sm" @click="elimina(p)">Elimina</button>
        </li>
      </ul>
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
