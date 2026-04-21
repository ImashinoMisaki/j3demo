<script lang="ts">
  import {
    AppWindowMac,
    ArrowRight,
    Boxes,
    CheckCircle2,
    CloudCog,
    Copy,
    Download,
    Fingerprint,
    KeyRound,
    LogOut,
    Play,
    ShieldCheck,
  } from 'lucide-svelte';

  import {
    clearSession as dropSession,
    getDefaultBackendUrl,
    loadStoredBackendUrl,
    loadStoredSession,
    login,
    normalizeBackendUrl,
    persistSession,
    register,
    saveBackendUrl,
    type AuthMode,
    type Session,
  } from '$lib/auth';

  interface FeatureItem {
    title: string;
    kicker: string;
    summary: string;
    detail: string;
    icon: typeof ShieldCheck;
  }

  interface MetricItem {
    value: string;
    label: string;
    detail: string;
  }

  interface LaunchStep {
    title: string;
    detail: string;
  }

  type NoticeTone = 'error' | 'info' | 'success';

  const desktopDownloadUrl = import.meta.env.VITE_DESKTOP_DOWNLOAD_URL ?? '';

  const featureItems: FeatureItem[] = [
    {
      title: '运行时内存注入',
      kicker: 'Protection',
      summary: '把关键类和受保护资源留在运行时内存路径，压缩反编译暴露面。',
      detail: '围绕 class loader、secure classes 和 native runtime 组织保护链，减少静态落盘痕迹。',
      icon: ShieldCheck,
    },
    {
      title: '账号与设备绑定',
      kicker: 'Identity',
      summary: '把账户体系、访问控制和部署策略放在同一个入口里统一管理。',
      detail: '登录注册与桌面客户端的工作流保持一致，便于发行授权和运营。',
      icon: Fingerprint,
    },
    {
      title: '制品与应用清单',
      kicker: 'Inventory',
      summary: '把 Jar、Classpath、Native 运行时和应用配置组织成可追踪的资产面板。',
      detail: 'Web 端负责沟通和分发，Desktop 端负责真正的保护、打包与启动。',
      icon: Boxes,
    },
    {
      title: 'Serverless Backend',
      kicker: 'Operations',
      summary: '通过 D1、R2、KV 驱动的后端接收 report、维护清单并分发元数据。',
      detail: '轻量发布链路适合对接控制面，而核心保护逻辑继续保留在本地客户端。',
      icon: CloudCog,
    },
  ];

  const metricItems: MetricItem[] = [
    {
      value: 'Memory-first',
      label: '核心保护策略',
      detail: '把“展示站”和“保护核心”角色明确拆分。',
    },
    {
      value: 'HWID-ready',
      label: '账户体系方向',
      detail: '面向绑定、授权、追踪这类发行场景设计。',
    },
    {
      value: 'Web -> Desktop',
      label: '入口体验',
      detail: '在网页里完成沟通、认证和客户端唤起。',
    },
  ];

  const launchSteps: LaunchStep[] = [
    {
      title: '在 Web 端确认目标 backend',
      detail: '使用与你的桌面客户端一致的 backend 地址，确保认证链路与资产列表保持同源。',
    },
    {
      title: '通过自定义协议拉起 Desktop',
      detail: '网页会构造 `jvmsense3://` 启动地址，把 backend 入口交给桌面端。',
    },
    {
      title: '在 Desktop 内继续保护流程',
      detail: '登录、制品整理、应用配置和本地保护动作仍由桌面客户端完成。',
    },
  ];

  let backendUrl = $state(loadStoredBackendUrl());
  let session = $state<Session | null>(loadStoredSession());
  let authMode = $state<AuthMode>('login');
  let username = $state('');
  let email = $state('');
  let identifier = $state('');
  let password = $state('');
  let authNotice = $state<{ text: string; tone: NoticeTone } | null>(null);
  let launchNotice = $state<{ text: string; tone: NoticeTone } | null>(null);
  let isAuthSubmitting = $state(false);
  let isCopying = $state(false);

  const normalizedBackend = $derived(normalizeBackendUrl(backendUrl) || getDefaultBackendUrl());
  const launchUrl = $derived(
    `jvmsense3://launch?backend_url=${encodeURIComponent(normalizedBackend)}&entry=web`,
  );
  const authHeading = $derived(
    authMode === 'login' ? '登录到你的控制面' : '创建一个新的保护工作区',
  );
  const authSubcopy = $derived(
    authMode === 'login'
      ? '继续管理 Java 制品、应用配置和桌面端启动流程。'
      : '注册完成后，后端会直接返回会话，你可以立即在 Web 和 Desktop 之间切换入口。',
  );
  const sessionExpiresAt = $derived(
    session
      ? new Intl.DateTimeFormat('zh-CN', {
          dateStyle: 'medium',
          timeStyle: 'short',
        }).format(new Date(session.expires_at * 1000))
      : '',
  );
  const maskedToken = $derived(
    session ? `${session.token.slice(0, 14)}...${session.token.slice(-10)}` : '',
  );

  function clearSession(): void {
    session = null;
    dropSession();
    authNotice = {
      text: '当前浏览器会话已清除。桌面端会话不受影响。',
      tone: 'info',
    };
  }

  function resetAuthFields(): void {
    username = '';
    email = '';
    identifier = '';
    password = '';
  }

  async function submitAuth(): Promise<void> {
    if (isAuthSubmitting) {
      return;
    }

    isAuthSubmitting = true;
    authNotice = null;

    try {
      const backend = normalizedBackend;
      saveBackendUrl(backend);

      const nextSession = authMode === 'login'
        ? await login(backend, identifier, password)
        : await register(backend, username, email, password);

      session = nextSession;
      persistSession(nextSession);
      resetAuthFields();
      authNotice = {
        text: authMode === 'login'
          ? `欢迎回来，${nextSession.user.username}。`
          : `账户 ${nextSession.user.username} 已创建，并已返回会话。`,
        tone: 'success',
      };
    } catch (error) {
      authNotice = {
        text: error instanceof Error ? error.message : '认证请求失败，请稍后重试。',
        tone: 'error',
      };
    } finally {
      isAuthSubmitting = false;
    }
  }

  async function copyLaunchAddress(): Promise<void> {
    if (!navigator.clipboard) {
      launchNotice = {
        text: '当前浏览器无法直接写入剪贴板，请手动复制启动地址。',
        tone: 'error',
      };
      return;
    }

    isCopying = true;
    try {
      await navigator.clipboard.writeText(launchUrl);
      launchNotice = {
        text: '启动地址已复制到剪贴板，可直接发给测试同事或本机调试。',
        tone: 'success',
      };
    } catch {
      launchNotice = {
        text: '复制失败，请检查浏览器权限。',
        tone: 'error',
      };
    } finally {
      isCopying = false;
    }
  }

  function openDesktopClient(): void {
    saveBackendUrl(normalizedBackend);
    launchNotice = {
      text: '已发起 `jvmsense3://` 协议唤起。如果桌面端没有响应，请先安装并注册该协议。',
      tone: 'info',
    };
    window.location.href = launchUrl;
  }

  function openDesktopDownload(): void {
    if (!desktopDownloadUrl) {
      void copyLaunchAddress();
      return;
    }

    window.open(desktopDownloadUrl, '_blank', 'noopener,noreferrer');
  }
