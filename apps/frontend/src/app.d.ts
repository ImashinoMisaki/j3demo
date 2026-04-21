interface ImportMetaEnv {
  readonly VITE_DEFAULT_BACKEND_URL?: string;
  readonly VITE_DESKTOP_DOWNLOAD_URL?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
