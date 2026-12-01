import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath, URL } from "node:url";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // Reuse the existing Vercel env vars (NEXT_PUBLIC_SUPABASE_URL, ...) without renaming them.
  envPrefix: ["VITE_", "NEXT_PUBLIC_"],
  // Local dev reads the repo-root .env.local (only VITE_/NEXT_PUBLIC_ vars are exposed).
  envDir: "..",
  resolve: {
    alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
  },
  server: {
    port: 5173,
    proxy: { "/api": "http://127.0.0.1:3001" },
  },
  build: {
    target: "es2020",
    cssCodeSplit: true,
    sourcemap: false,
    modulePreload: { polyfill: false },
    rollupOptions: {
      output: {
        // Keep the framework in its own long-cached chunk; pages are split per route.
        manualChunks(id) {
          if (/node_modules[\\/](react|react-dom|scheduler|react-router)[\\/]/.test(id)) return "vendor";
          if (/node_modules[\\/]@supabase[\\/]/.test(id)) return "supabase";
          return undefined;
        },
      },
    },
  },
});
