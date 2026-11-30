async function run() {
	const rig = window.__rig
	await rig.whenReady()
	await rig.sleep(Number(window.__rigOnly || 20000))
	return 'held'
}

window.__rigScenario = run
