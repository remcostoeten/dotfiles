try {
	window.__DORA_CAPTURE_MODE = true
	localStorage.setItem('dora_perf_fixtures', '1')
	localStorage.setItem('dora_has_seen_scroll_hint', 'true')
	localStorage.setItem('dora_onboarding_tour_completed', '1')
	sessionStorage.setItem('dora_demo_notice_dismissed', 'true')
} catch (error) {
	console.warn('[rig] storage unavailable', error)
}

const select = {
	cell: '[data-cell-key="0:1"]',
	grid: 'table[role="grid"]',
	tree: '[role="tree"]',
	editor: '.monaco-editor',
	dialog: '[role="dialog"]',
	menu: '[role="menu"]',
	connectionTrigger: 'button[aria-label^="Change database connection"]',
	tableItem: (name) => `[role="treeitem"][aria-label^="${name},"]`,
	navItem: (label) => `[role="menuitem"][aria-label="${label}"]`
}

async function openConnectionMenu(rig) {
	rig.press(select.connectionTrigger)
	await rig.waitFor(() => document.querySelector(select.menu) !== null, 3000)
	await rig.sleep(300)
}

async function closeMenus(rig) {
	rig.key('Escape')
	await rig.waitFor(() => document.querySelector(select.menu) === null, 3000)
	await rig.settle()
}

window.__rigApp = {
	ready: () => document.querySelector(select.cell) !== null,

	interactions: {
		tableSwitchCached: {
			async setup(rig) {
				for (const name of ['perf_accounts', 'perf_regions']) {
					rig.click(select.tableItem(name))
					await rig.sleep(900)
				}
			},
			before: (rig) => rig.text(select.cell),
			action: (rig, _previous, index) =>
				rig.click(select.tableItem(index % 2 ? 'perf_regions' : 'perf_accounts')),
			done: (rig, previous) => rig.text(select.cell) !== previous && rig.text(select.cell) !== '',
			samples: 20,
			warmup: 2
		},
		viewToConsole: {
			action: (rig) => rig.click(select.navItem('SQL Console')),
			done: (rig) => rig.isVisible(select.editor),
			async after(rig) {
				rig.click(select.navItem('Data Viewer'))
				await rig.waitFor(() => rig.isVisible(select.cell), 3000)
				await rig.sleep(400)
			}
		},
		connectionMenuOpen: {
			action: (rig) => rig.press(select.connectionTrigger),
			done: () => document.querySelector(select.menu) !== null,
			after: closeMenus,
			samples: 6
		},
		connectionMenuClose: {
			before: openConnectionMenu,
			action: (rig) => rig.key('Escape'),
			done: () => document.querySelector(select.menu) === null,
			samples: 6
		},
		addConnectionOpen: {
			before: openConnectionMenu,
			action: (rig) => rig.click(rig.byText('[role="menu"] [role="menuitem"]', 'Add connection')),
			done: () => document.querySelector(select.dialog) !== null,
			async after(rig) {
				rig.key('Escape')
				await rig.waitFor(() => document.querySelector(select.dialog) === null, 3000)
				await closeMenus(rig)
			},
			samples: 5,
			watchMs: 700
		}
	},

	scrolls: {
		gridScroll: {
			async setup(rig) {
				rig.click(select.tableItem('perf_events'))
				await rig.sleep(900)
			},
			target: () => document.querySelector(select.grid)
		},
		sidebarScroll: {
			target: () => document.querySelector(select.tree),
			speed: 1.2
		}
	}
}
