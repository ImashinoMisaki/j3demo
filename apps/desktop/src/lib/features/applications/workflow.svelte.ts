import { getContext, setContext } from 'svelte';

import { saveApplication } from '$lib/api/backend';
import { appState } from '$lib/stores/app-state.svelte.ts';
import { applicationsStore } from '$lib/stores/applications.svelte.ts';
import { sessionStore } from '$lib/stores/session.svelte.ts';
import { listenEvent } from '$lib/tauri/events';
import { invokeCommand } from '$lib/tauri/invoke';
import type { SelectedJarFile, UploadItem } from '$lib/types/domain';
import type { LaunchProgressEvent, UploadProgressEvent } from '$lib/types/events';
import { artifactKindForUpload, normalizeError } from '$lib/utils/format';
import {
  MAIN_CLASS_PATTERN,
  validateResolvedArtifactHashes,
  validateResolvedArtifacts,
} from '$lib/utils/validation';

const WORKFLOW_KEY = Symbol('applications-workflow');

function stageProgress(
  payload: { bytes_processed: number; total_bytes: number },
  fallbackTotal: number,
): number {
  const bytesProcessed = Number(payload.bytes_processed || 0);
  const totalBytes = Number(payload.total_bytes || 0) || fallbackTotal;
  if (totalBytes <= 0) {
    return 0;
  }
  return Math.max(0, Math.min(1, bytesProcessed / totalBytes));
}

class ApplicationsWorkflow {
  unlistenUpload: (() => void) | null = null;
  unlistenLaunch: (() => void) | null = null;

  async initialize(): Promise<void> {
    if (!this.unlistenUpload) {
      this.unlistenUpload = await listenEvent('java-artifact-upload-progress', (payload: UploadProgressEvent) => {
        const item = applicationsStore.uploadItems.find((entry: UploadItem) => entry.localId === payload.upload_id);
        if (!item) {
          return;
        }

        const next: Partial<UploadItem> = {
          message: payload.message || item.message,
        };
        const stage = String(payload.stage || '');

        if (payload.sha256) next.sha256 = payload.sha256;
        if (payload.compressed_size_bytes != null) next.compressedSizeBytes = Number(payload.compressed_size_bytes);
        if (payload.storage_encoding) next.storageEncoding = payload.storage_encoding;
        if (payload.artifact_id != null) next.artifactId = Number(payload.artifact_id);
        if (typeof payload.deduplicated === 'boolean') next.deduplicated = payload.deduplicated;
        if (typeof payload.compression_ratio === 'number' && Number.isFinite(payload.compression_ratio)) {
          next.compressionRatio = payload.compression_ratio;
        }

        if (stage === 'hashing') {
          next.status = 'hashing';
          next.progress = stageProgress(payload, item.sizeBytes);
        } else if (stage === 'checking') {
          next.status = 'checking';
          next.progress = 1;
        } else if (stage === 'compressing') {
          next.status = 'compressing';
          next.progress = stageProgress(payload, item.sizeBytes);
        } else if (stage === 'uploading') {
          next.status = 'uploading';
          next.progress = stageProgress(payload, item.compressedSizeBytes || item.sizeBytes);
        } else if (stage === 'completed') {
          next.status = 'uploaded';
          next.progress = 1;
        } else if (stage === 'error') {
          next.status = 'error';
          next.progress = 0;
        }

        this.updateUploadItem(item.localId, next);
        applicationsStore.setUploadStatus(
          `${item.fileName}: ${payload.message}`,
          stage === 'completed' ? 'success' : stage === 'error' ? 'error' : 'neutral',
        );
      });
    }

    if (!this.unlistenLaunch) {
      this.unlistenLaunch = await listenEvent('java-application-launch-progress', (payload: LaunchProgressEvent) => {
        const stage = String(payload.stage || '');
        const artifactPrefix = payload.artifact_file_name ? `${payload.artifact_file_name}: ` : '';
        let message = `${artifactPrefix}${payload.message || '正在启动应用...'}`;

        if (stage === 'completed' && payload.log_path) {
          message = `${message} 日志: ${payload.log_path}`;
        }

        applicationsStore.setLaunchStatus(
          message,
          stage === 'completed' ? 'success' : stage === 'error' ? 'error' : 'neutral',
        );
      });
    }
  }

