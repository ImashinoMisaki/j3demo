<script lang="ts">
  import type { ActiveTab } from '$lib/types/domain';

  import { appState } from '$lib/stores/app-state.svelte.ts';
  import { sessionStore } from '$lib/stores/session.svelte.ts';

  const guestTabs: Array<{ id: ActiveTab; label: string }> = [
    { id: 'news', label: 'News' },
    { id: 'home', label: 'Home' },
    { id: 'login', label: 'Login' },
  ];

  const memberTabs: Array<{ id: ActiveTab; label: string }> = [
    { id: 'news', label: 'News' },
    { id: 'home', label: 'Home' },
    { id: 'applications', label: 'Apps' },
    { id: 'settings', label: 'Settings' },
  ];

  let tabs = $derived(sessionStore.value ? memberTabs : guestTabs);
</script>

<nav class="titlebar-tabs" aria-label="Primary">
  {#each tabs as tab (tab.id)}
    <button
      class:titlebar-tab--active={appState.activeTab === tab.id}
      class="titlebar-tab"
      type="button"
      onclick={() => appState.setActiveTab(tab.id)}
    >
      <span class="titlebar-tab__label">{tab.label}</span>
    </button>
  {/each}
</nav>
