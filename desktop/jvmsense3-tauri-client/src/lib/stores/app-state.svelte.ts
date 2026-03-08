import type { ActiveTab, AuthMode, NotificationState } from '$lib/types/domain';

class AppState {
  activeTab = $state<ActiveTab>('home');
  authMode = $state<AuthMode>('login');
  notification = $state<NotificationState | null>(null);

  setActiveTab(tab: ActiveTab): void {
    this.activeTab = tab;
    this.notification = null;
  }

  setAuthMode(mode: AuthMode): void {
    this.authMode = mode;
  }

  notify(notification: NotificationState): void {
    this.notification = notification;
  }

  clearNotification(): void {
    this.notification = null;
  }
}

export const appState = new AppState();
