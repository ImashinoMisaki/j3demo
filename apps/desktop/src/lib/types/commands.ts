import type {
  LaunchResponse,
  ResolvedArtifactResponse,
  SelectedJarFile,
  Session,
  UploadArtifactResponse,
} from './domain';

export interface ResolveArtifactsInput {
  uploadId: string;
  filePath: string;
  artifactKind: string;
}

export interface CommandMap {
  register_user: {
    args: { backendUrl: string; username: string; email: string; password: string };
    result: Session;
  };
  login_user: {
    args: { backendUrl: string; identifier: string; password: string };
    result: Session;
  };
  pick_entry_jar: {
    args: undefined;
    result: SelectedJarFile | null;
  };
  pick_classpath_jars: {
    args: undefined;
    result: SelectedJarFile[];
  };
  pick_native_jars: {
    args: undefined;
    result: SelectedJarFile[];
  };
  resolve_java_artifacts: {
    args: {
      backendUrl: string;
      token: string;
      tokenType: string;
      artifacts: ResolveArtifactsInput[];
    };
    result: ResolvedArtifactResponse[];
  };
  upload_java_artifact: {
    args: {
      backendUrl: string;
      uploadId: string;
      token: string;
      tokenType: string;
      filePath: string;
      artifactKind: string;
      resolvedSha256: string | null;
      resolvedSizeBytes: number | null;
    };
    result: UploadArtifactResponse;
  };
  launch_java_application: {
    args: {
      backendUrl: string;
      token: string;
      tokenType: string;
      applicationId: number;
    };
    result: LaunchResponse;
  };
}

export type CommandName = keyof CommandMap;

export type CommandArgs<K extends CommandName> = CommandMap[K]['args'];

export type CommandResult<K extends CommandName> = CommandMap[K]['result'];
