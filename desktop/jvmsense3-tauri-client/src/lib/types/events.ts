export interface UploadProgressEvent {
  upload_id: string;
  stage: string;
  bytes_processed: number;
  total_bytes: number;
  message: string;
  sha256: string | null;
  compressed_size_bytes: number | null;
  artifact_id: number | null;
  deduplicated: boolean | null;
  storage_encoding: string | null;
  compression_ratio: number | null;
}

export interface LaunchProgressEvent {
  application_id: number;
  stage: string;
  bytes_processed: number;
  total_bytes: number;
  message: string;
  artifact_id: number | null;
  artifact_file_name: string | null;
  cache_path: string | null;
  log_path: string | null;
  launcher_path: string | null;
}

export interface EventMap {
  'java-artifact-upload-progress': UploadProgressEvent;
  'java-application-launch-progress': LaunchProgressEvent;
}

export type EventName = keyof EventMap;
