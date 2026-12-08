import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

import { securityHeaders } from "./headers.ts";

// The dev dashboard (#3074). Deployed, page and `/api/*` share an origin via worker/index.ts; locally,
// `vite` proxies `/api` to the e2e server, so requests are same-origin there too.

/** Beside the web's 5173. */
export const ADMIN_PORT = 5174;

/** The e2e server (e2e/support/config.ts). */
export const LOCAL_SERVER = "http://localhost:8787";

const local = { port: ADMIN_PORT, strictPort: true, proxy: { "/api": LOCAL_SERVER } };

export default defineConfig({
  plugins: [react(), securityHeaders()],
  server: local,
  preview: local,
});
