const port = process.env.INSPECTOR_PORT || '9333'
const scenarioNames = (process.argv[2] || 'idle').split(',')
const minimumMs = Number(process.env.RIG_MIN_MS || 4)
const RENDERING = ['Layout', 'RecalculateStyles', 'Paint', 'Composite']

const pending = new Map()
const events = []
let nextId = 1
let targetId = null

function sleep(ms) {
	return new Promise((resolve) => setTimeout(resolve, ms))
}

function connect() {
	return new Promise((resolve, reject) => {
		const socket = new WebSocket(`ws://127.0.0.1:${port}/socket/1/1/WebPage`)
		socket.addEventListener('open', () => resolve(socket))
		socket.addEventListener('error', () => reject(new Error('inspector socket failed')))
	})
}

const socket = await connect()

socket.addEventListener('message', (message) => {
	const outer = JSON.parse(message.data)
	if (outer.method === 'Target.targetCreated') {
		targetId = outer.params.targetInfo.targetId
		return
	}
	if (outer.method !== 'Target.dispatchMessageFromTarget') return
	const inner = JSON.parse(outer.params.message)
	const waiter = inner.id ? pending.get(inner.id) : undefined
	if (waiter) {
		pending.delete(inner.id)
		if (inner.error) waiter.reject(new Error(JSON.stringify(inner.error)))
		else waiter.resolve(inner.result)
		return
	}
	if (inner.method) events.push(inner)
})

function send(method, params = {}) {
	const id = nextId++
	const message = JSON.stringify({ id, method, params })
	const envelope = {
		id: nextId++,
		method: 'Target.sendMessageToTarget',
		params: { targetId, message }
	}
	return new Promise((resolve, reject) => {
		pending.set(id, { resolve, reject })
		socket.send(JSON.stringify(envelope))
	})
}

async function evaluate(expression) {
	const reply = await send('Runtime.evaluate', {
		expression,
		returnByValue: true,
		emulateUserGesture: true
	})
	if (reply.wasThrown)
		throw new Error(`page threw: ${JSON.stringify(reply.result).slice(0, 300)}`)
	return reply.result.value
}

function flatten(record, depth, parentType, flat) {
	const duration = record.endTime === undefined ? 0 : (record.endTime - record.startTime) * 1000
	let childTime = 0
	for (const child of record.children || []) {
		childTime += flatten(child, depth + 1, record.type, flat)
	}
	flat.push({
		type: record.type,
		start: record.startTime,
		duration,
		self: Math.max(0, duration - childTime),
		depth,
		parentType,
		data: record.data,
		stack: record.stackTrace
	})
	return duration
}

function frameLabel(frame) {
	const file = (frame.url || '').split('/').pop() || ''
	return `${frame.functionName || frame.name || '(anon)'}@${file}:${frame.lineNumber ?? frame.line}`
}

function clipLabel(data) {
	const clip = data && data.clip
	if (!clip) return ''
	const width = Math.round(clip[2] - clip[0])
	const height = Math.round(clip[5] - clip[1])
	return ` clip=${width}x${height}@${Math.round(clip[0])},${Math.round(clip[1])}`
}

function printRecords(records) {
	const byType = new Map()
	for (const record of records) {
		const entry = byType.get(record.type) || { count: 0, self: 0 }
		entry.count += 1
		entry.self += record.self
		byType.set(record.type, entry)
	}
	const summary = [...byType.entries()]
		.filter(([, entry]) => entry.self >= 0.5)
		.sort((a, b) => b[1].self - a[1].self)
		.map(([type, entry]) => `${type}×${entry.count}=${entry.self.toFixed(0)}ms`)
	console.log(`  self time by record: ${summary.join('  ')}`)

	const origin = Math.min(...records.map((record) => record.start))
	const heavy = records
		.filter((record) => RENDERING.includes(record.type) && record.duration >= minimumMs)
		.sort((a, b) => a.start - b.start)
	for (const record of heavy.slice(0, 30)) {
		const at = ((record.start - origin) * 1000).toFixed(0).padStart(4)
		const forced = record.depth > 0 ? ` FORCED inside ${record.parentType}` : ''
		const frames = Array.isArray(record.stack) ? record.stack : (record.stack?.callFrames ?? [])
		const stack = frames.slice(0, 4).map(frameLabel).join(' < ')
		console.log(
			`    t+${at}ms ${record.type.padEnd(18)} ${record.duration.toFixed(1).padStart(6)}ms${forced}${clipLabel(record.data)} ${stack}`
		)
	}
}

