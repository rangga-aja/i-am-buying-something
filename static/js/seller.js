// Seller Workspace: Dashboard UMKM, Kelola Produk + Real Image Upload + SEO On-Page, Kelola Stok SKU, Pesanan & Komplain
const SellerModule = (() => {
  let initialized = false;
  let draftVariants = [];

  const preview = document.getElementById('qr-preview');
  const scanButton = document.getElementById('scan-qr');
  const scanStatus = document.getElementById('scan-status');
  const skuField = document.getElementById('stock-sku-input');
  let scanned = false;
  let scanId = 0;

  function stopCamera() {
    scanId++;
    preview.srcObject?.getTracks().forEach(track => track.stop());
    preview.srcObject = null;
    preview.hidden = true;
    scanButton.textContent = 'Pindai kode QR';
  }
  async function scan() {
    if (preview.srcObject) {
      stopCamera();
      scanStatus.textContent = 'Pemindaian dihentikan.';
      return;
    }
    const id = ++scanId;
    scanButton.disabled = true;
    try {
      if (!window.BarcodeDetector || !navigator.mediaDevices) throw Error();
      const detector = new BarcodeDetector({ formats: ['qr_code'] });
      const stream = await navigator.mediaDevices.getUserMedia({video: {facingMode: {ideal: 'environment'}}});
      if (id !== scanId) { stream.getTracks().forEach(track => track.stop()); return; }
      preview.srcObject = stream;
      preview.hidden = false;
      await preview.play();
      scanButton.disabled = false;
      scanButton.textContent = 'Hentikan kamera';
      scanStatus.textContent = 'Arahkan kamera ke kode QR berisi SKU.';
      while (id === scanId) {
        const [result] = await detector.detect(preview);
        if (id !== scanId) break;
        if (result?.rawValue.trim()) {
          skuField.value = result.rawValue.trim();
          scanned = true;
          stopCamera();
          scanStatus.textContent = 'SKU terbaca. Periksa kode sebelum menyimpan stok.';
          document.getElementById('stock-new-qty').focus();
          break;
        }
        await new Promise(resolve => setTimeout(resolve, 250));
      }
    } catch {
      if (id === scanId) {
        stopCamera();
        scanStatus.textContent = 'Kamera atau pembaca QR tidak tersedia. Masukkan SKU secara manual.';
        skuField.focus();
      }
    } finally { scanButton.disabled = false; }
  }
  scanButton.onclick = scan;
  skuField.oninput = () => { scanned = false; };
  document.addEventListener('visibilitychange', () => { if (document.hidden) stopCamera(); });
  document.querySelectorAll('.changepw-trigger,.logout-trigger').forEach(button => button.addEventListener('click', stopCamera));

  function switchTab(tabName) {
    stopCamera();
    window.scrollTo(0, 0);
    ['dashboard', 'products', 'vouchers', 'stock', 'orders'].forEach((t) => {
      document.getElementById(`seller-tab-${t}`).classList.toggle('hidden', t !== tabName);
    });
    document.querySelectorAll('[data-seller-tab]').forEach((b) => {
      b.classList.toggle('active', b.getAttribute('data-seller-tab') === tabName);
    });
    if (tabName === 'dashboard') loadDashboard();
    if (tabName === 'products') loadProducts();
    if (tabName === 'vouchers') loadVouchers();
    if (tabName === 'stock') loadStockLogs();
    if (tabName === 'orders') loadOrdersAndReturns();
  }

  async function loadVouchers() {
    try {
      const data = await AmbustAPI.get('/seller/vouchers');
      const list = document.getElementById('seller-vouchers-list');
      if (!list) return;
      const items = data.vouchers || [];
      list.innerHTML = items.length === 0
        ? '<p class="muted-text">Belum ada voucher toko.</p>'
        : items
            .map((v) => {
              const discTxt = v.discount_type === 'percent'
                ? `${v.discount_value}%${v.max_discount ? ` (maks. ${AmbustApp.formatRupiah(v.max_discount)})` : ''}`
                : AmbustApp.formatRupiah(v.discount_value);
              return `
                <div class="list-item-card">
                  <div class="section-head-row">
                    <strong translate="no">${AmbustApp.escapeHtml(v.code)}</strong>
                    <span class="status-badge ${v.used_count < v.quota ? 'ok' : 'warn'}">${v.used_count}/${v.quota} terpakai</span>
                  </div>
                  <div class="muted-text">Diskon: ${discTxt} • Min. belanja: ${AmbustApp.formatRupiah(v.min_spend)}</div>
                  <div class="btn-row mt-xs">
                    <button type="button" class="btn-danger-outline sv-del-btn" data-id="${v.id}">Hapus</button>
                  </div>
                </div>
              `;
            })
            .join('');
      list.querySelectorAll('.sv-del-btn').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(btn, '…', async () => {
            try {
              const res = await AmbustAPI.del(`/seller/vouchers/${btn.getAttribute('data-id')}`);
              AmbustApp.showToast(res.message, 'info');
              loadVouchers();
            } catch (err) {
              AmbustApp.showToast(err.message, 'error');
              return false;
            }
          });
        });
      });
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  function renderDraftVariants() {
    const el = document.getElementById('sp-variants-preview');
    if (draftVariants.length === 0) {
      el.innerHTML = '';
      return;
    }
    el.innerHTML = draftVariants
      .map((v, idx) => `
        <div class="list-item-card">
          <span>${AmbustApp.escapeHtml(v.character_option)}${v.side_option ? ' · ' + AmbustApp.escapeHtml(v.side_option) : ''} · Stok: ${v.stock}</span>
          <button type="button" class="text-link-btn sp-del-var-btn" data-idx="${idx}">Hapus</button>
        </div>
      `)
      .join('');
    el.querySelectorAll('.sp-del-var-btn').forEach((btn) => {
      btn.addEventListener('click', () => {
        draftVariants.splice(Number(btn.getAttribute('data-idx')), 1);
        renderDraftVariants();
      });
    });
  }

  async function loadDashboard() {
    try {
      const data = await AmbustAPI.get('/seller/dashboard');
      const shop = data.shop;
      const badge = document.getElementById('seller-shop-status-badge');
      badge.textContent = `Toko ${shop.name}: ${shop.verification_status.toUpperCase()}`;
      badge.className = `status-badge ${shop.verification_status === 'verified' ? 'ok' : shop.verification_status === 'pending' ? 'warn' : 'err'}`;

      const ssName = document.getElementById('ss-name');
      const ssCity = document.getElementById('ss-city');
      const ssDesc = document.getElementById('ss-desc');
      if (ssName) ssName.value = shop.name || '';
      if (ssCity) ssCity.value = shop.city || '';
      if (ssDesc) ssDesc.value = shop.description || '';

      const noteEl = document.getElementById('seller-verification-note');
      if (shop.verification_status !== 'verified') {
        noteEl.textContent = shop.revision_note
          ? `Status Toko (${shop.verification_status}): ${shop.revision_note}`
          : 'Toko UMKM Anda sedang menunggu verifikasi Admin Platform sebelum dapat menerbitkan produk.';
        noteEl.classList.remove('hidden');
      } else {
        noteEl.classList.add('hidden');
      }

      document.getElementById('seller-stats-grid').innerHTML = `
        <div class="kpi-card">
          <div class="kpi-label">Pendapatan Terbayar</div>
          <div class="kpi-val">${AmbustApp.formatRupiah(data.revenue)}</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Pesanan Baru / Perlu Diproses</div>
          <div class="kpi-val">${data.new_orders}</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Total Produk Aktif</div>
          <div class="kpi-val">${data.total_products}</div>
        </div>
        <div class="kpi-card">
          <div class="kpi-label">Komplain Retur Terbuka</div>
          <div class="kpi-val">${data.open_returns}</div>
        </div>
      `;

      const lowEl = document.getElementById('seller-low-stock-list');
      const lows = data.low_stock_products || [];
      if (lows.length === 0) {
        lowEl.innerHTML = '<p class="muted-text">Tidak ada produk dengan stok menipis.</p>';
      } else {
        lowEl.innerHTML = lows
          .map((p) => `
            <div class="list-item-card">
              <strong>${AmbustApp.escapeHtml(p.name)}</strong> (<span translate="no">${AmbustApp.escapeHtml(p.sku)}</span>)
              <span class="status-badge warn">Sisa ${p.stock} unit</span>
              <button class="text-link-btn" data-update-sku="${AmbustApp.escapeHtml(p.sku)}">Perbarui stok</button>
            </div>
          `)
          .join('');
        lowEl.querySelectorAll('[data-update-sku]').forEach(button => {
          button.onclick = () => {
            switchTab('stock');
            scanned = false;
            skuField.value = button.dataset.updateSku;
            const qty = document.getElementById('stock-new-qty');
            qty.value = '';
            qty.focus();
          };
        });
      }
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  const sp=id=>document.getElementById('sp-'+id);
  const productForm=document.getElementById('seller-product-form');
  const manual=new Set();
  let suffix='';
  function clearProductState(editing=false){
    manual.clear();
    suffix=crypto.getRandomValues(new Uint32Array(1))[0].toString(36).toUpperCase().padStart(5,'0').slice(-5);
    sp('sku').readOnly=editing;
    document.getElementById('sku-explain').textContent=editing?'Kode tetap untuk produk ini.':'Kode unik untuk stok.';
    productForm.querySelectorAll('details').forEach(d=>d.open=false);
    sp('feedback').hidden=true;
    clearInvalid();
  }
  function clearInvalid(){
    productForm.querySelectorAll('[aria-invalid="true"]').forEach(field=>{
      field.removeAttribute('aria-invalid');field.removeAttribute('aria-errormessage');
    });
    productForm.querySelectorAll('.product-issue').forEach(el=>el.remove());
  }
  function productIssue(id,reason,message){
    const field=sp(id);
    const more=field.closest('details');
    if(more)more.open=true;
    clearInvalid();
    const help=document.createElement('p');
    help.className='product-issue';help.id='sp-error';help.setAttribute('role','alert');
    help.textContent=message;
    field.closest('.form-group').append(help);
    field.setAttribute('aria-invalid','true');
    field.setAttribute('aria-errormessage',help.id);
    const focus=id==='image-file'&&document.getElementById('sample')||field;
    focus.focus({preventScroll:true});focus.scrollIntoView({block:'center'});
    productForm.dispatchEvent(new CustomEvent('product-issue',{detail:reason}));
    return false;
  }
  function suggest(){
    const name=sp('name').value.trim();
    if(!sp('edit-id').value){
      const stem=name.toLowerCase().normalize('NFKD').replace(/[\u0300-\u036f]/g,'').replace(/[^a-z0-9]+/g,'-').replace(/^-|-$/g,'')||'produk';
      const code=stem.slice(0,5).toUpperCase().replace(/-$/,'')+'-'+suffix;
      if(!manual.has('sku'))sp('sku').value=name?code:'';
      if(!manual.has('meta-title'))sp('meta-title').value=name;
      if(!manual.has('slug'))sp('slug').value=name?stem+'-'+suffix.toLowerCase():'';
    }
    updateSeoPreview();
  }
  function checkProduct(){
    if(sp('name').value.trim().length<3)return productIssue('name','name','Tulis nama produk minimal 3 karakter.');
    if(sp('sku').value.trim().length<3)return productIssue('sku','sku','Gunakan SKU minimal 3 karakter, misalnya TAS-101.');
    if(!sp('price').validity.valid)return productIssue('price','price','Tulis harga bulat minimal Rp100, tanpa titik.');
    if(!sp('stock').validity.valid)return productIssue('stock','inventory','Isi stok dengan angka bulat 0 atau lebih.');
    if(!sp('image-url').value&&!sp('edit-id').value)return productIssue('image-file','photo',document.getElementById('sample')?'Tekan Gunakan foto contoh.':'Pilih foto produk terlebih dahulu.');
    if(!sp('meta-title').value.trim())return productIssue('meta-title','seo','Lengkapi judul pencarian.');
    if(!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(sp('slug').value.trim()))return productIssue('slug','seo','Pakai huruf kecil, angka dan tanda hubung. Contoh tas-hijau.');
    return true;
  }
  function bindProductForm(){
    clearProductState();
    productForm.addEventListener('input',e=>{
      sp('feedback').hidden=true;
      if(e.target.hasAttribute('aria-invalid'))clearInvalid();
      if(['sp-sku','sp-meta-title','sp-slug'].includes(e.target.id))manual.add(e.target.id.slice(3));
      if(e.target===sp('name'))suggest();
    });
    sp('image-url').addEventListener('change',()=>{clearInvalid();sp('feedback').hidden=true});
  }

  function updateSeoPreview() {
    const title = document.getElementById('sp-meta-title').value.trim() || document.getElementById('sp-name').value.trim() || 'Judul Produk Anda · Ambust';
    const slug = (document.getElementById('sp-slug').value.trim() || 'nama-produk').toLowerCase().replace(/\s+/g, '-');
    const desc = document.getElementById('sp-desc').value.trim() || 'Deskripsi singkat produk untuk hasil pencarian.';
    document.getElementById('seo-preview-url').textContent = `https://ambust.id/p/${slug}`;
    document.getElementById('seo-preview-title').textContent = title;
    document.getElementById('seo-preview-desc').textContent = desc.slice(0, 140);
  }

  async function loadProducts() {
    try {
      const data = await AmbustAPI.get('/seller/products');
      const list = document.getElementById('seller-products-list');
      const prods = data.products || [];
      if (prods.length === 0) {
        list.innerHTML = '<p class="muted-text">Belum ada produk di toko Anda.</p>';
        return;
      }
      list.innerHTML = prods
        .map((p) => `
          <div class="list-item-card">
            <div class="section-head-row">
              <strong>${AmbustApp.escapeHtml(p.name)}</strong>
              <span class="status-badge ${p.status === 'active' ? 'ok' : 'err'}">${AmbustApp.escapeHtml(p.status)}</span>
            </div>
            <div class="muted-text">SKU: <span translate="no">${AmbustApp.escapeHtml(p.sku)}</span> • ${AmbustApp.escapeHtml(p.category)} • ${AmbustApp.formatRupiah(p.price)} • Stok: ${p.stock}</div>
            <div class="muted-text">SEO Slug: /p/${AmbustApp.escapeHtml(p.slug)}</div>
            <div class="btn-row mt-xs">
              <button type="button" class="btn-outline sp-edit-btn" data-id="${p.id}">Edit Produk &amp; SEO</button>
              <button type="button" class="btn-danger-outline seller-del-prod" data-id="${p.id}" data-name="${AmbustApp.escapeHtml(p.name)}">Hapus / Arsipkan</button>
            </div>
          </div>
        `)
        .join('');

      list.querySelectorAll('.sp-edit-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          const p = prods.find((x) => x.id === btn.getAttribute('data-id'));
          if (!p) return;
          let imgs = [];
          try { imgs = JSON.parse(p.images_json); } catch {}
          document.getElementById('seller-prod-form-title').textContent = `Edit Produk: ${p.sku}`;
          clearProductState(true);
          document.getElementById('sp-edit-id').value = p.id;
          document.getElementById('sp-name').value = p.name;
          document.getElementById('sp-sku').value = p.sku;
          document.getElementById('sp-category').value = p.category;
          document.getElementById('sp-price').value = p.price;
          document.getElementById('sp-stock').value = p.stock;
          document.getElementById('sp-desc').value = p.description;
          document.getElementById('sp-meta-title').value = p.meta_title;
          document.getElementById('sp-slug').value = p.slug;
          document.getElementById('sp-keywords').value = p.seo_keywords;
          document.getElementById('sp-image-url').value = imgs[0] || '';
          const preview = document.getElementById('sp-image-preview');
          if (imgs[0]) {
            preview.src = imgs[0];
            preview.classList.remove('hidden');
            document.getElementById('sp-upload-status').textContent = 'Menggunakan foto saat ini (unggah baru untuk mengganti).';
          }
          updateSeoPreview();
        });
      });

      list.querySelectorAll('.seller-del-prod').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const ok = await AmbustApp.openDialog({
            title: 'Hapus atau Arsipkan Produk',
            message: `Yakin ingin menghapus "${btn.getAttribute('data-name')}"? Jika sudah pernah dipesan, produk akan diarsipkan agar riwayat transaksi tetap aman.`,
            confirmLabel: 'Ya, Lanjutkan',
            cancelLabel: 'Batal',
          });
          if (!ok) return;
          await AmbustApp.withSubmitBusy(btn, 'Memproses…', async () => {
            try {
              const res = await AmbustAPI.del(`/seller/products/${btn.getAttribute('data-id')}`);
              AmbustApp.showToast(res.message, 'info');
              loadProducts();
            } catch (err) {
              AmbustApp.showToast(err.message, 'error');
              return false;
            }
          });
        });
      });
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  async function loadStockLogs() {
    try {
      const data = await AmbustAPI.get('/seller/stock/logs');
      const el = document.getElementById('seller-stock-logs');
      const logs = data.logs || [];
      el.innerHTML = logs.length === 0
        ? '<p class="muted-text">Belum ada riwayat pembaruan stok.</p>'
        : logs
            .map((l) => `
              <div class="list-item-card">
                <div class="section-head-row">
                  <strong>SKU: <span translate="no">${AmbustApp.escapeHtml(l.sku_scanned)}</span></strong>
                  <span class="status-badge ok">${AmbustApp.escapeHtml(l.scan_method)}</span>
                </div>
                <div class="muted-text">Stok: ${l.previous_stock} → <strong>${l.new_stock}</strong> (Selisih B2B: ${l.b2b_discrepancy}) · ${AmbustApp.formatDateTime(l.created_at)}</div>
                <div class="muted-text">${AmbustApp.escapeHtml(l.note)}</div>
              </div>
            `)
            .join('');
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  async function loadOrdersAndReturns() {
    try {
      const [ordData, retData] = await Promise.all([
        AmbustAPI.get('/seller/orders'),
        AmbustAPI.get('/seller/returns'),
      ]);

      const ordEl = document.getElementById('seller-orders-list');
      const orders = ordData.orders || [];
      ordEl.innerHTML = orders.length === 0
        ? '<p class="muted-text">Belum ada pesanan masuk.</p>'
        : orders
            .map((e) => {
              const o = e.order;
              const canProcess = o.order_status === 'diproses' && o.payment_status === 'paid' && o.escrow_status === 'held';
              return `
                <div class="list-item-card">
                  <div class="section-head-row">
                    <strong><span translate="no">${AmbustApp.escapeHtml(o.order_code)}</span> (${AmbustApp.escapeHtml(e.buyer_name)})</strong>
                    <span class="status-badge ${o.order_status === 'dikirim' || o.order_status === 'selesai' ? 'ok' : 'warn'}">${AmbustApp.escapeHtml(o.order_status)}</span>
                  </div>
                  <div class="muted-text">${AmbustApp.formatRupiah(o.total_amount)} • ${AmbustApp.escapeHtml(o.courier)} • Resi: <span translate="no">${AmbustApp.escapeHtml(o.tracking_number || '-')}</span></div>
                  ${canProcess ? `
                    <div class="btn-row mt-xs">
                      <label for="resi-${o.id}" class="sr-only">Nomor Resi Pengiriman</label>
                      <input type="text" id="resi-${o.id}" class="seller-resi-input" data-id="${o.id}" autocomplete="off" spellcheck="false" placeholder="Masukkan nomor resi…">
                      <button type="button" class="btn-cta seller-ship-btn" data-id="${o.id}">Konfirmasi &amp; Kirim</button>
                      <button type="button" class="btn-danger-outline seller-cancel-btn" data-id="${o.id}">Batalkan (Stok Kosong)</button>
                    </div>
                  ` : ''}
                </div>
              `;
            })
            .join('');

      ordEl.querySelectorAll('.seller-ship-btn').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const id = btn.getAttribute('data-id');
          const resiInput = ordEl.querySelector(`.seller-resi-input[data-id="${id}"]`);
          await AmbustApp.withSubmitBusy(
            btn,
            'Mengirim…',
            async () => {
              try {
                const res = await AmbustAPI.patch(`/seller/orders/${id}`, {
                  action: 'ship',
                  tracking_number: resiInput ? resiInput.value.trim() : '',
                });
                AmbustApp.showToast(res.message, 'success');
                loadOrdersAndReturns();
              } catch (err) {
                AmbustApp.showToast(err.message, 'error');
                return false;
              }
            },
            { successLabel: 'Dikirim' }
          );
        });
      });

      ordEl.querySelectorAll('.seller-cancel-btn').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const id = btn.getAttribute('data-id');
          await AmbustApp.withSubmitBusy(btn, 'Membatalkan…', async () => {
            try {
              const res = await AmbustAPI.patch(`/seller/orders/${id}`, { action: 'cancel' });
              AmbustApp.showToast(res.message, 'info');
              loadOrdersAndReturns();
            } catch (err) {
              AmbustApp.showToast(err.message, 'error');
              return false;
            }
          });
        });
      });

      const retEl = document.getElementById('seller-returns-list');
      const returns = retData.returns || [];
      retEl.innerHTML = returns.length === 0
        ? '<p class="muted-text">Tidak ada komplain retur aktif.</p>'
        : returns
            .map((r) => `
              <div class="list-item-card">
                <div class="section-head-row">
                  <strong>Tiket <span translate="no">${AmbustApp.escapeHtml(r.id.slice(0, 12))}</span></strong>
                  <span class="status-badge warn">${AmbustApp.escapeHtml(r.status)}</span>
                </div>
                <div class="muted-text mt-xs">${AmbustApp.escapeHtml(r.reason)}</div>
                <div class="muted-text">Bukti: <a href="${AmbustApp.escapeHtml(r.evidence_url)}" target="_blank" rel="noopener noreferrer">Lihat Foto Bukti</a></div>
                ${r.status === 'submitted' ? `
                  <div class="btn-row mt-xs">
                    <button type="button" class="btn-outline seller-ret-approve" data-id="${r.id}">Setujui Refund</button>
                    <button type="button" class="btn-cta seller-ret-escalate" data-id="${r.id}">Eskalasi Sengketa ke Admin</button>
                  </div>
                ` : ''}
              </div>
            `)
            .join('');

      retEl.querySelectorAll('.seller-ret-approve').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(
            btn,
            'Memproses…',
            async () => {
              try {
                const res = await AmbustAPI.patch(`/seller/returns/${btn.getAttribute('data-id')}`, {
                  action: 'approve_refund',
                  note: 'Disetujui oleh penjual UMKM',
                });
                AmbustApp.showToast(res.message, 'success');
                loadOrdersAndReturns();
              } catch (err) {
                AmbustApp.showToast(err.message, 'error');
                return false;
              }
            },
            { successLabel: 'Disetujui' }
          );
        });
      });

      retEl.querySelectorAll('.seller-ret-escalate').forEach((btn) => {
        btn.addEventListener('click', async () => {
          await AmbustApp.withSubmitBusy(btn, 'Mengeskalasi…', async () => {
            try {
              const res = await AmbustAPI.patch(`/seller/returns/${btn.getAttribute('data-id')}`, {
                action: 'escalate_admin',
                note: 'Membutuhkan mediasi Admin Platform.',
              });
              AmbustApp.showToast(res.message, 'info');
              loadOrdersAndReturns();
            } catch (err) {
              AmbustApp.showToast(err.message, 'error');
              return false;
            }
          });
        });
      });
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  function bindEventsOnce() {
    if (initialized) return;
    initialized = true;
    bindProductForm();

    document.querySelectorAll('[data-quick]').forEach(btn => {
      btn.onclick = () => {
        switchTab(btn.dataset.quick);
        if (btn.dataset.quick === 'products') document.getElementById('sp-reset-btn').click();
      };
    });
    document.querySelectorAll('[data-seller-tab]').forEach((btn) => {
      btn.addEventListener('click', () => switchTab(btn.getAttribute('data-seller-tab')));
    });

    ['sp-name', 'sp-desc', 'sp-meta-title', 'sp-slug'].forEach((id) => {
      document.getElementById(id).addEventListener('input', updateSeoPreview);
    });

    document.getElementById('sp-add-var-btn').addEventListener('click', () => {
      const ch = document.getElementById('sp-var-char').value.trim();
      const side = document.getElementById('sp-var-side').value.trim();
      const st = Number(document.getElementById('sp-var-stock').value || 0);
      const delta = Number(document.getElementById('sp-var-delta').value || 0);
      if (!ch || st < 0) {
        productForm.dispatchEvent(new CustomEvent('product-issue',{detail:'variant'}));
        AmbustApp.showToast('Isi nama opsi varian dan stok (>= 0).', 'error');
        return;
      }
      draftVariants.push({ character_option: ch, side_option: side, stock: st, price_delta: delta });
      document.getElementById('sp-var-char').value = '';
      document.getElementById('sp-var-side').value = '';
      document.getElementById('sp-var-stock').value = '';
      document.getElementById('sp-var-delta').value = '0';
      renderDraftVariants();
    });

    // Real Product Image Upload
    document.getElementById('sp-image-file').addEventListener('change', async (e) => {
      const f = e.target.files?.[0];
      if (!f) return;
      const statusEl = document.getElementById('sp-upload-status');
      const previewEl = document.getElementById('sp-image-preview');
      if(!['image/png','image/jpeg','image/webp'].includes(f.type)||f.size>2097152)return productIssue('image-file','photo','Gunakan JPG, PNG atau WebP hingga 2 MB.');
      sp('submit-btn').disabled=true;
      statusEl.textContent = 'Mengunggah foto produk…';
      try {
        const uploaded = await AmbustAPI.uploadFile(f);
        sp('image-url').value = uploaded.url;
        clearInvalid();
        statusEl.textContent = `Foto produk terunggah (${Math.round(uploaded.size / 1024)} KB).`;
        previewEl.src = uploaded.url;
        previewEl.classList.remove('hidden');
        AmbustApp.triggerPop(previewEl);
        AmbustApp.showToast('Foto produk berhasil diunggah.', 'success');
      } catch (err) {
        statusEl.textContent = err.message;
        AmbustApp.triggerShake(sp('image-file'));
        AmbustApp.showToast(err.message, 'error');
      } finally {sp('submit-btn').disabled=false}
    });

    document.getElementById('sp-reset-btn').addEventListener('click', () => {
      document.getElementById('seller-prod-form-title').textContent = 'Tambah Produk Baru';
      document.getElementById('sp-edit-id').value = '';
      document.getElementById('sp-image-url').value = '';
      document.getElementById('sp-upload-status').textContent = document.getElementById('sample')?'Pilih foto contoh tanpa membuka galeri.':'JPG, PNG atau WebP hingga 2 MB.';
      document.getElementById('sp-image-preview').classList.add('hidden');
      draftVariants = [];
      renderDraftVariants();
      productForm.reset();
      clearProductState();
      updateSeoPreview();
    });

    document.getElementById('seller-product-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      if(sp('submit-btn').disabled||!checkProduct())return;
      const editId = document.getElementById('sp-edit-id').value;
      const btn = document.getElementById('sp-submit-btn');
      const body = {
        name: document.getElementById('sp-name').value.trim(),
        sku: document.getElementById('sp-sku').value.trim(),
        category: document.getElementById('sp-category').value,
        price: Number(document.getElementById('sp-price').value),
        stock: Number(document.getElementById('sp-stock').value),
        description: document.getElementById('sp-desc').value.trim(),
        meta_title: document.getElementById('sp-meta-title').value.trim(),
        slug: document.getElementById('sp-slug').value.trim(),
        seo_keywords: document.getElementById('sp-keywords').value.trim(),
        image_url: document.getElementById('sp-image-url').value.trim(),
        variants: draftVariants,
      };
      await AmbustApp.withSubmitBusy(
        btn,
        'Menyimpan…',
        async () => {
          try {
            const res = editId
              ? await AmbustAPI.put(`/seller/products/${editId}`, body)
              : await AmbustAPI.post('/seller/products', body);
            AmbustApp.showToast(res.message, 'success');
            document.getElementById('sp-reset-btn').click();
            sp('feedback').textContent=body.name+' berhasil disimpan di katalog.';
            sp('feedback').className='saved';sp('feedback').hidden=false;
            loadProducts();
          } catch (err) {
            if(/SKU|slug/i.test(err.message)){
              const field=/^slug/i.test(err.message)||editId?'slug':'sku';
              return productIssue(field,'duplicate',err.message);
            }
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        },
        { successLabel: 'Tersimpan' }
      );
    });

    document.getElementById('seller-stock-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const btn = document.getElementById('stock-submit-btn');
      await AmbustApp.withSubmitBusy(
        btn,
        'Menyinkronkan…',
        async () => {
          try {
            const res = await AmbustAPI.post('/seller/stock/scan', {
              sku: skuField.value.trim(),
              scan_method: scanned ? 'qr_camera' : 'manual_sku',
              new_stock: Number(document.getElementById('stock-new-qty').value),
              note: document.getElementById('stock-note').value.trim() || null,
            });
            AmbustApp.showToast(res.message, 'success');
            await loadStockLogs();
            const logsEl = document.getElementById('seller-stock-logs');
            AmbustApp.triggerPop(logsEl?.firstElementChild || logsEl);
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        },
        { successLabel: 'Tersinkron' }
      );
    });

    document.getElementById('seller-shop-form')?.addEventListener('submit', async (e) => {
      e.preventDefault();
      const btn = document.getElementById('ss-submit-btn');
      await AmbustApp.withSubmitBusy(
        btn,
        'Menyimpan…',
        async () => {
          try {
            const res = await AmbustAPI.put('/seller/shop', {
              name: document.getElementById('ss-name').value.trim(),
              city: document.getElementById('ss-city').value.trim(),
              description: document.getElementById('ss-desc').value.trim(),
            });
            AmbustApp.showToast(res.message, 'success');
            loadDashboard();
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        },
        { successLabel: 'Tersimpan' }
      );
    });

    document.getElementById('seller-voucher-form')?.addEventListener('submit', async (e) => {
      e.preventDefault();
      const btn = document.getElementById('sv-submit-btn');
      await AmbustApp.withSubmitBusy(
        btn,
        'Membuat…',
        async () => {
          try {
            const maxD = Number(document.getElementById('sv-max-discount').value || 0);
            const res = await AmbustAPI.post('/seller/vouchers', {
              code: document.getElementById('sv-code').value.trim().toUpperCase(),
              discount_type: document.getElementById('sv-type').value,
              discount_value: Number(document.getElementById('sv-value').value),
              quota: Number(document.getElementById('sv-quota').value),
              min_spend: Number(document.getElementById('sv-min-spend').value || 0),
              max_discount: maxD > 0 ? maxD : null,
            });
            AmbustApp.showToast(res.message, 'success');
            document.getElementById('seller-voucher-form').reset();
            loadVouchers();
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        },
        { successLabel: 'Dibuat' }
      );
    });
  }

  function init() {
    bindEventsOnce();
    switchTab('dashboard');
  }

  return { init, switchTab };
})();
