self.addEventListener('push', event => {
  if (!event.data) return;
  let payload;
  try { payload = event.data.json(); } catch { return; }
  const title = typeof payload.title === 'string' ? payload.title : 'Developer';
  const body = typeof payload.body === 'string' ? payload.body : '';
  const url = typeof payload.url === 'string' ? payload.url : self.location.origin;
  let replyUrl = null;
  try { if (typeof payload.reply_url === 'string') replyUrl = new URL(payload.reply_url, self.location.origin); } catch { /* Invalid reply target has no inline action. */ }
  const canReply = replyUrl?.origin === self.location.origin && ['owner.input_required', 'model.responded'].includes(payload.kind);
  event.waitUntil(self.registration.showNotification(title, {
    body,
    tag: typeof payload.tag === 'string' ? payload.tag : payload.event_id,
    renotify: false,
    icon: '/developer-icon-192.png',
    actions: canReply ? [{action:'reply', type:'text', title:'Reply', placeholder:'Message the model…'}] : [],
    data: {url, reply_url:canReply ? replyUrl.href : null, message_id:crypto.randomUUID()},
  }));
});

self.addEventListener('notificationclick', event => {
  const data = event.notification.data || {};
  const target = typeof data.url === 'string' ? data.url : self.location.origin;
  event.waitUntil((async () => {
    if (event.action === 'reply') {
      const reply = typeof event.reply === 'string' ? event.reply.trim() : '';
      if (!reply || !data.reply_url || new URL(data.reply_url).origin !== self.location.origin) return;
      try {
        const response = await fetch(data.reply_url, {
          method:'POST', credentials:'same-origin', redirect:'error',
          headers:{'Content-Type':'application/json'},
          body:JSON.stringify({owner_text:reply, close_after_response:false, message_id:data.message_id}),
        });
        if (!response.ok || (await response.json()).message?.guidance_id !== data.message_id) throw new Error('Reply was not sent');
        event.notification.close();
      } catch {
        await self.registration.showNotification('Reply not sent', {
          body:'Your reply was not delivered. Open this Turn to send it.',
          tag:event.notification.tag, icon:'/developer-icon-192.png', data,
        });
      }
      return;
    }
    event.notification.close();
    const windows = await self.clients.matchAll({type:'window', includeUncontrolled:true});
    const matching = windows.find(client => {
      try { return new URL(client.url).origin === new URL(target).origin; } catch { return false; }
    });
    if (matching) {
      if ('navigate' in matching) await matching.navigate(target);
      return matching.focus();
    }
    return self.clients.openWindow(target);
  })());
});
