// Global App State, Formatting, Toast, Accessible Dialog, Cookie Auth
const AmbustApp = (() => {
  let currentUser = null;

  const rupiahFmt = new Intl.NumberFormat('id-ID');
  const dateFmt = new Intl.DateTimeFormat('id-ID', {
    dateStyle: 'medium',
    timeStyle: 'short',
  });

  function formatRupiah(amount) {
    const num = Math.round(Number(amount) || 0);
    return 'Rp ' + rupiahFmt.format(num);
  }

  function formatDateTime(iso) {
    if (!iso) return '-';
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return String(iso);
    return dateFmt.format(d);
  }

  function escapeHtml(str) {
    return String(str ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function triggerAnimationClass(el, className, durationMs) {
    if (!el) return;
    el.classList.remove(className);
    void el.offsetWidth;
    el.classList.add(className);
    const timer = setTimeout(() => el.classList.remove(className), durationMs);
    el.addEventListener(
      'animationend',
      () => {
        clearTimeout(timer);
        el.classList.remove(className);
      },
      { once: true }
    );
  }

  function triggerPop(el) {
    triggerAnimationClass(el, 'ambust-pop', 320);
  }

  function triggerShake(el) {
    triggerAnimationClass(el, 'ambust-shake', 360);
  }

  const TOAST_ICONS = {
    success:
      '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="m9 12 2 2 4-4"/></svg>',
    error:
      '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="m15 9-6 6"/><path d="m9 9 6 6"/></svg>',
    info:
      '<svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>',
  };

  function showToast(message, type = 'success') {
    const container = document.getElementById('toast-container');
    if (!container) return;
    const variant = TOAST_ICONS[type] ? type : 'info';
    const toast = document.createElement('div');
    toast.className = `toast ${variant}`;
    toast.setAttribute('role', variant === 'error' ? 'alert' : 'status');

    const icon = document.createElement('span');
    icon.className = 'toast-icon';
    icon.innerHTML = TOAST_ICONS[variant];

    const text = document.createElement('span');
    text.textContent = message;

    toast.append(icon, text);
    container.appendChild(toast);

    setTimeout(() => {
      toast.classList.add('toast-leaving');
      setTimeout(() => toast.remove(), 200);
    }, 3800);
  }

  function openDialog({
    title = 'Konfirmasi',
    message = '',
    confirmLabel = 'Lanjutkan',
    cancelLabel = 'Batal',
    inputLabel = '',
    inputDefault = '',
  } = {}) {
    const dlg = document.getElementById('ambust-dialog');
    const form = document.getElementById('dlg-form');
    const titleEl = document.getElementById('dlg-title');
    const msgEl = document.getElementById('dlg-message');
    const inputWrap = document.getElementById('dlg-input-wrap');
    const inputLabelEl = document.getElementById('dlg-input-label');
    const inputEl = document.getElementById('dlg-input');
    const cancelBtn = document.getElementById('dlg-cancel-btn');
    const confirmBtn = document.getElementById('dlg-confirm-btn');

    titleEl.textContent = title;
    msgEl.textContent = message;
    confirmBtn.textContent = confirmLabel;
    cancelBtn.textContent = cancelLabel;

    const hasInput = Boolean(inputLabel);
    inputWrap.classList.toggle('hidden', !hasInput);
    if (hasInput) {
      inputLabelEl.textContent = inputLabel;
      inputEl.value = inputDefault || '';
    }

    return new Promise((resolve) => {
      let settled = false;
      const cleanup = () => {
        form.removeEventListener('submit', onSubmit);
        cancelBtn.removeEventListener('click', onCancel);
        dlg.removeEventListener('cancel', onCancel);
        dlg.removeEventListener('click', onBackdrop);
      };
      const finish = (val) => {
        if (settled) return;
        settled = true;
        cleanup();
        if (dlg.open) dlg.close();
        resolve(val);
      };
      const onSubmit = (e) => {
        e.preventDefault();
        finish(hasInput ? inputEl.value : true);
      };
      const onCancel = () => finish(hasInput ? null : false);
      const onBackdrop = (e) => {
        if (e.target === dlg) onCancel();
      };

      form.addEventListener('submit', onSubmit);
      cancelBtn.addEventListener('click', onCancel);
      dlg.addEventListener('cancel', onCancel);
      dlg.addEventListener('click', onBackdrop);

      dlg.showModal();
      if (hasInput) inputEl.focus();
      else confirmBtn.focus();
    });
  }

  const CHECK_ICON_SVG =
    '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>';

  async function withSubmitBusy(btn, busyLabel, fn, opts = {}) {
    if (!btn) return fn();
    if (btn._ambustSuccessTimer) {
      clearTimeout(btn._ambustSuccessTimer);
      btn._ambustSuccessTimer = null;
    }
    const prevHtml = btn.dataset.ambustPrevHtml || btn.innerHTML;
    btn.dataset.ambustPrevHtml = prevHtml;
    btn.disabled = true;
    btn.setAttribute('aria-busy', 'true');
    btn.classList.remove('is-success');
    btn.classList.add('is-busy');
    btn.textContent = busyLabel;

    let res;
    let failed = false;
    try {
      res = await fn();
      if (res === false) failed = true;
      return res;
    } catch (err) {
      failed = true;
      throw err;
    } finally {
      btn.classList.remove('is-busy');
      const restore = () => {
        btn.classList.remove('is-success');
        btn.disabled = false;
        btn.removeAttribute('aria-busy');
        btn.innerHTML = prevHtml;
        delete btn.dataset.ambustPrevHtml;
      };
      if (!failed && opts.successLabel) {
        btn.classList.add('is-success');
        btn.innerHTML = `${CHECK_ICON_SVG}<span>${escapeHtml(opts.successLabel)}</span>`;
        btn._ambustSuccessTimer = setTimeout(() => {
          btn._ambustSuccessTimer = null;
          restore();
        }, opts.successMs || 950);
      } else {
        restore();
        if (failed) triggerShake(opts.shakeTarget || btn);
      }
    }
  }

  function showAuthCard(cardId) {
    ['auth-login-card', 'auth-register-card', 'auth-changepw-card'].forEach((id) => {
      document.getElementById(id).classList.toggle('hidden', id !== cardId);
    });
  }

  function showAuthView(cardId = 'auth-login-card') {
    document.getElementById('auth-view').classList.remove('hidden');
    document.getElementById('app-shell').classList.add('hidden');
    showAuthCard(cardId);
  }

  async function loadNotifications(animate = false) {
    const wrap = document.getElementById('notif-menu-wrap');
    const badge = document.getElementById('notif-badge-count');
    const listEl = document.getElementById('notif-list');
    if (!currentUser || !wrap || !badge || !listEl) return;
    wrap.classList.remove('hidden');
    try {
      const data = await AmbustAPI.get('/notifications');
      const unread = Number(data.unread_count || 0);
      const prev = badge.textContent;
      badge.textContent = unread > 99 ? '99+' : String(unread);
      badge.classList.toggle('hidden', unread === 0);
      if (animate && prev !== badge.textContent) triggerPop(badge);

      const items = data.notifications || [];
      if (items.length === 0) {
        listEl.innerHTML = '<p class="muted-text">Belum ada notifikasi.</p>';
        return;
      }
      listEl.innerHTML = items
        .map((n) => `
          <button type="button" class="notif-item ${n.is_read ? '' : 'unread'}" data-id="${escapeHtml(n.id)}">
            <div class="notif-item-title">${escapeHtml(n.title)}</div>
            <div class="notif-item-msg">${escapeHtml(n.message)}</div>
            <div class="notif-item-time">${escapeHtml(formatDateTime(n.created_at))}</div>
          </button>
        `)
        .join('');

      listEl.querySelectorAll('.notif-item.unread').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const nid = btn.getAttribute('data-id');
          try {
            await AmbustAPI.patch(`/notifications/${nid}/read`, {});
            await loadNotifications(true);
          } catch (_) {}
        });
      });
    } catch (_) {}
  }

  function enterPublicCatalog() {
    currentUser = null;
    document.getElementById('auth-view').classList.add('hidden');
    document.getElementById('app-shell').classList.remove('hidden');

    const header = document.getElementById('main-header');
    header.classList.remove('admin-header-theme');
    document.getElementById('role-pill-badge').textContent = 'Katalog';
    document.getElementById('header-search-wrap').classList.remove('hidden');

    document.getElementById('notif-menu-wrap')?.classList.add('hidden');
    document.getElementById('notif-dropdown')?.classList.add('hidden');
    document.getElementById('nav-guest-actions').classList.remove('hidden');
    document.getElementById('nav-buyer-actions').classList.add('hidden');
    document.getElementById('nav-seller-actions').classList.add('hidden');
    document.getElementById('nav-admin-actions').classList.add('hidden');

    document.getElementById('buyer-workspace').classList.remove('hidden');
    document.getElementById('seller-workspace').classList.add('hidden');
    document.getElementById('admin-workspace').classList.add('hidden');

    BuyerModule.init(false);
  }

  function enterRoleWorkspace(user) {
    currentUser = user;
    document.getElementById('auth-view').classList.add('hidden');
    document.getElementById('app-shell').classList.remove('hidden');

    const header = document.getElementById('main-header');
    const rolePill = document.getElementById('role-pill-badge');
    const searchWrap = document.getElementById('header-search-wrap');

    document.getElementById('notif-dropdown')?.classList.add('hidden');
    document.getElementById('nav-guest-actions').classList.add('hidden');
    document.getElementById('nav-buyer-actions').classList.add('hidden');
    document.getElementById('nav-seller-actions').classList.add('hidden');
    document.getElementById('nav-admin-actions').classList.add('hidden');
    document.getElementById('buyer-workspace').classList.add('hidden');
    document.getElementById('seller-workspace').classList.add('hidden');
    document.getElementById('admin-workspace').classList.add('hidden');
    header.classList.remove('admin-header-theme');

    if (user.role === 'admin') {
      header.classList.add('admin-header-theme');
      rolePill.textContent = 'Admin Platform';
      searchWrap.classList.add('hidden');
      document.getElementById('nav-admin-actions').classList.remove('hidden');
      document.getElementById('admin-workspace').classList.remove('hidden');
      AdminModule.init();
    } else if (user.role === 'seller') {
      rolePill.textContent = user.shop ? `Penjual · ${user.shop.name}` : 'Penjual UMKM';
      searchWrap.classList.add('hidden');
      document.getElementById('nav-seller-actions').classList.remove('hidden');
      document.getElementById('seller-workspace').classList.remove('hidden');
      SellerModule.init();
    } else {
      rolePill.textContent = 'Pembeli';
      searchWrap.classList.remove('hidden');
      document.getElementById('nav-buyer-actions').classList.remove('hidden');
      document.getElementById('buyer-workspace').classList.remove('hidden');
      document.getElementById('header-user-name').textContent = user.name || 'Akun Saya';
      BuyerModule.init(true);
    }
    loadNotifications(false);
  }

  function handleAuthSuccess(res) {
    if (res.csrf_token) AmbustAPI.setCsrfToken(res.csrf_token);
    showToast(`Selamat datang, ${res.user.name}!`, 'success');
    enterRoleWorkspace(res.user);
  }

  function requireAuthForAction(message = 'Silakan masuk sebagai Pembeli untuk melanjutkan.') {
    if (currentUser && currentUser.role === 'buyer') return true;
    if (currentUser) {
      showToast('Fitur belanja khusus untuk akun Pembeli.', 'error');
      return false;
    }
    showToast(message, 'error');
    showAuthView('auth-login-card');
    return false;
  }

  function bindAuthEvents() {
    const loginForm = document.getElementById('login-form');
    const emailInput = document.getElementById('login-email');
    const pwInput = document.getElementById('login-password');
    const emailErr = document.getElementById('login-email-err');
    const pwErr = document.getElementById('login-password-err');
    const globalErr = document.getElementById('login-global-err');
    const loginBtn = document.getElementById('login-submit-btn');

    document.getElementById('header-login-btn').addEventListener('click', () => {
      showAuthView('auth-login-card');
    });

    document.getElementById('back-to-catalog-btn').addEventListener('click', () => {
      enterPublicCatalog();
    });

    document.getElementById('toggle-login-pw').addEventListener('click', (e) => {
      const isPw = pwInput.type === 'password';
      pwInput.type = isPw ? 'text' : 'password';
      e.currentTarget.textContent = isPw ? 'Sembunyikan' : 'Lihat';
    });

    emailInput.addEventListener('input', () => {
      emailInput.classList.remove('input-error');
      emailErr.classList.add('hidden');
      globalErr.classList.add('hidden');
    });
    pwInput.addEventListener('input', () => {
      pwInput.classList.remove('input-error');
      pwErr.classList.add('hidden');
      globalErr.classList.add('hidden');
    });

    loginForm.addEventListener('submit', async (e) => {
      e.preventDefault();
      let firstInvalid = null;
      const email = emailInput.value.trim();
      const pw = pwInput.value;

      if (!email || !email.includes('@')) {
        emailInput.classList.add('input-error');
        emailErr.textContent = 'Masukkan alamat email yang valid (contoh: nama@domain.com).';
        emailErr.classList.remove('hidden');
        firstInvalid = emailInput;
      }
      if (!pw || pw.length < 8) {
        pwInput.classList.add('input-error');
        pwErr.textContent = 'Kata sandi minimal 8 karakter.';
        pwErr.classList.remove('hidden');
        if (!firstInvalid) firstInvalid = pwInput;
      }
      if (firstInvalid) {
        triggerShake(loginBtn);
        firstInvalid.focus();
        return;
      }

      const remember = document.getElementById('login-remember').checked;
      await withSubmitBusy(loginBtn, 'Memproses…', async () => {
        try {
          const res = await AmbustAPI.post('/auth/login', {
            email,
            password: pw,
            remember_me: remember,
          });
          handleAuthSuccess(res);
        } catch (err) {
          emailInput.classList.add('input-error');
          pwInput.classList.add('input-error');
          globalErr.textContent = err.message || 'Email atau kata sandi salah.';
          globalErr.classList.remove('hidden');
          emailInput.focus();
          return false;
        }
      });
    });

    document.getElementById('goto-register-btn').addEventListener('click', () => showAuthCard('auth-register-card'));
    document.getElementById('back-to-login-from-reg').addEventListener('click', () => showAuthCard('auth-login-card'));
    document.getElementById('reg-role').addEventListener('change', (e) => {
      document.getElementById('reg-seller-fields').classList.toggle('hidden', e.target.value !== 'seller');
    });

    document.getElementById('register-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const errBox = document.getElementById('reg-err');
      errBox.classList.add('hidden');
      const btn = document.getElementById('reg-submit-btn');
      await withSubmitBusy(btn, 'Mendaftarkan…', async () => {
        try {
          const res = await AmbustAPI.post('/auth/register', {
            name: document.getElementById('reg-name').value.trim(),
            email: document.getElementById('reg-email').value.trim(),
            password: document.getElementById('reg-password').value,
            role: document.getElementById('reg-role').value,
            shop_name: document.getElementById('reg-shop-name').value.trim() || null,
            shop_city: document.getElementById('reg-shop-city').value.trim() || null,
          });
          handleAuthSuccess(res);
        } catch (err) {
          errBox.textContent = err.message;
          errBox.classList.remove('hidden');
          return false;
        }
      });
    });

    // Change password
    document.querySelectorAll('.changepw-trigger').forEach((btn) => {
      btn.addEventListener('click', () => {
        document.getElementById('changepw-form').reset();
        document.getElementById('cpw-err').classList.add('hidden');
        showAuthView('auth-changepw-card');
      });
    });
    document.getElementById('cancel-changepw-btn').addEventListener('click', () => {
      if (currentUser) enterRoleWorkspace(currentUser);
      else enterPublicCatalog();
    });
    document.getElementById('changepw-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const errBox = document.getElementById('cpw-err');
      errBox.classList.add('hidden');
      const btn = document.getElementById('cpw-submit-btn');
      await withSubmitBusy(btn, 'Menyimpan…', async () => {
        try {
          const res = await AmbustAPI.post('/auth/change-password', {
            current_password: document.getElementById('cpw-current').value,
            new_password: document.getElementById('cpw-new').value,
          });
          showToast(res.message, 'success');
          if (currentUser) enterRoleWorkspace(currentUser);
        } catch (err) {
          errBox.textContent = err.message;
          errBox.classList.remove('hidden');
          return false;
        }
      }, { successLabel: 'Tersimpan' });
    });

    document.querySelectorAll('.logout-trigger').forEach((btn) => {
      btn.addEventListener('click', async () => {
        await withSubmitBusy(btn, 'Keluar…', async () => {
          try {
            await AmbustAPI.post('/auth/logout', {});
          } catch (_) {}
          AmbustAPI.clearCsrf();
          showToast('Anda telah keluar dari Ambust.', 'info');
          enterPublicCatalog();
        });
      });
    });

    document.addEventListener('click', (e) => {
      const target = e.target.closest(
        '.btn-cta, .btn-navy, .btn-outline, .btn-danger-outline, .btn-ghost, .nav-btn, .cat-tab, .variant-chip, .qty-stepper button, .btn-icon-trash, .modal-close-x'
      );
      if (!target || target.disabled) return;
      target.classList.remove('is-pulsing');
      void target.offsetWidth;
      target.classList.add('is-pulsing');
      setTimeout(() => target.classList.remove('is-pulsing'), 340);
    });

    const notifBtn = document.getElementById('notif-bell-btn');
    const notifDrop = document.getElementById('notif-dropdown');
    if (notifBtn && notifDrop) {
      notifBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        const willOpen = notifDrop.classList.contains('hidden');
        notifDrop.classList.toggle('hidden', !willOpen);
        notifBtn.setAttribute('aria-expanded', String(willOpen));
        if (willOpen) loadNotifications(false);
      });
      document.getElementById('notif-read-all-btn')?.addEventListener('click', async (e) => {
        await withSubmitBusy(e.currentTarget, 'Menandai…', async () => {
          try {
            const res = await AmbustAPI.post('/notifications/read-all', {});
            showToast(res.message || 'Notifikasi dibaca.', 'info');
            await loadNotifications(true);
          } catch (err) {
            showToast(err.message, 'error');
            return false;
          }
        });
      });
      document.addEventListener('click', (e) => {
        if (!e.target.closest('#notif-menu-wrap')) {
          notifDrop.classList.add('hidden');
          notifBtn.setAttribute('aria-expanded', 'false');
        }
      });
    }

    document.getElementById('footer-help-btn').addEventListener('click', () => {
      if (currentUser && currentUser.role === 'buyer') {
        BuyerModule.switchTab('help');
      } else {
        requireAuthForAction('Masuk sebagai Pembeli untuk mengakses Pusat Bantuan & Pengajuan Retur.');
      }
    });
  }

  async function bootstrap() {
    bindAuthEvents();
    try {
      const user = await AmbustAPI.get('/auth/me');
      if (user.csrf_token) AmbustAPI.setCsrfToken(user.csrf_token);
      enterRoleWorkspace(user);
    } catch (_) {
      enterPublicCatalog();
    }
  }

  document.addEventListener('DOMContentLoaded', bootstrap);

  return {
    formatRupiah,
    formatDateTime,
    escapeHtml,
    showToast,
    triggerPop,
    triggerShake,
    openDialog,
    withSubmitBusy,
    requireAuthForAction,
    refreshNotifications: () => loadNotifications(true),
    getUser: () => currentUser,
  };
})();
