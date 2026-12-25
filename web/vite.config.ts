import { defineConfig } from "vite";

export default defineConfig({
  // Relative paths so the build works under GitHub Pages' /<repo>/ prefix.
  base: "./",
  server: { host: true, port: 5173 },
  build: { target: "es2022", chunkSizeWarningLimit: 4096 },
});
