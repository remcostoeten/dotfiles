package vault

import (
	"strconv"
	"strings"

	tea "charm.land/bubbletea/v2"

	"secrets/internal/store"
	"secrets/internal/tui/core/registry"
	"secrets/internal/tui/core/render"
	"secrets/internal/tui/focus"
	"secrets/internal/tui/kernel"
	"secrets/internal/tui/layout"
	"secrets/internal/tui/ui"
)

const (
	regionTable   kernel.ID = "secrets.table"
	regionDetails kernel.ID = "secrets.details"
	timeFormat              = "2006-01-02 15:04"
)

type listView struct {
	store   *store.Store
	state   *state
	table   ui.Table
	names   []string
	version int
	rects   map[kernel.ID]kernel.Rect
}

func newList(s *store.Store, st *state) *listView {
	columns := []ui.Column{
		{Title: "NAME", Width: layout.Flex(2)},
		{Title: "ENV", Width: layout.Flex(2)},
		{Title: "UPDATED", Width: layout.Fixed(16)},
		{Title: "DESCRIPTION", Width: layout.Flex(3)},
	}
	v := &listView{store: s, state: st, table: ui.NewTable(columns, nil), version: -1, rects: map[kernel.ID]kernel.Rect{}}
	return v.sync()
}

func (v *listView) sync() *listView {
	if v.version == v.store.Version() {
		return v
	}
	secrets := v.store.List()
	rows := make([][]string, len(secrets))
	names := make([]string, len(secrets))
	for i, secret := range secrets {
		names[i] = secret.Name
		rows[i] = []string{secret.Name, dash(secret.Env), secret.UpdatedAt.Local().Format(timeFormat), secret.Description}
	}
	v.names = names
	v.table = v.table.SetRows(rows)
	v.version = v.store.Version()
	v.selectCurrent()
	return v
}

func (v *listView) selectCurrent() {
	v.state.selected = ""
	if row, ok := v.table.Selected(); ok && len(row) > 0 {
		v.state.selected = row[0]
	}
}

func (v *listView) Init() tea.Cmd {
	return nil
}

func (v *listView) FocusRegions() []focus.Region {
	return []focus.Region{
		{ID: regionTable, Order: 1, Label: "Secrets", JumpKey: 's'},
	}
}

func (v *listView) RegionRects(kernel.Rect) map[kernel.ID]kernel.Rect {
	return v.rects
}

func (v *listView) Update(ctx registry.Context, msg tea.Msg) (registry.View, tea.Cmd) {
	next := *v
	next.sync()
	next.table.Focused = true
	next.table, _ = next.table.Update(msg)
	next.selectCurrent()
	return &next, nil
}

func (v *listView) Render(rc render.Context) string {
	v.sync()
	area := rc.Rect
	rows := layout.Rows(area, layout.Flex(1), layout.Fixed(10))
	v.rects[regionTable] = rows[0]
	v.rects[regionDetails] = rows[1]

	var tableContent string
	if len(v.names) == 0 {
		tableContent = ui.EmptyState{
			Title: "No secrets yet",
			Hint:  "press a to add one",
		}.Render(rc.For(inner(rows[0])))
	} else {
		table := v.table.SetHeight(inner(rows[0]).Height)
		table.Focused = true
		tableContent = table.Render(rc.For(inner(rows[0])))
	}

	return render.Compose(area,
		render.At(rows[0], ui.Panel{
			Title:    "Secrets",
			Subtitle: count(len(v.names)),
			Focused:  true,
			Scroll:   v.table.ScrollPos(),
			Content:  tableContent,
		}.Render(rc.For(rows[0]))),
		render.At(rows[1], ui.Panel{
			Title:   "Details",
			Content: v.details(rc.For(inner(rows[1]))),
		}.Render(rc.For(rows[1]))),
	)
}

func (v *listView) details(rc render.Context) string {
	st := rc.Styles()
	secret, ok := v.store.Get(v.state.selected)
	if !ok {
		return st.Subtle.Render("Select a secret to see its details. Stored in " + v.store.Path())
	}

	value := store.Mask(secret.Value)
	valueStyle := st.Base
	if v.state.revealed == secret.Name {
		value = secret.Value
		valueStyle = st.Warning
	}

	lines := []struct {
		label string
		value string
		style func(...string) string
	}{
		{"Name", secret.Name, st.Accent.Render},
		{"Env var", dash(secret.Env), st.Base.Render},
		{"Description", dash(secret.Description), st.Base.Render},
		{"Value", value, valueStyle.Render},
		{"Created", secret.CreatedAt.Local().Format(timeFormat), st.Subtle.Render},
		{"Updated", secret.UpdatedAt.Local().Format(timeFormat), st.Subtle.Render},
	}
	out := make([]string, 0, len(lines))
	for _, line := range lines {
		label := st.Muted.Render(render.Fit(line.label, 13, render.Left, ""))
		out = append(out, label+line.style(render.Truncate(line.value, max(0, rc.Rect.Width-13), rc.Glyphs.Ellipsis)))
	}
	return strings.Join(out, "\n")
}

func inner(r kernel.Rect) kernel.Rect {
	return r.Inset(1).InsetXY(1, 0)
}

func dash(s string) string {
	if s == "" {
		return "-"
	}
	return s
}

func count(n int) string {
	if n == 1 {
		return "1 secret"
	}
	return strconv.Itoa(n) + " secrets"
}
