import type { Session } from '$lib/types/domain';

const SESSION_STORAGE_KEY = 'jvmsense3.desktop.session';
const DEFAULT_BACKEND_URL = 'https://api.huzuni.dev';

function normalizeSession(session: Session): Session {
  return {
    backend_url: String(session.backend_url || DEFAULT_BACKEND_URL),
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

  constructor() {
    this.value = loadStoredSession();
  }

  set(session: Session | null): void {
    this.value = session ? normalizeSession(session) : null;
    if (typeof localStorage === 'undefined') {
      return;
    }

    if (this.value) {
      localStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(this.value));
    } else {
      localStorage.removeItem(SESSION_STORAGE_KEY);
    }
  }

  clear(): void {
    this.set(null);
  }
}

export const sessionStore = new SessionStore();
export const DEFAULT_BACKEND = DEFAULT_BACKEND_URL;
