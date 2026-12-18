<script setup>
import { ref, reactive, computed, watch, onActivated } from 'vue'
import { useRoute } from 'vue-router'
import { passoKg, accento, accentiTema, accentoPersonale, tavolozzaPersonale, temaChiaro, PASSI_PESO, storicoSoloMinimo, usaRange, incrementoKg, PASSI_INCREMENTO, applicaSuggerimenti, durataObiettivo, vetro, avvicinamentoAttivo, serieAvvicinamento, impostaAvvicinamento, aggiungiAvvicinamento, rimuoviAvvicinamento, MAX_AVVICINAMENTO } from '../composables/useSettings'
import { provaSuono, allarmeAttivo, notificaAttiva, chiediNotifiche, durata, imposta, durataUnilaterale, impostaUnilaterale, PASSO } from '../composables/useRestTimer'
import { nomeUtente, esci } from '../composables/useAuth'
import { coda, svuotaCoda } from '../composables/useCoda'
import { mmss, ls } from '../utils'
import { api } from '../api'
import { toast, errore, conferma } from '../composables/useUi'
import Modal from '../components/Modal.vue'
import Stepper from '../components/Stepper.vue'

import { provaRecupero, attivaPush, disattivaPush, pushAttivo, serveInstallazione, errorepush } from '../composables/usePush'

const SEZIONI = {
  allenamento: { titolo: 'Allenamento', testo: 'Passo del peso, durata obiettivo, unilaterali' },
  carichi: { titolo: 'Carichi e avvicinamento', testo: 'Rep range, suggerimenti, serie di avvicinamento' },
  recupero: { titolo: 'Recupero e avvisi', testo: 'Durata del recupero, allarme, notifiche' },
  aspetto: { titolo: 'Aspetto', testo: 'Tema, colore, effetto vetro' },
  account: { titolo: 'Account e dati', testo: 'Email, uscita, backup, eliminazione' }
}
const route = useRoute()
const sezione = computed(() => (Object.hasOwn(SEZIONI, route.params.sezione ?? '') ? route.params.sezione : null))
watch(sezione, () => window.scrollTo(0, 0), { flush: 'post' })

const formatta = p => String(p).replace('.', ',')

const personaleAttivo = computed(() => accento.value === accentoPersonale.value)
const coloreAdattato = computed(() => personaleAttivo.value && tavolozzaPersonale.value.accento !== accentoPersonale.value)
const stilePersonale = computed(() => (tavolozzaPersonale.value ? { background: tavolozzaPersonale.value.accento } : null))
function riusaPersonale() { if (accentoPersonale.value) accento.value = accentoPersonale.value }

// Durata obiettivo: salvata in minuti totali, mostrata come ore + minuti
const limita = (v, max) => Math.min(max, Math.max(0, Math.round(Number(v) || 0)))
const obOre = computed({
  get: () => Math.floor(durataObiettivo.value / 60),
  set: v => { durataObiettivo.value = limita(v, 5) * 60 + (durataObiettivo.value % 60) }
})
const obMin = computed({
  get: () => durataObiettivo.value % 60,
  set: v => { durataObiettivo.value = Math.floor(durataObiettivo.value / 60) * 60 + limita(v, 59) }
})

// Email dell'account (serve per recuperare la password)
const emailAccount = ref(null)
const emailCaricata = ref(false)
async function caricaAccount() {
  try { emailAccount.value = (await api('/auth/io')).email ?? null } catch { /* non bloccante */ } finally { emailCaricata.value = true }
}
onActivated(caricaAccount)

// Diagnostica: dice cosa non va, oppure invia una notifica di prova tra 10 secondi (da provare a schermo bloccato)
async function provaPush() {
  try {
    const r = await provaRecupero()
    if (!r.configurato) toast('Il server non ha le chiavi push configurate.', 'errore', 8000)
    else if (!r.dispositivi) toast('Nessun dispositivo registrato: spegni e riaccendi la notifica di sistema.', 'errore', 8000)
    else toast('Tutto ok: blocca lo schermo, la notifica arriva tra 10 secondi.', 'info', 8000)
  } catch (e) { errore(e) }
}

