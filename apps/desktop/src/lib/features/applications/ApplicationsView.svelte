<script lang="ts">
  import { createInventoryQuery } from '$lib/query/inventory.svelte.ts';
  import { getApplicationsWorkflow } from '$lib/features/applications/workflow.svelte.ts';
  import { applicationsStore } from '$lib/stores/applications.svelte.ts';
  import { sessionStore } from '$lib/stores/session.svelte.ts';
  import { MAIN_CLASS_PATTERN } from '$lib/utils/validation.ts';
  import { Button, TextInput } from 'carbon-components-svelte';
  import { appState } from '$lib/stores/app-state.svelte.ts';
  type CreateFlowStep = 'cards' | 'name' | 'details';

  const inventoryQuery = createInventoryQuery();
  const workflow = getApplicationsWorkflow();

  let inventory = $derived(inventoryQuery.data ?? { artifacts: [], applications: [] });
  let createFlowStep = $state<CreateFlowStep>('cards');
  let applicationName = $state('');
  let mainClass = $state('');

  let entryItem = $derived(workflow.getEntryUploadItem());
  let classpathItems = $derived(workflow.getClasspathUploadItems());
  let nativeItems = $derived(workflow.getNativeUploadItems());

  function beginCreateApplication(): void {
    createFlowStep = 'name';
  }

  function continueToDetails(): void {
    if (!applicationName.trim()) {
      return;
    }
    createFlowStep = 'details';
  }

  function goBackToCards(): void {
    createFlowStep = 'cards';
  }

  function goBackToName(): void {
    createFlowStep = 'name';
  }

  async function handleSubmit(): Promise<void> {
    await workflow.submitApplication(applicationName, mainClass);
    createFlowStep = 'cards';
    applicationName = '';
    mainClass = '';
    await inventoryQuery.refetch();
  }
</script>

<section class="page-shell applications-page-shell">
  <header class="page-header">
    <h1>应用</h1>
  </header>

  {#if createFlowStep === 'cards'}
    {#if inventoryQuery.isLoading}
      <p class="empty-copy">正在加载应用列表...</p>
    {:else if !sessionStore.value}
      <p class="empty-copy">请先前往设置页登录，随后即可查看已保存应用。</p>
    {:else}
      <div class="app-card-grid app-card-grid--apps">
        {#each inventory.applications as application (application.id)}
          <button
            type="button"
            class="app-hcard app-hcard--button"
            disabled={applicationsStore.launchingApplicationId !== null}
            aria-busy={applicationsStore.launchingApplicationId === application.id}
            onclick={async () => {
              appState.setActiveTab('launch');
              await workflow.launchApplication(application.id);
            }}
          >
            <div class="app-hcard__cover">
              <span class="app-hcard__name-centered">{application.name}</span>
            </div>
          </button>
        {/each}

        <button type="button" class="app-hcard app-hcard--add" onclick={beginCreateApplication}>
          <div class="app-hcard__cover app-hcard__cover--add">
            <span class="app-hcard__name-centered">新建应用</span>
          </div>
        </button>
      </div>
    {/if}
  {:else if createFlowStep === 'name'}
    <section class="create-flow-panel">
      <div class="create-flow-panel__header">
        <p class="create-flow-panel__step">Step 1</p>
        <h2>填写应用名称</h2>
      </div>

      <div class="create-flow-panel__body">
        <TextInput
          bind:value={applicationName}
          labelText="应用名称"
          placeholder="My Protected App"
          disabled={applicationsStore.isSubmittingApplication}
        />
      </div>

      <div class="create-flow-panel__actions">
        <Button kind="secondary" onclick={goBackToCards} disabled={applicationsStore.isSubmittingApplication}>
          返回
        </Button>
        <Button onclick={continueToDetails} disabled={!applicationName.trim() || applicationsStore.isSubmittingApplication}>
          下一步
        </Button>
      </div>
    </section>
  {:else}
    <section class="create-flow-panel create-flow-panel--wide">
      <div class="create-flow-panel__header">
        <p class="create-flow-panel__step">Step 2</p>
        <h2>上传应用文件</h2>
        <p class="create-flow-panel__subtitle">为 {applicationName} 指定 Main-Class，并上传 entry / classpath / native 文件。</p>
      </div>

      <div class="create-flow-stack">
        <TextInput
          bind:value={mainClass}
          labelText="Main-Class"
          placeholder="com.example.Main"
          invalid={mainClass.length > 0 && !MAIN_CLASS_PATTERN.test(mainClass)}
          invalidText="请输入合法的 Java 全限定类名"
          disabled={applicationsStore.isSubmittingApplication}
        />

        <div class="create-upload-grid">
          <article class="create-upload-card">
            <div class="create-upload-card__header">
              <h3>Entry</h3>
              <div class="create-upload-card__actions">
                <Button kind="ghost" size="small" onclick={() => void workflow.selectEntryJar()} disabled={applicationsStore.isSubmittingApplication}>
                  选择
                </Button>
                <Button kind="ghost" size="small" onclick={() => workflow.clearKind('entry')} disabled={applicationsStore.isSubmittingApplication}>
                  清空
                </Button>
              </div>
            </div>
            <p class="create-upload-card__content">{entryItem ? entryItem.fileName : '尚未选择 entry Jar'}</p>
          </article>

          <article class="create-upload-card">
            <div class="create-upload-card__header">
              <h3>Classpath</h3>
              <div class="create-upload-card__actions">
                <Button kind="ghost" size="small" onclick={() => void workflow.selectClasspathJars()} disabled={applicationsStore.isSubmittingApplication}>
                  选择
                </Button>
                <Button kind="ghost" size="small" onclick={() => workflow.clearKind('classpath')} disabled={applicationsStore.isSubmittingApplication}>
                  清空
                </Button>
              </div>
            </div>
            <p class="create-upload-card__content">
              {#if classpathItems.length > 0}
                {classpathItems.map((item) => item.fileName).join(', ')}
              {:else}
                尚未选择 classpath Jar
              {/if}
            </p>
          </article>

          <article class="create-upload-card">
            <div class="create-upload-card__header">
              <h3>Native</h3>
              <div class="create-upload-card__actions">
                <Button kind="ghost" size="small" onclick={() => void workflow.selectNativeJars()} disabled={applicationsStore.isSubmittingApplication}>
                  选择
                </Button>
                <Button kind="ghost" size="small" onclick={() => workflow.clearKind('native')} disabled={applicationsStore.isSubmittingApplication}>
                  清空
                </Button>
              </div>
            </div>
            <p class="create-upload-card__content">
              {#if nativeItems.length > 0}
                {nativeItems.map((item) => item.fileName).join(', ')}
              {:else}
                尚未选择 native 文件
              {/if}
            </p>
          </article>
        </div>

        <p class="create-flow-status {applicationsStore.uploadTone === 'error' ? 'create-flow-status--error' : applicationsStore.uploadTone === 'success' ? 'create-flow-status--success' : ''}">
          {applicationsStore.uploadStatus}
        </p>
      </div>

      <div class="create-flow-panel__actions">
        <Button kind="secondary" onclick={goBackToName} disabled={applicationsStore.isSubmittingApplication}>
          上一步
        </Button>
        <Button
          onclick={() => void handleSubmit()}
          disabled={!applicationName.trim() || !mainClass.trim() || applicationsStore.isSubmittingApplication}
        >
          {applicationsStore.isSubmittingApplication ? '提交中...' : '保存应用'}
        </Button>
      </div>
    </section>
  {/if}
</section>
