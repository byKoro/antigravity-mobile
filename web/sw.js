self.addEventListener('install', () => {
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) => Promise.all(keys.map((k) => caches.delete(k))))
  );
  self.clients.claim();
});

// Sem interceptação de fetch: requisições vão direto para a rede.
// (respondWith(fetch()) gerava net::ERR_FAILED quando o servidor ainda não estava pronto)

const PAIR_NOTIF_OPTS = {
  body: 'Expanda esta notificação (seta v) e toque em "Digitar Código":',
  tag: 'adb-pair',
  renotify: true,
  requireInteraction: true,
  icon: '/icons/icon-192.png',
  actions: [
    {
      action: 'pair_code',
      type: 'text',
      title: 'Digitar Código',
      placeholder: 'Código 6 dígitos'
    }
  ]
};

self.addEventListener('notificationclick', (event) => {
  const rawReply = (event.reply || '').trim();

  if (event.action === 'pair_code' || rawReply) {
    event.notification.close();

    event.waitUntil(
      (async () => {
        const tokens = rawReply.split(/[\s:,-]+/).filter(Boolean);
        const code = tokens[0] || '';
        const port = tokens[1] || 'auto';

        try {
          const res = await fetch('/api/adb/pair', {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ host: 'auto', port, code })
          });
          const data = await res.json();

          const allClients = await self.clients.matchAll({ includeUncontrolled: true });
          for (const client of allClients) {
            client.postMessage({ type: 'adb_updated', data });
          }

          if (data.ok) {
            await self.registration.showNotification('[Antigravity] ADB Conectado', {
              body: 'Pareado e conectado com sucesso.',
              tag: 'adb-pair',
              icon: '/icons/icon-192.png'
            });
          } else {
            await self.registration.showNotification('[Antigravity] Parear ADB', {
              ...PAIR_NOTIF_OPTS,
              body: data.output || 'Tente novamente com a janela do código aberta.'
            });
          }
        } catch (err) {
          await self.registration.showNotification('[Antigravity] Erro ADB', {
            body: err.message || 'Erro de conexão.',
            tag: 'adb-pair'
          });
        }
      })()
    );
    return;
  }

  // If user tapped the notification body instead of the action button, keep it open with a hint
  event.waitUntil(
    self.registration.showNotification('[Antigravity] Parear ADB', {
      ...PAIR_NOTIF_OPTS,
      body: 'Toque no botão "Digitar Código" logo abaixo desta mensagem:'
    })
  );
});
