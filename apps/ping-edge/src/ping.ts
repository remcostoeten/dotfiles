import { connect } from "cloudflare:sockets";
import { detectHosting } from "./hosting.ts";
import { json } from "./http.ts";
import { countryFlag, describeNetwork, ipInfo, normalizeHost, resolve, round, withTimeout } from "./net.ts";

const SAMPLES = 5;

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

export function visitor(request: Request) {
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

export async function ping(request: Request, rawHost: string) {
	const host = normalizeHost(rawHost);
	if (!host) return json({ error: "missing host" }, 400);

	const resolved = await resolve(host);
	if (!resolved) return json({ host, error: "cannot resolve host" }, 404);
	const { ip, cnames } = resolved;

	const samples: (number | null)[] = [];
	for (let i = 0; i < SAMPLES; i++) samples.push(await tcpSample(ip));

	const [info, { headers, ...http }] = await Promise.all([ipInfo(ip), httpSample(host)]);
	const network = describeNetwork(info);
	const hosting = detectHosting({ ip, asn: network?.asn ?? null, cnames, headers });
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
