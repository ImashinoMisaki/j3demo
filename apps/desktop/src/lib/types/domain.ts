export type ActiveTab = 'news' | 'home' | 'login' | 'applications' | 'launch' | 'settings';

export type AuthMode = 'login' | 'register';

export type NotificationTone = 'neutral' | 'success' | 'error';

export type ArtifactKind = 'entry' | 'classpath' | 'native';

export type UploadStatus =
  | 'queued'
  | 'hashing'
  | 'checking'
  | 'compressing'
  | 'uploading'
  | 'uploaded'
  | 'error';

export interface AuthUser {
  id: number;
  username: string;
  email: string;
  created_at: number;
}

export interface Session {
  backend_url: string;
  token: string;
  token_type: string;
  expires_at: number;
  user: AuthUser;
}

export interface SelectedJarFile {
  path: string;
  file_name: string;
  size_bytes: number;
}

export interface UploadItem {
  localId: string;
  kind: ArtifactKind;
  order: number;
  filePath: string;
  fileName: string;
  sizeBytes: number;
  sha256: string | null;
  artifactId: number | null;
  deduplicated: boolean;
  progress: number;
  status: UploadStatus;
  message: string;
  compressedSizeBytes: number | null;
  storageEncoding: string | null;
  compressionRatio: number | null;
}

export interface ArtifactSummary {
  id: number;
  sha256: string;
  size_bytes: number;
  file_name: string;
  artifact_kind: string;
  updated_at: number;
  storage_encoding?: string | null;
  stored_size_bytes?: number | null;
}

export interface ApplicationArtifactRef {
  artifact_id: number;
  file_name: string;
  sha256: string;
  size_bytes: number;
}

export interface ApplicationSummary {
  id: number;
  name: string;
  main_class: string;
  updated_at: number;
  entry_artifact: ApplicationArtifactRef;
  classpath_count: number;
  native_count: number;
}

export interface LaunchResponse {
  application_id: number;
  application_name: string;
  main_class: string;
  launcher_path: string;
  cache_root: string;
  manifest_path: string;
  log_path: string;
  pid: number;
}

export interface ResolvedArtifactResponse {
  upload_id: string;
  file_name: string;
  sha256: string;
  size_bytes: number;
  artifact_kind: string;
  upload_required: boolean;
  artifact_id: number | null;
  deduplicated: boolean;
  storage_encoding: string | null;
  stored_size_bytes: number | null;
  compression_ratio: number | null;
}

export interface UploadArtifactResponse {
  id: number;
  sha256: string;
  size_bytes: number;
  content_type: string;
  file_name: string;
  artifact_kind: string;
  created_at: number;
  updated_at: number;
  deduplicated: boolean;
  storage_encoding: string;
  stored_size_bytes: number;
  compressed_size_bytes: number;
  compression_ratio: number;
}

export interface SaveApplicationPayload {
  name: string;
  main_class: string;
  entry_artifact_id: number;
  classpath_artifact_ids: number[];
  native_artifact_ids: number[];
}

export interface NotificationState {
  title: string;
  message: string;
  tone: NotificationTone;
}

export interface InventoryData {
  artifacts: ArtifactSummary[];
  applications: ApplicationSummary[];
}
