import { readFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const rig = join(here, '..', 'rig')
const port = process.argv[2]
const scenarioPath = process.argv[3]
const pending = new Map()
let nextId = 1
let targetId = null

function sleep(ms) {
	return new Promise((resolve) => setTimeout(resolve, ms))
}

async function connect() {
	for (let attempt = 0; attempt < 80; attempt += 1) {
		try {
			return await new Promise((resolve, reject) => {
				const socket = new WebSocket(`ws://127.0.0.1:${port}/socket/1/1/WebPage`)
				socket.addEventListener('open', () => resolve(socket))
				socket.addEventListener('error', () => reject(new Error('refused')))
			})
		} catch {
			await sleep(250)
		}
	}
	throw new Error(`no inspector on port ${port}: is it a debug build started with WEBKIT_INSPECTOR_HTTP_SERVER?`)
}

function send(method, params = {}) {
	const id = nextId++
	const envelope = {
		id: nextId++,
		method: 'Target.sendMessageToTarget',
		params: { targetId, message: JSON.stringify({ id, method, params }) }
	}
	return new Promise((resolve, reject) => {
		pending.set(id, { resolve, reject })
		socket.send(JSON.stringify(envelope))
	})
}

async function evaluate(expression) {
	const reply = await send('Runtime.evaluate', { expression, returnByValue: true })
	if (reply.wasThrown) throw new Error(`page threw: ${JSON.stringify(reply.result).slice(0, 300)}`)
	return reply.result.value
}

function injectedSource() {
	let source = readFileSync(join(rig, 'inject', 'kit.js'), 'utf8')
	if (process.env.RIG_APP) source += `\n${readFileSync(process.env.RIG_APP, 'utf8')}`
	if (process.env.RIG_ATTRIB === '1') source += `\n${readFileSync(join(rig, 'inject', 'commits.js'), 'utf8')}`
	if (process.env.RIG_LAYOUT === '1') source += `\n${readFileSync(join(rig, 'inject', 'layout.js'), 'utf8')}`
	return source
}

const socket = await connect()
socket.addEventListener('message', (message) => {
	const outer = JSON.parse(message.data)
	if (outer.method === 'Target.targetCreated') {
		targetId = outer.params.targetInfo.targetId
		return
	}
	if (outer.method === 'Target.targetDestroyed' && outer.params.targetId === targetId) {
		targetId = null
		return
	}
	if (outer.method !== 'Target.dispatchMessageFromTarget') return
	const inner = JSON.parse(outer.params.message)
	const waiter = inner.id ? pending.get(inner.id) : undefined
	if (!waiter) return
	pending.delete(inner.id)
	if (inner.error) waiter.reject(new Error(JSON.stringify(inner.error)))
	else waiter.resolve(inner.result)
})

async function waitForTarget() {
	for (let attempt = 0; attempt < 100 && !targetId; attempt += 1) await sleep(100)
	if (!targetId) {
		console.error('The inspector announced no page target. Connect a few seconds after the window appears.')
		process.exit(1)
	}
}

await waitForTarget()

if (process.env.RIG_MAXIMIZE === '1') {
	await evaluate(
		"window.__TAURI_INTERNALS__.invoke('plugin:window|maximize', { label: 'main' }).catch((error) => console.warn(error))"
	)
	await sleep(2500)
}

// The kit must exist before React loads to count commits, so it is installed
// as a bootstrap script and the page is loaded again.
await send('Page.enable').catch(() => undefined)
await send('Page.setBootstrapScript', { source: injectedSource() })
await send('Page.reload', { ignoreCache: false }).catch(() => undefined)
await sleep(Number(process.env.RIG_RELOAD_WAIT || 3000))
await waitForTarget()
for (let attempt = 0; attempt < 100; attempt += 1) {
	const installed = await evaluate('typeof window.__rig').catch(() => 'undefined')
	if (installed === 'object') break
	await sleep(200)
}

const scenario = readFileSync(scenarioPath, 'utf8')
await evaluate(
	`window.__rigOnly = ${JSON.stringify(process.env.RIG_ONLY || '')}; window.__rigResult = undefined; void (async () => { ${scenario}\nreturn await window.__rigScenario() })().then((value) => { window.__rigResult = { value } }, (error) => { window.__rigResult = { error: String(error) } })`
)

const deadline = Date.now() + Number(process.env.RIG_TIMEOUT_MS || 240000)
while (Date.now() < deadline) {
	await sleep(500)
	const result = await evaluate('window.__rigResult ? JSON.stringify(window.__rigResult) : ""')
	if (!result) continue
	const parsed = JSON.parse(result)
	if (parsed.error) console.log('ERR', parsed.error)
	else console.log('RESULT', parsed.value)
	socket.close()
	process.exit(parsed.error ? 1 : 0)
}
console.log('ERR scenario timed out')
process.exit(1)
