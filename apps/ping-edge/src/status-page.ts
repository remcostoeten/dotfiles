const PAGE = String.raw`<!doctype html>
<html lang="en" class="bg-[#0f0f14]">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Uptime</title>
<script src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4.1.11"></script>
<style type="text/tailwindcss">
@theme {
	--color-bg: #0f0f14;
	--color-panel: #16161e;
	--color-line: #24283b;
	--color-text: #c0caf5;
	--color-muted: #737aa2;
	--color-faint: #565f89;
	--color-accent: #7aa2f7;
	--color-good: #9ece6a;
	--color-warn: #e0af68;
	--color-bad: #f7768e;
	--font-mono: "JetBrains Mono", ui-monospace, monospace;
}
</style>
</head>
<body class="bg-bg text-text font-mono text-sm antialiased">
<main class="mx-auto max-w-4xl px-4 py-10">
	<header class="mb-6 flex flex-wrap items-baseline justify-between gap-2">
		<h1 class="text-base font-bold">uptime</h1>
		<p id="summary" class="text-muted">loading</p>
	</header>

	<form id="add" class="mb-3 flex items-center gap-3 rounded-md bg-panel px-4 py-3">
		<span class="text-accent">+</span>
		<input id="add-input" autocomplete="off" spellcheck="false" placeholder="add a site, e.g. example.com  (a)"
			class="w-full bg-transparent text-text placeholder:text-faint focus:outline-none">
		<span id="add-error" class="shrink-0 text-bad"></span>
	</form>

	<ul id="sites" class="divide-y divide-line overflow-hidden rounded-md bg-panel"></ul>
	<p class="mt-4 text-faint">checked every 5 minutes · down after 2 failed checks · history kept 30 days</p>
</main>

<script>
const list = document.getElementById("sites");
const summary = document.getElementById("summary");
const form = document.getElementById("add");
const input = document.getElementById("add-input");
const addError = document.getElementById("add-error");
let sites = [];
let armed = null;

function ago(seconds) {
	if (!seconds) return "never";
	const diff = Math.max(0, Math.floor(Date.now() / 1000) - seconds);
	if (diff < 60) return diff + "s ago";
	if (diff < 3600) return Math.floor(diff / 60) + "m ago";
	if (diff < 86400) return Math.floor(diff / 3600) + "h ago";
	return Math.floor(diff / 86400) + "d ago";
}

function latencyClass(ms) {
	if (ms == null) return "text-faint";
	if (ms < 300) return "text-good";
	if (ms < 1000) return "text-warn";
	return "text-bad";
}

function uptimeClass(value) {
	if (value == null) return "text-faint";
	if (value >= 99.5) return "text-good";
	if (value >= 95) return "text-warn";
	return "text-bad";
}

function sparkline(values) {
	const width = 120;
	const height = 22;
	const points = values.slice(-96);
	if (!points.length) return '<svg width="' + width + '" height="' + height + '"></svg>';
	const numbers = points.filter((value) => value != null);
	const max = Math.max(300, ...numbers);
	const step = width / Math.max(points.length - 1, 1);
	let path = "";
	let ticks = "";
	points.forEach((value, index) => {
		const x = (index * step).toFixed(1);
		if (value == null) {
			ticks += '<line x1="' + x + '" x2="' + x + '" y1="2" y2="' + height + '" stroke="#f7768e" stroke-width="1.5"/>';
			path += " ";
			return;
		}
		const y = (height - 2 - (value / max) * (height - 4)).toFixed(1);
		path += (path.endsWith(" ") || !path ? "M" : "L") + x + " " + y;
	});
	return '<svg width="' + width + '" height="' + height + '" class="shrink-0"><path d="' + path.trim() + '" fill="none" stroke="#7aa2f7" stroke-width="1.5" stroke-linejoin="round"/>' + ticks + "</svg>";
}

function escapeHtml(value) {
	return String(value ?? "").replace(/[&<>"]/g, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[char]);
}

function row(site) {
	const dot = site.state === "up" ? "bg-good" : site.state === "down" ? "bg-bad" : "bg-faint";
	const status = site.state === "down"
		? '<span class="text-bad">' + escapeHtml(site.status ? "HTTP " + site.status : site.error || "no response") + " · " + ago(site.stateSince) + "</span>"
		: '<span class="' + latencyClass(site.ms) + '">' + (site.ms == null ? "–" : Math.round(site.ms) + " ms") + "</span>";
	const removeLabel = armed === site.id ? "remove?" : "×";
	const removeClass = armed === site.id ? "text-bad" : "text-faint hover:text-bad";
	return '<li class="flex items-center gap-4 px-4 py-3" data-id="' + site.id + '">' +
		'<span class="size-2 shrink-0 rounded-full ' + dot + '"></span>' +
		'<div class="min-w-0 flex-1">' +
			'<a href="' + escapeHtml(site.url) + '" target="_blank" rel="noreferrer" class="block truncate text-text hover:text-accent focus:text-accent focus:outline-none">' + escapeHtml(site.host) + "</a>" +
			'<span class="block truncate text-faint">' + escapeHtml(site.hosting || "hosting unknown") + "</span>" +
		"</div>" +
		'<div class="hidden sm:block">' + sparkline(site.recentMs) + "</div>" +
		'<div class="w-24 text-right">' + status + "</div>" +
		'<div class="hidden w-28 text-right md:block"><span class="' + uptimeClass(site.uptimeDay) + '">' + (site.uptimeDay == null ? "–" : site.uptimeDay + "%") + '</span> <span class="text-faint">24h</span></div>' +
		'<button type="button" data-remove="' + site.id + '" class="w-16 shrink-0 text-right ' + removeClass + ' focus:text-bad focus:outline-none">' + removeLabel + "</button>" +
	"</li>";
}

function render() {
	const up = sites.filter((site) => site.state === "up").length;
	const down = sites.filter((site) => site.state === "down").length;
	summary.innerHTML = '<span class="text-good">' + up + " up</span>" +
		(down ? ' · <span class="text-bad">' + down + " down</span>" : "") +
		' · <span class="text-faint">' + (window.checkedAt ? "checked " + ago(window.checkedAt) : "waiting for first check") + "</span>";
	const ordered = [...sites].sort((a, b) => (a.state === "down") === (b.state === "down") ? a.host.localeCompare(b.host) : a.state === "down" ? -1 : 1);
	list.innerHTML = ordered.length ? ordered.map(row).join("") : '<li class="px-4 py-6 text-faint">no sites yet</li>';
}

async function load() {
	try {
		const response = await fetch("/api/status", { credentials: "same-origin" });
		if (!response.ok) throw new Error(response.status);
		const data = await response.json();
		sites = data.sites;
		window.checkedAt = data.checkedAt;
		render();
	} catch (error) {
		summary.textContent = "could not load status (" + error.message + ")";
	}
}

form.addEventListener("submit", async (event) => {
	event.preventDefault();
	const value = input.value.trim();
	if (!value) return;
	addError.textContent = "";
	const optimistic = { id: "new-" + Date.now(), url: value, host: value.replace(/^https?:\/\//, "").replace(/\/.*$/, ""), state: "unknown", recentMs: [], hosting: "checking in the next run" };
	sites = [...sites, optimistic];
	input.value = "";
	render();
	try {
		const response = await fetch("/api/sites", { method: "POST", credentials: "same-origin", headers: { "content-type": "application/json" }, body: JSON.stringify({ url: value }) });
		if (!response.ok) throw new Error((await response.json()).error || "failed");
		await load();
	} catch (error) {
		sites = sites.filter((site) => site !== optimistic);
		addError.textContent = error.message;
		input.value = value;
		render();
	}
});

list.addEventListener("click", async (event) => {
	const button = event.target.closest("[data-remove]");
	if (!button) return;
	const id = Number(button.dataset.remove);
	if (armed !== id) {
		armed = id;
		render();
		list.querySelector('[data-remove="' + id + '"]')?.focus();
		return;
	}
	armed = null;
	const removed = sites.find((site) => site.id === id);
	sites = sites.filter((site) => site.id !== id);
	render();
	try {
		const response = await fetch("/api/sites/" + id, { method: "DELETE", credentials: "same-origin" });
		if (!response.ok) throw new Error("failed");
	} catch {
		if (removed) sites = [...sites, removed];
		summary.innerHTML = '<span class="text-bad">could not remove ' + escapeHtml(removed?.host) + "</span>";
		render();
	}
});

document.addEventListener("keydown", (event) => {
	if (event.key === "Escape") {
		if (armed !== null) {
			armed = null;
			render();
		}
		if (document.activeElement === input) {
			input.value = "";
			addError.textContent = "";
			input.blur();
		}
		return;
	}
	if (event.key === "a" && document.activeElement !== input && !event.metaKey && !event.ctrlKey && !event.altKey) {
		event.preventDefault();
		input.focus();
	}
});

load();
setInterval(load, 60_000);
</script>
</body>
</html>`;

/**
 * @name statusPage
 * @description Returns the HTML of the uptime status page. The page loads its
 * data from /api/status with the login cookie.
 *
 * @example
 * return html(statusPage())
 */
export function statusPage() {
	return PAGE;
}

/**
 * @name lockedPage
 * @description Returns the HTML shown when the status page is opened without
 * a valid key.
 *
 * @example
 * return html(lockedPage(), 401)
 */
export function lockedPage() {
	return `<!doctype html><html lang="en" class="bg-[#0f0f14]"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Uptime</title>
<script src="https://cdn.jsdelivr.net/npm/@tailwindcss/browser@4.1.11"></script></head>
<body class="grid min-h-screen place-items-center bg-[#0f0f14] font-mono text-sm text-[#737aa2]">
<p>open this page from <code class="text-[#c0caf5]">ping</code> in your terminal to sign in</p></body></html>`;
}
