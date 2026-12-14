const COOKIE = "ping_edge_key";
const COOKIE_MAX_AGE = 60 * 60 * 24 * 365;

function safeEqual(a: string, b: string) {
	const encoder = new TextEncoder();
	const left = encoder.encode(a);
	const right = encoder.encode(b);
	if (left.byteLength !== right.byteLength) return false;
	return crypto.subtle.timingSafeEqual(left, right);
}

function cookieValue(request: Request) {
	const cookie = request.headers.get("cookie") ?? "";
	const match = cookie.split(";").find((part) => part.trim().startsWith(`${COOKIE}=`));
	return match ? decodeURIComponent(match.trim().slice(COOKIE.length + 1)) : null;
}

/**
 * @name isAuthorized
 * @description Checks the `x-ping-key` header or the login cookie against the
 * Worker's PING_KEY secret, in constant time.
 *
 * @example
 * if (!isAuthorized(request, env.PING_KEY)) return json({ error: "unauthorized" }, 401)
 */
export function isAuthorized(request: Request, key: string) {
	if (!key) return false;
	const provided = request.headers.get("x-ping-key") ?? cookieValue(request);
	return provided !== null && safeEqual(provided, key);
}

/**
 * @name loginRedirect
 * @description Turns a `?key=` visit into an HttpOnly cookie and redirects to
 * the same path without the key, so the key leaves the address bar right away.
 * Returns null when the URL carries no valid key.
 *
 * @example
 * const redirect = loginRedirect(request, env.PING_KEY)
 * if (redirect) return redirect
 */
export function loginRedirect(request: Request, key: string) {
	const url = new URL(request.url);
	const provided = url.searchParams.get("key");
	if (!provided || !key || !safeEqual(provided, key)) return null;
	url.searchParams.delete("key");
	return new Response(null, {
		status: 303,
		headers: {
			location: url.pathname + url.search,
			"set-cookie": `${COOKIE}=${encodeURIComponent(provided)}; Max-Age=${COOKIE_MAX_AGE}; Path=/; HttpOnly; Secure; SameSite=Strict`,
		},
	});
}
