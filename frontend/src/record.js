const kg = n => `${String(Math.round(n * 100) / 100).replace('.', ',')} kg`

export function testoRecord(nome, record) {
  if (!record) return null
  const titolo = record.tipo === 'carico' ? 'Nuovo record' : 'Nuovo massimale stimato'
  return `🏆 ${titolo}! ${nome}: ${kg(record.valore)} (prima ${kg(record.precedente)})`
}
