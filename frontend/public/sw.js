// Service worker di GymTracker: serve solo a ricevere le notifiche push (fine recupero) a schermo spento.
self.addEventListener('install', () => self.skipWaiting())
self.addEventListener('activate', e => e.waitUntil(self.clients.claim()))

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
