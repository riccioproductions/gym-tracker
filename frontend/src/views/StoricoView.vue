<script setup>
import { ref, watch, onActivated } from 'vue'
import { api } from '../api'
import { errore, conferma } from '../composables/useUi'
import StoricoCard from '../components/StoricoCard.vue'
import AndamentoModal from '../components/AndamentoModal.vue'
import PesoModal from '../components/PesoModal.vue'

const schede = ref([])
const giorni = ref([])
const schedaId = ref('')
const giornoId = ref('')
const voci = ref([])
const mostraGiorno = ref(true)
const messaggio = ref('')
const caricamento = ref(false)
const andamento = ref({ id: null, nome: '' }) // esercizio di cui si sta guardando il grafico
const pesoAperto = ref(false)                 // popup del peso corporeo

async function init() {
  try {
    schede.value = await api('/schede')
    if (schedaId.value && !schede.value.some(s => s.id === schedaId.value)) schedaId.value = ''
    await ricarica()
  } catch (e) { errore(e) }
}
onActivated(init)

// Vista predefinita: ultimi 8 allenamenti. Riepilogo e trend (rispetto alla sessione precedente dello STESSO giorno) arrivano già calcolati dal server.
async function caricaRecenti() {
  caricamento.value = true
  try {
    voci.value = await api('/storico/recenti?limite=8')
    mostraGiorno.value = true
    messaggio.value = voci.value.length ? '' : 'Nessun allenamento registrato ancora.'
  } finally { caricamento.value = false }
}

async function caricaGiorno() {
  caricamento.value = true
  try {
    voci.value = await api(`/storico/giorno/${giornoId.value}`)
    mostraGiorno.value = false
    messaggio.value = voci.value.length ? '' : 'Nessun allenamento registrato per questo giorno.'
  } finally { caricamento.value = false }
}

async function ricarica() {
  try {
    if (giornoId.value) await caricaGiorno()
    else if (schedaId.value) { voci.value = []; messaggio.value = 'Seleziona un giorno per vedere lo storico.' }
    else await caricaRecenti()
  } catch (e) { errore(e) }
}

// Nei select si usano watcher (non @change) per essere sicuri che il v-model sia già aggiornato
watch(schedaId, async () => {
  giornoId.value = ''
  giorni.value = []
  try {
    if (schedaId.value) giorni.value = await api(`/schede/${schedaId.value}/giorni`)
    await ricarica()
  } catch (e) { errore(e) }
})
watch(giornoId, () => { if (giornoId.value) ricarica() })

function mostraRecenti() {
  schedaId.value = ''
  giornoId.value = ''
}

async function elimina(id) {
  if (!await conferma("Confermi l'eliminazione definitiva di questo log allenamento? L'operazione non è reversibile.")) return
  try { await api(`/allenamenti/${id}`, 'DELETE'); await ricarica() } catch (e) { errore(e) }
}
</script>

<template>
  <section>
    <header class="titolo-pagina">
      <h1>Storico allenamenti</h1>
      <button class="btn btn-sm" @click="pesoAperto = true">Peso corporeo</button>
    </header>

    <div class="card filtri">
      <label class="campo">
        <span>Filtra per scheda</span>
        <select v-model="schedaId">
          <option value="">Tutte (ultimi allenamenti)</option>
          <option v-for="s in schede" :key="s.id" :value="s.id">{{ s.nome }}</option>
        </select>
      </label>
      <label v-if="schedaId" class="campo">
        <span>Filtra per giorno</span>
        <select v-model="giornoId">
          <option value="">Seleziona giorno…</option>
          <option v-for="g in giorni" :key="g.id" :value="g.id">{{ g.nome }}</option>
        </select>
      </label>
      <button v-if="schedaId || giornoId" class="btn btn-ghost btn-blocco" @click="mostraRecenti">Mostra ultimi allenamenti</button>
    </div>

    <p v-if="caricamento" class="vuoto">Caricamento…</p>
    <p v-else-if="messaggio" class="vuoto">{{ messaggio }}</p>
    <StoricoCard v-for="v in voci" :key="v.id" :voce="v" :mostra-giorno="mostraGiorno"
                 @elimina="elimina" @andamento="(id, nome) => andamento = { id, nome }" />

    <AndamentoModal :esercizio-giorno-id="andamento.id" :nome="andamento.nome"
                    @chiudi="andamento = { id: null, nome: '' }" />

    <PesoModal :aperto="pesoAperto" @chiudi="pesoAperto = false" />
  </section>
</template>
