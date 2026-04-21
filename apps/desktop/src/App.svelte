<script lang="ts">
  import { QueryClientProvider } from '@tanstack/svelte-query';
  import type { QueryClient } from '@tanstack/svelte-query';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { onMount } from 'svelte';
  import { Maximize2, Minimize2, Square, X } from 'lucide-svelte';

  import TopTabNavigation from '$lib/components/TopTabNavigation.svelte';
  import StatusNotice from '$lib/components/StatusNotice.svelte';
  import ApplicationsView from '$lib/features/applications/ApplicationsView.svelte';
  import { setApplicationsWorkflow } from '$lib/features/applications/workflow.svelte.ts';
  import HomeView from '$lib/features/home/HomeView.svelte';
  import LaunchView from '$lib/features/launch/LaunchView.svelte';
  import LoginView from '$lib/features/login/LoginView.svelte';
  import SettingsView from '$lib/features/settings/SettingsView.svelte';
  import { appState } from '$lib/stores/app-state.svelte.ts';
  import { sessionStore } from '$lib/stores/session.svelte.ts';
  import { initializeDeepLinkHandling } from '$lib/tauri/deep-link';

  let { queryClient }: { queryClient: QueryClient } = $props();

  const workflow = setApplicationsWorkflow();
  const appWindow = getCurrentWindow();

  let isMaximized = $state(false);
  let isFocused = $state(true);

  async function syncWindowState(): Promise<void> {
    isMaximized = await appWindow.isMaximized();
    isFocused = await appWindow.isFocused();
  }

  async function toggleMaximize(): Promise<void> {
    await appWindow.toggleMaximize();
    await syncWindowState();
  }

  async function minimizeWindow(): Promise<void> {
    await appWindow.minimize();
  }

  async function closeWindow(): Promise<void> {
    await appWindow.close();
  }

  $effect(() => {
    if (!sessionStore.value && (appState.activeTab === 'applications' || appState.activeTab === 'settings')) {
      appState.setActiveTab('home');
      return;
    }

    if (sessionStore.value && appState.activeTab === 'login') {
      appState.setActiveTab('applications');
    }
  });

  onMount(() => {
    void syncWindowState();
    void workflow.initialize();

    let unlistenResize: (() => void) | undefined;
    let unlistenMove: (() => void) | undefined;
    let unlistenFocus: (() => void) | undefined;
    let unlistenDeepLink: (() => void) | undefined;

    void initializeDeepLinkHandling()
      .then((unlisten) => {
        unlistenDeepLink = unlisten;
      })
      .catch((error) => {
        console.error('failed to initialize deep link handling', error);
      });

    void appWindow.onResized(async () => {
      await syncWindowState();
    }).then((unlisten) => {
      unlistenResize = unlisten;
    });

    void appWindow.onMoved(async () => {
      await syncWindowState();
    }).then((unlisten) => {
      unlistenMove = unlisten;
    });

    void appWindow.onFocusChanged(async ({ payload }) => {
      isFocused = payload;
      if (payload) {
        await syncWindowState();
      }
    }).then((unlisten) => {
      unlistenFocus = unlisten;
    });

    return () => {
      workflow.dispose();
      unlistenResize?.();
      unlistenMove?.();
      unlistenFocus?.();
      unlistenDeepLink?.();
    };
  });
</script>

<QueryClientProvider client={queryClient}>
  <div class="app-frame">
    <div
      class:titlebar--inactive={!isFocused}
      class:titlebar--maximized={isMaximized}
      class="titlebar"
    >
      <div class="titlebar__brand" data-tauri-drag-region>
        <h1 class="titlebar__wordmark">EpsteinAntiLeak</h1>
      </div>

      <div class="titlebar__center" data-tauri-drag-region>
        <TopTabNavigation />
      </div>

      <div class="titlebar__controls">
        <button aria-label="最小化" class="window-control window-control--minimize" type="button" onclick={() => void minimizeWindow()}>
          <Minimize2 size={16} />
        </button>
        <button aria-label={isMaximized ? '还原' : '最大化'} class="window-control window-control--maximize" type="button" onclick={() => void toggleMaximize()}>
          {#if isMaximized}
            <Square size={15} />
          {:else}
            <Maximize2 size={15} />
          {/if}
        </button>
        <button aria-label="关闭" class="window-control window-control--danger" type="button" onclick={() => void closeWindow()}>
          <X size={16} />
        </button>
      </div>
    </div>

    {#if appState.notification}
      <div class="notification-strip">
        <StatusNotice
          title={appState.notification.title}
          message={appState.notification.message}
          tone={appState.notification.tone}
        />
      </div>
    {/if}

    <main class="app-content">
      <div class="content-shell">
        {#if appState.activeTab === 'news'}
          <HomeView />
        {:else if appState.activeTab === 'home'}
          <HomeView />
        {:else if appState.activeTab === 'login'}
          <LoginView />
        {:else if appState.activeTab === 'applications'}
          <ApplicationsView />
        {:else if appState.activeTab === 'launch'}
          <LaunchView />
        {:else}
          <SettingsView />
        {/if}
      </div>
    </main>

  </div>
</QueryClientProvider>
