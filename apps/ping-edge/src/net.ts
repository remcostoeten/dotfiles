const TIMEOUT_MS = 3000;

export type IpInfo = {
	city?: string;
	region?: string;
	country?: string;
	org?: string;
	hostname?: string;
	anycast?: boolean;
	bogon?: boolean;
};

export function countryFlag(code?: string) {
	if (!code || !/^[A-Za-z]{2}$/.test(code)) return null;
	return String.fromCodePoint(...[...code.toUpperCase()].map((char) => 0x1f1e6 + char.charCodeAt(0) - 65));
}

export function round(value: number) {
	return Math.round(value * 10) / 10;
}

export function normalizeHost(raw: string) {
	let host = decodeURIComponent(raw).trim();
	host = host.replace(/^[a-z]+:\/+/i, "");
	host = host.split(/[/?#]/)[0] ?? "";
	host = host.replace(/^.*@/, "");
	if (host.startsWith("[")) return host.slice(1, host.indexOf("]"));
	if ((host.match(/:/g) ?? []).length === 1) host = host.split(":")[0] ?? "";
	return host.toLowerCase();
}

export function isIp(host: string) {
	return /^\d{1,3}(\.\d{1,3}){3}$/.test(host) || host.includes(":");
}

export async function resolve(host: string) {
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

export async function ipInfo(ip: string) {
	try {
		const response = await fetch(`https://ipinfo.io/${ip}/json`, { cf: { cacheTtl: 86400, cacheEverything: true } });
		if (!response.ok) return null;
		return (await response.json()) as IpInfo;
	} catch {
		return null;
	}
}

export function describeNetwork(info: IpInfo | null) {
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

export function withTimeout<T>(promise: Promise<T>) {
	return Promise.race([
		promise,
		new Promise<never>((_, reject) => setTimeout(() => reject(new Error("timeout")), TIMEOUT_MS)),
	]);
}

