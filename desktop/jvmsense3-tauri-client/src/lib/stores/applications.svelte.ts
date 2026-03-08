import type { UploadItem } from '$lib/types/domain';

class ApplicationsStore {
  uploadItems = $state<UploadItem[]>([]);
  selectedLaunchApplicationId = $state<number | null>(null);
  isSubmittingApplication = $state(false);
  isRefreshingInventory = $state(false);
  launchingApplicationId = $state<number | null>(null);
  uploadStatus = $state('选择入口 Jar、classpath 和 native 后开始上传。');
  uploadTone = $state<'neutral' | 'success' | 'error'>('neutral');
  launchStatus = $state('选择一个已保存应用后，可直接下载缓存并交给 jvmsense3.exe 启动。');
  launchTone = $state<'neutral' | 'success' | 'error'>('neutral');
  lastLaunch = $state<{
    applicationName: string;
    pid: number;
    logPath: string;
    launcherPath: string;
  } | null>(null);

  setUploadStatus(message: string, tone: 'neutral' | 'success' | 'error'): void {
    this.uploadStatus = message;
    this.uploadTone = tone;
  }

  setLaunchStatus(message: string, tone: 'neutral' | 'success' | 'error'): void {
    this.launchStatus = message;
    this.launchTone = tone;
  }

  clearWorkflowState(): void {
    this.uploadItems = [];
    this.selectedLaunchApplicationId = null;
    this.isSubmittingApplication = false;
    this.isRefreshingInventory = false;
    this.launchingApplicationId = null;
    this.lastLaunch = null;
    this.setUploadStatus('请先登录后再上传 Jar。', 'neutral');
    this.setLaunchStatus('请先登录后再启动应用。', 'neutral');
  }
}

export const applicationsStore = new ApplicationsStore();
