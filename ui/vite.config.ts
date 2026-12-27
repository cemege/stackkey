import { defineConfig } from "vite";

export default defineConfig({
  server: { port: 5183, strictPort: true },
  // Edge WebView2 on Windows, Safari's engine on macOS 13 and later.
  build: { target: ["chrome110", "safari16"], chunkSizeWarningLimit: 900 },
});
