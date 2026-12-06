import { connect } from "cloudflare:sockets";
import { detectHosting } from "./hosting.ts";

const SAMPLES = 5;
const TIMEOUT_MS = 3000;
const CORS = {
	"access-control-allow-origin": "*",
	"access-control-allow-methods": "GET, OPTIONS",
};

type IpInfo = {
	city?: string;
	region?: string;
	country?: string;
	org?: string;
	hostname?: string;
	anycast?: boolean;
	bogon?: boolean;
};

function json(body: unknown, status = 200) {
	return new Response(`${JSON.stringify(body, null, 2)}\n`, {
		status,
		headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store", ...CORS },
	});
}

function countryFlag(code?: string) {
	if (!code || !/^[A-Za-z]{2}$/.test(code)) return null;
	return String.fromCodePoint(...[...code.toUpperCase()].map((char) => 0x1f1e6 + char.charCodeAt(0) - 65));
}

function round(value: number) {
	return Math.round(value * 10) / 10;
}

function normalizeHost(raw: string) {
	let host = decodeURIComponent(raw).trim();
	host = host.replace(/^[a-z]+:\/+/i, "");
	host = host.split(/[/?#]/)[0] ?? "";
	host = host.replace(/^.*@/, "");
	if (host.startsWith("[")) return host.slice(1, host.indexOf("]"));
	if ((host.match(/:/g) ?? []).length === 1) host = host.split(":")[0] ?? "";
	return host.toLowerCase();
}

function isIp(host: string) {
	return /^\d{1,3}(\.\d{1,3}){3}$/.test(host) || host.includes(":");
}

async function resolve(host: string) {
	if (isIp(host)) return { ip: host, cnames: [] };
	const response = await fetch(`https://cloudflare-dns.com/dns-query?name=${encodeURIComponent(host)}&type=A`, {
		headers: { accept: "application/dns-json" },
	});
	if (!response.ok) return null;
	const body = (await response.json()) as { Answer?: { type: number; data: string }[] };
	const ip = body.Answer?.find((answer) => answer.type === 1)?.data;
	if (!ip) return null;
	const cnames = (body.Answer ?? []).filter((answer) => answer.type === 5).map((answer) => answer.data.replace(/\.$/, ""));
	return { ip, cnames };
}

async function ipInfo(ip: string) {
	try {
		const response = await fetch(`https://ipinfo.io/${ip}/json`, { cf: { cacheTtl: 86400, cacheEverything: true } });
		if (!response.ok) return null;
		return (await response.json()) as IpInfo;
	} catch {
		return null;
	}
}

function describeNetwork(info: IpInfo | null) {
	if (!info || info.bogon) return null;
	const [asn, ...rest] = info.org?.split(" ") ?? [];
	const hasAsn = asn?.startsWith("AS") ?? false;
	return {
		country: info.country ?? null,
		flag: countryFlag(info.country),
		city: info.city ?? null,
		region: info.region ?? null,
		isp: hasAsn ? rest.join(" ") : (info.org ?? null),
		asn: hasAsn ? Number(asn?.slice(2)) : null,
		ispUrl: hasAsn ? `https://bgp.tools/as/${asn?.slice(2)}` : null,
		hostname: info.hostname ?? null,
		anycast: info.anycast ?? false,
	};
}

function withTimeout<T>(promise: Promise<T>) {
	return Promise.race([
		promise,
		new Promise<never>((_, reject) => setTimeout(() => reject(new Error("timeout")), TIMEOUT_MS)),
	]);
}

async function tcpSample(ip: string) {
	const started = performance.now();
	const socket = connect({ hostname: ip, port: 443 });
	try {
		await withTimeout(socket.opened);
		return performance.now() - started;
	} catch {
		return null;
	} finally {
		socket.close().catch(() => undefined);
	}
}

async function httpSample(host: string) {
	const started = performance.now();
	try {
		const response = await withTimeout(fetch(`https://${host}/`, { method: "HEAD", redirect: "manual" }));
		return { status: response.status, ms: round(performance.now() - started), headers: response.headers };
	} catch (error) {
		return { status: null, ms: null, headers: null, error: error instanceof Error ? error.message : "failed" };
	}
}

function summarize(samples: (number | null)[]) {
	const times = samples.filter((sample): sample is number => sample !== null);
	const received = times.length;
	const jitter =
		received > 1 ? times.slice(1).reduce((sum, time, index) => sum + Math.abs(time - (times[index] ?? time)), 0) / (received - 1) : 0;
	return {
		sent: samples.length,
		received,
		lossPercent: Math.round(((samples.length - received) / samples.length) * 100),
		minMs: received ? round(Math.min(...times)) : null,
		avgMs: received ? round(times.reduce((sum, time) => sum + time, 0) / received) : null,
		maxMs: received ? round(Math.max(...times)) : null,
		jitterMs: received ? round(jitter) : null,
		samplesMs: samples.map((sample) => (sample === null ? null : round(sample))),
	};
}

function edgeInfo(request: Request) {
	const cf = request.cf;
	return {
		colo: cf?.colo ?? null,
		country: cf?.country ?? null,
		flag: countryFlag(cf?.country as string | undefined),
	};
}

function visitor(request: Request) {
	const cf = request.cf;
	return {
		ip: request.headers.get("cf-connecting-ip"),
		country: cf?.country ?? null,
		flag: countryFlag(cf?.country as string | undefined),
		city: cf?.city ?? null,
		region: cf?.region ?? null,
		timezone: cf?.timezone ?? null,
		isp: cf?.asOrganization ?? null,
		asn: cf?.asn ?? null,
		ispUrl: cf?.asn ? `https://bgp.tools/as/${cf.asn}` : null,
		rttMs: cf?.clientTcpRtt ?? null,
		httpProtocol: cf?.httpProtocol ?? null,
		tlsVersion: cf?.tlsVersion ?? null,
		edgeColo: cf?.colo ?? null,
	};
}

async function ping(request: Request, rawHost: string) {
	const host = normalizeHost(rawHost);
	if (!host) return json({ error: "missing host" }, 400);

	const resolved = await resolve(host);
	if (!resolved) return json({ host, error: "cannot resolve host" }, 404);
	const { ip, cnames } = resolved;

	const samples: (number | null)[] = [];
	for (let i = 0; i < SAMPLES; i++) samples.push(await tcpSample(ip));

	const [info, { headers, ...http }] = await Promise.all([ipInfo(ip), httpSample(host)]);
	const network = describeNetwork(info);
	const hosting = detectHosting({ asn: network?.asn ?? null, cnames, headers });
	const tcp = summarize(samples);
	const blockedByCloudflare = tcp.received === 0 && network?.asn === 13335;

	return json({
		host,
		ip,
		cnames,
		hosting: { provider: hosting[0]?.name ?? null, layers: hosting },
		network,
		tcp: blockedByCloudflare
			? { port: 443, skipped: "Workers cannot open sockets to Cloudflare IPs; use the http timing instead" }
			: { port: 443, ...tcp },
		http,
		measuredFrom: edgeInfo(request),
		note: "latency is measured from the Cloudflare edge, not from the caller",
	});
}

export default {
	async fetch(request) {
		if (request.method === "OPTIONS") return new Response(null, { headers: CORS });
		if (request.method !== "GET") return json({ error: "method not allowed" }, 405);

		const path = new URL(request.url).pathname.slice(1);
		if (path === "" || path === "me") return json(visitor(request));
		if (path === "favicon.ico") return new Response(null, { status: 204 });
		return ping(request, path);
	},
} satisfies ExportedHandler;
