import { detectHosting } from "./hosting.ts";
import { describeNetwork, ipInfo, resolve, round } from "./net.ts";

const CHECK_TIMEOUT_MS = 10_000;
const FAILS_BEFORE_DOWN = 2;
const RETENTION_SECONDS = 60 * 60 * 24 * 30;
const HOSTING_REFRESH_SECONDS = 60 * 60 * 24;
const HOSTING_REFRESHES_PER_RUN = 3;
const MAX_SITES = 40;
// Workers allow six open connections at once; more would queue and inflate the timings.
const CONCURRENCY = 6;

type SiteRow = {
	id: number;
	url: string;
	state: "up" | "down" | "unknown";
	fail_count: number;
	state_since: number | null;
	hosting_checked: number;
};

type CheckResult = {
	ok: boolean;
	status: number | null;
	ms: number | null;
	error: string | null;
	headers: Headers | null;
};

let schemaReady = false;

function now() {
	return Math.floor(Date.now() / 1000);
}

function formatDuration(seconds: number) {
	if (seconds < 60) return `${seconds}s`;
	if (seconds < 3600) return `${Math.round(seconds / 60)}m`;
	if (seconds < 86400) return `${Math.round(seconds / 360) / 10}h`;
	return `${Math.round(seconds / 8640) / 10}d`;
}

/**
 * @name ensureSchema
 * @description Creates the monitor tables in D1 when they do not exist yet.
 * Runs once per isolate.
 *
 * @example
 * await ensureSchema(env.DB)
 */
export async function ensureSchema(db: D1Database) {
	if (schemaReady) return;
	await db.batch([
		db.prepare(
			`CREATE TABLE IF NOT EXISTS sites (
				id INTEGER PRIMARY KEY AUTOINCREMENT,
				url TEXT NOT NULL UNIQUE,
				created_at INTEGER NOT NULL,
				state TEXT NOT NULL DEFAULT 'unknown',
				fail_count INTEGER NOT NULL DEFAULT 0,
				state_since INTEGER,
				last_status INTEGER,
				last_ms REAL,
				last_error TEXT,
				last_checked INTEGER,
				hosting TEXT,
				hosting_checked INTEGER NOT NULL DEFAULT 0
			)`,
		),
		db.prepare(
			`CREATE TABLE IF NOT EXISTS checks (
				site_id INTEGER NOT NULL,
				ts INTEGER NOT NULL,
				ok INTEGER NOT NULL,
				status INTEGER,
				ms REAL
			)`,
		),
		db.prepare("CREATE INDEX IF NOT EXISTS checks_site_ts ON checks (site_id, ts)"),
		db.prepare("CREATE INDEX IF NOT EXISTS checks_ts ON checks (ts)"),
	]);
	schemaReady = true;
}

/**
 * @name normalizeSiteUrl
 * @description Turns user input such as `example.com/path` into a clean
 * `https://` URL, or null when it is not a usable http(s) address.
 *
 * @example
 * normalizeSiteUrl("blog.example.com")
 */
