const VERSIONE = 'sviluppo'
const FILE = []
const PREFISSO = 'gymtracker-'
const CACHE = PREFISSO + VERSIONE
const ATTESA_RETE_MS = 3000

const cerca = async richiesta => (await caches.match(richiesta, { cacheName: CACHE })) ?? caches.match(richiesta)

async function prepara() {
  if (!FILE.length || await caches.match('/', { cacheName: CACHE })) return
  const cache = await caches.open(CACHE)
  try {
    await cache.addAll(['/', ...FILE].map(u => new Request(u, { cache: 'reload' })))
  } catch (e) {
    await caches.delete(CACHE)
    throw e
  }
}

async function pulisci() {
  if (!await caches.match('/', { cacheName: CACHE })) return
  const versioni = (await caches.keys()).filter(k => k.startsWith(PREFISSO))
  await Promise.all(versioni.slice(0, -2).filter(k => k !== CACHE).map(k => caches.delete(k)))
}

async function pagina(richiesta) {
  const rete = fetch(richiesta)
  rete.catch(() => {})
  try {
    const risposta = await Promise.race([
      rete,
      new Promise((_, no) => setTimeout(() => no(new Error('Rete troppo lenta')), ATTESA_RETE_MS))
    ])
    if (risposta.status < 500) return risposta
  } catch {}
  return (await cerca('/')) ?? rete
}

self.addEventListener('install', e => {
  self.skipWaiting()
  e.waitUntil(prepara().catch(() => {}))
})
self.addEventListener('activate', e => e.waitUntil(Promise.all([self.clients.claim(), pulisci().catch(() => {})])))

self.addEventListener('fetch', event => {
  const { request } = event
  const url = new URL(request.url)
  if (!FILE.length || request.method !== 'GET' || url.origin !== self.location.origin) return
  if (request.mode === 'navigate') {
    if (url.pathname !== '/' && url.pathname !== '/index.html') return
    event.respondWith(pagina(request))
    event.waitUntil(prepara().catch(() => {}))
    return
  }
  if (url.pathname.startsWith('/assets/') || FILE.includes(url.pathname)) {
    event.respondWith(cerca(request).then(copia => copia ?? fetch(request)))
  }
})

// Ogni push DEVE mostrare una notifica (su iOS, altrimenti Safari revoca la sottoscrizione).
// Se una notifica di recupero è stata mostrata da meno di 30 s (es. quella locale dell'app), la nuova
// la sostituisce in silenzio (stesso tag, senza renotify): niente doppio suono.
self.addEventListener('push', event => {
  let d = {}
  try { d = event.data ? event.data.json() : {} } catch { /* payload non valido: si usano i testi predefiniti */ }
  event.waitUntil((async () => {
    let recente = false
    try {
      const esistenti = await self.registration.getNotifications({ tag: 'recupero' })
      recente = esistenti.some(n => Date.now() - (n.data?.ts || 0) < 30000)
    } catch { /* se non si può leggere, si mostra normalmente */ }
    await self.registration.showNotification(d.titolo || 'Recupero terminato', {
      body: d.corpo || 'Puoi iniziare la serie successiva.',
      tag: 'recupero',      // sostituisce eventuali notifiche di recupero già presenti
      renotify: !recente,
      data: { ts: Date.now() },
      icon: '/icon-192.png',
      badge: '/badge-96.png',
      vibrate: [400, 150, 400, 150, 700]
    })
  })())
})

self.addEventListener('notificationclick', event => {
  event.notification.close()
  event.waitUntil((async () => {
    const finestre = await self.clients.matchAll({ type: 'window', includeUncontrolled: true })
    for (const c of finestre) { if ('focus' in c) return c.focus() }
    return self.clients.openWindow('/')
  })())
})
