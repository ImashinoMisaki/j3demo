import type { Session } from '$lib/types/domain';

const SESSION_STORAGE_KEY = 'jvmsense3.desktop.session';
const BACKEND_STORAGE_KEY = 'jvmsense3.desktop.backend-url';
const DEFAULT_BACKEND_URL = 'https://api.huzuni.dev';

export function normalizeBackendUrl(backendUrl: string | null | undefined): string {
  const trimmed = String(backendUrl ?? '').trim();
  if (!trimmed) {
    return DEFAULT_BACKEND_URL;
  }

  return trimmed.replace(/\/+$/, '');
}

function normalizeSession(session: Session): Session {
  return {
    backend_url: normalizeBackendUrl(session.backend_url),
    token: String(session.token),
    token_type: String(session.token_type || 'Bearer'),
    expires_at: Number(session.expires_at),
    user: {
      id: Number(session.user.id),
      username: String(session.user.username),
      email: String(session.user.email),
      created_at: Number(session.user.created_at),
    },
  };
}

function persistBackendUrl(backendUrl: string): void {
  if (typeof localStorage === 'undefined') {
    return;
  }

  localStorage.setItem(BACKEND_STORAGE_KEY, normalizeBackendUrl(backendUrl));
}

function loadStoredBackendUrl(): string {
  if (typeof localStorage === 'undefined') {
    return DEFAULT_BACKEND_URL;
  }

  return normalizeBackendUrl(localStorage.getItem(BACKEND_STORAGE_KEY));
}

function loadStoredSession(): Session | null {
  if (typeof localStorage === 'undefined') {
    return null;
  }

  const raw = localStorage.getItem(SESSION_STORAGE_KEY);
  if (!raw) {
    return null;
  }

  try {
    const parsed = normalizeSession(JSON.parse(raw) as Session);
    if (parsed.expires_at <= Math.floor(Date.now() / 1000)) {
      localStorage.removeItem(SESSION_STORAGE_KEY);
      return null;
    }
    return parsed;
  } catch {
    localStorage.removeItem(SESSION_STORAGE_KEY);
    return null;
  }
}

class SessionStore {
  value = $state<Session | null>(null);
  backendUrl = $state(DEFAULT_BACKEND_URL);

  constructor() {
    this.value = loadStoredSession();
    this.backendUrl = this.value?.backend_url ?? loadStoredBackendUrl();
    persistBackendUrl(this.backendUrl);
  }

  set(session: Session | null): void {
    this.value = session ? normalizeSession(session) : null;
    if (this.value) {
      this.backendUrl = this.value.backend_url;
    }

    if (typeof localStorage === 'undefined') {
      return;
    }

    if (this.value) {
      localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(this.value));
      persistBackendUrl(this.backendUrl);
    } else {
      localStorage.removeItem(SESSION_STORAGE_KEY);
    }
  }

  setBackendUrl(backendUrl: string): { changed: boolean; sessionCleared: boolean; backendUrl: string } {
    const normalized = normalizeBackendUrl(backendUrl);
    const changed = normalized !== this.backendUrl;
    const sessionCleared = Boolean(this.value && this.value.backend_url !== normalized);

    this.backendUrl = normalized;
    persistBackendUrl(normalized);

    if (sessionCleared) {
      this.value = null;
      if (typeof localStorage !== 'undefined') {
        localStorage.removeItem(SESSION_STORAGE_KEY);
      }
    }

    return {
      changed,
      sessionCleared,
      backendUrl: normalized,
    };
  }

  clear(): void {
    this.set(null);
  }
}

export const sessionStore = new SessionStore();
export const DEFAULT_BACKEND = DEFAULT_BACKEND_URL;
