import type { ArtifactKind, UploadStatus } from '$lib/types/domain';

export function formatTimestamp(unixSeconds: number): string {
  return new Intl.DateTimeFormat('zh-CN', {
    dateStyle: 'medium',
    timeStyle: 'medium',
  }).format(new Date(unixSeconds * 1000));
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) {
    return '0 B';
  }

  const units = ['B', 'KB', 'MB', 'GB'];
  let value = bytes;
  let unitIndex = 0;

  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }

  return `${value.toFixed(value >= 10 || unitIndex === 0 ? 0 : 1)} ${units[unitIndex]}`;
}

export function shortHash(value: string): string {
  if (value.length <= 20) {
    return value;
  }

  return `${value.slice(0, 12)}...${value.slice(-8)}`;
}

export function uploadKindLabel(kind: ArtifactKind): string {
  if (kind === 'entry') return '入口 Jar';
  if (kind === 'native') return 'Native 库';
  return 'Classpath';
}

export function artifactKindForUpload(kind: ArtifactKind): string {
  return kind === 'native' ? 'native-library' : 'java-archive';
}

export function artifactKindLabel(kind: string): string {
  return kind === 'native-library' ? 'Native 库' : 'Java Archive';
}

export function statusLabel(status: UploadStatus, percent: number): string {
  if (status === 'uploading') return `上传中 ${percent}%`;
  if (status === 'checking') return '服务器校验';
  if (status === 'compressing') return `压缩中 ${percent}%`;
  if (status === 'uploaded') return '已完成';
  if (status === 'hashing') return `计算哈希 ${percent}%`;
  if (status === 'error') return '失败';
  return '等待中';
}

export function isSupportedArtifactFileName(kind: ArtifactKind, fileName: string): boolean {
  if (kind === 'native') {
    return /\.(dll|so|dylib)$/i.test(fileName);
  }
  return /\.jar$/i.test(fileName);
}

export function normalizeError(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error instanceof Error) return error.message;
  if (error && typeof error === 'object' && 'message' in error) {
    return String((error as { message: unknown }).message);
  }
  return '发生未知错误';
}