  dispose(): void {
    this.unlistenUpload?.();
    this.unlistenLaunch?.();
    this.unlistenUpload = null;
    this.unlistenLaunch = null;
  }

  updateUploadItem(localId: string, patch: Partial<UploadItem>): void {
    const index = applicationsStore.uploadItems.findIndex((entry: UploadItem) => entry.localId === localId);
    if (index < 0) {
      return;
    }

    const current = applicationsStore.uploadItems[index];
    applicationsStore.uploadItems[index] = { ...current, ...patch };
    applicationsStore.uploadItems = [...applicationsStore.uploadItems];
  }

  createUploadItem(selection: SelectedJarFile, kind: UploadItem['kind'], order: number): UploadItem {
    return {
      localId: crypto.randomUUID(),
      kind,
      order,
      filePath: selection.path,
      fileName: selection.file_name,
      sizeBytes: Number(selection.size_bytes),
      sha256: null,
      artifactId: null,
      deduplicated: false,
      progress: 0,
      status: 'queued',
      message: '等待上传',
      compressedSizeBytes: null,
      storageEncoding: null,
      compressionRatio: null,
    };
  }

  async selectEntryJar(): Promise<void> {
    this.requireSession();
    const selected = await invokeCommand('pick_entry_jar');
    if (!selected) {
      return;
    }

    applicationsStore.uploadItems = applicationsStore.uploadItems.filter((item: UploadItem) => item.kind !== 'entry');
    applicationsStore.uploadItems.unshift(this.createUploadItem(selected, 'entry', 0));
    applicationsStore.setUploadStatus(`已选择入口 Jar ${selected.file_name}。`, 'neutral');
  }

  async selectClasspathJars(): Promise<void> {
    this.requireSession();
    const selected = await invokeCommand('pick_classpath_jars');
    applicationsStore.uploadItems = applicationsStore.uploadItems.filter((item: UploadItem) => item.kind !== 'classpath');
    selected.forEach((item: SelectedJarFile, index: number) => {
      applicationsStore.uploadItems.push(this.createUploadItem(item, 'classpath', index));
    });
    applicationsStore.uploadItems = [...applicationsStore.uploadItems];

    if (selected.length > 0) {
      applicationsStore.setUploadStatus(`已选择 ${selected.length} 个 classpath Jar。`, 'neutral');
    }
  }

  async selectNativeJars(): Promise<void> {
    this.requireSession();
    const selected = await invokeCommand('pick_native_jars');
    applicationsStore.uploadItems = applicationsStore.uploadItems.filter((item: UploadItem) => item.kind !== 'native');
    selected.forEach((item: SelectedJarFile, index: number) => {
      applicationsStore.uploadItems.push(this.createUploadItem(item, 'native', index));
    });
    applicationsStore.uploadItems = [...applicationsStore.uploadItems];

    if (selected.length > 0) {
      applicationsStore.setUploadStatus(`已选择 ${selected.length} 个 native 库文件。`, 'neutral');
    }
  }

  clearKind(kind: UploadItem['kind']): void {
    applicationsStore.uploadItems = applicationsStore.uploadItems.filter((item: UploadItem) => item.kind !== kind);
    if (kind === 'entry') {
      applicationsStore.setUploadStatus('入口 Jar 已清空。', 'neutral');
    } else if (kind === 'classpath') {
      applicationsStore.setUploadStatus('Classpath Jar 列表已清空。', 'neutral');
    } else {
      applicationsStore.setUploadStatus('Native 库列表已清空。', 'neutral');
    }
  }

  getEntryUploadItem(): UploadItem | null {
    return applicationsStore.uploadItems.find((item: UploadItem) => item.kind === 'entry') ?? null;
  }

