async function run() {
	const rig = window.__rig
	const report = { w: innerWidth, h: innerHeight, dpr: devicePixelRatio }

	if (window.__rigApp?.ready) await rig.whenReady()
	await rig.sleep(1000)
	report.idle = await rig.frames(1500)

	const box = document.createElement('div')
	box.style.cssText =
		'position:fixed;inset:0;z-index:99999;background:linear-gradient(90deg,#123,#456);opacity:.5;will-change:transform'
	document.body.appendChild(box)
	report.transform = await rig.frames(2000, (elapsed) => {
		box.style.transform = `translateX(${Math.sin(elapsed / 200) * 200}px)`
	})
	box.style.transform = ''
	report.opacity = await rig.frames(2000, (elapsed) => {
		box.style.opacity = String(0.3 + 0.3 * Math.abs(Math.sin(elapsed / 200)))
	})
	box.remove()

	const tall = document.createElement('div')
	tall.style.cssText =
		'position:fixed;inset:0;z-index:99999;overflow:auto;background:#111;color:#ddd;font:13px monospace'
	let html = '<table style="border-collapse:collapse;width:100%">'
	for (let row = 0; row < 600; row += 1) {
		html += '<tr>'
		for (let column = 0; column < 14; column += 1) {
			html += `<td style="border:1px solid #333;padding:6px">row ${row} col ${column}</td>`
		}
		html += '</tr>'
	}
	tall.innerHTML = `${html}</table>`
	document.body.appendChild(tall)
	await rig.frames(300)
	report.scroll = await rig.frames(2000, (elapsed) => {
		tall.scrollTop = elapsed * 0.9
	})
	tall.remove()

	report.errors = window.__rigState.errors.slice(0, 5)
	return JSON.stringify(report)
}

window.__rigScenario = run
