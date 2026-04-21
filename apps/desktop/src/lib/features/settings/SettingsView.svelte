<script lang="ts">
  import { sessionStore } from '$lib/stores/session.svelte.ts';
</script>

<section class="page-shell">
  <header class="page-header">
    <h1>设置</h1>
  </header>

  {#if sessionStore.value}
    <section class="surface-section settings-profile-card">
      <div class="settings-profile-card__header">
        <p class="settings-profile-card__eyebrow">当前账户</p>
        <h2>{sessionStore.value.user.username}</h2>
      </div>

      <div class="settings-profile-card__grid">
        <div class="settings-profile-card__item">
          <span class="settings-profile-card__label">用户名</span>
          <strong>{sessionStore.value.user.username}</strong>
        </div>
        <div class="settings-profile-card__item">
          <span class="settings-profile-card__label">邮箱</span>
          <strong>{sessionStore.value.user.email}</strong>
        </div>
      </div>
    </section>
  {:else}
    <section class="surface-section settings-profile-card">
      <div class="settings-profile-card__header">
        <p class="settings-profile-card__eyebrow">当前账户</p>
        <h2>未登录</h2>
      </div>

      <div class="settings-profile-card__grid">
        <div class="settings-profile-card__item">
          <span class="settings-profile-card__label">用户名</span>
          <strong>—</strong>
        </div>
        <div class="settings-profile-card__item">
          <span class="settings-profile-card__label">邮箱</span>
          <strong>—</strong>
        </div>
      </div>
    </section>
  {/if}
</section>
