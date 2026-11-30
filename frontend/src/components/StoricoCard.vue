<script setup>
import { computed } from 'vue'
import { dataIt, oraIt, durataIt } from '../utils'
import { storicoSoloMinimo, durataObiettivo } from '../composables/useSettings'

const props = defineProps({ voce: Object, mostraGiorno: Boolean })
defineEmits(['elimina', 'andamento'])

const SIMBOLI = { su: '▲', giu: '▼', uguale: '=' }

// Durata in minuti (null se l'allenamento non è terminato)
const minuti = computed(() => {
  const a = props.voce
  return a.dataFine ? Math.max(0, Math.round((new Date(a.dataFine) - new Date(a.dataInizio)) / 60000)) : null
})
const durata = computed(() => (minuti.value === null ? '-' : durataIt(minuti.value)))
// Minuti oltre la durata obiettivo (0 = nessuno sforamento o obiettivo disattivato)
const oltre = computed(() => (minuti.value === null || !durataObiettivo.value ? 0 : Math.max(0, minuti.value - durataObiettivo.value)))

const completato = computed(() => props.voce.stato === 'COMPLETATO')

// Il server manda entrambe le versioni delle serie: qui si sceglie solo quale mostrare (spunta in Impostazioni)
const esercizi = computed(() => props.voce.esercizi.map(e => ({
  ...e,
  mostrate: storicoSoloMinimo.value ? e.serieMinime : e.serie
})))
</script>

<template>
  <article class="card storico">
    <header class="storico-testa">
      <h2 class="storico-giorno">
        {{ mostraGiorno ? voce.giornoNome : dataIt(voce.dataInizio) }}
        <span v-if="!completato" class="in-corso">In corso</span>
      </h2>
      <button class="btn btn-pericolo btn-sm btn-icona" aria-label="Elimina allenamento" @click="$emit('elimina', voce.id)">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
      </button>
    </header>

    <p class="storico-meta2 dim">{{ mostraGiorno ? dataIt(voce.dataInizio) + ' · ' : '' }}{{ oraIt(voce.dataInizio) }}</p>
    <p class="storico-durata">
      <strong class="num">{{ durata }}</strong>
      <span v-if="oltre > 0" class="oltre">+{{ durataIt(oltre) }}</span>
    </p>

    <p v-if="!esercizi.length" class="dim">Nessuna serie registrata.</p>
    <div v-for="e in esercizi" :key="e.esercizioGiornoId" class="storico-esercizio">
      <button type="button" class="nome-esercizio" title="Vedi l'andamento del carico"
              @click="$emit('andamento', e.esercizioGiornoId, e.nome)">{{ e.nome }}</button>
      <span v-if="e.trend" :class="'trend-' + e.trend.tipo" :title="e.trend.titolo" :aria-label="e.trend.titolo">{{ SIMBOLI[e.trend.tipo] }}</span>
      <div class="serie-chips">
        <span v-for="s in e.mostrate" :key="s.id" class="tag num">{{ s.lato ? s.lato + ' ' : '' }}{{ s.ripetizioniEffettuate }}×{{ s.caricoEffettivo ?? '-' }}kg</span>
      </div>
    </div>
  </article>
</template>
