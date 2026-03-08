import { listen } from '@tauri-apps/api/event';

import type { EventMap, EventName } from '$lib/types/events';

export async function listenEvent<K extends EventName>(
  event: K,
  handler: (payload: EventMap[K]) => void,
): Promise<() => void> {
  return listen<EventMap[K]>(event, ({ payload }) => {
    handler(payload);
  });
}
