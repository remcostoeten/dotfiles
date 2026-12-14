export const CORS = {
	"access-control-allow-origin": "*",
	"access-control-allow-methods": "GET, OPTIONS",
};

export function json(body: unknown, status = 200, headers: Record<string, string> = {}) {
	return new Response(`${JSON.stringify(body, null, 2)}\n`, {
		status,
		headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store", ...CORS, ...headers },
	});
}

export function html(body: string, status = 200, headers: Record<string, string> = {}) {
	return new Response(body, {
		status,
		headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", ...headers },
	});
}