export function normalizeSiteUrl(input: string) {
	const trimmed = input.trim();
	if (!trimmed) return null;
	try {
		const url = new URL(/^https?:\/\//i.test(trimmed) ? trimmed : `https://${trimmed}`);
		if (url.protocol !== "https:" && url.protocol !== "http:") return null;
		if (!url.hostname.includes(".")) return null;
		url.hash = "";
		return url.toString().replace(/\/$/, "");
	} catch {
		return null;
	}
}

async function checkSite(url: string): Promise<CheckResult> {
	const started = performance.now();
	try {
		const response = await fetch(url, {
			redirect: "follow",
			headers: { "user-agent": "Mozilla/5.0 (compatible; ping-edge-monitor/1.0)" },
			signal: AbortSignal.timeout(CHECK_TIMEOUT_MS),
		});
		const ms = round(performance.now() - started);
		await response.body?.cancel();
		const challenged = response.headers.has("cf-mitigated");
		return { ok: response.status < 500 || challenged, status: response.status, ms, error: null, headers: response.headers };
	} catch (error) {
		return { ok: false, status: null, ms: null, error: error instanceof Error ? error.message : "failed", headers: null };
	}
}

async function inPool<T, R>(items: T[], size: number, task: (item: T) => Promise<R>) {
	const results: R[] = new Array(items.length);
	let next = 0;
	async function worker() {
		while (next < items.length) {
			const index = next++;
			const item = items[index];
			if (item !== undefined) results[index] = await task(item);
		}
	}
	await Promise.all(Array.from({ length: Math.min(size, items.length) }, () => worker()));
	return results;
}

async function hostingFor(url: string, headers: Headers | null) {
	const host = new URL(url).hostname;
	const resolved = await resolve(host);
	if (!resolved) return null;
	const network = describeNetwork(await ipInfo(resolved.ip));
	const layers = detectHosting({ ip: resolved.ip, asn: network?.asn ?? null, cnames: resolved.cnames, headers });
	return layers.map((layer) => layer.name).join(" → ") || null;
}

async function notify(topic: string, title: string, message: string, url: string, down: boolean) {
	if (!topic) return;
	try {
		await fetch(`https://ntfy.sh/${topic}`, {
			method: "POST",
			body: message,
			headers: {
				title,
				tags: down ? "rotating_light" : "white_check_mark",
				priority: down ? "high" : "default",
				click: url,
			},
		});
	} catch (error) {
		console.error("ntfy failed", error);
	}
}

/**
 * @name runChecks
 * @description Checks every monitored site once, stores the results, flips a
 * site to down after two failed checks in a row and back to up on the first
 * success, and sends an ntfy notification on every flip. Also refreshes stale
 * hosting info for a few sites and prunes checks older than 30 days.
 *
 * @example
 * ctx.waitUntil(runChecks(env.DB, env.NTFY_TOPIC))
 */
export async function runChecks(db: D1Database, topic: string) {
	await ensureSchema(db);
	const { results: sites } = await db
		.prepare("SELECT id, url, state, fail_count, state_since, hosting_checked FROM sites ORDER BY id LIMIT ?")
		.bind(MAX_SITES)
		.all<SiteRow>();

	const ts = now();
	const results = await inPool(sites, CONCURRENCY, (site) => checkSite(site.url));
	const statements: D1PreparedStatement[] = [];
	const notifications: Promise<void>[] = [];
	let refreshes = 0;

	for (const [index, site] of sites.entries()) {
		const result = results[index];
		if (!result) continue;

		const failCount = result.ok ? 0 : site.fail_count + 1;
		let state = site.state;
		let stateSince = site.state_since ?? ts;

		if (result.ok && state !== "up") {
			if (state === "down") {
				const reason = `back after ${formatDuration(ts - stateSince)}`;
				notifications.push(notify(topic, `${new URL(site.url).hostname} is up`, `${reason}, ${result.status} in ${result.ms} ms`, site.url, false));
			}
			state = "up";
			stateSince = ts;
		} else if (!result.ok && failCount >= FAILS_BEFORE_DOWN && state !== "down") {
			const reason = result.status ? `HTTP ${result.status}` : (result.error ?? "no response");
			notifications.push(notify(topic, `${new URL(site.url).hostname} is down`, reason, site.url, true));
			state = "down";
			stateSince = ts;
		}

		let hosting: string | null | undefined;
		if (result.ok && refreshes < HOSTING_REFRESHES_PER_RUN && ts - site.hosting_checked > HOSTING_REFRESH_SECONDS) {
			refreshes++;
			hosting = await hostingFor(site.url, result.headers).catch(() => null);
		}

		statements.push(
			db.prepare("INSERT INTO checks (site_id, ts, ok, status, ms) VALUES (?, ?, ?, ?, ?)").bind(site.id, ts, result.ok ? 1 : 0, result.status, result.ms),
			db
				.prepare(
					`UPDATE sites SET state = ?, fail_count = ?, state_since = ?, last_status = ?, last_ms = ?, last_error = ?, last_checked = ?
					${hosting !== undefined ? ", hosting = ?, hosting_checked = ?" : ""} WHERE id = ?`,
				)
				.bind(
					...[state, failCount, stateSince, result.status, result.ms, result.error, ts],
					...(hosting !== undefined ? [hosting, ts] : []),
					site.id,
				),
		);
	}

	statements.push(db.prepare("DELETE FROM checks WHERE ts < ?").bind(ts - RETENTION_SECONDS));
	await db.batch(statements);
	await Promise.all(notifications);
}

/**
 * @name addSite
 * @description Adds a URL to the monitor. Returns the stored URL, or null when
 * the input is not a usable address or the site limit is reached.
 *
 * @example
 * const url = await addSite(env.DB, "blog.example.com")
 */
export async function addSite(db: D1Database, input: string) {
	await ensureSchema(db);
	const url = normalizeSiteUrl(input);
	if (!url) return null;
	const count = await db.prepare("SELECT COUNT(*) AS n FROM sites").first<number>("n");
	if ((count ?? 0) >= MAX_SITES) return null;
	await db.prepare("INSERT OR IGNORE INTO sites (url, created_at) VALUES (?, ?)").bind(url, now()).run();
	return url;
}

/**
 * @name removeSite
 * @description Removes a monitored site and its check history.
 *
 * @example
 * await removeSite(env.DB, 3)
 */
export async function removeSite(db: D1Database, id: number) {
	await ensureSchema(db);
	await db.batch([db.prepare("DELETE FROM checks WHERE site_id = ?").bind(id), db.prepare("DELETE FROM sites WHERE id = ?").bind(id)]);
}

/**
 * @name statusData
 * @description Returns every monitored site with its current state, last
 * check, uptime over 24 hours and 7 days, and the response times of the last
 * 24 hours for a sparkline.
 *
 * @example
 * return json(await statusData(env.DB))
 */
export async function statusData(db: D1Database) {
	await ensureSchema(db);
	const ts = now();
	const [sites, uptime, recent] = await db.batch([
		db.prepare("SELECT id, url, state, state_since, last_status, last_ms, last_error, last_checked, hosting FROM sites ORDER BY url"),
		db.prepare(
			`SELECT site_id,
				AVG(CASE WHEN ts > ? THEN ok END) AS day,
				AVG(ok) AS week
			FROM checks WHERE ts > ? GROUP BY site_id`,
		).bind(ts - 86400, ts - 86400 * 7),
		db.prepare("SELECT site_id, ok, ms FROM checks WHERE ts > ? ORDER BY ts").bind(ts - 86400),
	]);

	const uptimeById = new Map((uptime?.results as { site_id: number; day: number | null; week: number | null }[]).map((row) => [row.site_id, row]));
	const recentById = new Map<number, (number | null)[]>();
	for (const row of recent?.results as { site_id: number; ok: number; ms: number | null }[]) {
		const list = recentById.get(row.site_id) ?? [];
		list.push(row.ok ? row.ms : null);
		recentById.set(row.site_id, list);
	}

	const rows = (sites?.results ?? []) as {
		id: number;
		url: string;
		state: string;
		state_since: number | null;
		last_status: number | null;
		last_ms: number | null;
		last_error: string | null;
		last_checked: number | null;
		hosting: string | null;
	}[];

	return {
		checkedAt: rows.reduce((latest, row) => Math.max(latest, row.last_checked ?? 0), 0) || null,
		sites: rows.map((row) => {
			const stats = uptimeById.get(row.id);
			return {
				id: row.id,
				url: row.url,
				host: new URL(row.url).hostname,
				state: row.state,
				stateSince: row.state_since,
				status: row.last_status,
				ms: row.last_ms,
				error: row.last_error,
				hosting: row.hosting,
				uptimeDay: stats?.day == null ? null : round(stats.day * 100),
				uptimeWeek: stats?.week == null ? null : round(stats.week * 100),
				recentMs: recentById.get(row.id) ?? [],
			};
		}),
	};
}
