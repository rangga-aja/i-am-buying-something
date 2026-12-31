// Buyer & Public Catalog Workspace
const BuyerModule = (() => {
  let initialized = false;
  let requestNumber = 0;
  let orderTimer;
  let previousOrders = '';
  let previousFocus;
  const heart = '<svg class="icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d="M20.8 4.6a5.5 5.5 0 0 0-7.8 0l-1 1-1-1a5.5 5.5 0 1 0-7.8 7.8l1 1L12 21l7.8-7.6 1-1a5.5 5.5 0 0 0 0-7.8Z"/></svg>';
  let isAuthenticatedBuyer = false;
  let currentCategory = 'For You';
  let currentQuery = '';
  let cartData = { items: [], total_items: 0, subtotal: 0 };
  let activeModalProduct = null;
  let activeModalVariants = [];
  let selectedChar = '';
  let selectedSide = '';
  let wishlistIds = new Set();
  let savedAddresses = [];
  let appliedVoucher = null; // { code, discount_amount }

  const ICON_TRASH = `<svg viewBox="0 0 20 20" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><path d="M4 6h12M8 6V4h4v2M6 6l1 10h6l1-10" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
  const ICON_CLOCK = `<svg viewBox="0 0 20 20" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><circle cx="10" cy="10" r="7.5"/><path d="M10 6v4l2.5 1.5" stroke-linecap="round"/></svg>`;
  const ICON_SEARCH = `<svg viewBox="0 0 20 20" width="15" height="15" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><circle cx="9" cy="9" r="5.5"/><path d="M13.5 13.5L17 17" stroke-linecap="round"/></svg>`;

  const SEARCH_HISTORY_KEY = 'ambust_search_history';

  function getSearchHistory() {
    try {
      return JSON.parse(localStorage.getItem(SEARCH_HISTORY_KEY) || '[]');
    } catch {
      return [];
    }
  }

  function pushSearchHistory(term) {
    const clean = term.trim();
    if (!clean) return;
    let hist = getSearchHistory().filter((t) => t.toLowerCase() !== clean.toLowerCase());
    hist.unshift(clean);
    hist = hist.slice(0, 5);
    localStorage.setItem(SEARCH_HISTORY_KEY, JSON.stringify(hist));
  }

  function syncUrlParams() {
    const url = new URL(window.location.href);
    if (currentCategory && currentCategory !== 'For You') url.searchParams.set('category', currentCategory);
    else url.searchParams.delete('category');
    if (currentQuery) url.searchParams.set('q', currentQuery);
    else url.searchParams.delete('q');
    window.history.replaceState(null, '', url.toString());
  }

  function restoreUrlParams() {
    const url = new URL(window.location.href);
    const cat = url.searchParams.get('category');
    const q = url.searchParams.get('q');
    if (cat) {
      currentCategory = cat;
      document.querySelectorAll('.cat-tab').forEach((t) => {
        t.classList.toggle('active', t.getAttribute('data-cat') === cat);
      });
    }
    if (q) {
      currentQuery = q;
      const inp = document.getElementById('global-search-input');
      if (inp) inp.value = q;
    }
  }

  function switchTab(tabName) {
    if (!['home', 'help'].includes(tabName) && !AmbustApp.requireAuthForAction()) return;
    clearInterval(orderTimer);
    window.scrollTo(0, 0);
    ['home', 'wishlist', 'cart', 'orders', 'help'].forEach((t) => {
      document.getElementById(`buyer-tab-${t}`).classList.toggle('hidden', t !== tabName);
    });
    document.getElementById('account-dropdown').classList.add('hidden');
    if (tabName === 'home') loadProducts();
    if (tabName === 'wishlist') {
      loadWishlist();
      loadAddresses();
    }
    if (tabName === 'cart') {
      loadCart();
      loadAddresses();
    }
    if (tabName === 'orders') {
      loadOrders();
      orderTimer = setInterval(() => {
        if (!document.hidden && !document.querySelector('dialog[open], #app-shell.hidden')) loadOrders();
      }, 15000);
    }
    if (tabName === 'help') {
      document.getElementById('buyer-returns').classList.toggle('hidden', !isAuthenticatedBuyer);
      if (isAuthenticatedBuyer) loadHelpData();
    }
  }

  async function loadWishlist() {
    if (!isAuthenticatedBuyer) {
      wishlistIds = new Set();
      return;
    }
    try {
      const data = await AmbustAPI.get('/wishlist');
      wishlistIds = new Set(data.product_ids || []);
      document.querySelectorAll('.card-wish-btn').forEach(btn => {
        const active = wishlistIds.has(btn.dataset.id);
        btn.classList.toggle('active', active);
        btn.setAttribute('aria-pressed', String(active));
      });
      const listEl = document.getElementById('buyer-wishlist-list');
      if (listEl) {
        const items = data.items || [];
        listEl.innerHTML = items.length === 0
          ? '<p class="muted-text">Belum ada produk favorit disimpan.</p>'
          : items
              .map((p) => {
                let imgs = [];
                try { imgs = JSON.parse(p.images_json); } catch {}
                return `
                  <div class="list-item-card">
                    <div class="section-head-row">
                      <div>
                        <strong>${AmbustApp.escapeHtml(p.name)}</strong>
                        <div class="muted-text">${AmbustApp.escapeHtml(p.shop_name)} • ${AmbustApp.formatRupiah(p.price)}</div>
                      </div>
                      <div class="btn-row">
                        <button type="button" class="btn-cta wl-open-btn" data-id="${p.id}">Lihat</button>
                        <button type="button" class="btn-danger-outline wl-remove-btn" data-id="${p.id}">Hapus</button>
                      </div>
                    </div>
                  </div>
                `;
              })
              .join('');
        listEl.querySelectorAll('.wl-open-btn').forEach((btn) => {
          btn.addEventListener('click', () => openProductModal(btn.getAttribute('data-id')));
        });
        listEl.querySelectorAll('.wl-remove-btn').forEach((btn) => {
          btn.addEventListener('click', async () => {
            await toggleProductWishlist(btn.getAttribute('data-id'), btn);
            loadWishlist();
          });
        });
      }
      refreshModalWishlistBtn();
    } catch (_) {}
  }

  async function toggleProductWishlist(productId, btnEl) {
    if (!AmbustApp.requireAuthForAction('Silakan masuk sebagai Pembeli untuk menyimpan Favorit.')) {
      return;
    }
    let toggledOk = false;
    await AmbustApp.withSubmitBusy(btnEl, '…', async () => {
      try {
        const res = await AmbustAPI.post(`/wishlist/${productId}`, {});
        wishlistIds = new Set(res.product_ids || []);
        AmbustApp.showToast(res.message, res.wishlisted ? 'success' : 'info');
        toggledOk = true;
      } catch (err) {
        AmbustApp.showToast(err.message, 'error');
        return false;
      }
    });
    if (toggledOk) {
      refreshModalWishlistBtn();
      document.querySelectorAll(`.card-wish-btn[data-id="${productId}"]`).forEach((b) => {
        const active = wishlistIds.has(productId);
        b.classList.toggle('active', active);
        b.setAttribute('aria-pressed', String(active));
        b.innerHTML = heart;
      });
      if (btnEl) AmbustApp.triggerPop(btnEl);
    }
  }

  function refreshModalWishlistBtn() {
    const btn = document.getElementById('pm-wishlist-btn');
    const lbl = document.getElementById('pm-wishlist-label');
    if (!btn || !lbl || !activeModalProduct) return;
    const active = wishlistIds.has(activeModalProduct.id);
    btn.classList.toggle('active', active);
    btn.setAttribute('aria-pressed', String(active));
    lbl.textContent = active ? 'Tersimpan' : 'Favorit';
  }

  async function loadAddresses() {
    if (!isAuthenticatedBuyer) return;
    try {
      const data = await AmbustAPI.get('/addresses');
      savedAddresses = data.addresses || [];

      const picker = document.getElementById('co-saved-address');
      if (picker) {
        picker.innerHTML = '<option value="">-- Ketik alamat baru di bawah --</option>' +
          savedAddresses
            .map((a) => `<option value="${AmbustApp.escapeHtml(a.id)}">${AmbustApp.escapeHtml(a.label)} — ${AmbustApp.escapeHtml(a.recipient_name)}</option>`)
            .join('');
        const def = savedAddresses.find((a) => a.is_default === 1);
        const coAddr = document.getElementById('co-address');
        if (def && coAddr && !coAddr.value.trim()) {
          picker.value = def.id;
          coAddr.value = `${def.recipient_name} (${def.phone}) — ${def.full_address}`;
        }
      }

      const listEl = document.getElementById('buyer-addresses-list');
      if (listEl) {
        listEl.innerHTML = savedAddresses.length === 0
          ? '<p class="muted-text">Belum ada alamat tersimpan.</p>'
          : savedAddresses
              .map((a) => `
                <div class="list-item-card">
                  <div class="section-head-row">
                    <strong>${AmbustApp.escapeHtml(a.label)} ${a.is_default ? '<span class="status-badge ok">Utama</span>' : ''}</strong>
                    <button type="button" class="btn-danger-outline addr-del-btn" data-id="${a.id}">Hapus</button>
                  </div>
                  <div class="muted-text">${AmbustApp.escapeHtml(a.recipient_name)} · ${AmbustApp.escapeHtml(a.phone)}</div>
                  <div class="muted-text">${AmbustApp.escapeHtml(a.full_address)}</div>
                </div>
              `)
              .join('');
        listEl.querySelectorAll('.addr-del-btn').forEach((btn) => {
          btn.addEventListener('click', async () => {
            await AmbustApp.withSubmitBusy(btn, '…', async () => {
              try {
                await AmbustAPI.del(`/addresses/${btn.getAttribute('data-id')}`);
                AmbustApp.showToast('Alamat dihapus.', 'info');
                loadAddresses();
              } catch (err) {
                AmbustApp.showToast(err.message, 'error');
                return false;
              }
            });
          });
        });
      }
    } catch (_) {}
  }

  async function openShopModal(shopId) {
    if (!shopId) return;
    try {
      const data = await AmbustAPI.get(`/shops/${shopId}`);
      const s = data.shop;
      document.getElementById('sm-name').textContent = s.name;
      document.getElementById('sm-city').textContent = s.city;
      document.getElementById('sm-desc').textContent = s.description || 'Mitra UMKM terverifikasi Ambust.';
      document.getElementById('sm-stats').innerHTML = `
        <span class="shop-stat-pill">${data.stats.total_products} Produk</span>
        <span class="shop-stat-pill">${data.stats.total_sold} Terjual</span>
        <span class="shop-stat-pill">★ ${Number(data.stats.avg_rating).toFixed(1)}</span>
      `;
      const grid = document.getElementById('sm-products-grid');
      const prods = data.products || [];
      grid.innerHTML = prods.length === 0
        ? '<p class="muted-text">Belum ada produk aktif di toko ini.</p>'
        : prods
            .map((p) => {
              let imgs = [];
              try { imgs = JSON.parse(p.images_json); } catch {}
              const thumb = imgs[0] || '/ambust.jpeg';
              return `
                <article class="product-card">
                  <div class="product-card-img-wrap">
                    ${thumb ? `<img src="${AmbustApp.escapeHtml(thumb)}" alt="${AmbustApp.escapeHtml(p.name)}" width="240" height="240" loading="lazy">` : ''}
                  </div>
                  <div class="product-card-body">
                    <h3 class="product-card-title">${AmbustApp.escapeHtml(p.name)}</h3>
                    <div class="product-card-price">${AmbustApp.formatRupiah(p.price)}</div>
                    <button type="button" class="btn-cta product-card-btn sm-open-prod-btn" data-id="${p.id}">Lihat Detail</button>
                  </div>
                </article>
              `;
            })
            .join('');
      grid.querySelectorAll('.sm-open-prod-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          document.getElementById('shop-modal-backdrop').classList.add('hidden');
          openProductModal(btn.getAttribute('data-id'));
        });
      });
      document.getElementById('shop-modal-backdrop').classList.remove('hidden');
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  function syncCartBadge(total, animate = true) {
    const badge = document.getElementById('cart-badge-count');
    if (!badge) return;
    const next = String(total || 0);
    const changed = badge.textContent !== next;
    badge.textContent = next;
    badge.closest('button').setAttribute('aria-label', 'Keranjang, ' + next + ' barang');
    if (animate && changed) AmbustApp.triggerPop(badge);
  }

  async function loadCart() {
    if (!isAuthenticatedBuyer) {
      cartData = { items: [], total_items: 0, subtotal: 0 };
      syncCartBadge(0, false);
      return;
    }
    try {
      cartData = await AmbustAPI.get('/cart');
      syncCartBadge(cartData.total_items || 0, false);
      renderCartView();
      refreshModalCartIndicator();
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  function cartKey() {
    return JSON.stringify(cartData.items.map(i => [i.id, i.quantity, i.unit_price]));
  }

  function clearVoucher() {
    appliedVoucher = null;
    document.getElementById('co-voucher-feedback').classList.add('hidden');
    updateCheckoutTotals();
  }

  function renderCartView() {
    if (appliedVoucher && cartKey() !== appliedVoucher.key) clearVoucher();
    document.getElementById('checkout-submit-btn').disabled = !cartData.items.length;
    const listEl = document.getElementById('cart-items-list');
    if (!listEl) return;

    if (!cartData.items || cartData.items.length === 0) {
      listEl.innerHTML = `
        <div class="empty-state">
          <p>Keranjang Anda masih kosong.</p>
          <button type="button" class="btn-cta" id="cart-empty-shop-btn">Mulai Belanja</button>
        </div>
      `;
      document.getElementById('cart-empty-shop-btn').addEventListener('click', () => switchTab('home'));
      updateCheckoutTotals();
      return;
    }

    listEl.innerHTML = cartData.items
      .map((item) => {
        const variantTxt = [item.character_option, item.side_option].filter(Boolean).join(' • ');
        const lockedWarn = item.is_locked_oversell === 1
          ? '<div class="field-error">Item dikunci sementara oleh Admin (Prevent Overselling).</div>'
          : '';
        return `
          <div class="cart-item-row">
            ${item.image_url ? `<img src="${AmbustApp.escapeHtml(item.image_url)}" alt="${AmbustApp.escapeHtml(item.product_name)}" width="68" height="68" class="cart-item-img">` : ''}
            <div class="cart-item-info">
              <strong>${AmbustApp.escapeHtml(item.product_name)}</strong>
              <div class="muted-text">${AmbustApp.escapeHtml(item.shop_name)} (${AmbustApp.escapeHtml(item.shop_city)})</div>
              ${variantTxt ? `<div class="muted-text">Varian: ${AmbustApp.escapeHtml(variantTxt)}</div>` : ''}
              <div class="product-card-price">${AmbustApp.formatRupiah(item.unit_price)}</div>
              <div class="muted-text">Stok tersedia: ${item.available_stock}</div>
              ${lockedWarn}
            </div>
            <div class="qty-stepper">
              <button type="button" class="cart-dec-btn" data-id="${item.id}" data-qty="${item.quantity}" aria-label="Kurangi jumlah">−</button>
              <input type="text" readonly value="${item.quantity}" aria-label="Kuantitas">
              <button type="button" class="cart-inc-btn" data-id="${item.id}" data-qty="${item.quantity}" data-max="${item.available_stock}" aria-label="Tambah jumlah">+</button>
            </div>
            <button type="button" class="btn-icon-trash cart-del-btn" data-id="${item.id}" aria-label="Hapus item">${ICON_TRASH}</button>
          </div>
        `;
      })
      .join('');

    listEl.querySelectorAll('.cart-dec-btn').forEach((btn) => {
      btn.addEventListener('click', async () => {
        const id = btn.getAttribute('data-id');
        const qty = Number(btn.getAttribute('data-qty'));
        if (qty <= 1) {
          const ok = await AmbustApp.openDialog({
            title: 'Hapus Item dari Keranjang',
            message: 'Kuantitas mencapai 1. Hapus item ini dari keranjang belanja?',
            confirmLabel: 'Hapus Item',
            cancelLabel: 'Pertahankan',
          });
          if (!ok) return;
        }
        await AmbustApp.withSubmitBusy(btn, '…', async () => {
          try {
            cartData = await AmbustAPI.patch(`/cart/${id}`, { quantity: qty - 1 });
            syncCartBadge(cartData.total_items || 0, true);
            renderCartView();
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        });
      });
    });

    listEl.querySelectorAll('.cart-inc-btn').forEach((btn) => {
      btn.addEventListener('click', async () => {
        const id = btn.getAttribute('data-id');
        const qty = Number(btn.getAttribute('data-qty'));
        const max = Number(btn.getAttribute('data-max'));
        if (qty + 1 > max) {
          AmbustApp.triggerShake(btn);
          AmbustApp.showToast(`Maksimal pembelian sesuai stok real-time (${max}).`, 'error');
          return;
        }
        await AmbustApp.withSubmitBusy(btn, '…', async () => {
          try {
            cartData = await AmbustAPI.patch(`/cart/${id}`, { quantity: qty + 1 });
            syncCartBadge(cartData.total_items || 0, true);
            renderCartView();
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        });
      });
    });

    listEl.querySelectorAll('.cart-del-btn').forEach((btn) => {
      btn.addEventListener('click', async () => {
        const id = btn.getAttribute('data-id');
        await AmbustApp.withSubmitBusy(btn, '…', async () => {
          try {
            cartData = await AmbustAPI.del(`/cart/${id}`);
            syncCartBadge(cartData.total_items || 0, true);
            AmbustApp.showToast('Item dihapus dari keranjang.', 'info');
            renderCartView();
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        });
      });
    });

    updateCheckoutTotals();
  }

  function updateCheckoutTotals() {
    const courierSel = document.getElementById('co-courier');
    const parts = (courierSel?.value || 'JNE Reguler|15000').split('|');
    const shopCount = new Set(cartData.items.map(i => i.shop_id)).size;
    const shipCost = Number(parts[1]) * shopCount;
    document.getElementById('co-ship-label').textContent = 'Ongkos kirim (' + shopCount + ' toko)';
    const subtotal = Number(cartData.subtotal || 0);
    const discount = subtotal > 0 && appliedVoucher ? Math.min(subtotal, Number(appliedVoucher.discount_amount || 0)) : 0;
    const discRow = document.getElementById('co-discount-row');
    if (discRow) discRow.classList.toggle('hidden', discount <= 0);
    const discEl = document.getElementById('co-discount');
    if (discEl) discEl.textContent = `− ${AmbustApp.formatRupiah(discount)}`;
    document.getElementById('co-subtotal').textContent = AmbustApp.formatRupiah(subtotal);
    document.getElementById('co-shipping').textContent = AmbustApp.formatRupiah(shipCost);
    document.getElementById('co-total').textContent = AmbustApp.formatRupiah(Math.max(0, subtotal - discount) + shipCost);
  }

  async function loadProducts() {
    const request = ++requestNumber;
    syncUrlParams();
    document.querySelectorAll('.cat-tab').forEach(button => {
      const selected = currentCategory === button.dataset.cat;
      button.classList.toggle('active', selected);
      button.setAttribute('aria-pressed', String(selected));
    });
    const params = new URLSearchParams();
    if (currentQuery) params.set('q', currentQuery);
    if (currentCategory && currentCategory !== 'For You') params.set('category', currentCategory);

    const minP = document.getElementById('filter-min-price').value;
    const maxP = document.getElementById('filter-max-price').value;
    const minR = document.getElementById('filter-rating').value;
    const city = document.getElementById('filter-city').value;
    const sort = document.getElementById('filter-sort').value;

    if (minP) params.set('min_price', minP);
    if (maxP) params.set('max_price', maxP);
    if (minR) params.set('min_rating', minR);
    if (city) params.set('city', city);
    if (sort) params.set('sort', sort);

    try {
      const data = await AmbustAPI.get(`/products?${params.toString()}`);
      if (request !== requestNumber) return;
      const filtering = Boolean(minP || maxP || minR || city);
      document.querySelector('.hero-section').classList.toggle('hidden', Boolean(currentQuery || filtering || currentCategory !== 'For You'));
      document.getElementById('filter-toggle').classList.toggle('filtered', filtering);
      const citySel = document.getElementById('filter-city');
      const prevCity = citySel.value;
      citySel.innerHTML = '<option value="">Semua Kota</option>' +
        (data.cities || []).map((c) => `<option value="${AmbustApp.escapeHtml(c)}">${AmbustApp.escapeHtml(c)}</option>`).join('');
      citySel.value = prevCity;

      const heading = currentQuery
        ? `Hasil Pencarian: "${currentQuery}"`
        : currentCategory === 'For You'
          ? 'Rekomendasi untukmu'
          : `Kategori ${currentCategory}`;
      document.getElementById('catalog-heading').textContent = heading;
      document.getElementById('catalog-count').textContent = `${data.total} produk`;

      const grid = document.getElementById('product-grid');
      const emptyEl = document.getElementById('catalog-empty-state');

      if (!data.products || data.products.length === 0) {
        grid.innerHTML = '';
        emptyEl.classList.remove('hidden');
        return;
      }

      emptyEl.classList.add('hidden');
      grid.innerHTML = data.products
        .map((p) => {
          let imgs = [];
          try { imgs = JSON.parse(p.images_json); } catch {}
          const thumb = imgs[0] || '';
          return `
            <article class="product-card">
              <div class="product-card-img-wrap">
                <img src="${AmbustApp.escapeHtml(thumb || '/ambust.jpeg')}" alt="" width="300" height="300" loading="lazy">
                ${p.is_locked_oversell === 1 || !p.stock ? `<span class="product-lock-tag">${!p.stock ? 'Habis' : 'Audit stok'}</span>` : ''}
              </div>
              <div class="product-card-body">
                <h3 class="product-card-title"><button class="open-product-btn" data-id="${AmbustApp.escapeHtml(p.id)}">${AmbustApp.escapeHtml(p.name)}</button></h3>
                <div class="product-card-price">${AmbustApp.formatRupiah(p.price)}</div>
                <div class="product-card-meta"><span class="star">★</span> ${Number(p.rating).toFixed(1).replace('.', ',')} <span>·</span> ${p.sold_count.toLocaleString('id-ID')} terjual</div>
                <div class="product-card-shop"><svg width="15" height="15" viewBox="0 0 20 20" fill="#078664" aria-hidden="true"><path d="M10 0 13 2 17 3 18 7 20 10 18 13 17 17 13 18 10 20 7 18 3 17 2 13 0 10 2 7 3 3 7 2Z"/><path d="m6 10 3 3 5-6" stroke="white" stroke-width="2" fill="none"/></svg>${AmbustApp.escapeHtml(p.shop_name)}</div>
                <button type="button" class="card-wish-btn ${wishlistIds.has(p.id) ? 'active' : ''}" data-id="${AmbustApp.escapeHtml(p.id)}" aria-label="Favoritkan ${AmbustApp.escapeHtml(p.name)}" aria-pressed="${wishlistIds.has(p.id)}">${heart}</button>
              </div>
            </article>
          `;
        })
        .join('');

      grid.querySelectorAll('.open-product-btn').forEach((btn) => {
        btn.addEventListener('click', () => openProductModal(btn.getAttribute('data-id')));
      });
      grid.querySelectorAll('.card-wish-btn').forEach((btn) => {
        btn.addEventListener('click', () => toggleProductWishlist(btn.getAttribute('data-id'), btn));
      });
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  function getSelectedVariant() {
    if (!activeModalVariants || activeModalVariants.length === 0) return null;
    const hasSide = activeModalVariants.some((v) => v.side_option && v.side_option.trim() !== '');
    return activeModalVariants.find((v) => {
      const charOk = v.character_option === selectedChar;
      const sideOk = hasSide ? v.side_option === selectedSide : true;
      return charOk && sideOk;
    }) || null;
  }

  function refreshModalCartIndicator() {
    if (!activeModalProduct) return;
    const variantId = getSelectedVariant()?.id || null;
    const inCart = cartData.items.find(i => i.product_id === activeModalProduct.id && i.variant_id === variantId);
    document.getElementById('pm-in-cart-bell').classList.toggle('hidden', !inCart);
    document.getElementById('pm-remove-cart-btn').classList.toggle('hidden', !inCart);
    document.getElementById('pm-remove-cart-btn').setAttribute('data-cart-id', inCart ? inCart.id : '');
  }

  function updateModalVariantState() {
    if (!activeModalProduct) return;
    const hasVariants = activeModalVariants.length > 0;
    const variant = getSelectedVariant();
    const isLocked = activeModalProduct.is_locked_oversell === 1;

    const unitPrice = activeModalProduct.price + (variant ? variant.price_delta : 0);
    const inCart = cartData.items.filter(i => i.product_id === activeModalProduct.id);
    const remaining = activeModalProduct.stock - inCart.reduce((total, i) => total + i.quantity, 0);
    const selectedQty = inCart.find(i => i.variant_id === variant?.id)?.quantity || 0;
    const maxStock = Math.max(0, variant ? Math.min(remaining, variant.stock - selectedQty) : remaining);
    refreshModalCartIndicator();

    document.getElementById('pm-price').textContent = AmbustApp.formatRupiah(unitPrice);
    document.getElementById('pm-variant-hint').classList.add('hidden');
    document.getElementById('pm-stock-label').textContent = `Tersedia ${maxStock}`;

    const qtyInput = document.getElementById('pm-qty-input');
    qtyInput.max = String(Math.max(1, maxStock));
    if (Number(qtyInput.value) > maxStock && maxStock > 0) {
      qtyInput.value = String(maxStock);
    }

    const addBtn = document.getElementById('pm-add-cart-btn');
    const buyBtn = document.getElementById('pm-buy-now-btn');
    const hint = document.getElementById('pm-variant-hint');

    if (isLocked) {
      document.getElementById('pm-lock-alert').textContent =
        'Item ini sedang dikunci sementara oleh Admin untuk audit stok (Prevent Overselling).';
      document.getElementById('pm-lock-alert').classList.remove('hidden');
      addBtn.disabled = true;
      buyBtn.disabled = true;
      return;
    }
    document.getElementById('pm-lock-alert').classList.add('hidden');

    if (hasVariants && !variant) {
      addBtn.disabled = true;
      buyBtn.disabled = true;
      hint.classList.remove('hidden');
      hint.textContent = 'Pilih varian untuk melanjutkan.';
    } else if (maxStock <= 0) {
      addBtn.disabled = true;
      buyBtn.disabled = true;
      hint.classList.remove('hidden');
      hint.textContent = 'Tidak ada stok tambahan untuk pilihan ini.';
    } else {
      addBtn.disabled = false;
      buyBtn.disabled = false;
      hint.classList.add('hidden');
    }
  }

  async function openProductModal(productId) {
    try {
      const res = await AmbustAPI.get(`/products/${productId}`);
      activeModalProduct = res.product;
      activeModalVariants = res.variants || [];
      selectedChar = '';
      selectedSide = '';

      document.getElementById('pm-shop-badge').textContent = activeModalProduct.shop_name;
      document.getElementById('pm-shop-city').textContent = activeModalProduct.shop_city;
      document.getElementById('pm-title').textContent = activeModalProduct.name;
      document.getElementById('pm-rating').textContent = Number(activeModalProduct.rating).toFixed(1).replace('.', ',');
      document.getElementById('pm-sold').textContent = `${activeModalProduct.sold_count.toLocaleString('id-ID')} terjual`;
      document.getElementById('pm-desc-text').textContent = activeModalProduct.description;
      document.getElementById('pm-qty-input').value = '1';

      let specs = [];
      try { specs = JSON.parse(activeModalProduct.specs_json); } catch {}
      document.getElementById('pm-specs-list').innerHTML = specs
        .map((s) => `<li>${AmbustApp.escapeHtml(s)}</li>`)
        .join('');

      let imgs = [];
      try { imgs = JSON.parse(activeModalProduct.images_json); } catch {}
      const mainImg = document.getElementById('pm-main-img');
      document.getElementById('pm-tooltip-box').classList.add('hidden');
      document.getElementById('pm-tooltip-toggle').setAttribute('aria-expanded', 'false');
      if (imgs[0]) {
        mainImg.src = imgs[0];
        mainImg.alt = activeModalProduct.name;
      } else {
        mainImg.src = '/ambust.jpeg';
        mainImg.alt = activeModalProduct.name;
      }

      const thumbsEl = document.getElementById('pm-thumbs');
      thumbsEl.innerHTML = imgs
        .map(
          (src, idx) => `
            <button type="button" class="pm-thumb-btn ${idx === 0 ? 'active' : ''}" data-src="${AmbustApp.escapeHtml(src)}" aria-label="Gambar ${idx + 1}">
              <img src="${AmbustApp.escapeHtml(src)}" alt="Thumbnail ${idx + 1}" width="64" height="64">
            </button>
          `
        )
        .join('');
      thumbsEl.querySelectorAll('.pm-thumb-btn').forEach((btn) => {
        btn.addEventListener('click', () => {
          thumbsEl.querySelectorAll('.pm-thumb-btn').forEach((b) => b.classList.remove('active'));
          btn.classList.add('active');
          mainImg.src = btn.getAttribute('data-src');
        });
      });

      const varSection = document.getElementById('pm-variants-section');
      if (activeModalVariants.length > 0) {
        varSection.classList.remove('hidden');
        const chars = [...new Set(activeModalVariants.map((v) => v.character_option))];
        const sides = [...new Set(activeModalVariants.map((v) => v.side_option).filter((s) => s && s.trim() !== ''))];

        const charEl = document.getElementById('pm-char-options');
        charEl.innerHTML = chars
          .map((c) => `<button type="button" class="variant-chip" data-char="${AmbustApp.escapeHtml(c)}">${AmbustApp.escapeHtml(c)}</button>`)
          .join('');
        charEl.querySelectorAll('.variant-chip').forEach((btn) => {
          btn.addEventListener('click', () => {
            charEl.querySelectorAll('.variant-chip').forEach((b) => b.classList.remove('active'));
            btn.classList.add('active');
            selectedChar = btn.getAttribute('data-char');
            updateModalVariantState();
          });
        });

        const sideGroup = document.getElementById('pm-side-group');
        const sideEl = document.getElementById('pm-side-options');
        if (sides.length > 0) {
          sideGroup.classList.remove('hidden');
          sideEl.innerHTML = sides
            .map((s) => `<button type="button" class="variant-chip" data-side="${AmbustApp.escapeHtml(s)}">${AmbustApp.escapeHtml(s)}</button>`)
            .join('');
          sideEl.querySelectorAll('.variant-chip').forEach((btn) => {
            btn.addEventListener('click', () => {
              sideEl.querySelectorAll('.variant-chip').forEach((b) => b.classList.remove('active'));
              btn.classList.add('active');
              selectedSide = btn.getAttribute('data-side');
              updateModalVariantState();
            });
          });
        } else {
          sideGroup.classList.add('hidden');
          sideEl.innerHTML = '';
        }
      } else {
        varSection.classList.add('hidden');
      }

      const revCount = Number(res.review_count || 0);
      document.getElementById('pm-reviews-count').textContent = `${revCount} ulasan`;
      const revList = document.getElementById('pm-reviews-list');
      const revs = res.reviews || [];
      revList.innerHTML = revs.length === 0
        ? '<p class="muted-text">Belum ada ulasan terverifikasi untuk produk ini.</p>'
        : revs
            .map((r) => `
              <div class="review-item">
                <div class="review-head">
                  <strong>${AmbustApp.escapeHtml(r.buyer_name)}</strong>
                  <span class="review-stars">★ ${r.rating}</span>
                </div>
                <p class="mt-xs">${AmbustApp.escapeHtml(r.comment)}</p>
                <div class="muted-text">${AmbustApp.escapeHtml(AmbustApp.formatDateTime(r.created_at))}</div>
              </div>
            `)
            .join('');

      updateModalVariantState();
      refreshModalCartIndicator();
      refreshModalWishlistBtn();
      previousFocus = document.activeElement;
      const backdrop = document.getElementById('product-modal-backdrop');
      backdrop.classList.remove('hidden');
      document.getElementById('app-shell').inert = true;
      backdrop.querySelector('.modal-card').scrollTop = 0;
      document.getElementById('pm-close-btn').focus({ preventScroll:true });
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  function closeProductModal() {
    const backdrop = document.getElementById('product-modal-backdrop');
    if (backdrop.classList.contains('hidden')) return;
    backdrop.classList.add('hidden');
    document.getElementById('app-shell').inert = false;
    previousFocus?.focus({ preventScroll:true });
  }

  async function addCurrentModalToCart(goToCheckout = false, triggerBtn = null) {
    if (!AmbustApp.requireAuthForAction('Silakan masuk sebagai Pembeli untuk menambahkan produk ke Keranjang.')) {
      closeProductModal();
      return;
    }
    if (!activeModalProduct) return;
    const variant = getSelectedVariant();
    const input = document.getElementById('pm-qty-input');
    if (!input.reportValidity()) return;
    const qty = Number(input.value);
    const btn = triggerBtn || document.getElementById(goToCheckout ? 'pm-buy-now-btn' : 'pm-add-cart-btn');

    await AmbustApp.withSubmitBusy(
      btn,
      goToCheckout ? 'Memproses…' : 'Menambahkan…',
      async () => {
        try {
          cartData = await AmbustAPI.post('/cart', {
            product_id: activeModalProduct.id,
            variant_id: variant ? variant.id : null,
            quantity: qty,
          });
          syncCartBadge(cartData.total_items || 0, true);
          refreshModalCartIndicator();
          AmbustApp.showToast('Produk ditambahkan ke Keranjang!', 'success');
          if (goToCheckout) {
            closeProductModal();
            switchTab('cart');
          }
        } catch (err) {
          AmbustApp.showToast(err.message, 'error');
          return false;
        }
      },
      {}
    );
    updateModalVariantState();
  }

  async function loadOrders() {
    try {
      const data = await AmbustAPI.get('/orders');
      const snapshot = JSON.stringify(data.orders);
      if (snapshot === previousOrders) return;
      previousOrders = snapshot;
      const container = document.getElementById('buyer-orders-list');
      if (!data.orders || data.orders.length === 0) {
        container.innerHTML = '<div class="empty-state"><p>Belum ada riwayat pesanan.</p></div>';
        return;
      }

      container.innerHTML = data.orders
        .map((entry) => {
          const o = entry.order;
          const itemsHtml = (entry.items || [])
            .map((it) => `<li>${AmbustApp.escapeHtml(it.product_name)}${it.variant_label ? ' (' + AmbustApp.escapeHtml(it.variant_label) + ')' : ''} × ${it.quantity} · ${AmbustApp.formatRupiah(it.unit_price * it.quantity)}</li>`)
            .join('');

          const s1 = true;
          const s2 = o.payment_status === 'paid';
          const s3 = o.order_status === 'dikirim' || o.order_status === 'selesai';
          const s4 = o.order_status === 'selesai';

          const canConfirm = o.payment_status === 'paid' && o.order_status === 'dikirim' && o.escrow_status === 'held';

          return `
            <div class="card-panel">
              <div class="section-head-row">
                <div>
                  <strong translate="no">${AmbustApp.escapeHtml(o.order_code)}</strong>
                  <span class="muted-text">• ${AmbustApp.escapeHtml(entry.shop_name)} · ${AmbustApp.escapeHtml(AmbustApp.formatDateTime(o.created_at))}</span>
                </div>
                <span class="status-badge ${o.payment_status === 'paid' ? 'ok' : 'warn'}">
                  ${AmbustApp.escapeHtml(({paid:'Lunas',pending:'Menunggu pembayaran',timeout:'Pembayaran kedaluwarsa',failed:'Gagal bayar',refunded:'Dana dikembalikan'})[o.payment_status] || o.payment_status)} · ${AmbustApp.escapeHtml(o.order_status.replaceAll('_',' '))}
                </span>
              </div>
              <div class="muted-text">Kurir: ${AmbustApp.escapeHtml(o.courier)} • Resi: <strong translate="no">${AmbustApp.escapeHtml(o.tracking_number || 'Menunggu konfirmasi penjual')}</strong></div>
              <div class="track-timeline">
                <span class="track-step ${s1 ? 'done' : ''}">1. Pesanan Dibuat</span>
                <span class="track-step ${s2 ? 'done' : ''}">2. Pembayaran Terverifikasi</span>
                <span class="track-step ${s3 ? 'done' : ''}">3. Dalam Pengiriman</span>
                <span class="track-step ${s4 ? 'done' : ''}">4. Selesai</span>
              </div>
              <ul>${itemsHtml}</ul>
              <div class="section-head-row">
                <div>
                  <strong>Total: ${AmbustApp.formatRupiah(o.total_amount)} (${AmbustApp.escapeHtml(o.payment_method)})</strong>
                  ${o.discount_amount > 0 ? `<div class="muted-text">Hemat ${AmbustApp.formatRupiah(o.discount_amount)} (${AmbustApp.escapeHtml(o.voucher_code || 'Voucher')})</div>` : ''}
                </div>
                <div class="btn-row">
                  ${canConfirm ? `<select aria-label="Beri nilai pesanan"><option value="5">5 bintang</option><option value="4">4 bintang</option><option value="3">3 bintang</option><option value="2">2 bintang</option><option value="1">1 bintang</option></select><button type="button" class="btn-navy confirm-order-btn" data-id="${o.id}">Konfirmasi Terima &amp; Beri Ulasan</button>` : ''}
                </div>
              </div>
              ${o.buyer_review ? `<div class="muted-text mt-xs">Ulasan Anda (★ ${o.buyer_rating}): "${AmbustApp.escapeHtml(o.buyer_review)}"</div>` : ''}
            </div>
          `;
        })
        .join('');

      container.querySelectorAll('.confirm-order-btn').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const review = await AmbustApp.openDialog({
            title: 'Konfirmasi Terima Pesanan',
            message: 'Dana escrow akan diteruskan ke Penjual setelah konfirmasi ini.',
            inputLabel: 'Ulasan Anda untuk produk ini',
            inputDefault: '',
            confirmLabel: 'Konfirmasi & Kirim Ulasan',
            cancelLabel: 'Batal',
          });
          if (review === null) return;
          await AmbustApp.withSubmitBusy(
            btn,
            'Mengonfirmasi…',
            async () => {
              try {
                const res = await AmbustAPI.post(`/orders/${btn.getAttribute('data-id')}/confirm`, {
                  rating: Number(btn.closest('.btn-row').querySelector('select').value),
                  review: String(review).trim() || 'Pesanan diterima dengan baik.',
                });
                AmbustApp.showToast(res.message, 'success');
                loadOrders();
              } catch (err) {
                AmbustApp.showToast(err.message, 'error');
                return false;
              }
            },
            { successLabel: 'Dikonfirmasi' }
          );
        });
      });
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  async function loadHelpData() {
    try {
      const [ordData, retData] = await Promise.all([
        AmbustAPI.get('/orders'),
        AmbustAPI.get('/returns'),
      ]);

      const sel = document.getElementById('ret-order-id');
      const orders = ordData.orders || [];
      sel.innerHTML = orders.length
        ? orders
            .map((e) => `<option value="${e.order.id}">${AmbustApp.escapeHtml(e.order.order_code)} · ${AmbustApp.escapeHtml(e.shop_name)} (${AmbustApp.formatRupiah(e.order.total_amount)})</option>`)
            .join('')
        : '<option value="">Belum ada pesanan</option>';

      const histEl = document.getElementById('buyer-returns-history');
      const returns = retData.returns || [];
      if (returns.length === 0) {
        histEl.innerHTML = '<p class="muted-text">Belum ada pengajuan retur.</p>';
      } else {
        histEl.innerHTML = returns
          .map((r) => `
            <div class="list-item-card">
              <div><strong>Status:</strong> <span class="status-badge warn">${AmbustApp.escapeHtml(r.status)}</span></div>
              <div class="muted-text mt-xs">${AmbustApp.escapeHtml(r.reason)}</div>
              <div class="muted-text">Waktu: ${AmbustApp.escapeHtml(AmbustApp.formatDateTime(r.created_at))}</div>
              ${r.admin_resolution ? `<div class="muted-text"><strong>Keputusan Admin:</strong> ${AmbustApp.escapeHtml(r.admin_resolution)}</div>` : ''}
            </div>
          `)
          .join('');
      }
    } catch (err) {
      AmbustApp.showToast(err.message, 'error');
    }
  }

  async function renderSearchDropdown() {
    const drop = document.getElementById('search-dropdown');
    try {
      const sugg = await AmbustAPI.get('/products/suggestions');
      if (document.activeElement !== document.getElementById('global-search-input')) return;
      const hist = getSearchHistory();
      const kws = sugg.keywords || [];
      if (hist.length === 0 && kws.length === 0) {
        drop.classList.add('hidden');
        return;
      }

      let html = '';
      if (hist.length > 0) {
        html += '<div class="search-drop-section">Riwayat Pencarian</div>';
        html += hist
          .map((h) => `<button type="button" class="search-drop-item" data-kw="${AmbustApp.escapeHtml(h)}">${ICON_CLOCK}<span>${AmbustApp.escapeHtml(h)}</span></button>`)
          .join('');
      }
      if (kws.length > 0) {
        html += '<div class="search-drop-section">Produk Populer</div>';
        html += kws
          .map((k) => `<button type="button" class="search-drop-item" data-kw="${AmbustApp.escapeHtml(k)}">${ICON_SEARCH}<span>${AmbustApp.escapeHtml(k)}</span></button>`)
          .join('');
      }

      drop.innerHTML = html;
      drop.classList.remove('hidden');
      drop.querySelectorAll('.search-drop-item').forEach((btn) => {
        btn.addEventListener('click', () => {
          const kw = btn.getAttribute('data-kw');
          document.getElementById('global-search-input').value = kw;
          currentQuery = kw;
          pushSearchHistory(kw);
          drop.classList.add('hidden');
          switchTab('home');
        });
      });
    } catch (_) {}
  }

  function bindEventsOnce() {
    if (initialized) return;
    initialized = true;

    document.getElementById('brand-home-link').addEventListener('click', (e) => {
      e.preventDefault();
      if (['seller', 'admin'].includes(AmbustApp.getUser()?.role)) return;
      resetAllFilters();
    });
    document.querySelectorAll('[data-buyer-tab]').forEach((btn) => {
      btn.addEventListener('click', () => switchTab(btn.getAttribute('data-buyer-tab')));
    });

    const accToggle = document.getElementById('account-menu-toggle');
    const accDrop = document.getElementById('account-dropdown');
    accToggle.addEventListener('click', () => {
      const open = accDrop.classList.toggle('hidden');
      accToggle.setAttribute('aria-expanded', String(!open));
    });

    const searchInput = document.getElementById('global-search-input');
    const searchDrop = document.getElementById('search-dropdown');
    searchInput.addEventListener('focus', renderSearchDropdown);
    searchInput.addEventListener('input', () => searchDrop.classList.add('hidden'));
    searchInput.addEventListener('keydown', e => { if (e.key === 'Escape') searchDrop.classList.add('hidden'); });
    document.addEventListener('click', (e) => {
      if (!e.target.closest('#header-search-wrap')) searchDrop.classList.add('hidden');
      if (!e.target.closest('.account-menu-wrap')) accDrop.classList.add('hidden');
    });

    document.getElementById('global-search-form').addEventListener('submit', (e) => {
      e.preventDefault();
      currentCategory = 'For You';
      currentQuery = searchInput.value.trim();
      pushSearchHistory(currentQuery);
      searchDrop.classList.add('hidden');
      switchTab('home');
    });

    document.querySelectorAll('.cat-tab').forEach((tab) => {
      tab.addEventListener('click', () => {
        document.querySelectorAll('.cat-tab').forEach((t) => t.classList.remove('active'));
        tab.classList.add('active');
        currentQuery = searchInput.value = '';
        currentCategory = tab.getAttribute('data-cat');
        loadProducts();
      });
    });

    const resetAllFilters = () => {
      currentQuery = '';
      currentCategory = 'For You';
      searchInput.value = '';
      document.getElementById('filter-min-price').value = '';
      document.getElementById('filter-max-price').value = '';
      document.getElementById('filter-rating').value = '';
      document.getElementById('filter-city').value = '';
      document.getElementById('filter-sort').value = 'popular';
      document.querySelectorAll('.cat-tab').forEach((t) => {
        t.classList.toggle('active', t.getAttribute('data-cat') === 'For You');
      });
      switchTab('home');
    };
    const controls = document.getElementById('filters');
    const toggle = document.getElementById('filter-toggle');
    toggle.onclick = () => toggle.setAttribute('aria-expanded', String(!controls.classList.toggle('hidden')));
    controls.onsubmit = event => {
      event.preventDefault();
      const min = Number(document.getElementById('filter-min-price').value);
      const max = Number(document.getElementById('filter-max-price').value);
      if (max && min > max) return AmbustApp.showToast('Harga minimum melebihi harga maksimum.', 'error');
      loadProducts();
      toggle.click();
    };
    document.getElementById('filter-sort').onchange = loadProducts;
    document.getElementById('hero-cta').onclick ??= () => document.querySelector('[data-cat="Elektronik"]').click();
    document.getElementById('pm-qty-input').required = true;
    document.getElementById('reset-filter-btn').addEventListener('click', resetAllFilters);
    document.getElementById('empty-reset-btn').addEventListener('click', resetAllFilters);

    document.getElementById('pm-close-btn').addEventListener('click', closeProductModal);
    document.getElementById('product-modal-backdrop').addEventListener('keydown', (event) => {
      if (event.key !== 'Tab') return;
      const controls = [...event.currentTarget.querySelectorAll(
        'button:enabled, a[href], input:enabled, select:enabled, textarea:enabled, [tabindex="0"]'
      )].filter(el => el.tabIndex >= 0 && el.getClientRects().length);
      const first = controls[0], last = controls[controls.length - 1];
      if (first && document.activeElement === (event.shiftKey ? first : last)) {
        event.preventDefault();
        (event.shiftKey ? last : first).focus();
      }
    });
    document.getElementById('product-modal-backdrop').addEventListener('click', (e) => {
      if (e.target.id === 'product-modal-backdrop') closeProductModal();
    });
    document.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape' || document.querySelector('dialog[open]')) return;
      closeProductModal();
      document.getElementById('shop-modal-backdrop').classList.add('hidden');
    });

    document.getElementById('pm-tooltip-toggle').addEventListener('click', (e) => {
      const box = document.getElementById('pm-tooltip-box');
      const hidden = box.classList.toggle('hidden');
      e.currentTarget.setAttribute('aria-expanded', String(!hidden));
    });

    document.getElementById('pm-qty-minus').addEventListener('click', async () => {
      const inp = document.getElementById('pm-qty-input');
      const val = Number(inp.value || 1);
      if (val <= 1) {
        const cartId = document.getElementById('pm-remove-cart-btn').getAttribute('data-cart-id');
        if (cartId) {
          const ok = await AmbustApp.openDialog({
            title: 'Hapus Produk dari Keranjang',
            message: 'Kuantitas mencapai 1. Hapus item ini dari keranjang Anda?',
            confirmLabel: 'Hapus Item',
            cancelLabel: 'Batal',
          });
          if (ok) document.getElementById('pm-remove-cart-btn').click();
        }
        return;
      }
      inp.value = String(val - 1);
      AmbustApp.triggerPop(inp);
    });

    document.getElementById('pm-qty-plus').addEventListener('click', (e) => {
      const inp = document.getElementById('pm-qty-input');
      const max = Number(inp.max || 99);
      const val = Number(inp.value || 1);
      if (val < max) {
        inp.value = String(val + 1);
        AmbustApp.triggerPop(inp);
      } else {
        AmbustApp.triggerShake(e.currentTarget);
        AmbustApp.showToast(`Maksimal pembelian sesuai stok (${max}).`, 'error');
      }
    });

    document.getElementById('pm-remove-cart-btn').addEventListener('click', async (e) => {
      const btn = e.currentTarget;
      const cid = btn.getAttribute('data-cart-id');
      if (!cid) return;
      await AmbustApp.withSubmitBusy(btn, 'Menghapus…', async () => {
        try {
          cartData = await AmbustAPI.del(`/cart/${cid}`);
          syncCartBadge(cartData.total_items || 0, true);
          updateModalVariantState();
          AmbustApp.showToast('Produk dihapus dari keranjang.', 'info');
        } catch (err) {
          AmbustApp.showToast(err.message, 'error');
          return false;
        }
      });
    });

    document.getElementById('pm-add-cart-btn').addEventListener('click', (e) => addCurrentModalToCart(false, e.currentTarget));
    document.getElementById('pm-buy-now-btn').addEventListener('click', (e) => addCurrentModalToCart(true, e.currentTarget));
    document.getElementById('pm-wishlist-btn').addEventListener('click', (e) => {
      if (activeModalProduct) toggleProductWishlist(activeModalProduct.id, e.currentTarget);
    });
    document.getElementById('pm-shop-badge').addEventListener('click', () => {
      if (activeModalProduct) {
        closeProductModal();
        openShopModal(activeModalProduct.shop_id);
      }
    });
    document.getElementById('sm-close-btn').addEventListener('click', () => {
      document.getElementById('shop-modal-backdrop').classList.add('hidden');
    });
    document.getElementById('shop-modal-backdrop').addEventListener('click', (e) => {
      if (e.target.id === 'shop-modal-backdrop') e.currentTarget.classList.add('hidden');
    });

    document.getElementById('co-saved-address').addEventListener('change', (e) => {
      const a = savedAddresses.find((x) => x.id === e.target.value);
      if (a) {
        document.getElementById('co-address').value = `${a.recipient_name} (${a.phone}) — ${a.full_address}`;
      }
    });

    document.getElementById('address-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const btn = document.getElementById('addr-submit-btn');
      await AmbustApp.withSubmitBusy(
        btn,
        'Menyimpan…',
        async () => {
          try {
            const res = await AmbustAPI.post('/addresses', {
              label: document.getElementById('addr-label').value.trim(),
              recipient_name: document.getElementById('addr-recipient').value.trim(),
              phone: document.getElementById('addr-phone').value.trim(),
              full_address: document.getElementById('addr-full').value.trim(),
              is_default: document.getElementById('addr-default').checked,
            });
            AmbustApp.showToast(res.message, 'success');
            document.getElementById('address-form').reset();
            loadAddresses();
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        },
        { successLabel: 'Tersimpan' }
      );
    });

    document.getElementById('co-apply-voucher-btn').addEventListener('click', async (e) => {
      const btn = e.currentTarget;
      const code = document.getElementById('co-voucher-code').value.trim().toUpperCase();
      const fb = document.getElementById('co-voucher-feedback');
      if (!code) {
        appliedVoucher = null;
        fb.classList.add('hidden');
        updateCheckoutTotals();
        return;
      }
      await AmbustApp.withSubmitBusy(btn, 'Cek…', async () => {
        try {
          const res = await AmbustAPI.post('/vouchers/validate', {
            code,
            subtotal: Number(cartData.subtotal || 0),
          });
          appliedVoucher = { code: res.code, discount_amount: res.discount_amount, key: cartKey() };
          fb.textContent = `${res.message} Potongan ${AmbustApp.formatRupiah(res.discount_amount)}.`;
          fb.classList.remove('hidden', 'field-error');
          fb.classList.add('muted-text');
          AmbustApp.showToast(res.message, 'success');
          updateCheckoutTotals();
        } catch (err) {
          appliedVoucher = null;
          fb.textContent = err.message;
          fb.classList.remove('hidden', 'muted-text');
          fb.classList.add('field-error');
          AmbustApp.showToast(err.message, 'error');
          updateCheckoutTotals();
          return false;
        }
      });
    });

    document.getElementById('co-voucher-code').addEventListener('input', clearVoucher);
    document.getElementById('co-courier').addEventListener('change', updateCheckoutTotals);
    document.getElementById('checkout-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const btn = document.getElementById('checkout-submit-btn');
      if (!cartData.items || cartData.items.length === 0) {
        AmbustApp.triggerShake(btn);
        AmbustApp.showToast('Keranjang masih kosong.', 'error');
        return;
      }
      if (!appliedVoucher && document.getElementById('co-voucher-code').value.trim()) {
        document.getElementById('checkout-form').dispatchEvent(new Event('voucher-missing'));
        AmbustApp.showToast('Tekan Pakai untuk memeriksa diskon atau hapus kode voucher.', 'error');
        document.getElementById('co-apply-voucher-btn').focus();
        return;
      }
      const parts = document.getElementById('co-courier').value.split('|');
      await AmbustApp.withSubmitBusy(
        btn,
        'Memproses Checkout…',
        async () => {
          try {
            const voucherCode = appliedVoucher
              ? appliedVoucher.code
              : document.getElementById('co-voucher-code').value.trim().toUpperCase() || null;
            const res = await AmbustAPI.post('/checkout', {
              shipping_address: document.getElementById('co-address').value.trim(),
              courier: parts[0],
              shipping_cost: Number(parts[1] || 15000),
              payment_method: document.getElementById('co-payment').value,
              voucher_code: voucherCode,
            });
            appliedVoucher = null;
            document.getElementById('co-voucher-code').value = '';
            document.getElementById('co-voucher-feedback').classList.add('hidden');
            AmbustApp.showToast(res.message, 'success');
            await loadCart();
            switchTab('orders');
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        },
        { successLabel: 'Checkout Berhasil' }
      );
    });

    // Real Image Upload for Return Evidence
    document.getElementById('ret-evidence-file').addEventListener('change', async (e) => {
      const f = e.target.files?.[0];
      if (!f) return;
      const statusEl = document.getElementById('ret-upload-status');
      const previewEl = document.getElementById('ret-evidence-preview');
      statusEl.textContent = 'Mengunggah foto bukti…';
      try {
        const uploaded = await AmbustAPI.uploadFile(f);
        document.getElementById('ret-evidence').value = uploaded.url;
        statusEl.textContent = `Foto bukti terunggah (${Math.round(uploaded.size / 1024)} KB).`;
        previewEl.src = uploaded.url;
        previewEl.classList.remove('hidden');
      } catch (err) {
        statusEl.textContent = err.message;
        AmbustApp.showToast(err.message, 'error');
      }
    });

    document.getElementById('return-form').addEventListener('submit', async (e) => {
      e.preventDefault();
      const btn = document.getElementById('return-submit-btn');
      await AmbustApp.withSubmitBusy(
        btn,
        'Mengirim Retur…',
        async () => {
          try {
            const res = await AmbustAPI.post('/returns', {
              order_id: document.getElementById('ret-order-id').value,
              reason: document.getElementById('ret-reason').value.trim(),
              evidence_url: document.getElementById('ret-evidence').value.trim(),
            });
            AmbustApp.showToast(res.message, 'success');
            document.getElementById('return-form').reset();
            document.getElementById('ret-evidence').value = '';
            document.getElementById('ret-upload-status').textContent = 'Belum ada foto bukti diunggah.';
            document.getElementById('ret-evidence-preview').classList.add('hidden');
            loadHelpData();
          } catch (err) {
            AmbustApp.showToast(err.message, 'error');
            return false;
          }
        },
        { successLabel: 'Terkirim' }
      );
    });
  }

  function init(isBuyer = false) {
    isAuthenticatedBuyer = Boolean(isBuyer);
    appliedVoucher = null;
    bindEventsOnce();
    restoreUrlParams();
    loadCart();
    loadWishlist();
    switchTab('home');
  }

  return { init, switchTab };
})();