// Attiva/disattiva la notifica di fine recupero anche a schermo spento (push dal server)
async function cambiaNotifica(attiva) {
  if (!attiva) return disattivaPush()
  if (!await attivaPush()) toast(errorepush.value || 'Notifiche non attivate.', 'errore', 12000)
}

// Scarica schede, esercizi e storico in un unico file JSON
async function scaricaBackup() {
  try {
    const dati = await api('/export')
    const blob = new Blob([JSON.stringify(dati, null, 2)], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    a.href = url
    a.download = `gymtracker-backup-${new Date().toISOString().slice(0, 10)}.json`
    document.body.appendChild(a)
    a.click()
    a.remove()
    setTimeout(() => URL.revokeObjectURL(url), 1000)
    toast('Backup scaricato.')
  } catch (e) { errore(e) }
}

// Importa un backup: SOSTITUISCE tutti i dati (esercizi, schede, storico) con quelli del file
async function importaBackup(ev) {
  const file = ev.target.files[0]
  ev.target.value = '' // permette di riscegliere lo stesso file
  if (!file) return
  let dati
  try { dati = JSON.parse(await file.text()) } catch { return errore(new Error('Il file non è un JSON valido.')) }
  const data = dati?.esportatoIl ? ` del ${String(dati.esportatoIl).slice(0, 10)}` : ''
  if (!await conferma(`Stai per SOSTITUIRE tutti i tuoi dati attuali (schede, esercizi, storico) con quelli del backup${data}. Quello che hai fatto dopo quella data andrà perso. L'operazione non è reversibile: se vuoi tenere i dati attuali, scarica prima un backup. Procedere?`, { etichetta: 'Sostituisci tutto' })) return
  try {
    const r = await api('/import', 'POST', dati)
    ls.set('gt_scheda', '')
    toast(`Ripristinati: ${r.schede} schede, ${r.esercizi} esercizi, ${r.allenamenti} allenamenti.`, 'info', 6000)
    setTimeout(() => location.reload(), 1800)
  } catch (e) { errore(e) }
}

// Azioni protette dalla password: cambio email ed eliminazione account
const pw = reactive({ aperto: false, tipo: '', password: '', email: '', occupato: false })
const titoloPw = computed(() => (pw.tipo === 'elimina' ? 'Elimina account' : 'Email di recupero'))

function apriPw(tipo) {
  Object.assign(pw, { aperto: true, tipo, password: '', email: tipo === 'email' ? (emailAccount.value ?? '') : '', occupato: false })
}
const chiudiPw = () => Object.assign(pw, { aperto: false, password: '' })

async function procediPw() {
  if (pw.tipo === 'email' && !pw.email.trim()) return errore(new Error("Inserisci l'email."))
  if (!pw.password) return errore(new Error('Inserisci la password.'))
  pw.occupato = true
  try {
    if (pw.tipo === 'email') {
      await api('/auth/email', 'POST', { email: pw.email, password: pw.password })
      emailAccount.value = pw.email.trim().toLowerCase()
      chiudiPw()
      toast('Email salvata.')
    } else {
      await api('/auth/account/elimina', 'POST', { password: pw.password })
      esci({ scartaCoda: true }) // pulisce il dispositivo e torna al login
    }
  } catch (e) { errore(e) } finally { pw.occupato = false }
}

async function chiediUscita() {
  if (!await svuotaCoda() && !await conferma(
    `Ci sono dati dell'allenamento non ancora inviati (${coda.value.length}). Uscendo ora andranno persi.`, { etichetta: 'Esci comunque' })) return
  esci({ scartaCoda: true })
}
</script>

<template>
  <section>
    <template v-if="!sezione">
      <header class="titolo-pagina"><h1>Impostazioni</h1></header>
      <nav class="card righe" aria-label="Sezioni delle impostazioni">
        <RouterLink v-for="(s, chiave) in SEZIONI" :key="chiave" :to="`/impostazioni/${chiave}`" class="riga voce-menu">
          <span class="riga-testo"><strong>{{ s.titolo }}</strong><span class="dim">{{ s.testo }}</span></span>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m9 18 6-6-6-6"/></svg>
        </RouterLink>
      </nav>
    </template>

    <header v-else>
      <RouterLink to="/impostazioni" class="indietro">
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="m15 18-6-6 6-6"/></svg>Impostazioni
      </RouterLink>
      <div class="titolo-pagina"><h1>{{ SEZIONI[sezione].titolo }}</h1></div>
    </header>

    <template v-if="sezione === 'allenamento'">
      <div class="card">
        <h3>Passo del peso</h3>
        <p class="dim spiegazione">Di quanto cambiano i pulsanti − e + del peso durante l'allenamento.</p>
        <div class="segmenti" role="group" aria-label="Passo del peso">
          <button v-for="p in PASSI_PESO" :key="p" :aria-pressed="passoKg === p" @click="passoKg = p">{{ formatta(p) }} kg</button>
        </div>
      </div>

      <div class="card">
        <h3>Durata obiettivo</h3>
        <p class="dim spiegazione">Durante l'allenamento vedi l'orario di fine previsto e di quanti minuti stai sforando. Con 0 ore e 0 minuti la funzione è disattivata.</p>
        <div style="display: grid; grid-template-columns: 1fr 1fr; gap: 8px">
          <Stepper v-model="obOre" etichetta="Ore" :min="0" :max="5" />
          <Stepper v-model="obMin" etichetta="Minuti" :min="0" :max="59" :step="5" />
        </div>
      </div>

      <div class="card">
        <h3>Esercizi unilaterali</h3>
        <label class="interruttore campo"><input type="checkbox" v-model="storicoSoloMinimo"><span>Nello storico mostra solo il valore minore</span></label>
        <p class="dim spiegazione">Attiva: per ogni serie compare solo il lato con meno ripetizioni. Disattiva: compaiono entrambi i lati (SX e DX).</p>
      </div>
    </template>

    <template v-if="sezione === 'carichi'">
      <div class="card">
        <h3>Rep range</h3>
        <p class="dim spiegazione">Al posto delle ripetizioni target, ogni esercizio del giorno ha un intervallo (es. 4-6). A fine allenamento riceverai un suggerimento sul carico.</p>
        <label class="interruttore campo"><input type="checkbox" v-model="usaRange"><span>Usa il rep range</span></label>
        <template v-if="usaRange">
          <p class="dim spiegazione">Di quanto aumentare o ridurre il carico:</p>
          <div class="segmenti" role="group" aria-label="Incremento del carico" style="margin-bottom: 14px">
            <button v-for="p in PASSI_INCREMENTO" :key="p" :aria-pressed="incrementoKg === p" @click="incrementoKg = p">{{ formatta(p) }} kg</button>
          </div>
          <label class="interruttore campo"><input type="checkbox" v-model="applicaSuggerimenti"><span>Applica i suggerimenti alla scheda</span></label>
          <p class="dim spiegazione">Attiva: a fine allenamento ti viene chiesto se aggiornare il carico degli esercizi nella scheda con i valori suggeriti. Disattiva: ricevi solo il suggerimento.</p>
        </template>
      </div>

      <div class="card">
        <h3>Serie di avvicinamento</h3>
        <p class="dim spiegazione">Si attivano per il singolo esercizio spuntando l'opzione nel form dell'esercizio in scheda. Il carico è la percentuale del carico delle serie allenanti.</p>
        <label class="interruttore campo"><input type="checkbox" v-model="avvicinamentoAttivo"><span>Usa le serie di avvicinamento</span></label>
        <template v-if="avvicinamentoAttivo">
          <div v-for="(s, i) in serieAvvicinamento" :key="i" style="margin-bottom: 14px">
            <div style="display: flex; align-items: center; justify-content: space-between; gap: 8px">
              <p class="dim spiegazione" style="margin: 0"><strong>Serie {{ i + 1 }}</strong></p>
              <button v-if="serieAvvicinamento.length > 1" class="btn btn-ghost btn-sm" @click="rimuoviAvvicinamento(i)">Rimuovi</button>
            </div>
            <div style="display: grid; grid-template-columns: 1fr 1fr; gap: 8px">
              <Stepper :model-value="s.perc" etichetta="Carico (%)" :min="1" :max="100" :step="5" @update:model-value="v => impostaAvvicinamento(i, 'perc', v)" />
              <Stepper :model-value="s.rip" etichetta="Ripetizioni" :min="1" :max="99" @update:model-value="v => impostaAvvicinamento(i, 'rip', v)" />
            </div>
          </div>
          <button class="btn btn-sm" :disabled="serieAvvicinamento.length >= MAX_AVVICINAMENTO" @click="aggiungiAvvicinamento">+ Aggiungi serie</button>
        </template>
      </div>
    </template>

    <template v-if="sezione === 'recupero'">
      <div class="card">
        <h3>Recupero predefinito</h3>
        <p class="dim spiegazione">Recupero dopo ogni serie degli esercizi normali. Durante l'allenamento si può ritoccare dal timer.</p>
        <div class="recupero-riga" style="grid-template-columns: auto 1fr auto; margin-bottom: 18px">
          <button class="btn btn-sm" @click="imposta(durata - PASSO)" aria-label="Riduci recupero di 15 secondi">−{{ PASSO }}s</button>
          <div class="recupero-tempo"><small>Esercizi normali</small><strong class="num">{{ mmss(durata) }}</strong></div>
          <button class="btn btn-sm" @click="imposta(durata + PASSO)" aria-label="Aumenta recupero di 15 secondi">+{{ PASSO }}s</button>
        </div>
        <p class="dim spiegazione">Recupero dopo ogni sottoserie (SX o DX) degli esercizi unilaterali.</p>
        <div class="recupero-riga" style="grid-template-columns: auto 1fr auto">
          <button class="btn btn-sm" @click="impostaUnilaterale(durataUnilaterale - PASSO)" aria-label="Riduci recupero unilaterali di 15 secondi">−{{ PASSO }}s</button>
          <div class="recupero-tempo"><small>Unilaterali</small><strong class="num">{{ mmss(durataUnilaterale) }}</strong></div>
          <button class="btn btn-sm" @click="impostaUnilaterale(durataUnilaterale + PASSO)" aria-label="Aumenta recupero unilaterali di 15 secondi">+{{ PASSO }}s</button>
        </div>
      </div>

      <div class="card">
        <h3>Avviso di fine recupero</h3>
        <p class="dim spiegazione">Suono, popup a centro schermo e, dove supportata, vibrazione, ripetuti ogni 4 secondi finché non tocchi lo schermo. Prova l'avviso e regola il volume del telefono.</p>
        <label class="interruttore campo"><input type="checkbox" v-model="allarmeAttivo"><span>Allarme sonoro in app</span></label>
        <label class="interruttore campo"><input type="checkbox" v-model="notificaAttiva" @change="cambiaNotifica($event.target.checked)"><span>Notifica di sistema (anche a schermo spento)</span></label>
        <p v-if="serveInstallazione" class="dim spiegazione">Su iPhone/iPad, per ricevere l'avviso a schermo spento: Condividi → Aggiungi alla schermata Home, apri l'app da lì e riattiva qui la notifica.</p>
        <p v-else-if="notificaAttiva && pushAttivo" class="dim spiegazione">Attiva anche a schermo spento su questo dispositivo.</p>
        <div class="riga-azioni">
          <button class="btn btn-primario" @click="provaSuono">Prova avviso</button>
          <button class="btn" @click="provaPush">Prova notifica a schermo spento</button>
        </div>
      </div>
    </template>

    <template v-if="sezione === 'aspetto'">
      <div class="card">
        <h3>Tema</h3>
        <div class="segmenti" role="group" aria-label="Tema dell'app" style="margin-top: 10px">
          <button :aria-pressed="!temaChiaro" @click="temaChiaro = false">Scuro</button>
          <button :aria-pressed="temaChiaro" @click="temaChiaro = true">Chiaro</button>
        </div>
      </div>

      <div class="card">
        <h3>Colore dell'app</h3>
        <p class="dim spiegazione">Il colore usato per pulsanti, timer e serie completate.</p>
        <div class="swatches" role="group" aria-label="Colore dell'app">
          <button v-for="(a, chiave) in accentiTema" :key="chiave" class="swatch" :aria-pressed="accento === chiave"
                  :aria-label="a.nome" :title="a.nome" :style="{ background: a.accento }" @click="accento = chiave"></button>
          <label class="swatch swatch-personale" :class="{ attiva: personaleAttivo, vuota: !accentoPersonale }" :style="stilePersonale" title="Colore personalizzato">
            <input type="color" aria-label="Colore personalizzato" :value="accentoPersonale ?? '#3d7bff'" @click="riusaPersonale" @input="accento = $event.target.value.toLowerCase()">
            <svg viewBox="0 0 24 24" aria-hidden="true" :style="{ color: tavolozzaPersonale?.ink ?? '#ffffff' }"><path d="M12 5v14M5 12h14"/></svg>
          </label>
        </div>
        <p class="dim spiegazione" style="margin: 12px 0 0">Il cerchio con il + apre la scelta di un colore libero.</p>
        <p v-if="coloreAdattato" class="dim spiegazione" style="margin: 6px 0 0">Il colore scelto si vedrebbe poco con questo tema: l'app ne usa una versione {{ temaChiaro ? 'più scura' : 'più chiara' }}.</p>
      </div>

      <div class="card">
        <h3>Effetto vetro</h3>
        <label class="interruttore campo"><input type="checkbox" v-model="vetro"><span>Effetto vetro (Liquid Glass)</span></label>
        <p class="dim spiegazione">Disattivalo se l'app è lenta o a scatti sul telefono.</p>
      </div>
    </template>

    <template v-if="sezione === 'account'">
      <div class="card">
        <h3>Account</h3>
        <p class="dim spiegazione">Sei collegato come <strong>{{ nomeUtente }}</strong>.</p>
        <p v-if="emailCaricata && emailAccount" class="dim spiegazione">Email di recupero: <strong>{{ emailAccount }}</strong></p>
        <p v-else-if="emailCaricata" class="spiegazione">Non hai ancora un'email: aggiungila per poter recuperare la password se la dimentichi.</p>
        <div class="riga-azioni">
          <button class="btn" @click="apriPw('email')">{{ emailAccount ? 'Cambia email' : 'Aggiungi email' }}</button>
          <button class="btn btn-pericolo" @click="chiediUscita">Esci</button>
        </div>
      </div>

      <div class="card">
        <h3>Backup dei dati</h3>
        <p class="dim spiegazione">Scarica un file con le tue schede, i tuoi esercizi e tutto il tuo storico. Importando un backup, tutti i dati attuali vengono sostituiti con quelli del file.</p>
        <div class="riga-azioni">
          <button class="btn btn-primario" @click="scaricaBackup">Scarica backup</button>
          <label class="btn btn-pericolo" style="cursor: pointer">
            Importa backup
            <input type="file" accept=".json,application/json" hidden @change="importaBackup">
          </label>
        </div>
      </div>

      <div class="card">
        <h3>Elimina account</h3>
        <p class="dim spiegazione">Cancella per sempre il tuo account e tutti i tuoi dati: schede, esercizi e storico. Scarica prima un backup se vuoi conservarli.</p>
        <button class="btn btn-pericolo" @click="apriPw('elimina')">Elimina il mio account</button>
      </div>
    </template>

    <Modal :aperto="pw.aperto" :titolo="titoloPw" @chiudi="chiudiPw">
      <p v-if="pw.tipo === 'elimina'" class="testo-conferma" style="margin-bottom: 14px">
        Stai per eliminare definitivamente il tuo account e tutti i dati collegati. <strong>L'operazione non è reversibile.</strong> Inserisci la password per confermare.
      </p>
      <label v-if="pw.tipo === 'email'" class="campo">
        <span>Email</span>
        <input v-model="pw.email" type="email" autocomplete="email" autocapitalize="none" autocorrect="off" spellcheck="false">
      </label>
      <label class="campo">
        <span>Password</span>
        <input v-model="pw.password" type="password" autocomplete="current-password" @keyup.enter="procediPw">
      </label>
      <template #piede>
        <button class="btn btn-ghost" @click="chiudiPw">Annulla</button>
        <button class="btn" :class="pw.tipo === 'elimina' ? 'btn-pericolo-pieno' : 'btn-primario'" :disabled="pw.occupato" @click="procediPw">
          {{ pw.tipo === 'elimina' ? 'Elimina definitivamente' : 'Salva email' }}
        </button>
      </template>
    </Modal>
  </section>
</template>
