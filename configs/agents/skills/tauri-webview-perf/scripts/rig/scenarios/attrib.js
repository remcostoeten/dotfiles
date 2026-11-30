async function run() {
	const rig = window.__rig
	const app = window.__rigApp
	const log = window.__commitLog
	const captures = []

	await rig.whenReady()
	await rig.sleep(2000)

	for (const name of Object.keys(app.interactions || {})) {
		if (!rig.wants(name)) continue
		const watchMs = (app.interactions[name].watchMs ?? 450) + 250
		for (let pass = 0; pass < 3; pass += 1) {
			await rig.stage(name, pass)
			const from = log.length
			const start = performance.now()
			rig.fire(name)
			const sync = Math.round(performance.now() - start)
			await rig.sleep(watchMs)
			const commits = log.slice(from).map((entry) => ({
				t: Math.round(entry.at - start),
				ms: entry.total,
				n: entry.count,
				roots: entry.roots,
				top: entry.top,
				error: entry.error
			}))
			await rig.unstage(name)
			if (pass > 0) captures.push({ label: `${name} #${pass}`, sync, commits })
		}
	}

	return JSON.stringify(captures)
}

window.__rigScenario = run
