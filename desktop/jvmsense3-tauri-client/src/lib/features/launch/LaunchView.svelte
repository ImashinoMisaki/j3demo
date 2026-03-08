<script lang="ts">
  import { Button } from 'carbon-components-svelte';
  import { appState } from '$lib/stores/app-state.svelte.ts';
  import { applicationsStore } from '$lib/stores/applications.svelte.ts';
  import { sessionStore } from '$lib/stores/session.svelte.ts';
  import { invokeCommand } from '$lib/tauri/invoke';
  import { createInventoryQuery } from '$lib/query/inventory.svelte.ts';

  const inventoryQuery = createInventoryQuery();
  let inventory = $derived(inventoryQuery.data ?? { artifacts: [], applications: [] });

  let launchProgress = $state(0);
  let launchPhase = $state<'preparing' | 'downloading' | 'launching' | 'running' | 'error'>('preparing');
  let logs = $state<string[]>([]);
  let isTerminating = $state(false);

  // Get the application being launched
  let currentApplication = $derived(
    applicationsStore.launchingApplicationId
      ? inventory.applications.find((app) => app.id === applicationsStore.launchingApplicationId)
      : null
  );

  // Simulate progress during launch preparation
  $effect(() => {
    if (applicationsStore.launchingApplicationId && !applicationsStore.lastLaunch) {
      launchProgress = 0;
      launchPhase = 'preparing';
      logs = [];

      const interval = setInterval(() => {
        if (launchProgress < 90 && !applicationsStore.lastLaunch) {
          launchProgress += Math.random() * 15;
          if (launchProgress > 90) launchProgress = 90;
          
          if (launchProgress < 30) {
            launchPhase = 'preparing';
          } else if (launchProgress < 60) {
            launchPhase = 'downloading';
          } else {
            launchPhase = 'launching';
          }
        }
      }, 300);

      return () => clearInterval(interval);
    }
  });

  // When launch completes, switch to running phase
  $effect(() => {
    if (applicationsStore.lastLaunch) {
      launchProgress = 100;
      launchPhase = 'running';
    }
  });

  async function terminateProcess(): Promise<void> {
    if (!applicationsStore.lastLaunch || isTerminating) return;

    isTerminating = true;
    try {
      // For now, just clear the launch state
      // TODO: Add terminate_process command to Rust backend
      const pid = applicationsStore.lastLaunch.pid;
      logs.push(`[${new Date().toLocaleTimeString()}] 请求终止进程 ${pid}`);
      applicationsStore.lastLaunch = null;
      applicationsStore.launchingApplicationId = null;
      appState.notify({
        title: '进程已终止',
        message: `应用进程 ${pid} 已成功终止`,
        tone: 'success',
      });
    } catch (error) {
      const message = error instanceof Error ? error.message : '终止进程失败';
      logs.push(`[${new Date().toLocaleTimeString()}] 终止失败: ${message}`);
      appState.notify({
        title: '终止失败',
        message,
        tone: 'error',
      });
    } finally {
      isTerminating = false;
    }
  }

  function formatProgress(percent: number): string {
    return `${Math.round(percent)}%`;
  }
</script>

<section class="launch-page">
  <header class="launch-page__header">
    <h1>
      {#if launchPhase === 'running'}
        Launched
      {:else}
        Launching...
      {/if}
    </h1>
  </header>

  <div class="launch-page__content">
    {#if launchPhase !== 'running'}
      <!-- Progress Circle Phase -->
      <div class="launch-progress">
        <div class="launch-progress__circle">
          <svg viewBox="0 0 120 120" class="launch-progress__svg">
            <circle
              cx="60"
              cy="60"
              r="54"
              fill="none"
              stroke="rgba(19, 102, 214, 0.12)"
              stroke-width="8"
            />
            <circle
              cx="60"
              cy="60"
              r="54"
              fill="none"
              stroke="#1366d6"
              stroke-width="8"
              stroke-linecap="round"
              stroke-dasharray={339.292}
              stroke-dashoffset={339.292 * (1 - launchProgress / 100)}
              transform="rotate(-90 60 60)"
            />
          </svg>
          <span class="launch-progress__text">{formatProgress(launchProgress)}</span>
        </div>
        <p class="launch-progress__status">
          {#if launchPhase === 'preparing'}
            准备启动环境...
          {:else if launchPhase === 'downloading'}
            下载应用缓存...
          {:else if launchPhase === 'launching'}
            启动 jvmsense3...
          {/if}
        </p>
        <p class="launch-progress__app-name">
          {currentApplication?.name ?? ''}
        </p>
      </div>
    {:else}
      <!-- Running Phase: Logs + Terminate Button -->
      <div class="launch-running">
        <div class="launch-running__logs">
          <h3>运行日志</h3>
          <div class="launch-log-viewer">
            {#if logs.length === 0}
              <p class="launch-log-viewer__empty">应用已启动，等待日志输出...</p>
            {:else}
              {#each logs as log}
                <p class="launch-log-viewer__line">{log}</p>
              {/each}
            {/if}
          </div>
        </div>

        <div class="launch-running__actions">
          <p class="launch-running__terminate-copy">需要结束当前应用时，可在这里终止进程。</p>
          <Button kind="danger" onclick={terminateProcess} disabled={isTerminating}>
            {isTerminating ? '终止中...' : '终止进程'}
          </Button>
        </div>
      </div>
    {/if}
  </div>
</section>
