async function run() {
	const rig = window.__rig
	const app = window.__rigApp
	const report = { w: innerWidth, h: innerHeight, dpr: devicePixelRatio }

	await rig.whenReady()
	await rig.sleep(1500)

	if (rig.wants('idle')) report.idle = await rig.frames(1500)

	for (const name of Object.keys(app.interactions || {})) {
		if (!rig.wants(name)) continue
		report[name] = rig.collect(await rig.sample(name))
	}

	for (const [name, scroll] of Object.entries(app.scrolls || {})) {
		if (!rig.wants(name)) continue
		if (scroll.setup) await scroll.setup(rig)
		const scroller = rig.scrollerOf(scroll.target(rig))
		if (!scroller) {
			report[name] = { error: 'target has no scrollable ancestor' }
			continue
		}
		const span = scroller.scrollHeight - scroller.clientHeight
		const speed = scroll.speed ?? 0.9
		report[name] = await rig.frames(scroll.ms ?? 2500, (elapsed) => {
			scroller.scrollTop = Math.abs(((elapsed * speed) % (span * 2)) - span)
		})
		scroller.scrollTop = 0
		await rig.settle()
	}

	report.errors = window.__rigState.errors.slice(0, 5)
	return JSON.stringify(report)
}

window.__rigScenario = run
