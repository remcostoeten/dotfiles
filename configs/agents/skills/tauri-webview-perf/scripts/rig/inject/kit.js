;(function installRigKit() {
	if (window.top !== window) return

	const state = { commits: [], errors: [] }
	window.__rigState = state
	window.addEventListener('error', (event) => state.errors.push(String(event.message)))

	let nextRendererId = 0
	const renderers = new Map()
	Object.defineProperty(window, '__REACT_DEVTOOLS_GLOBAL_HOOK__', {
		value: {
			renderers,
			supportsFiber: true,
			isDisabled: false,
			inject(renderer) {
				nextRendererId += 1
				renderers.set(nextRendererId, renderer)
				return nextRendererId
			},
			onCommitFiberRoot() {
				state.commits.push(performance.now())
			},
			onPostCommitFiberRoot() {},
			onCommitFiberUnmount() {},
			onScheduleFiberRoot() {},
			checkDCE() {},
			emit() {},
			on() {},
			off() {},
			sub() {
				return () => {}
			},
			getFiberRoots() {
				return new Set()
			}
		},
		configurable: true,
		writable: true
	})

	function frame() {
		return new Promise((resolve) => requestAnimationFrame(() => resolve(performance.now())))
	}

	function sleep(ms) {
		return new Promise((resolve) => setTimeout(resolve, ms))
	}

	function quantile(sorted, fraction) {
		if (sorted.length === 0) return 0
		return sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * fraction))]
	}

	function round(value) {
		return Math.round(value * 10) / 10
	}

	function summarize(samples) {
		const sorted = [...samples].sort((a, b) => a - b)
		return {
			n: samples.length,
			p50: round(quantile(sorted, 0.5)),
			p95: round(quantile(sorted, 0.95)),
			max: round(sorted[sorted.length - 1] ?? 0)
		}
	}

	function resolveNode(target) {
		return typeof target === 'string' ? document.querySelector(target) : target
	}

	async function settle() {
		await frame()
		await frame()
	}

	async function waitFor(test, timeoutMs) {
		const deadline = performance.now() + timeoutMs
		while (performance.now() < deadline) {
			if (test()) return true
			await frame()
		}
		return test()
	}

	function click(target) {
		const node = resolveNode(target)
		if (!(node instanceof HTMLElement)) return false
		node.click()
		return true
	}

	function press(target) {
		const node = resolveNode(target)
		if (!(node instanceof HTMLElement)) return false
		const rect = node.getBoundingClientRect()
		const init = {
			bubbles: true,
			cancelable: true,
			composed: true,
			button: 0,
			buttons: 1,
			clientX: rect.left + rect.width / 2,
			clientY: rect.top + rect.height / 2,
			pointerId: 1,
			pointerType: 'mouse',
			isPrimary: true
		}
		node.dispatchEvent(new PointerEvent('pointerdown', init))
		node.dispatchEvent(new MouseEvent('mousedown', init))
		node.dispatchEvent(new PointerEvent('pointerup', { ...init, buttons: 0 }))
		node.dispatchEvent(new MouseEvent('mouseup', { ...init, buttons: 0 }))
		node.click()
		return true
	}

	function key(name, options) {
		const target = document.activeElement || document.body
		const init = { key: name, bubbles: true, cancelable: true, composed: true, ...options }
		target.dispatchEvent(new KeyboardEvent('keydown', init))
		target.dispatchEvent(new KeyboardEvent('keyup', init))
	}

	function text(selector) {
		return document.querySelector(selector)?.textContent ?? ''
	}

	function scrollerOf(node) {
		let candidate = node
		while (candidate) {
			const overflows = candidate.scrollHeight > candidate.clientHeight + 10
			if (overflows && getComputedStyle(candidate).overflowY !== 'visible') return candidate
			candidate = candidate.parentElement
		}
		return null
	}

	async function interaction(action, done, watchMs, timeoutMs) {
		const commitsBefore = state.commits.length
		const gaps = []
		let watching = true
		let last = performance.now()
		const start = last
		function tick(now) {
			gaps.push(now - last)
			last = now
			if (watching) requestAnimationFrame(tick)
		}
		requestAnimationFrame(tick)
		action()
		const sync = performance.now() - start
		const reached = await waitFor(done, timeoutMs ?? 5000)
		const ready = performance.now() - start
		await settle()
		const painted = performance.now() - start
		const remaining = watchMs - (performance.now() - start)
		if (remaining > 0) await sleep(remaining)
		watching = false
		await frame()
		return {
			sync,
			ready,
			painted,
			commits: state.commits.length - commitsBefore,
			worstGap: Math.max(...gaps.slice(1), 0),
			frames: gaps.length - 1,
			timedOut: !reached
		}
	}

	async function frames(durationMs, perFrame) {
		const deltas = []
		let last = performance.now()
		const start = last
		while (last - start < durationMs) {
			const now = await frame()
			deltas.push(now - last)
			last = now
			if (perFrame) perFrame(now - start)
		}
		const total = deltas.reduce((sum, delta) => sum + delta, 0)
		return { fps: round(1000 / (total / deltas.length)), ...summarize(deltas) }
	}

	function collect(runs) {
		const summary = { timeouts: runs.filter((run) => run.timedOut).length }
		for (const metric of ['sync', 'ready', 'painted', 'worstGap', 'commits']) {
			summary[metric] = summarize(runs.map((run) => run[metric]))
		}
		return summary
	}

	function byText(selector, label) {
		return [...document.querySelectorAll(selector)].find((node) =>
			(node.textContent || '').trim().startsWith(label)
		)
	}

	function spec(name) {
		const found = window.__rigApp?.interactions?.[name]
		if (!found) throw new Error(`rig.app.js defines no interaction named ${name}`)
		return found
	}

	async function sample(name) {
		const entry = spec(name)
		if (entry.setup) await entry.setup(api)
		const warmup = entry.warmup ?? 1
		const runs = []
		for (let index = 0; index < warmup + (entry.samples ?? 8); index += 1) {
			const context = entry.before ? await entry.before(api, index) : undefined
			runs.push(
				await interaction(
					() => entry.action(api, context, index),
					() => entry.done(api, context, index),
					entry.watchMs ?? 450,
					entry.timeoutMs
				)
			)
			if (entry.after) await entry.after(api, context, index)
		}
		return runs.slice(warmup)
	}

	const staged = new Map()

	async function stage(name, index) {
		const entry = spec(name)
		if (index === 0 && entry.setup) await entry.setup(api)
		staged.set(name, {
			index,
			context: entry.before ? await entry.before(api, index) : undefined
		})
	}

	function fire(name) {
		const held = staged.get(name)
		spec(name).action(api, held?.context, held?.index ?? 0)
	}

	async function unstage(name) {
		const entry = spec(name)
		const held = staged.get(name)
		await waitFor(() => entry.done(api, held?.context, held?.index ?? 0), entry.timeoutMs ?? 5000)
		if (entry.after) await entry.after(api, held?.context, held?.index ?? 0)
		staged.delete(name)
	}

	async function whenReady() {
		const ready = window.__rigApp?.ready
		if (!ready) throw new Error('rig.app.js must define window.__rigApp.ready')
		const reached = await waitFor(() => ready(api), 30000)
		if (!reached) throw new Error(`the app never became ready at ${location.href}: ${document.body?.innerText.slice(0, 160)}`)
		await settle()
	}

	function isVisible(selector) {
		const node = document.querySelector(selector)
		return node !== null && node.getBoundingClientRect().width > 0
	}

	function wants(group) {
		const only = (window.__rigOnly || '').split(',').filter(Boolean)
		return only.length === 0 || only.includes(group)
	}

	const api = {
		isVisible,
		wants,
		frame,
		sleep,
		settle,
		waitFor,
		click,
		press,
		key,
		text,
		byText,
		scrollerOf,
		interaction,
		frames,
		collect,
		summarize,
		sample,
		stage,
		fire,
		unstage,
		whenReady
	}
	window.__rig = api
})()
