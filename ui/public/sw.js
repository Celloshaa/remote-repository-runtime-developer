self.addEventListener('push', event => {
  if (!event.data) return;
  let payload;
  try {
    payload = event.data.json();
  } catch {
    return;
  }
  const title = typeof payload.title === 'string' ? payload.title : 'Developer';
  const body = typeof payload.body === 'string' ? payload.body : '';
  const url = typeof payload.url === 'string' ? payload.url : self.location.origin;
  const tag = typeof payload.event_id === 'string' ? payload.event_id : undefined;
  event.waitUntil(self.registration.showNotification(title, {
    body,
    tag,
    renotify: false,
    icon: '/developer-icon-192.png',
    data: { url },
  }));
});

self.addEventListener('notificationclick', event => {
  event.notification.close();
  const target = event.notification.data && typeof event.notification.data.url === 'string'
    ? event.notification.data.url
    : self.location.origin;
  event.waitUntil((async () => {
    const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
    const matching = windows.find(client => {
      try { return new URL(client.url).origin === new URL(target).origin; }
      catch { return false; }
    });
    if (matching) {
      if ('navigate' in matching) await matching.navigate(target);
      return matching.focus();
    }
    return self.clients.openWindow(target);
  })());
});
