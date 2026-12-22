import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";
import devServer from "./dev-server.json" with { type: "json" };
import tauriConf from "./src-tauri/tauri.conf.json" with { type: "json" };

export default defineConfig({
  plugins: [svelte()],
  define: {
    __APP_VERSION__: JSON.stringify(typeof tauriConf.version === "string" ? tauriConf.version : ""),
  },
  clearScreen: false,
  server: {
    port: devServer.port,
    strictPort: true,
    host: devServer.host,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
});
