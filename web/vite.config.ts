import { resolve } from "node:path";
import { defineConfig } from "vite";

export default defineConfig({
  // Relative paths so the build works under GitHub Pages' /<repo>/ prefix.
  base: "./",
  server: { host: true, port: 5173 },
  build: {
    target: "es2022",
    chunkSizeWarningLimit: 4096,
    // Two pages: the light landing page (no WASM) and the game itself.
    rollupOptions: {
      input: {
        main: resolve(import.meta.dirname, "index.html"),
        play: resolve(import.meta.dirname, "play.html"),
      },
    },
  },
});
