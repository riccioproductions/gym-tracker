export const SFONDO = { scuro: '#1b1f26', chiaro: '#f0f2f6' }
const INCHIOSTRI = ['#ffffff', '#10131a']
const MINIMO_TESTO = { scuro: 4.5, chiaro: 6 }
const MINIMO_RIEMPIMENTO = { scuro: 3, chiaro: 2 }

export const coloreValido = v => typeof v === 'string' && /^#[0-9a-f]{6}$/.test(v)

const canali = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16))
const inHex = rgb => '#' + rgb.map(v => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, '0')).join('')

function luminanza(hex) {
  const [r, g, b] = canali(hex).map(v => {
    const c = v / 255
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

export function contrasto(a, b) {
  const [x, y] = [luminanza(a), luminanza(b)]
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}

function inHsl(hex) {
  const [r, g, b] = canali(hex).map(v => v / 255)
  const max = Math.max(r, g, b)
  const min = Math.min(r, g, b)
  const d = max - min
  const l = (max + min) / 2
  if (!d) return [0, 0, l]
  const s = d / (1 - Math.abs(2 * l - 1))
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4
  return [h * 60, s, l]
}

function daHsl(h, s, l) {
  const a = s * Math.min(l, 1 - l)
  return inHex([0, 8, 4].map(n => {
    const k = (n + h / 30) % 12
    return 255 * (l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1)))
  }))
}

export function adatta(hex, tema, minimo) {
  if (contrasto(hex, SFONDO[tema]) >= minimo) return hex
  const [h, s, partenza] = inHsl(hex)
  const passo = tema === 'chiaro' ? -0.01 : 0.01
  for (let l = partenza + passo; l > 0 && l < 1; l += passo) {
    const prova = daHsl(h, s, l)
    if (contrasto(prova, SFONDO[tema]) >= minimo) return prova
  }
  return tema === 'chiaro' ? '#000000' : '#ffffff'
}

const conBianco = hex => inHex(canali(hex).map(v => v * 0.62 + 255 * 0.38))
const inchiostro = hex => (contrasto(hex, INCHIOSTRI[0]) >= contrasto(hex, INCHIOSTRI[1]) ? INCHIOSTRI[0] : INCHIOSTRI[1])

export function tavolozza(hex, tema, ink = null) {
  const accento = adatta(hex, tema, MINIMO_RIEMPIMENTO[tema])
  return {
    accento,
    ink: ink && accento === hex ? ink : inchiostro(accento),
    testo: adatta(tema === 'chiaro' ? accento : conBianco(accento), tema, MINIMO_TESTO[tema])
  }
}
