import { DurableObject } from "cloudflare:workers";
import { runChecks } from "./monitor.ts";

const INTERVAL_MS = 5 * 60 * 1000;

export class Scheduler extends DurableObject<Env> {
	async ensure() {
		const next = await this.ctx.storage.getAlarm();
		if (next === null || next < Date.now() - INTERVAL_MS) await this.ctx.storage.setAlarm(Date.now() + 5_000);
		return next;
	}

	async alarm() {
		await this.ctx.storage.setAlarm(Date.now() + INTERVAL_MS);
		await runChecks(this.env.DB, this.env.NTFY_TOPIC);
	}
}
