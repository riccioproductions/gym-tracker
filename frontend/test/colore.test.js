// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { SFONDO, coloreValido, contrasto, tavolozza } from '../src/colore'

const COLORI = ['#000000', '#ffffff', '#000080', '#5a3010', '#ffff00', '#808080', '#3d7bff', '#ff0000', '#00ff00', '#0000ff', '#f4f6f8', '#1b1f26']

describe('tavolozza', () => {
  it.each(COLORI.flatMap(c => [[c, 'scuro'], [c, 'chiaro']]))('%s resta leggibile nel tema %s', (colore, tema) => {
    const t = tavolozza(colore, tema)
    expect(contrasto(t.accento, SFONDO[tema])).toBeGreaterThanOrEqual(tema === 'scuro' ? 3 : 2)
    expect(contrasto(t.testo, SFONDO[tema])).toBeGreaterThanOrEqual(tema === 'scuro' ? 4.5 : 6)
    expect(contrasto(t.ink, t.accento)).toBeGreaterThanOrEqual(4.3)
  })

  it('non tocca i colori già leggibili', () => {
    expect(tavolozza('#ff8a3d', 'scuro', '#1f0d00')).toMatchObject({ accento: '#ff8a3d', ink: '#1f0d00' })
  })

  it('schiarisce il blu scuro mantenendolo blu', () => {
    const [r, g, b] = [1, 3, 5].map(i => parseInt(tavolozza('#000080', 'scuro').accento.slice(i, i + 2), 16))
    expect(r).toBe(g)
    expect(b).toBeGreaterThan(r + 60)
  })
})

it('accetta solo codici completi in minuscolo', () => {
  expect(['#3d7bff', '#3D7BFF', '#fff', 'blu', '', null, 5].map(coloreValido)).toEqual([true, false, false, false, false, false, false])
})

describe('impostazioni', () => {
  const radice = document.documentElement
  const stile = nome => radice.style.getPropertyValue(nome)
  const carica = () => { vi.resetModules(); return import('../src/composables/useSettings') }

  beforeEach(() => {
    const memoria = {}
    vi.stubGlobal('localStorage', { getItem: k => memoria[k] ?? null, setItem: (k, v) => { memoria[k] = v }, removeItem: k => delete memoria[k] })
    radice.removeAttribute('class')
    radice.removeAttribute('style')
  })

  it('parte scuro e arancione come prima', async () => {
    await carica()
    expect(radice.classList.contains('chiaro')).toBe(false)
    expect(stile('--accent')).toBe('#ff8a3d')
    expect(stile('--accent-ink')).toBe('#1f0d00')
  })

  it('ricorda tema e colore personalizzato', async () => {
    const s = await carica()
    s.temaChiaro.value = true
    s.accento.value = '#000080'
    await nextTick()
    const dopo = await carica()
    expect(radice.classList.contains('chiaro')).toBe(true)
    expect(dopo.accento.value).toBe('#000080')
    expect(stile('--accent')).toBe('#000080')
    dopo.temaChiaro.value = false
    await nextTick()
    expect(stile('--accent')).not.toBe('#000080')
    expect(dopo.accento.value).toBe('#000080')
  })

  it('tenuto da parte quando si torna a un colore predefinito', async () => {
    const s = await carica()
    s.accento.value = '#123456'
    await nextTick()
    s.accento.value = 'verde'
    await nextTick()
    expect(s.accentoPersonale.value).toBe('#123456')
    expect(stile('--accent')).toBe('#34b76b')
  })

  it('il bianco diventa nero nel tema chiaro', async () => {
    const s = await carica()
    s.accento.value = 'bianco'
    s.temaChiaro.value = true
    await nextTick()
    expect(stile('--accent')).toBe('#1d2430')
    expect(s.accentiTema.value.bianco.nome).toBe('Nero')
  })
})
