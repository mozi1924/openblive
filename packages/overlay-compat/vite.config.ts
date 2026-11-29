import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  base: "/overlay/",
  test: {
    environment: "jsdom",
  },
  build: {
    outDir: "../../dist/overlay",
    emptyOutDir: true,
  },
});
