import { isAuthorized, loginRedirect } from "./auth.ts";
import { CORS, html, json } from "./http.ts";
import { addSite, removeSite, runChecks, statusData } from "./monitor.ts";
import { ping, visitor } from "./ping.ts";
import { lockedPage, statusPage } from "./status-page.ts";

import type { Scheduler } from "./scheduler.ts";

export { Scheduler } from "./scheduler.ts";

function scheduler(env: Env) {
	// The binding names this Worker by string, so cf cannot infer the class type.
	return env.SCHEDULER.get(env.SCHEDULER.idFromName("monitor")) as unknown as DurableObjectStub<Scheduler>;
}

async function handleApi(request: Request, env: Env, path: string) {
	if (!isAuthorized(request, env.PING_KEY)) return json({ error: "unauthorized" }, 401);
	await scheduler(env).ensure();

	if (path === "api/status" && request.method === "GET") return json(await statusData(env.DB));

	if (path === "api/sites" && request.method === "POST") {
		const body = (await request.json().catch(() => null)) as { url?: string } | null;
		const url = await addSite(env.DB, body?.url ?? "");
		return url ? json({ url }, 201) : json({ error: "not a valid url, or the 40 site limit is reached" }, 400);
	}

	const removeMatch = path.match(/^api\/sites\/(\d+)$/);
	if (removeMatch && request.method === "DELETE") {
		await removeSite(env.DB, Number(removeMatch[1]));
		return json({ ok: true });
	}

	if (path === "api/check" && request.method === "POST") {
		await runChecks(env.DB, env.NTFY_TOPIC);
		return json(await statusData(env.DB));
	}

	return json({ error: "not found" }, 404);
}

export default {
	async fetch(request, env) {
		if (request.method === "OPTIONS") return new Response(null, { headers: CORS });

		const path = new URL(request.url).pathname.slice(1);
		if (path.startsWith("api/")) return handleApi(request, env, path);
		if (request.method !== "GET") return json({ error: "method not allowed" }, 405);

		if (path === "" || path === "me") return json(visitor(request));
		if (path === "favicon.ico") return new Response(null, { status: 204 });

		if (path === "status") {
			const redirect = loginRedirect(request, env.PING_KEY);
			if (redirect) return redirect;
			return isAuthorized(request, env.PING_KEY) ? html(statusPage()) : html(lockedPage(), 401);
		}

		if (!isAuthorized(request, env.PING_KEY)) return json({ error: "unauthorized; send the x-ping-key header" }, 401);
		return ping(request, path);
	},
} satisfies ExportedHandler<Env>;
