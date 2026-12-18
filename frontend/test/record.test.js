import { expect, it } from 'vitest'
import { testoRecord } from '../src/record'

it('descrive il record', () => {
  expect(testoRecord('Panca', { tipo: 'carico', valore: 62.5, precedente: 60 })).toBe('🏆 Nuovo record! Panca: 62,5 kg (prima 60 kg)')
  expect(testoRecord('Panca', { tipo: 'massimale', valore: 78, precedente: 76 })).toContain('Nuovo massimale stimato')
  expect(testoRecord('Panca', null)).toBe(null)
  expect(testoRecord('Panca', undefined)).toBe(null)
})