</script>

<svelte:head>
  <title>jvmsense3 | Web Frontend</title>
  <meta
    name="description"
    content="面向 Java 应用保护链路的 Web 入口站，提供功能特性展示、账号登录注册和 Desktop Client 唤起。"
  />
</svelte:head>

<div class="relative min-h-screen overflow-hidden">
  <div class="absolute inset-x-0 top-0 h-40 bg-[linear-gradient(180deg,rgba(19,102,214,0.08),transparent)]"></div>

  <header class="mx-auto flex max-w-7xl items-center justify-between gap-4 px-6 py-6 lg:px-8">
    <div class="panel flex items-center gap-4 px-5 py-4">
      <div class="flex h-11 w-11 items-center justify-center border border-[rgba(19,102,214,0.18)] bg-[rgba(19,102,214,0.08)] text-[var(--web-accent)]">
        <ShieldCheck size={20} />
      </div>
      <div>
        <p class="eyebrow m-0">Java Protection Surface</p>
        <h1 class="m-0 text-lg font-semibold tracking-[0.01em]">jvmsense3</h1>
      </div>
    </div>

    <nav class="hidden items-center gap-6 text-sm font-semibold text-[var(--web-muted)] md:flex">
      <a class="transition-colors hover:text-[var(--web-text)]" href="#features">特性</a>
      <a class="transition-colors hover:text-[var(--web-text)]" href="#desktop">Desktop</a>
      <a class="transition-colors hover:text-[var(--web-text)]" href="#auth">登录注册</a>
    </nav>

    <div class="flex items-center gap-3">
      <button class="secondary-btn px-4 py-3 text-sm font-semibold" type="button" onclick={() => void copyLaunchAddress()}>
        复制启动地址
      </button>
      <button class="primary-btn inline-flex items-center gap-2 px-4 py-3 text-sm font-semibold" type="button" onclick={openDesktopClient}>
        拉起 Desktop
        <ArrowRight size={16} />
      </button>
    </div>
  </header>

  <main class="mx-auto flex max-w-7xl flex-col gap-8 px-6 pb-20 lg:px-8">
    <section class="grid gap-6 lg:grid-cols-[1.25fr_0.92fr]">
      <div class="panel overflow-hidden px-6 py-7 md:px-8 md:py-9">
        <div class="mb-6 flex flex-wrap items-center gap-3">
          <span class="signal-pill">
            <span class="signal-pill__dot"></span>
            与 `apps/desktop` 同品牌语气的 Web 入口站
          </span>
          <span class="signal-pill">Svelte 5 + TypeScript + TailwindCSS</span>
        </div>

        <div class="max-w-4xl">
          <p class="eyebrow mb-3">Web Frontend</p>
          <h2 class="hero-title mb-5">把展示、认证和桌面启动入口放在同一张控制面上。</h2>
          <p class="muted-copy max-w-3xl text-base md:text-lg">
            这个前端不承担真正的保护执行，而是作为面向客户、测试和运营的前台：说明能力边界，
            处理登录注册，确认 backend，并把用户平滑送进桌面客户端完成后续保护链路。
          </p>
        </div>

        <div class="mt-8 flex flex-wrap gap-3">
          <a class="primary-btn inline-flex items-center gap-2 px-5 py-3 font-semibold no-underline" href="#auth">
            进入登录注册
            <KeyRound size={17} />
          </a>
          <a class="secondary-btn inline-flex items-center gap-2 px-5 py-3 font-semibold no-underline" href="#desktop">
            查看 Desktop Relay
            <AppWindowMac size={17} />
          </a>
        </div>

        <div class="metric-strip mt-10">
          {#each metricItems as metric (metric.label)}
            <article class="panel-soft px-5 py-5">
              <p class="eyebrow mb-3">{metric.label}</p>
              <h3 class="preview-title mb-2 text-2xl font-semibold">{metric.value}</h3>
              <p class="muted-copy m-0 text-sm">{metric.detail}</p>
            </article>
          {/each}
        </div>
      </div>

      <aside class="panel flex flex-col gap-5 px-6 py-6" id="desktop">
        <div class="flex items-start justify-between gap-4">
          <div>
            <p class="eyebrow mb-2">Desktop Relay</p>
            <h3 class="preview-title m-0 text-3xl font-semibold">从 Web 发起客户端启动</h3>
          </div>
          <div class="flex h-11 w-11 items-center justify-center border border-[rgba(19,102,214,0.18)] bg-[rgba(19,102,214,0.08)] text-[var(--web-accent)]">
            <Play size={18} />
          </div>
        </div>

        <p class="muted-copy m-0 text-sm">
          Web 端只负责构造启动上下文。真正的本地保护执行、应用整理与启动链仍在桌面端完成。
        </p>

        <label class="grid gap-2">
          <span class="field-label">Backend URL</span>
          <input
            bind:value={backendUrl}
            class="field-input"
            placeholder="https://api.huzuni.dev"
            type="url"
          />
        </label>

        <div class="grid gap-3 sm:grid-cols-2">
          <button class="primary-btn inline-flex items-center justify-center gap-2 px-4 py-3 font-semibold" type="button" onclick={openDesktopClient}>
            拉起 Desktop
            <ArrowRight size={16} />
          </button>
          <button class="secondary-btn inline-flex items-center justify-center gap-2 px-4 py-3 font-semibold" type="button" onclick={() => void copyLaunchAddress()}>
            {isCopying ? '复制中...' : '复制 Deeplink'}
            <Copy size={16} />
          </button>
        </div>

        <button class="ghost-btn inline-flex items-center justify-center gap-2 px-4 py-3 font-semibold" type="button" onclick={openDesktopDownload}>
          {desktopDownloadUrl ? '下载 Desktop Client' : '未配置下载地址，复制启动链接'}
          <Download size={16} />
        </button>

        <div class="panel-soft px-4 py-4 text-sm">
          <p class="field-label mb-2">Launch URI</p>
          <code class="block break-all text-[0.82rem] text-[var(--web-text)]">{launchUrl}</code>
        </div>

        {#if launchNotice}
          <div class="panel-soft status-card px-4 py-4" data-tone={launchNotice.tone}>
            <p class="m-0 text-sm text-[var(--web-text)]">{launchNotice.text}</p>
          </div>
        {/if}
      </aside>
    </section>

    <section class="grid gap-5" id="features">
      <div class="flex flex-col gap-3 lg:flex-row lg:items-end lg:justify-between">
        <div>
          <p class="eyebrow mb-3">Capability Surface</p>
          <h2 class="section-title m-0">展示站负责解释边界，桌面端负责执行动作。</h2>
        </div>
        <p class="muted-copy m-0 max-w-2xl">
          这个前端刻意不伪装成完整控制台，而是像一个“前置操作台”。
          它把叙事、认证和入口压到最前面，让用户在真正进入 desktop 前先知道自己要做什么。
        </p>
      </div>

      <div class="grid gap-4 lg:grid-cols-2">
        {#each featureItems as feature (feature.title)}
          <article class="panel overflow-hidden px-5 py-5 md:px-6 md:py-6">
            <div class="mb-5 flex items-start justify-between gap-4">
              <div>
                <p class="eyebrow mb-2">{feature.kicker}</p>
                <h3 class="preview-title m-0 text-2xl font-semibold">{feature.title}</h3>
              </div>
              <div class="flex h-11 w-11 items-center justify-center border border-[rgba(19,102,214,0.18)] bg-[rgba(19,102,214,0.08)] text-[var(--web-accent)]">
                <feature.icon size={18} />
              </div>
            </div>
            <p class="m-0 text-base font-medium text-[var(--web-text)]">{feature.summary}</p>
            <p class="muted-copy mt-3 mb-0 text-sm">{feature.detail}</p>
          </article>
        {/each}
      </div>
    </section>

    <section class="grid gap-6 lg:grid-cols-[1.05fr_0.95fr]">
      <article class="panel overflow-hidden" aria-labelledby="desktop-preview-title">
        <div class="desktop-window">
          <div class="desktop-window__topbar">
            <div>
              <p class="eyebrow m-0">Desktop Reference</p>
              <h3 class="preview-title m-0 text-xl font-semibold" id="desktop-preview-title">参考桌面端语气而不是照抄窗口。</h3>
            </div>
            <div class="desktop-window__tabs">
              <span class="desktop-window__tab desktop-window__tab--active">Home</span>
              <span class="desktop-window__tab">Login</span>
              <span class="desktop-window__tab">Applications</span>
            </div>
          </div>

          <div class="desktop-window__screen">
            <div class="grid gap-3 md:grid-cols-[1.1fr_0.9fr]">
              <div class="panel-soft px-4 py-4">
                <p class="eyebrow mb-2">Desktop Promise</p>
                <h4 class="preview-title mb-2 text-2xl font-semibold">Local execution for protection-critical work.</h4>
                <p class="muted-copy m-0 text-sm">
                  桌面端继续承担 native runtime、launch manifest、artifact inventory 和本地文件链路。
                </p>
              </div>
              <div class="panel-soft px-4 py-4">
                <p class="eyebrow mb-2">Web Promise</p>
                <h4 class="preview-title mb-2 text-2xl font-semibold">A clean entry for humans.</h4>
                <p class="muted-copy m-0 text-sm">
                  页面负责展示、账号接入和入口组织，让 first-touch 体验更像产品而不是工具箱。
                </p>
              </div>
            </div>

            <div class="grid gap-3 md:grid-cols-3">
              {#each launchSteps as step, index (step.title)}
                <div class="panel-soft px-4 py-4">
                  <p class="eyebrow mb-2">Step {index + 1}</p>
                  <h4 class="m-0 text-lg font-semibold">{step.title}</h4>
                  <p class="muted-copy mt-2 mb-0 text-sm">{step.detail}</p>
                </div>
              {/each}
            </div>
          </div>
        </div>
      </article>

      <section class="panel px-6 py-6" id="auth">
        <div class="mb-6 flex items-start justify-between gap-4">
          <div>
            <p class="eyebrow mb-2">Account Entry</p>
            <h2 class="section-title m-0">{authHeading}</h2>
            <p class="muted-copy mt-3 mb-0 max-w-xl">{authSubcopy}</p>
          </div>
          <div class="flex h-11 w-11 items-center justify-center border border-[rgba(19,102,214,0.18)] bg-[rgba(19,102,214,0.08)] text-[var(--web-accent)]">
            <KeyRound size={18} />
          </div>
        </div>

        <div class="auth-toggle mb-6">
          <button
            class:auth-toggle__button--active={authMode === 'login'}
            class="auth-toggle__button"
            type="button"
            onclick={() => (authMode = 'login')}
          >
            登录
          </button>
          <button
            class:auth-toggle__button--active={authMode === 'register'}
            class="auth-toggle__button"
            type="button"
            onclick={() => (authMode = 'register')}
          >
            注册
          </button>
        </div>

        <div class="grid gap-4 md:grid-cols-2">
          {#if authMode === 'register'}
            <label class="grid gap-2">
              <span class="field-label">用户名</span>
              <input bind:value={username} class="field-input" placeholder="your-name" type="text" />
            </label>
            <label class="grid gap-2">
              <span class="field-label">邮箱</span>
              <input bind:value={email} class="field-input" placeholder="you@example.com" type="email" />
            </label>
          {:else}
            <label class="grid gap-2 md:col-span-2">
              <span class="field-label">用户名或邮箱</span>
              <input
                bind:value={identifier}
                class="field-input"
                placeholder="your-name / you@example.com"
                type="text"
              />
            </label>
          {/if}

          <label class="grid gap-2 md:col-span-2">
            <span class="field-label">密码</span>
            <input bind:value={password} class="field-input" placeholder="••••••••" type="password" />
          </label>
        </div>

        <div class="mt-6 flex flex-wrap gap-3">
          <button
            class="primary-btn inline-flex items-center gap-2 px-5 py-3 font-semibold"
            disabled={isAuthSubmitting}
            type="button"
            onclick={() => void submitAuth()}
          >
            {isAuthSubmitting ? '提交中...' : authMode === 'login' ? '登录并进入' : '创建账户'}
            <ArrowRight size={16} />
          </button>

          <button class="secondary-btn inline-flex items-center gap-2 px-5 py-3 font-semibold" type="button" onclick={openDesktopClient}>
            登录后拉起 Desktop
            <AppWindowMac size={16} />
          </button>
        </div>

        {#if authNotice}
          <div class="panel-soft status-card mt-5 px-4 py-4" data-tone={authNotice.tone}>
            <p class="m-0 text-sm">{authNotice.text}</p>
          </div>
        {/if}

        {#if session}
          <div class="panel-soft mt-6 grid gap-4 px-4 py-4">
            <div class="flex flex-wrap items-start justify-between gap-4">
              <div>
                <p class="eyebrow mb-2">Current Web Session</p>
                <h3 class="preview-title m-0 text-2xl font-semibold">{session.user.username}</h3>
                <p class="muted-copy mt-2 mb-0 text-sm">
                  {session.user.email} · 过期时间 {sessionExpiresAt}
                </p>
              </div>
              <button class="ghost-btn inline-flex items-center gap-2 px-4 py-3 font-semibold" type="button" onclick={clearSession}>
                清除会话
                <LogOut size={16} />
              </button>
            </div>

            <div class="grid gap-3 md:grid-cols-2">
              <div class="panel-soft px-4 py-4">
                <p class="field-label mb-2">Backend</p>
                <p class="m-0 break-all text-sm text-[var(--web-text)]">{session.backend_url}</p>
              </div>
              <div class="panel-soft px-4 py-4">
                <p class="field-label mb-2">Token Snapshot</p>
                <p class="m-0 break-all text-sm text-[var(--web-text)]">{maskedToken}</p>
              </div>
            </div>

            <div class="flex items-start gap-3 border border-[rgba(25,128,56,0.16)] bg-[rgba(25,128,56,0.06)] px-4 py-4">
              <CheckCircle2 class="mt-0.5 shrink-0 text-[var(--web-ok)]" size={18} />
              <p class="m-0 text-sm text-[var(--web-text)]">
                浏览器端会话仅用于 Web 入口本身。若你需要 Desktop 复用登录，请在桌面端完成对应的会话接入能力，而不是把 token 暴露在 deeplink 参数里。
              </p>
            </div>
          </div>
        {/if}
      </section>
    </section>
  </main>
</div>
