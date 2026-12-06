import { defineConfig } from "cf/config";
import * as entrypoint from "./src/index.ts" with { type: "cf-worker" };

export default defineConfig({
	worker: {
		name: "ping-edge",
		compatibilityDate: "2026-11-13",
		entrypoint,
		observability: { enabled: true },
	},
});
