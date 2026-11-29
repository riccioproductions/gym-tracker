export const ls = {
  get(k, d) { try { const v = localStorage.getItem(k); return v === null ? d : JSON.parse(v) } catch { return d } },
  set(k, v) { try { localStorage.setItem(k, JSON.stringify(v)) } catch { /* storage non disponibile */ } }
}

const due = n => String(n).padStart(2, '0')
export const mmss = s => `${due(Math.floor(s / 60))}:${due(s % 60)}`
export const hhmmss = s => `${due(Math.floor(s / 3600))}:${mmss(s % 3600)}`
export const dataIt = iso => new Date(iso).toLocaleDateString('it-IT', { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' })
export const oraIt = iso => new Date(iso).toLocaleTimeString('it-IT', { hour: '2-digit', minute: '2-digit' })
export const durataIt = min => (min < 60 ? `${min} min` : `${Math.floor(min / 60)} h ${due(min % 60)} min`)

/** Per ordinare SX prima di DX */
export const pesoLato = s => (s.lato === 'DX' ? 1 : 0)