  getClasspathUploadItems(): UploadItem[] {
    return applicationsStore.uploadItems
      .filter((item: UploadItem) => item.kind === 'classpath')
      .sort((left: UploadItem, right: UploadItem) => left.order - right.order);
  }

  getNativeUploadItems(): UploadItem[] {
    return applicationsStore.uploadItems
      .filter((item: UploadItem) => item.kind === 'native')
      .sort((left: UploadItem, right: UploadItem) => left.order - right.order);
  }

  async resolveSelectedArtifacts(items: UploadItem[]): Promise<void> {
    const session = this.requireSession();
    const pendingItems = items.filter((item) => !item.artifactId);
    if (!pendingItems.length) {
      return;
    }

    const resolvedArtifacts = await invokeCommand('resolve_java_artifacts', {
      backendUrl: session.backend_url,
      token: session.token,
      tokenType: session.token_type,
      artifacts: pendingItems.map((item) => ({
        uploadId: item.localId,
        filePath: item.filePath,
        artifactKind: artifactKindForUpload(item.kind),
      })),
    });

    for (const resolved of resolvedArtifacts) {
      const next: Partial<UploadItem> = {
        sha256: resolved.sha256,
        deduplicated: Boolean(resolved.deduplicated),
        storageEncoding: resolved.storage_encoding || null,
        compressedSizeBytes:
          resolved.stored_size_bytes == null ? null : Number(resolved.stored_size_bytes),
        compressionRatio:
          typeof resolved.compression_ratio === 'number' && Number.isFinite(resolved.compression_ratio)
            ? Number(resolved.compression_ratio)
            : null,
      };

      if (resolved.upload_required) {
        this.updateUploadItem(resolved.upload_id, {
          ...next,
          artifactId: null,
          status: 'queued',
          progress: 0,
          message: '服务端未命中该文件，需要继续压缩并上传。',
        });
        continue;
      }

      this.updateUploadItem(resolved.upload_id, {
        ...next,
        artifactId: Number(resolved.artifact_id),
        status: 'uploaded',
        progress: 1,
        message: resolved.deduplicated
          ? `已复用远端 artifact #${resolved.artifact_id}`
          : `已解析 artifact #${resolved.artifact_id}`,
      });
    }
  }

  async ensureArtifactUploaded(item: UploadItem): Promise<void> {
    const session = this.requireSession();
    if (item.artifactId) {
      this.updateUploadItem(item.localId, {
        status: 'uploaded',
        progress: 1,
        message: `已复用 artifact #${item.artifactId}`,
      });
      return;
    }

    const response = await invokeCommand('upload_java_artifact', {
      backendUrl: session.backend_url,
      uploadId: item.localId,
      token: session.token,
      tokenType: session.token_type,
      filePath: item.filePath,
      artifactKind: artifactKindForUpload(item.kind),
      resolvedSha256: item.sha256,
      resolvedSizeBytes: item.sha256 ? item.sizeBytes : null,
    });

    this.updateUploadItem(item.localId, {
      artifactId: response.id,
      sha256: response.sha256,
      deduplicated: Boolean(response.deduplicated),
      status: 'uploaded',
      progress: 1,
      message: response.deduplicated
        ? `已复用远端 artifact #${response.id}`
        : `上传完成，artifact #${response.id}`,
      compressedSizeBytes: Number(response.compressed_size_bytes),
      storageEncoding: response.storage_encoding,
      compressionRatio: Number(response.compression_ratio),
    });
  }

