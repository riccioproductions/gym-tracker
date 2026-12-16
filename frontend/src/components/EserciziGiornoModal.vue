<script setup>
import { ref, reactive, watch } from 'vue'
import { api } from '../api'
import { errore, conferma } from '../composables/useUi'
import { passoKg, usaRange } from '../composables/useSettings'
import Modal from './Modal.vue'
import Stepper from './Stepper.vue'

const props = defineProps({ giorno: Object }) // { id, nome } oppure null
const emit = defineEmits(['chiudi'])

const catalogo = ref([])
const lista = ref([])
const spostando = ref(false) // finché una richiesta di riordino è in corso, le frecce sono bloccate
const vuotoForm = () => ({ aperto: false, id: null, esercizioId: '', serie: null, rip: null, carico: null, note: '', unilaterale: false, avvicinamento: false, ripMax: null })
const form = reactive(vuotoForm())

watch(() => props.giorno, async g => {
  Object.assign(form, vuotoForm())
  if (!g) return
  try {
    catalogo.value = await api('/esercizi')
    await carica()
  } catch (e) { errore(e) }
})

async function carica(id = props.giorno?.id) {
  if (id == null) return
  lista.value = await api(`/giorni/${id}/esercizi`)
}

function apriForm(eg = null) {
  Object.assign(form, vuotoForm(), eg ? {
    id: eg.id, esercizioId: eg.esercizio.id, serie: eg.serie, rip: eg.ripetizioniTarget, ripMax: eg.ripetizioniMax ?? null,
    carico: eg.carico, note: eg.note ?? '', unilaterale: !!eg.unilaterale, avvicinamento: !!eg.avvicinamento
  } : {}, { aperto: true })
}
const chiudiForm = () => Object.assign(form, vuotoForm())

async function salva() {
  if (!form.esercizioId) return errore(new Error('Seleziona un esercizio dal catalogo.'))
  const dato = {
    serie: form.serie ?? null, ripetizioniTarget: form.rip ?? null, carico: form.carico ?? null,
    note: form.note.trim() || null,
    unilaterale: form.unilaterale,
    avvicinamento: form.avvicinamento,
    ripetizioniMax: form.ripMax ?? null
  }
  if (usaRange.value && form.rip && form.ripMax && form.ripMax < form.rip) return errore(new Error('Il massimo del range non può essere minore del minimo.'))
  try {
    if (form.id) await api(`/giorni/${props.giorno.id}/esercizi/${form.id}/${form.esercizioId}`, 'PUT', dato)
    else await api(`/giorni/${props.giorno.id}/esercizi/${form.esercizioId}`, 'POST', dato)
    chiudiForm()
    await carica()
  } catch (e) { errore(e) }
}

async function elimina(eg) {
  const giornoId = props.giorno?.id
  if (!giornoId) return
  if (!await conferma("Confermi l'eliminazione di questo esercizio dal giorno?")) return
  try {
    await api(`/giorni/${giornoId}/esercizi/${eg.id}`, 'DELETE')
    await carica(giornoId)
  } catch (e) { errore(e) }
}

// Una richiesta alla volta: ogni spostamento parte dalla lista aggiornata dal server, mai da una versione vecchia
async function sposta(i, delta) {
  if (spostando.value) return
  const j = i + delta
  if (j < 0 || j >= lista.value.length) return
  const ids = lista.value.map(eg => eg.id)
  ;[ids[i], ids[j]] = [ids[j], ids[i]]
  spostando.value = true
  try {
    lista.value = await api(`/giorni/${props.giorno.id}/esercizi/ordine`, 'PUT', { ids })
  } catch (e) {
    errore(e)
    try { await carica() } catch { /* resta la lista attuale */ }
  } finally { spostando.value = false }
}

const ripTxt = eg => (usaRange.value && eg.ripetizioniMax ? `${eg.ripetizioniTarget ?? '-'}-${eg.ripetizioniMax}` : (eg.ripetizioniTarget ?? '-'))
</script>

<template>
  <Modal :aperto="!!giorno" :titolo="giorno ? `Esercizi · ${giorno.nome}` : ''" @chiudi="emit('chiudi')">
    <p v-if="!lista.length" class="dim">Nessun esercizio in questo giorno.</p>
    <ul class="righe">
      <li v-for="(eg, i) in lista" :key="eg.id" class="riga">
        <div class="riga-testo">
          <strong>{{ eg.esercizio.nome }}</strong>
          <span class="dim num">{{ eg.serie ?? '-' }} × {{ ripTxt(eg) }} · {{ eg.carico ?? '-' }} kg</span>
          <span v-if="eg.unilaterale" class="tag">Unilaterale</span>
          <span v-if="eg.note" class="dim">{{ eg.note }}</span>
        </div>
        <div class="riga-azioni">
          <button class="btn btn-ghost btn-sm" :disabled="i === 0 || spostando" @click="sposta(i, -1)" aria-label="Sposta su">↑</button>
          <button class="btn btn-ghost btn-sm" :disabled="i === lista.length - 1 || spostando" @click="sposta(i, 1)" aria-label="Sposta giù">↓</button>
          <button class="btn btn-sm" @click="apriForm(eg)">Modifica</button>
          <button class="btn btn-pericolo btn-sm" @click="elimina(eg)">Elimina</button>
        </div>
      </li>
    </ul>
    <template #piede>
      <button class="btn btn-primario" @click="apriForm()">Aggiungi esercizio</button>
    </template>
  </Modal>

  <Modal :aperto="form.aperto" :titolo="form.id ? 'Modifica esercizio' : 'Nuovo esercizio'" @chiudi="chiudiForm">
    <p v-if="!catalogo.length" class="dim">Il catalogo è vuoto: aggiungi prima un esercizio da Esercizi.</p>
    <label class="campo">
      <span>Esercizio</span>
      <select v-model="form.esercizioId">
        <option value="">Seleziona esercizio…</option>
        <option v-for="e in catalogo" :key="e.id" :value="e.id">{{ e.nome }}</option>
      </select>
    </label>
    <div class="tre-colonne">
      <Stepper v-model="form.serie" etichetta="Serie" :min="1" />
      <template v-if="usaRange">
        <Stepper v-model="form.rip" etichetta="Rip. min" :min="1" />
        <Stepper v-model="form.ripMax" etichetta="Rip. max" :min="1" />
      </template>
      <template v-else>
        <Stepper v-model="form.rip" etichetta="Rip. target" :min="1" />
        <Stepper v-model="form.carico" etichetta="Carico (kg)" :step="passoKg" decimale />
      </template>
    </div>
    <div v-if="usaRange" class="campo">
      <Stepper v-model="form.carico" etichetta="Carico (kg)" :step="passoKg" decimale />
    </div>
    <label class="campo"><span>Note (facoltative)</span><input v-model="form.note"></label>
    <label class="interruttore campo"><input type="checkbox" v-model="form.unilaterale"><span>Esercizio unilaterale (serie separate per SX e DX)</span></label>
    <label class="interruttore campo"><input type="checkbox" v-model="form.avvicinamento"><span>Esegui serie di avvicinamento</span></label>
    <template #piede>
      <button class="btn btn-ghost" @click="chiudiForm">Annulla</button>
      <button class="btn btn-primario" @click="salva">Salva</button>
    </template>
  </Modal>
</template>
