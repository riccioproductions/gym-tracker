export const ordinati = lista => [...(lista ?? [])].sort((a, b) => (a.ordine ?? 0) - (b.ordine ?? 0) || a.id - b.id)

export function trovaProssimo(schede, ultimoGiornoId, schedaRicordata) {
  const conUltimo = schede.find(s => s.giorni.some(g => g.id === ultimoGiornoId))
  const scheda = conUltimo ?? schede.find(s => s.id === schedaRicordata) ?? (schede.length === 1 ? schede[0] : null)
  const giorni = ordinati(scheda?.giorni)
  const partenza = giorni.findIndex(g => g.id === ultimoGiornoId) + 1
  const giorno = [...giorni.slice(partenza), ...giorni.slice(0, partenza)].find(g => g.esercizi.length)
  return giorno ? { schedaId: scheda.id, scheda: scheda.nome, giorno } : null
}

const LETTERE = ['L', 'M', 'M', 'G', 'V', 'S', 'D']
const NOMI = ['lunedì', 'martedì', 'mercoledì', 'giovedì', 'venerdì', 'sabato', 'domenica']

export function settimana(inizi, adesso) {
  const oggi = new Date(adesso)
  const giornoOggi = (oggi.getDay() + 6) % 7
  const data = i => new Date(oggi.getFullYear(), oggi.getMonth(), oggi.getDate() - giornoOggi + i)
  const date = inizi.map(i => new Date(i))
  const giorni = LETTERE.map((lettera, i) => ({
    lettera,
    nome: NOMI[i],
    oggi: i === giornoOggi,
    allenamenti: date.filter(d => d >= data(i) && d < data(i + 1)).length
  }))
  return { giorni, totale: giorni.reduce((t, g) => t + g.allenamenti, 0) }
}
