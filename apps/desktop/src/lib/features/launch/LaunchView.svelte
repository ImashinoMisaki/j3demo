<script lang="ts">
  import { Button } from 'carbon-components-svelte';
  import { applicationsStore } from '$lib/stores/applications.svelte.ts';
  import { createInventoryQuery } from '$lib/query/inventory.svelte.ts';

  const inventoryQuery = createInventoryQuery();
  let inventory = $derived(inventoryQuery.data ?? { artifacts: [], applications: [] });

  let launchProgress = $state(0);
  let launchPhase = $state<'preparing' | 'downloading' | 'launching' | 'running' | 'error'>('preparing');
  let logs = $state<string[]>([]);

  let currentApplication = $derived(
    applicationsStore.launchingApplicationId
      ? inventory.applications.find((app) => app.id === applicationsStore.launchingApplicationId)
      : null
  );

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

  $effect(() => {
    if (applicationsStore.lastLaunch) {
      launchProgress = 100;
      launchPhase = 'running';
    }
  });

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
              {#each logs as log, index (`${index}-${log}`)}
                <p class="launch-log-viewer__line">{log}</p>
              {/each}
            {/if}
          </div>
        </div>

        <div class="launch-running__actions">
          <p class="launch-running__terminate-copy">终止进程尚未接入 Rust 后端，当前版本不提供假终止操作。</p>
          <Button kind="danger" disabled>
            终止进程
          </Button>
        </div>
      </div>
    {/if}
  </div>
</section>
