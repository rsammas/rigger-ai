import { defineConfig } from "vitest/config";

// Kept separate from vite.config.ts so unit tests do not need a Cloudflare login.
export default defineConfig({ test: { include: ["test/**/*.test.ts"] } });