  async submitApplication(name: string, mainClass: string): Promise<void> {
    const session = this.requireSession();
    const entryItem = this.getEntryUploadItem();
    const classpathItems = this.getClasspathUploadItems();
    const nativeItems = this.getNativeUploadItems();

    if (!name.trim()) {
      throw new Error('应用名称不能为空。');
    }
    if (!MAIN_CLASS_PATTERN.test(mainClass.trim())) {
      throw new Error('Main-Class 必须是合法的 Java 全限定类名。');
    }
    if (!entryItem) {
      throw new Error('必须选择一个入口 Jar。');
    }

    const invalidItem = [entryItem, ...classpathItems, ...nativeItems].find(
      (item) => !/\.(jar|dll|so|dylib)$/i.test(item.fileName),
    );
    if (invalidItem) {
      throw new Error(`${invalidItem.fileName} 不是该分组允许的文件类型。`);
    }

    applicationsStore.isSubmittingApplication = true;
    applicationsStore.setUploadStatus('正在计算文件哈希并向服务端确认哪些文件需要上传...', 'neutral');

    try {
      await this.resolveSelectedArtifacts([entryItem, ...classpathItems, ...nativeItems]);
      validateResolvedArtifactHashes(entryItem, classpathItems, nativeItems);

      await this.ensureArtifactUploaded(entryItem);

      for (const item of classpathItems) {
        applicationsStore.setUploadStatus(`正在处理 classpath Jar ${item.fileName}...`, 'neutral');
        await this.ensureArtifactUploaded(item);
      }

      for (const item of nativeItems) {
        applicationsStore.setUploadStatus(`正在处理 native 文件 ${item.fileName}...`, 'neutral');
        await this.ensureArtifactUploaded(item);
      }

      validateResolvedArtifacts(entryItem, classpathItems, nativeItems);

      const application = await saveApplication(session.backend_url, session.token_type, session.token, {
        name: name.trim(),
        main_class: mainClass.trim(),
        entry_artifact_id: entryItem.artifactId!,
        classpath_artifact_ids: classpathItems.map((item) => item.artifactId!),
        native_artifact_ids: nativeItems.map((item) => item.artifactId!),
      });

      applicationsStore.setUploadStatus(
        `应用 ${application.name} 已保存，入口 artifact #${application.entry_artifact.artifact_id}。`,
        'success',
      );
      appState.notify({
        title: '应用已保存',
        message: `应用 ${application.name} 已成功保存到后端。`,
        tone: 'success',
      });
    } catch (error) {
      const message = normalizeError(error);
      applicationsStore.setUploadStatus(message, 'error');
      appState.notify({
        title: '保存失败',
        message,
        tone: 'error',
      });
      throw error;
    } finally {
      applicationsStore.isSubmittingApplication = false;
    }
  }

  async launchApplication(applicationId: number): Promise<void> {
    const session = this.requireSession();
    applicationsStore.lastLaunch = null;
    applicationsStore.launchingApplicationId = applicationId;
    applicationsStore.selectedLaunchApplicationId = applicationId;
    applicationsStore.setLaunchStatus(`正在准备启动应用 #${applicationId}...`, 'neutral');

    try {
      const response = await invokeCommand('launch_java_application', {
        backendUrl: session.backend_url,
        token: session.token,
        tokenType: session.token_type,
        applicationId,
      });

      applicationsStore.lastLaunch = {
        applicationName: response.application_name,
        pid: response.pid,
        logPath: response.log_path,
        launcherPath: response.launcher_path,
      };
      applicationsStore.setLaunchStatus(
        `${response.application_name} 已启动，PID ${response.pid}。日志: ${response.log_path}`,
        'success',
      );
      appState.notify({
        title: '应用已启动',
        message: `应用 ${response.application_name} 已交给 jvmsense3.exe 启动。`,
        tone: 'success',
      });
    } catch (error) {
      const message = normalizeError(error);
      applicationsStore.setLaunchStatus(message, 'error');
      appState.notify({
        title: '启动失败',
        message,
        tone: 'error',
      });
      throw error;
    } finally {
      applicationsStore.launchingApplicationId = null;
    }
  }

  requireSession() {
    const session = sessionStore.value;
    if (!session) {
      throw new Error('请先登录。');
    }
    return session;
  }
}

export function setApplicationsWorkflow(): ApplicationsWorkflow {
  const workflow = new ApplicationsWorkflow();
  setContext(WORKFLOW_KEY, workflow);
  return workflow;
}

export function getApplicationsWorkflow(): ApplicationsWorkflow {
  return getContext<ApplicationsWorkflow>(WORKFLOW_KEY);
}
