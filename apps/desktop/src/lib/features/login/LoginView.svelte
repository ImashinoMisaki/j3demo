<script lang="ts">
  import { Button, PasswordInput, TextInput } from 'carbon-components-svelte';

  import { invokeCommand } from '$lib/tauri/invoke';
  import { appState } from '$lib/stores/app-state.svelte.ts';
  import { sessionStore } from '$lib/stores/session.svelte.ts';

  let username = $state('');
  let email = $state('');
  let identifier = $state('');
  let password = $state('');
  let isSubmitting = $state(false);

  async function submitAuth(): Promise<void> {
    if (isSubmitting) {
      return;
    }

    isSubmitting = true;
    try {
      const session = appState.authMode === 'login'
        ? await invokeCommand('login_user', {
            backendUrl: sessionStore.backendUrl,
            identifier: identifier.trim(),
            password,
          })
        : await invokeCommand('register_user', {
            backendUrl: sessionStore.backendUrl,
            username: username.trim(),
            email: email.trim(),
            password,
          });

      sessionStore.set(session);
      appState.notify({
        title: appState.authMode === 'login' ? '登录成功' : '注册成功',
        message: `欢迎回来，${session.user.username}`,
        tone: 'success',
      });
    } catch (error) {
      const message = error instanceof Error ? error.message : '认证失败，请稍后重试。';
      appState.notify({
        title: appState.authMode === 'login' ? '登录失败' : '注册失败',
        message,
        tone: 'error',
      });
    } finally {
      isSubmitting = false;
    }
  }
</script>

<section class="page-shell">
  <header class="page-header">
    <h1>{appState.authMode === 'login' ? '登录' : '注册'}</h1>
    <p>当前 backend: {sessionStore.backendUrl}</p>
  </header>

  <section class="surface-section login-auth-card">
    <div class="auth-switcher">
      <button class:auth-switcher__button--active={appState.authMode === 'login'} class="auth-switcher__button" type="button" onclick={() => appState.setAuthMode('login')}>
        登录
      </button>
      <button class:auth-switcher__button--active={appState.authMode === 'register'} class="auth-switcher__button" type="button" onclick={() => appState.setAuthMode('register')}>
        注册
      </button>
    </div>

    <div class="settings-form-grid">
      {#if appState.authMode === 'register'}
        <TextInput bind:value={username} labelText="用户名" placeholder="your-name" disabled={isSubmitting} />
        <TextInput bind:value={email} labelText="邮箱" placeholder="you@example.com" disabled={isSubmitting} />
      {:else}
        <TextInput bind:value={identifier} labelText="用户名或邮箱" placeholder="your-name / you@example.com" disabled={isSubmitting} />
      {/if}

      <PasswordInput bind:value={password} labelText="密码" placeholder="••••••••" disabled={isSubmitting} />
    </div>

    <div class="settings-actions settings-actions--auth">
      <Button onclick={() => void submitAuth()} disabled={isSubmitting}>
        {isSubmitting ? '提交中...' : appState.authMode === 'login' ? '登录' : '注册'}
      </Button>
    </div>
  </section>
</section>
