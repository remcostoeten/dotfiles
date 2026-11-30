// Runs at document start, before the app's own scripts. Use the top of the file
// for anything the app must see on boot: fixture flags, dismissed onboarding.
try {
	localStorage.setItem('onboarding_done', '1')
} catch (error) {
	console.warn('[rig] storage unavailable', error)
}

const selectors = {
	firstRow: '[data-row-index="0"]',
	dialog: '[role="dialog"]',
	menu: '[role="menu"]',
	menuTrigger: 'button[aria-label="Open menu"]',
	list: '[role="list"]'
}

function pageLink(title) {
	return `[role="treeitem"][aria-label="${title}"]`
}

window.__rigApp = {
	// True once the first screen is fully usable. Every scenario waits on it.
	ready: () => document.querySelector(selectors.firstRow) !== null,

	// One entry per user-visible action. `action` must be synchronous and is the
	// only part that is timed. `done` says when the DOM shows the result.
	interactions: {
		openPage: {
			// Runs once. Visit both targets so the timed runs hit warm caches.
			async setup(rig) {
				for (const title of ['Roadmap', 'Notes']) {
					rig.click(pageLink(title))
					await rig.sleep(900)
				}
			},
			// Runs before every sample. Its return value reaches action and done.
			before: (rig) => rig.text(selectors.firstRow),
			action: (rig, _previous, index) => rig.click(pageLink(index % 2 ? 'Notes' : 'Roadmap')),
			done: (rig, previous) => {
				const now = rig.text(selectors.firstRow)
				return now !== '' && now !== previous
			},
			samples: 12,
			warmup: 2,
			watchMs: 450
		},
		menuOpen: {
			action: (rig) => rig.press(selectors.menuTrigger),
			done: () => document.querySelector(selectors.menu) !== null,
			// Runs after every sample. Put the app back where `before` expects it.
			async after(rig) {
				rig.key('Escape')
				await rig.waitFor(() => document.querySelector(selectors.menu) === null, 3000)
				await rig.settle()
			}
		},
		menuClose: {
			async before(rig) {
				rig.press(selectors.menuTrigger)
				await rig.waitFor(() => document.querySelector(selectors.menu) !== null, 3000)
				await rig.sleep(300)
			},
			action: (rig) => rig.key('Escape'),
			done: () => document.querySelector(selectors.menu) === null
		}
	},

	// Scripted scrolls for frame pacing. `target` is any element inside the scroller.
	scrolls: {
		listScroll: {
			target: () => document.querySelector(selectors.list),
			speed: 0.9
		}
	}
}
