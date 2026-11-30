async function run() {
	const rig = window.__rig
	const app = window.__rigApp
	const probe = window.__layoutProbe
	const captures = []

	await rig.whenReady()
	await rig.sleep(2000)

	for (const name of Object.keys(app.interactions || {})) {
		if (!rig.wants(name)) continue
		const watchMs = (app.interactions[name].watchMs ?? 450) + 250
		for (let pass = 0; pass < 2; pass += 1) {
			await rig.stage(name, pass)
			const fromSlow = probe.slow.length
			const before = JSON.parse(JSON.stringify(probe.totals))
			const start = performance.now()
			rig.fire(name)
			const sync = Math.round(performance.now() - start)
			await rig.sleep(watchMs)
			const totals = {}
			for (const [call, entry] of Object.entries(probe.totals)) {
				const prior = before[call] || { n: 0, ms: 0 }
				if (entry.ms - prior.ms < 1) continue
				totals[call] = { n: entry.n - prior.n, ms: Math.round(entry.ms - prior.ms) }
			}
			const slow = probe.slow
				.slice(fromSlow, fromSlow + 12)
				.map((entry) => ({ ...entry, at: entry.at - Math.round(start) }))
			await rig.unstage(name)
			captures.push({ label: `${name} #${pass}`, sync, totals, slow })
		}
	}

	return JSON.stringify(captures)
}

window.__rigScenario = run
