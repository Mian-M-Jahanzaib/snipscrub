import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  // Keep Rust's compile errors on screen during `tauri dev`.
  clearScreen: false,
  server: {
    // Tauri loads the dev server from this address (devUrl in tauri.conf.json).
    host: "localhost",
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
});
