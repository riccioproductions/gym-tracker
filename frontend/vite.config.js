import { createHash } from 'node:crypto'
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

const ESCLUSI = /^(index\.html|sw\.js|og-image.*|.*\.woff|.*:.*)$/

function elencoOffline() {
  let cartella
  return {
    name: 'elenco-offline',
    apply: 'build',
    configResolved(config) { cartella = resolve(config.root, config.build.outDir) },
    closeBundle() {
      const file = readdirSync(cartella, { recursive: true, withFileTypes: true })
        .filter(f => f.isFile() && !ESCLUSI.test(f.name))
        .map(f => join(f.parentPath, f.name).slice(cartella.length))
        .sort()
      const impronta = createHash('sha256')
      for (const f of ['/index.html', ...file]) impronta.update(f).update(readFileSync(join(cartella, f)))
      const percorso = join(cartella, 'sw.js')
      const originale = readFileSync(percorso, 'utf8')
      const finale = originale
        .replace("const VERSIONE = 'sviluppo'", `const VERSIONE = '${impronta.digest('hex').slice(0, 12)}'`)
        .replace('const FILE = []', `const FILE = ${JSON.stringify(file)}`)
      if (finale.includes("'sviluppo'") || finale.includes('const FILE = []')) throw new Error('Elenco offline non inserito in sw.js')
      writeFileSync(percorso, finale)
    }
  }
}

export default defineConfig({
  plugins: [vue(), elencoOffline()],
  server: { proxy: { '/api': 'http://localhost:8080' } }
})
