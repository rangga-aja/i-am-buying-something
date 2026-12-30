// Admin Platform Workspace: System Health, Platform Moderation, Payment & Escrow Monitoring, Centralized Stock Control
const AdminModule = (() => {
  let initialized = false;

  function labelRows(wrap) {
    const titles = [...wrap.querySelectorAll('thead th')].map(th => th.textContent);
    wrap.querySelectorAll('tbody tr').forEach(row => {
      [...row.cells].forEach((cell, i) => cell.dataset.label = titles[i]);
    });
  }

  function switchTab(tabName) {
    window.scrollTo(0, 0);
    ['health', 'moderation', 'payments', 'stock'].forEach((t) => {
      document.getElementById(`admin-tab-${t}`).classList.toggle('hidden', t !== tabName);
    });
    document.querySelectorAll('[data-admin-tab]').forEach((b) => {
      b.classList.toggle('active', b.getAttribute('data-admin-tab') === tabName);
    });
    if (tabName === 'health') loadHealth();
    if (tabName === 'moderation') loadModeration();
    if (tabName === 'payments') loadPayments();
    if (tabName === 'stock') loadStockControl();
  }

  async function loadHealth() {
    try {
      const data = await AmbustAPI.get('/admin/health');
      document.getElementById('admin-health-kpis').innerHTML = `
        <div class="kpi-card">
          <div class="kpi-label">Koneksi basis data</div>
          <div class="kpi-val-sm">${AmbustApp.escapeHtml(data.db_status)}</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Waktu aktif server</div>
          <div class="kpi-val">${data.uptime_seconds} dtk</div>
          <div class="muted-text">Total API: ${data.total_requests} req</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Waktu respons rata-rata</div>
          <div class="kpi-val">${data.avg_latency_ms} ms</div>
          <div class="muted-text">Galat server (5xx) ${data.error_count}</div>
        </div>
      `;

      const queue = document.getElementById('admin-queue');
      queue.replaceChildren();
      for (const [key, title, tab] of [
        ['shops', 'Pengajuan toko', 'moderation'],
        ['payments', 'Transaksi bermasalah', 'payments'],
        ['stock', 'Selisih stok', 'stock'],
        ['chat', 'Chat belum dibalas', 'chat'],
      ]) {
        const button = document.createElement('button');
        button.className = 'btn-outline';
        const count = document.createElement('span');
        count.className = 'status-badge ' + (data.queue[key] ? 'warn' : 'ok');
        count.textContent = data.queue[key];
        button.append(title, count);
        button.onclick = () => tab === 'chat' ? document.getElementById('admin-chat-btn').click() : switchTab(tab);
        queue.append(button);
      }
      const logsEl = document.getElementById('admin-security-logs');
      const logs = data.security_logs || [];
      logsEl.innerHTML = logs.length === 0
        ? '<p class="muted-text">Belum ada catatan log audit.</p>'
        : logs
            .map((l) => `
              <div class="list-item-card">
                <div class="section-head-row">
                  <strong translate="no">${AmbustApp.escapeHtml(l.action)}</strong>
                  <span class="muted-text">${AmbustApp.escapeHtml(AmbustApp.formatDateTime(l.created_at))}</span>
                </div>
                <div class="muted-text">${AmbustApp.escapeHtml(l.details)}</div>
              </div>
            `)
            .join('');
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
      return false;
    }
  }

  async function loadModeration() {
    try {
      const data = await AmbustAPI.get('/admin/moderation');

      const users = document.getElementById('admin-users');
      users.replaceChildren();
      for (const user of data.users) {
        const row = document.createElement('div');
        row.className = 'user-row';
        const button = document.createElement('button');
        button.className = user.active ? 'btn-danger-outline' : 'btn-outline';
        button.textContent = user.active ? 'Tangguhkan' : 'Aktifkan';
        button.onclick = async () => {
          if (!await AmbustApp.openDialog({
            title: button.textContent + ' akses ' + user.name + '?',
            message: user.active ? 'Semua sesi akun ini akan ditutup dan produk tokonya disembunyikan.' : 'Pengguna dapat kembali masuk.',
            confirmLabel: button.textContent,
          })) return;
          await AmbustApp.withSubmitBusy(button, 'Memproses…', async () => {
            try {
              const res = await AmbustAPI.patch('/admin/users/' + encodeURIComponent(user.id), { active: !user.active });
              AmbustApp.showToast(res.message);
              loadModeration();
            } catch (err) { AmbustApp.showToast(err.message, 'error'); return false; }
          });
        };
        row.append(user.name + (user.role === 'buyer' ? ' · Pembeli' : ' · Penjual'), button);
        users.append(row);
      }
      const shopsEl = document.getElementById('admin-shops-queue');
      const shops = data.shops || [];
      shopsEl.innerHTML = shops.length === 0
        ? '<p class="muted-text">Belum ada toko UMKM terdaftar.</p>'
        : shops
            .map((s) => `
              <div class="list-item-card">
                <div class="section-head-row">
                  <div>
                    <strong>${AmbustApp.escapeHtml(s.name)}</strong> (${AmbustApp.escapeHtml(s.city)})
                  </div>
                  <span class="status-badge ${s.verification_status === 'verified' ? 'ok' : s.verification_status === 'pending' ? 'warn' : 'err'}">
                    ${AmbustApp.escapeHtml(s.verification_status)}
                  </span>
                </div>
                <div class="muted-text">${AmbustApp.escapeHtml(s.description)}</div>
                ${s.revision_note ? `<div class="muted-text">Catatan: ${AmbustApp.escapeHtml(s.revision_note)}</div>` : ''}
                <div class="btn-row mt-xs">
                  <button type="button" class="btn-cta admin-verify-shop" data-id="${s.id}" data-status="verified">Setujui Verifikasi</button>
                  <button type="button" class="btn-danger-outline admin-reject-shop" data-id="${s.id}">Tolak dengan Catatan Revisi</button>
                </div>
              </div>
            `)
            .join('');

      shopsEl.querySelectorAll('.admin-verify-shop').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(
            btn,
            'Menyetujui…',
            async () => {
              try {
                const res = await AmbustAPI.patch(`/admin/shops/${btn.getAttribute('data-id')}/verify`, {
                  status: 'verified',
                  revision_note: 'Dokumen UMKM diverifikasi dan disetujui Admin.',
                });
                AmbustApp.showToast(res.message, 'success');
                loadModeration();
              } catch (err) {
                AmbustApp.showToast(err.message, 'error');
                return false;
              }
            },
            { successLabel: 'Disetujui' }
          );
        });
      });

      shopsEl.querySelectorAll('.admin-reject-shop').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const note = await AmbustApp.openDialog({
            title: 'Tolak Verifikasi Toko UMKM',
            message: 'Berikan catatan revisi yang jelas agar mitra penjual dapat memperbaiki pengajuan.',
            inputLabel: 'Catatan Revisi',
            inputDefault: '',
            confirmLabel: 'Kirim Penolakan',
            cancelLabel: 'Batal',
          });
          if (!note || !String(note).trim()) return;
          await AmbustApp.withSubmitBusy(btn, 'Menolak…', async () => {
            try {
              const res = await AmbustAPI.patch(`/admin/shops/${btn.getAttribute('data-id')}/verify`, {
                status: 'rejected',
                revision_note: String(note).trim(),
              });
              AmbustApp.showToast(res.message, 'info');
              loadModeration();
            } catch (err) {
              AmbustApp.showToast(err.message, 'error');
              return false;
            }
          });
        });
      });

      const dispEl = document.getElementById('admin-disputes-queue');
      const disputes = data.disputes || [];
      dispEl.innerHTML = disputes.length === 0
        ? '<p class="muted-text">Tidak ada tiket sengketa retur.</p>'
        : disputes
            .map((d) => `
              <div class="list-item-card">
                <div class="section-head-row">
                  <strong>Sengketa Order: <span translate="no">${AmbustApp.escapeHtml(d.order_id)}</span></strong>
                  <span class="status-badge ${d.status === 'escalated_admin' ? 'warn' : 'ok'}">${AmbustApp.escapeHtml(d.status)}</span>
                </div>
                <div class="muted-text">Alasan Pembeli: ${AmbustApp.escapeHtml(d.reason)}</div>
                <div class="muted-text">Catatan Penjual: ${AmbustApp.escapeHtml(d.seller_note || '-')}</div>
                <div class="btn-row mt-xs">
                  <button type="button" class="btn-cta admin-resolve-disp" data-id="${d.id}" data-res="resolved_refund">Putuskan Refund Pembeli</button>
                  <button type="button" class="btn-outline admin-resolve-disp" data-id="${d.id}" data-res="resolved_rejected">Tolak Retur (Lepas Escrow)</button>
                </div>
              </div>
            `)
            .join('');

      dispEl.querySelectorAll('.admin-resolve-disp').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(
            btn,
            'Memproses…',
            async () => {
              try {
                const res = await AmbustAPI.patch(`/admin/disputes/${btn.getAttribute('data-id')}/resolve`, {
                  resolution: btn.getAttribute('data-res'),
                  note: 'Diputuskan oleh Admin Platform Ambust.',
                });
                AmbustApp.showToast(res.message, 'success');
                loadModeration();
              } catch (err) {
                AmbustApp.showToast(err.message, 'error');
                return false;
              }
            },
            { successLabel: 'Diputuskan' }
          );
        });
      });

      const prodEl = document.getElementById('admin-products-audit');
      const prods = data.products || [];
      prodEl.innerHTML = prods.length === 0
        ? '<p class="muted-text">Belum ada produk terdaftar.</p>'
        : prods
            .map((p) => `
              <div class="list-item-card">
                <div class="section-head-row">
                  <strong>${AmbustApp.escapeHtml(p.name)} (<span translate="no">${AmbustApp.escapeHtml(p.sku)}</span>)</strong>
                  <span class="status-badge ${p.status === 'active' ? 'ok' : 'err'}">${AmbustApp.escapeHtml(p.status)}</span>
                </div>
                <div class="btn-row mt-xs">
                  ${p.status === 'active'
                    ? `<button type="button" class="btn-danger-outline admin-mod-prod" data-id="${p.id}" data-act="takedown">Takedown Produk</button>`
                    : `<button type="button" class="btn-outline admin-mod-prod" data-id="${p.id}" data-act="restore">Pulihkan Produk</button>`}
                  <button type="button" class="btn-danger-outline admin-mod-prod" data-id="${p.id}" data-act="suspend_seller">Suspend Akun Toko</button>
                </div>
              </div>
            `)
            .join('');

      prodEl.querySelectorAll('.admin-mod-prod').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(btn, 'Memproses…', async () => {
            try {
              const res = await AmbustAPI.patch(`/admin/products/${btn.getAttribute('data-id')}/moderate`, {
                action: btn.getAttribute('data-act'),
              });
              AmbustApp.showToast(res.message, 'info');
              loadModeration();
            } catch (err) {
              AmbustApp.showToast(err.message, 'error');
              return false;
            }
          });
        });
      });
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
      return false;
    }
  }

  async function loadPayments() {
    try {
      const data = await AmbustAPI.get('/admin/payments');
      const wrap = document.getElementById('admin-webhooks-list');
      const hooks = data.webhooks || [];
      if (hooks.length === 0) {
        wrap.innerHTML = '<p class="muted-text">Belum ada transaksi pembayaran tercatat.</p>';
        return;
      }
      wrap.innerHTML = `
        <table class="data-table">
          <thead>
            <tr>
              <th>Kode Order</th>
              <th>Provider</th>
              <th>Status Webhook</th>
              <th>Retry</th>
              <th>Aksi Rekonsiliasi</th>
            </tr>
          </thead>
          <tbody>
            ${hooks
              .map((w) => `
                <tr>
                  <td><strong translate="no">${AmbustApp.escapeHtml(w.order_code)}</strong></td>
                  <td>${AmbustApp.escapeHtml(w.provider)}</td>
                  <td><span class="status-badge ${w.status === 'success' || w.status === 'reconciled' ? 'ok' : w.status === 'timeout' ? 'warn' : 'err'}">${AmbustApp.escapeHtml(w.status)}</span></td>
                  <td>${w.retry_count}</td>
                  <td>
                    <div class="btn-row">
                      <button type="button" class="btn-cta admin-reconcile-btn" data-id="${w.id}" data-act="retry_reconcile" ${['failed', 'timeout'].includes(w.status) ? '' : 'disabled'}>Rekonsiliasi</button>
                      <button type="button" class="btn-outline admin-reconcile-btn" data-id="${w.id}" data-act="hold_escrow">Tahan Escrow</button>
                      <button type="button" class="btn-danger-outline admin-reconcile-btn" data-id="${w.id}" data-act="cancel_fraud">Batalkan Duplikat/Fraud</button>
                    </div>
                  </td>
                </tr>
              `)
              .join('')}
          </tbody>
        </table>
      `;

      labelRows(wrap);
      wrap.querySelectorAll('.admin-reconcile-btn').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(btn, 'Memproses…', async () => {
            try {
              const res = await AmbustAPI.post(`/admin/payments/${btn.getAttribute('data-id')}/reconcile`, {
                action: btn.getAttribute('data-act'),
              });
              AmbustApp.showToast(res.message, 'success');
              loadPayments();
            } catch (err) {
              AmbustApp.showToast(err.message, 'error');
              return false;
            }
          });
        });
      });
      loadAdminVouchers();
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
      return false;
    }
  }

  async function loadAdminVouchers() {
    const list = document.getElementById('admin-vouchers-list');
    if (!list) return;
    try {
      const data = await AmbustAPI.get('/admin/vouchers');
      const items = data.vouchers || [];
      list.innerHTML = items.length === 0
        ? '<p class="muted-text">Belum ada voucher terdaftar.</p>'
        : items
            .map((v) => {
              const discTxt = v.discount_type === 'percent'
                ? `${v.discount_value}%${v.max_discount ? ` (maks. ${AmbustApp.formatRupiah(v.max_discount)})` : ''}`
                : AmbustApp.formatRupiah(v.discount_value);
              const scope = v.shop_id ? 'Toko UMKM' : 'Platform Global';
              return `
                <div class="list-item-card">
                  <div class="section-head-row">
                    <div>
                      <strong translate="no">${AmbustApp.escapeHtml(v.code)}</strong>
                      <span class="muted-text">• ${scope}</span>
                    </div>
                    <span class="status-badge ${v.used_count < v.quota ? 'ok' : 'warn'}">${v.used_count}/${v.quota}</span>
                  </div>
                  <div class="muted-text">Diskon: ${discTxt} • Min.: ${AmbustApp.formatRupiah(v.min_spend)}</div>
                  <div class="btn-row mt-xs">
                    <button type="button" class="btn-danger-outline av-del-btn" data-id="${v.id}">Hapus</button>
                  </div>
                </div>
              `;
            })
            .join('');
      list.querySelectorAll('.av-del-btn').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(btn, '…', async () => {
            try {
              const res = await AmbustAPI.del(`/admin/vouchers/${btn.getAttribute('data-id')}`);
              AmbustApp.showToast(res.message, 'info');
              loadAdminVouchers();
            } catch (err) {
              AmbustApp.showToast(err.message, 'error');
              return false;
            }
          });
        });
      });
    } catch (_) {}
  }

  async function loadStockControl() {
    try {
      const data = await AmbustAPI.get('/admin/stock-control');
      const wrap = document.getElementById('admin-stock-table');
      const prods = data.products || [];
      wrap.innerHTML = prods.length === 0
        ? '<p class="muted-text">Belum ada produk untuk diaudit.</p>'
        : `
          <table class="data-table">
            <thead>
              <tr>
                <th>SKU &amp; Produk</th>
                <th>Stok B2C (Aktif)</th>
                <th>Stok B2B (Target)</th>
                <th>Selisih</th>
                <th>Status Kunci</th>
                <th>Kontrol Terpusat</th>
              </tr>
            </thead>
            <tbody>
              ${prods
                .map((p) => {
                  const diff = p.stock - p.b2b_stock_expected;
                  return `
                    <tr>
                      <td><strong translate="no">${AmbustApp.escapeHtml(p.sku)}</strong><br><span class="muted-text">${AmbustApp.escapeHtml(p.name)}</span></td>
                      <td>${p.stock}</td>
                      <td>${p.b2b_stock_expected}</td>
                      <td><span class="status-badge ${diff === 0 ? 'ok' : 'warn'}">${diff}</span></td>
                      <td>${p.is_locked_oversell === 1 ? '<span class="status-badge err">Terkunci</span>' : '<span class="status-badge ok">Terbuka</span>'}</td>
                      <td>
                        <div class="btn-row">
                          <button type="button" class="btn-outline admin-lock-btn" data-id="${p.id}">
                            ${p.is_locked_oversell === 1 ? 'Buka Kunci' : 'Kunci stok'}
                          </button>
                          <button type="button" class="btn-cta admin-sync-btn" data-id="${p.id}">Samakan stok</button>
                        </div>
                      </td>
                    </tr>
                  `;
                })
                .join('')}
            </tbody>
          </table>
        `;

      labelRows(wrap);
      wrap.querySelectorAll('.admin-lock-btn').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(btn, 'Memproses…', async () => {
            try {
              const res = await AmbustAPI.post(`/admin/stock-control/${btn.getAttribute('data-id')}/lock`, {});
              AmbustApp.showToast(res.message, 'info');
              loadStockControl();
            } catch (err) {
              AmbustApp.showToast(err.message, 'error');
              return false;
            }
          });
        });
      });

      wrap.querySelectorAll('.admin-sync-btn').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(
            btn,
            'Menyinkronkan…',
            async () => {
              try {
                const res = await AmbustAPI.post(`/admin/stock-control/${btn.getAttribute('data-id')}/sync`, {});
                AmbustApp.showToast(res.message, 'success');
                loadStockControl();
              } catch (err) {
                AmbustApp.showToast(err.message, 'error');
                return false;
              }
            },
            { successLabel: 'Tersinkron' }
          );
        });
      });

      const logsEl = document.getElementById('admin-qr-logs');
      const logs = data.qr_logs || [];
      logsEl.innerHTML = logs.length === 0
        ? '<p class="muted-text">Belum ada log pembaruan stok.</p>'
        : logs
            .map((l) => `
              <div class="list-item-card">
                <strong translate="no">${AmbustApp.escapeHtml(l.sku_scanned)}</strong> (${AmbustApp.escapeHtml(l.scan_method)}): ${l.previous_stock} → ${l.new_stock} · <span class="muted-text">${AmbustApp.escapeHtml(AmbustApp.formatDateTime(l.created_at))}</span>
                <div class="muted-text">${AmbustApp.escapeHtml(l.note)}</div>
              </div>
            `)
            .join('');
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
      return false;
    }
  }

  function bindEventsOnce() {
    if (initialized) return;
    initialized = true;

    document.querySelectorAll('[data-admin-tab]').forEach((btn) => {
      btn.addEventListener('click', () => switchTab(btn.getAttribute('data-admin-tab')));
    });

    document.getElementById('admin-refresh-health-btn').addEventListener('click', async (e) => {
      await AmbustApp.withSubmitBusy(
        e.currentTarget,
        'Menyegarkan…',
        loadHealth,
        { successLabel: 'Diperbarui' }
      );
    });

    document.getElementById('admin-voucher-form')?.addEventListener('submit', async (e) => {
      e.preventDefault();
      const btn = document.getElementById('av-submit-btn');
      await AmbustApp.withSubmitBusy(
        btn,
        'Menerbitkan…',
        async () => {
          try {
            const maxD = Number(document.getElementById('av-max-discount').value || 0);
            const res = await AmbustAPI.post('/admin/vouchers', {
              code: document.getElementById('av-code').value.trim().toUpperCase(),
              discount_type: document.getElementById('av-type').value,
              discount_value: Number(document.getElementById('av-value').value),
              quota: Number(document.getElementById('av-quota').value),
              min_spend: Number(document.getElementById('av-min-spend').value || 0),
              max_discount: maxD > 0 ? maxD : null,
            });
            AmbustApp.showToast(res.message, 'success');
            document.getElementById('admin-voucher-form').reset();
            loadAdminVouchers();
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        },
        { successLabel: 'Diterbitkan' }
      );
    });
  }

  function init() {
    bindEventsOnce();
    switchTab('health');
  }

  return { init, switchTab };
})();
