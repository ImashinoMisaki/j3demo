import { getCurrent, onOpenUrl } from '@tauri-apps/plugin-deep-link';

import { appState } from '$lib/stores/app-state.svelte.ts';
import { normalizeBackendUrl, sessionStore } from '$lib/stores/session.svelte.ts';

type DeepLinkSource = 'startup' | 'runtime';

interface LaunchContext {
  backendUrl: string;
  entry: string | null;
}

function parseLaunchContext(rawUrl: string): LaunchContext | null {
  try {
    const url = new URL(rawUrl);
    if (url.protocol !== 'jvmsense3:' || url.hostname !== 'launch') {
      return null;
    }

    const backendParam = url.searchParams.get('backend_url');
    if (!backendParam) {
      return null;
    }

    const backendUrl = normalizeBackendUrl(backendParam);
    if (!/^https?:\/\//i.test(backendUrl)) {
      return null;
    }

    return {
      backendUrl,
      entry: url.searchParams.get('entry'),
    };
  } catch {
    return null;
  }
}

function applyLaunchContext(context: LaunchContext, source: DeepLinkSource): void {
  const result = sessionStore.setBackendUrl(context.backendUrl);
  const sourceLabel = context.entry === 'web' ? 'Web' : '外部入口';

  appState.setAuthMode('login');
  appState.setActiveTab(sessionStore.value ? 'applications' : 'login');

  if (result.sessionCleared) {
    appState.notify({
      title: '已切换后端入口',
      message: `${sourceLabel} 在${source === 'startup' ? '启动时' : '运行中'}下发了新的 backend：${result.backendUrl}。原会话已清空，请重新登录。`,
      tone: 'neutral',
    });
    return;
  }

  if (result.changed) {
    appState.notify({
      title: '已接收启动参数',
      message: `${sourceLabel} 已把 backend 切换到 ${result.backendUrl}。`,
      tone: 'success',
    });
    return;
  }

  appState.notify({
    title: '已识别启动参数',
    message: `当前 backend 仍为 ${result.backendUrl}，无需再次切换。`,
    tone: 'neutral',
  });
}

function handleUrls(urls: string[] | null | undefined, source: DeepLinkSource): void {
  if (!urls?.length) {
    return;
  }

  const context = urls.map(parseLaunchContext).find((item): item is LaunchContext => item !== null);
  if (!context) {
    appState.notify({
      title: '忽略未知启动参数',
      message: '收到的 deeplink 不符合 jvmsense3://launch?backend_url=... 约定，已忽略。',
      tone: 'error',
    });
    return;
  }

  applyLaunchContext(context, source);
}

export async function initializeDeepLinkHandling(): Promise<() => void> {
  const startupUrls = await getCurrent();
  handleUrls(startupUrls, 'startup');

  return onOpenUrl((urls) => {
    handleUrls(urls, 'runtime');
  });
}
