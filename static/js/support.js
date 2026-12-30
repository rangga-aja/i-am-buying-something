// A single conversation for each buyer, shared by the support team.
(() => {
  const dialog = document.getElementById('support-dialog');
  const log = document.getElementById('chat-log');
  const picker = document.getElementById('chat-picker');
  const field = document.getElementById('chat-text');
  const form = document.getElementById('chat-form');
  let admin = false;
  let timer;
  let lastMessage;
  let revision = 0;

  async function refresh() {
    const request = ++revision;
    try {
      if (admin) {
        const inbox = await AmbustAPI.get('/support/inbox');
        if (request !== revision) return;
        const selected = picker.value;
        picker.replaceChildren(...inbox.map(row => new Option(row.name, row.id)));
        if (inbox.some(row => row.id === selected)) picker.value = selected;
        form.classList.toggle('hidden', !inbox.length);
        if (!inbox.length) {
          log.textContent = 'Belum ada pesan masuk.';
          return;
        }
      }
      const path = admin ? '/support?buyer=' + encodeURIComponent(picker.value) : '/support';
      const messages = await AmbustAPI.get(path);
      if (request !== revision || !dialog.open) return;
      const latest = messages.at(-1)?.id || 0;
      if (lastMessage === latest) return;
      lastMessage = latest;
      log.replaceChildren();
      if (!messages.length) log.textContent = 'Kirim pertanyaanmu di sini. Balasan admin akan muncul di percakapan ini.';
      for (const message of messages) {
        const bubble = document.createElement('p');
        const stamp = document.createElement('small');
        if (message.mine) bubble.className = 'mine';
        stamp.textContent = AmbustApp.formatDateTime(message.at);
        bubble.append(message.body, stamp);
        log.append(bubble);
      }
      log.scrollTop = log.scrollHeight;
    } catch (err) {
      if (request === revision) {
        lastMessage = undefined;
        log.textContent = err.message;
      }
    }
  }

  function open(asAdmin) {
    if (!asAdmin && !AmbustApp.requireAuthForAction('Masuk untuk mengirim pesan ke admin.')) return;
    admin = asAdmin;
    picker.classList.toggle('hidden', !admin);
    lastMessage = undefined;
    log.textContent = 'Memuat percakapan…';
    dialog.showModal();
    refresh();
    timer = setInterval(() => { if (!document.hidden) refresh(); }, 5000);
  }
  dialog.onclose = () => { clearInterval(timer); revision++; };
  document.getElementById('close-chat').onclick = () => dialog.close();
  document.getElementById('admin-chat-btn').onclick = () => open(true);
  document.getElementById('buyer-chat-btn').onclick = () => open(false);
  picker.onchange = () => { field.value = ''; lastMessage = undefined; refresh(); };
  form.onsubmit = async event => {
    event.preventDefault();
    if (!field.value.trim()) return;
    const message = { text: field.value, buyer: admin ? picker.value : null };
    field.disabled = picker.disabled = true;
    try {
      await AmbustAPI.post('/support', message);
      field.value = '';
      await refresh();
    } catch (err) {
      lastMessage = undefined;
      log.textContent = err.message;
    } finally {
      field.disabled = picker.disabled = false;
      field.focus();
    }
  };
})();
