import { createApp } from 'vue'
import { createRouter, createWebHashHistory } from 'vue-router'
import App from './App.vue'
import { sbloccaAudio } from './composables/useRestTimer'
import { token } from './composables/useAuth'
import { assicuraPush } from './composables/usePush'
import { avviaCoda } from './composables/useCoda'
import { sincronizzaImpostazioni } from './composables/useSync'
import './composables/useSettings'
import '@fontsource/barlow/latin-400.css'
import '@fontsource/barlow/latin-500.css'
import '@fontsource/barlow/latin-600.css'
import '@fontsource/barlow-condensed/latin-500.css'
import '@fontsource/barlow-condensed/latin-600.css'
import '@fontsource/barlow-condensed/latin-700.css'
import './style.css'

const router = createRouter({
  history: createWebHashHistory(),
  routes: [
    { path: '/', redirect: '/allenamento' },
    { path: '/login', component: () => import('./views/LoginView.vue') },
    { path: '/allenamento', component: () => import('./views/AllenamentoView.vue') },
    { path: '/schede', component: () => import('./views/SchedeView.vue') },
    { path: '/esercizi', component: () => import('./views/EserciziView.vue') },
    { path: '/storico', component: () => import('./views/StoricoView.vue') },
    { path: '/impostazioni/:sezione?', component: () => import('./views/ImpostazioniView.vue') },
    { path: '/:altro(.*)', redirect: '/allenamento' }
  ]
})

router.beforeEach(to => {
  if (!token.value && to.path !== '/login') return '/login'
  if (token.value && to.path === '/login') return '/allenamento'
})

document.addEventListener('pointerdown', sbloccaAudio, { passive: true })

const SOGLIA_RIAPERTURA_MS = 10 * 60 * 1000
let nascostaDa = null

document.addEventListener('visibilitychange', () => {
  if (document.hidden) {
    nascostaDa = Date.now()
    return
  }
  const assente = nascostaDa ? Date.now() - nascostaDa : 0
  nascostaDa = null
  if (router.currentRoute.value.path === '/allenamento') return
  if (token.value && assente > SOGLIA_RIAPERTURA_MS) location.reload()
})

window.addEventListener('pageshow', e => {
  if (e.persisted && token.value && router.currentRoute.value.path !== '/allenamento') location.reload()
})

const standalone = window.matchMedia?.('(display-mode: standalone)').matches || navigator.standalone === true

function riallineaViewport() {
  if (window.scrollY > 0) return
  const meta = document.querySelector('meta[name="viewport"]')
  if (meta) {
    const originale = meta.getAttribute('content')
    meta.setAttribute('content', originale.replace(/,\s*viewport-fit=cover/, ''))
    requestAnimationFrame(() => {
      meta.setAttribute('content', originale)
      window.dispatchEvent(new Event('resize'))
    })
  }
  const spaziatore = document.createElement('div')
  spaziatore.style.cssText = 'height:4px;width:1px;pointer-events:none;visibility:hidden'
  document.body.appendChild(spaziatore)
  window.scrollTo(0, 2)
  requestAnimationFrame(() => {
    window.scrollTo(0, 0)
    spaziatore.remove()
  })
}

if (standalone) {
  const lancia = () => [0, 300].forEach(ms => setTimeout(riallineaViewport, ms))
  if (document.readyState === 'complete') lancia()
  else window.addEventListener('load', lancia, { once: true })
}

createApp(App).use(router).mount('#app')

if (token.value) {
  sincronizzaImpostazioni()
  avviaCoda()
}

if ('serviceWorker' in navigator) {
  window.addEventListener('load', () => {
    navigator.serviceWorker.register('/sw.js')
      .then(registrazione => {
        registrazione.update().catch(() => {})
        if (token.value) assicuraPush()
      })
      .catch(() => {})
  })
}
