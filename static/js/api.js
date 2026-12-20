// Cookie-based Fetch API Client with Automatic CSRF Token & Multipart Upload
const AmbustAPI = (() => {
  let activeRequests = 0;
  let cachedCsrf = '';

  function setLoader(visible) {
    const el = document.getElementById('global-loader');
    if (!el) return;
    el.classList.toggle('hidden', !visible);
  }

  function readCookie(name) {
    const prefix = name + '=';
    const parts = document.cookie ? document.cookie.split(';') : [];
    for (const part of parts) {
      const trimmed = part.trim();
      if (trimmed.startsWith(prefix)) {
        return decodeURIComponent(trimmed.slice(prefix.length));
      }
    }
    return '';
  }

  async function ensureCsrfToken() {
    const fromCookie = readCookie('ambust_csrf');
    if (fromCookie) {
      cachedCsrf = fromCookie;
      return cachedCsrf;
    }
    const resp = await fetch('/api/auth/csrf', {
      method: 'GET',
      credentials: 'same-origin',
    });
    const data = await resp.json().catch(() => ({}));
    cachedCsrf = readCookie('ambust_csrf') || data.csrf_token || '';
    return cachedCsrf;
  }

  function setCsrfToken(token) {
    if (token) cachedCsrf = token;
  }

  function clearCsrf() {
    cachedCsrf = '';
  }

  async function request(path, options = {}) {
    activeRequests += 1;
    setLoader(true);
    try {
      const method = (options.method || 'GET').toUpperCase();
      const headers = Object.assign({}, options.headers || {});
      const isMutation = method !== 'GET' && method !== 'HEAD';

      if (isMutation) {
        const csrf = await ensureCsrfToken();
        if (csrf) headers['X-CSRF-Token'] = csrf;
      }

      let body = options.body;
      if (body !== undefined && !(body instanceof FormData)) {
        headers['Content-Type'] = 'application/json';
        body = JSON.stringify(body);
      }

      const resp = await fetch(`/api${path}`, {
        method,
        headers,
        credentials: 'same-origin',
        body,
      });

      const data = await resp.json().catch(() => ({}));
      if (data && data.csrf_token) {
        cachedCsrf = data.csrf_token;
      }
      if (!resp.ok) {
        const err = new Error(data.error || `Permintaan gagal (${resp.status})`);
        err.status = resp.status;
        err.data = data;
        throw err;
      }
      return data;
    } finally {
      activeRequests = Math.max(0, activeRequests - 1);
      if (activeRequests === 0) setLoader(false);
    }
  }

  return {
    setCsrfToken,
    clearCsrf,
    get: (path) => request(path, { method: 'GET' }),
    post: (path, body) => request(path, { method: 'POST', body }),
    put: (path, body) => request(path, { method: 'PUT', body }),
    patch: (path, body) => request(path, { method: 'PATCH', body }),
    del: (path) => request(path, { method: 'DELETE' }),
    uploadFile: (file) => {
      const fd = new FormData();
      fd.append('file', file);
      return request('/uploads', { method: 'POST', body: fd });
    },
  };
})();