function printSamples(samples) {
	const traces = samples.stackTraces
	const selfMs = new Map()
	for (const trace of traces) {
		const top = trace.stackFrames[0]
		if (!top) continue
		const label = `${top.name || '(anon)'}@${(top.url || '').split('/').pop()}:${top.line}`
		selfMs.set(label, (selfMs.get(label) || 0) + 1)
	}
	const top = [...selfMs.entries()]
		.sort((a, b) => b[1] - a[1])
		.slice(0, 14)
		.map(([label, ms]) => `${label}=${ms}ms`)
	console.log(`  JS: about ${traces.length} ms sampled; top self: ${top.join('  ')}`)
}

async function profile(label, action, waitMs) {
	events.length = 0
	await send('ScriptProfiler.startTracking', { includeSamples: true })
	await send('Timeline.start', { maxCallStackDepth: 12 })
	await sleep(120)
	await evaluate(action)
	await sleep(waitMs)
	await send('Timeline.stop')
	await send('ScriptProfiler.stopTracking')
	await sleep(500)

	const records = []
	let samples = null
	for (const event of events) {
		if (event.method === 'Timeline.eventRecorded')
			flatten(event.params.record, 0, null, records)
		if (event.method === 'ScriptProfiler.trackingComplete') samples = event.params.samples
	}
	console.log(`\n### ${label}`)
	if (records.length > 0) printRecords(records)
	if (samples?.stackTraces) printSamples(samples)
}

async function prime(action, waitMs) {
	await evaluate(action)
	await sleep(waitMs)
}

async function settled(expression) {
	await evaluate(
		`window.__rigPending = 'pending'; void (${expression}).then(() => { window.__rigPending = 'done' }, (error) => { window.__rigPending = 'failed: ' + error })`
	)
	for (let attempt = 0; attempt < 200; attempt += 1) {
		const value = await evaluate('window.__rigPending')
		if (value === 'done') return
		if (value !== 'pending') throw new Error(String(value))
		await sleep(100)
	}
	throw new Error(`timed out waiting for ${expression}`)
}

async function profileInteraction(name) {
	const quoted = JSON.stringify(name)
	const watchMs = await evaluate(`window.__rigApp.interactions[${quoted}]?.watchMs ?? 450`)
	const repeats = Number(process.env.RIG_REPEAT || 2)
	for (let pass = 0; pass <= repeats; pass += 1) {
		await settled(`window.__rig.stage(${quoted}, ${pass})`)
		if (pass === 0) await prime(`window.__rig.fire(${quoted})`, watchMs + 300)
		else await profile(`${name} #${pass}`, `window.__rig.fire(${quoted})`, watchMs + 300)
		await settled(`window.__rig.unstage(${quoted})`)
		await sleep(300)
	}
}

async function profileScroll(name) {
	const quoted = JSON.stringify(name)
	await settled(
		`(async () => { const scroll = window.__rigApp.scrolls[${quoted}]; if (scroll.setup) await scroll.setup(window.__rig) })()`
	)
	await sleep(800)
	await profile(
		`scroll ${name} 1.2s`,
		`(() => {
			const scroll = window.__rigApp.scrolls[${quoted}]
			const scroller = window.__rig.scrollerOf(scroll.target(window.__rig))
			const span = scroller.scrollHeight - scroller.clientHeight
			const start = performance.now()
			function tick(now) {
				scroller.scrollTop = ((now - start) * (scroll.speed ?? 0.9)) % span
				if (now - start < 1200) requestAnimationFrame(tick)
			}
			requestAnimationFrame(tick)
		})()`,
		1500
	)
}

async function profileCustom() {
	if (process.env.RIG_SETUP)
		await prime(process.env.RIG_SETUP, Number(process.env.RIG_SETUP_WAIT || 1000))
	const repeats = Number(process.env.RIG_REPEAT || 2)
	for (let index = 0; index < repeats; index += 1) {
		await profile(`custom #${index}`, process.env.RIG_ACTION, Number(process.env.RIG_WAIT || 800))
		if (process.env.RIG_RESET)
			await prime(process.env.RIG_RESET, Number(process.env.RIG_RESET_WAIT || 800))
	}
}

for (let attempt = 0; attempt < 50 && !targetId; attempt += 1) await sleep(100)
if (!targetId) {
	console.error('The inspector did not announce a page target')
	process.exit(1)
}

// WebKit only starts the clock behind record timestamps once these domains are enabled.
for (const method of [
	'Inspector.enable',
	'Inspector.initialized',
	'Page.enable',
	'Debugger.enable'
]) {
	await send(method).catch(() => undefined)
}
await send('Timeline.enable')

for (const name of scenarioNames) {
	try {
		if (name === 'idle') await profile('idle 1s', 'undefined', 1000)
		else if (name === 'custom') await profileCustom()
		else if (name.startsWith('scroll:')) await profileScroll(name.slice(7))
		else await profileInteraction(name)
	} catch (error) {
		console.error(`${name}: ${error.message}`)
	}
}
socket.close()
process.exit(0)
