interface ImportMetaEnv {
  readonly VITE_IPC_BRIDGE?: "fake" | "tauri";
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}

declare const __APP_VERSION__: string;
