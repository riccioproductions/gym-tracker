import { expect, it } from 'vitest'
import { settimana, trovaProssimo } from '../src/prossimo'

const giorno = (id, ordine, esercizi = [{}]) => ({ id, nome: `G${id}`, ordine, esercizi })
const schede = [
  { id: 1, nome: 'Vecchia', giorni: [giorno(10, 1), giorno(11, 2)] },
  { id: 2, nome: 'Nuova', giorni: [giorno(22, 3), giorno(20, 1), giorno(21, 2), giorno(23, 4, [])] }
]
const prossimo = (...a) => trovaProssimo(...a)?.giorno.id

it("segue l'ordine della scheda dell'ultimo allenamento e ricomincia da capo", () => {
  expect(prossimo(schede, 20, 1)).toBe(21)
  expect(prossimo(schede, 21, 1)).toBe(22)
  expect(prossimo(schede, 22, 1)).toBe(20)
})

it('senza un ultimo allenamento usa la scheda ricordata o quella unica', () => {
  expect(prossimo(schede, undefined, 2)).toBe(20)
  expect(prossimo(schede, 999, 1)).toBe(10)
  expect(prossimo(schede, undefined, '')).toBe(undefined)
  expect(prossimo([schede[0]], undefined, '')).toBe(10)
  expect(prossimo([{ id: 3, giorni: [giorno(30, 1, [])] }], undefined, 3)).toBe(undefined)
  expect(prossimo([], undefined, '')).toBe(undefined)
})

it('conta gli allenamenti da lunedì a domenica', () => {
  const s = settimana(
    ['2026-12-13T23:59:00', '2026-12-14T00:00:00', '2026-12-16T09:00:00', '2026-12-16T18:00:00', '2026-12-20T20:00:00', '2026-12-21T08:00:00'],
    new Date(2026, 11, 20, 12)
  )
  expect(s.giorni.map(g => g.allenamenti)).toEqual([1, 0, 2, 0, 0, 0, 1])
  expect(s.giorni.findIndex(g => g.oggi)).toBe(6)
  expect(s.totale).toBe(4)
})
