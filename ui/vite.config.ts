import { defineConfig } from "vite";

export default defineConfig({
  // The language files are in the parent directory.
  server: { port: 5183, strictPort: true, fs: { allow: [".."] } },
  // WebView2 (Edge) on Windows, WebKit (Safari) on macOS 13 and later.
  build: { target: ["chrome110", "safari16"], chunkSizeWarningLimit: 900 },
});
