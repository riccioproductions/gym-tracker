<script setup>
import { computed } from 'vue'
import { dataIt, oraIt, perEsercizio, riepilogo, trend, compatta, pesoLato, durataIt } from '../utils'
import { storicoSoloMinimo, durataObiettivo } from '../composables/useSettings'

const props = defineProps({ allenamento: Object, serie: Array, precedente: Object, mostraGiorno: Boolean })
defineEmits(['elimina'])

// Durata in minuti (null se l'allenamento non è terminato)
const minuti = computed(() => {
  const a = props.allenamento
  return a.dataFine ? Math.max(0, Math.round((new Date(a.dataFine) - new Date(a.dataInizio)) / 60000)) : null
})
const durata = computed(() => (minuti.value === null ? '-' : durataIt(minuti.value)))
// Minuti oltre la durata obiettivo (0 = nessuno sforamento o obiettivo disattivato)
const oltre = computed(() => (minuti.value === null || !durataObiettivo.value ? 0 : Math.max(0, minuti.value - durataObiettivo.value)))

const completato = computed(() => props.allenamento.stato === 'COMPLETATO')
const esercizi = computed(() => {
  const att = riepilogo(props.serie) // il trend si basa sempre sul lato più debole
  // Spunta in Impostazioni: solo il valore minore per gli unilaterali, oppure entrambi i lati
  const mostrate = storicoSoloMinimo.value ? compatta(props.serie) : props.serie
  return [...perEsercizio(mostrate)].map(([id, lista]) => ({
    id,
    nome: lista[0].nomeEsercizio || lista[0].esercizioGiorno.esercizio.nome,
    serie: [...lista].sort((a, b) => a.numeroSerie - b.numeroSerie || pesoLato(a) - pesoLato(b)),
    trend: trend(att[id], props.precedente ? props.precedente[id] : null)
  }))
})
</script>

<template>
  <article class="card storico">
    <header class="storico-testa">
      <h2 class="storico-giorno">
        {{ mostraGiorno ? allenamento.giorno.nome : dataIt(allenamento.dataInizio) }}
        <span v-if="!completato" class="in-corso">In corso</span>
      </h2>
      <button class="btn btn-pericolo btn-sm btn-icona" aria-label="Elimina allenamento" @click="$emit('elimina', allenamento.id)">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6h18"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>
      </button>
    </header>

    <p class="storico-meta2 dim">{{ mostraGiorno ? dataIt(allenamento.dataInizio) + ' · ' : '' }}{{ oraIt(allenamento.dataInizio) }}</p>
    <p class="storico-durata">
      <strong class="num">{{ durata }}</strong>
      <span v-if="oltre > 0" class="oltre">+{{ durataIt(oltre) }}</span>
    </p>

    <p v-if="!esercizi.length" class="dim">Nessuna serie registrata.</p>
    <div v-for="e in esercizi" :key="e.id" class="storico-esercizio">
      <strong>{{ e.nome }}</strong>
      <span v-if="e.trend" :class="'trend-' + e.trend.tipo" :title="e.trend.titolo" :aria-label="e.trend.titolo">{{ e.trend.simbolo }}</span>
      <div class="serie-chips">
        <span v-for="s in e.serie" :key="s.id" class="tag num">{{ s.lato ? s.lato + ' ' : '' }}{{ s.ripetizioniEffettuate }}×{{ s.caricoEffettivo ?? '-' }}kg</span>
      </div>
    </div>
  </article>
</template>