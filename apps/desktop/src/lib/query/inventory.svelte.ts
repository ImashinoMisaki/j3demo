import { createQuery } from '@tanstack/svelte-query';

import { fetchInventory } from '$lib/api/backend';
import { sessionStore } from '$lib/stores/session.svelte.ts';

export function createInventoryQuery() {
  return createQuery(() => ({
    queryKey: ['inventory', sessionStore.value?.user.id ?? 'guest'],
    enabled: Boolean(sessionStore.value),
    queryFn: async () => {
      const session = sessionStore.value;
      if (!session) {
        throw new Error('未登录，无法获取远端资源。');
      }

      return fetchInventory(session.backend_url, session.token_type, session.token);
    },
  }));
}
