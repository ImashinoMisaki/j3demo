import type { UploadItem } from '$lib/types/domain';

export const MAIN_CLASS_PATTERN =
  /^[A-Za-z_$][A-Za-z0-9_$]*(\.[A-Za-z_$][A-Za-z0-9_$]*)*$/;

export function requireResolvedArtifactHash(item: UploadItem | null): string {
  if (!item?.sha256) {
    throw new Error('存在文件尚未完成哈希校验，请重试。');
  }

  return item.sha256;
}

export function validateResolvedArtifactHashes(
  entryItem: UploadItem,
  classpathItems: UploadItem[],
  nativeItems: UploadItem[],
): void {
  const entryHash = requireResolvedArtifactHash(entryItem);
  const classpathHashes = classpathItems.map(requireResolvedArtifactHash);
  const nativeHashes = nativeItems.map(requireResolvedArtifactHash);
  const uniqueClasspathHashes = new Set(classpathHashes);
  const uniqueNativeHashes = new Set(nativeHashes);

  if (uniqueClasspathHashes.size !== classpathHashes.length) {
    throw new Error('Classpath 中存在重复 Jar 或内容相同的 Jar，后端不会保存该应用。');
  }

  if (uniqueNativeHashes.size !== nativeHashes.length) {
    throw new Error('Native 中存在重复文件或内容相同的文件，后端不会保存该应用。');
  }

  if (uniqueClasspathHashes.has(entryHash)) {
    throw new Error('入口 Jar 不能同时出现在 classpath 中。');
  }

  if (uniqueNativeHashes.has(entryHash)) {
    throw new Error('入口 Jar 不能同时出现在 native 中。');
  }

  if (nativeHashes.some((hash) => uniqueClasspathHashes.has(hash))) {
    throw new Error('Classpath 和 native 不能包含相同的 Jar 或内容相同的 Jar。');
  }
}

export function validateResolvedArtifacts(
  entryItem: UploadItem,
  classpathItems: UploadItem[],
  nativeItems: UploadItem[],
): void {
  const classpathIds = classpathItems.map((item) => item.artifactId);
  const nativeIds = nativeItems.map((item) => item.artifactId);
  const uniqueClasspathIds = new Set(classpathIds);
  const uniqueNativeIds = new Set(nativeIds);

  if (uniqueClasspathIds.size !== classpathIds.length) {
    throw new Error('Classpath 中存在重复 Jar 或内容相同的 Jar，后端不会保存该应用。');
  }

  if (uniqueNativeIds.size !== nativeIds.length) {
    throw new Error('Native 中存在重复文件或内容相同的文件，后端不会保存该应用。');
  }

  if (classpathIds.includes(entryItem.artifactId)) {
    throw new Error('入口 Jar 不能同时出现在 classpath 中。');
  }

  if (nativeIds.includes(entryItem.artifactId)) {
    throw new Error('入口 Jar 不能同时出现在 native 中。');
  }

  if (nativeIds.some((artifactId) => uniqueClasspathIds.has(artifactId))) {
    throw new Error('Classpath 和 native 不能包含相同的 Jar 或内容相同的 Jar。');
  }
}
