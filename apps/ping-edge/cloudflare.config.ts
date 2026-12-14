import { bindings, defineConfig, exports } from "cf/config";
import * as entrypoint from "./src/index.ts" with { type: "cf-worker" };

export default defineConfig({
	worker: {
		name: "ping-edge",
		compatibilityDate: "2026-11-13",
		entrypoint,
		observability: { enabled: true },
		workersDev: true,
		exports: {
			Scheduler: exports.durableObject({ storage: "sqlite" }),
		},
		env: {
			DB: bindings.d1({ name: "ping-edge" }),
			SCHEDULER: bindings.durableObject({ worker: "ping-edge", exportName: "Scheduler" }),
			PING_KEY: bindings.secret(),
			NTFY_TOPIC: bindings.secret(),
		},
	},
});
