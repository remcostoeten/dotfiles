package vault

import (
	"strings"

	tea "charm.land/bubbletea/v2"

	"secrets/internal/store"
	"secrets/internal/tui/core/registry"
	"secrets/internal/tui/core/render"
	"secrets/internal/tui/focus"
	"secrets/internal/tui/kernel"
	"secrets/internal/tui/layout"
	navigation "secrets/internal/tui/navigation"
	"secrets/internal/tui/ui"
)

const regionForm kernel.ID = "secrets.form"

const (
	fieldName = iota
	fieldEnv
	fieldDescription
	fieldValue
	fieldCount
)

var fieldLabels = [fieldCount]string{"Name", "Env var", "Description", "Value"}

type saveMsg struct{}

type formView struct {
	store    *store.Store
	editing  string
	fields   [fieldCount]ui.Input
	cursor   int
	revealed bool
	err      string
	rects    map[kernel.ID]kernel.Rect
}

func newForm(s *store.Store, name string) *formView {
	f := &formView{store: s, editing: name, rects: map[kernel.ID]kernel.Rect{}}
	f.fields[fieldName] = ui.NewInput("letters, digits, . - _  (e.g. anthropic-api-key)")
	f.fields[fieldEnv] = ui.NewInput("optional, e.g. ANTHROPIC_API_KEY")
	f.fields[fieldDescription] = ui.NewInput("optional short description")
	f.fields[fieldValue] = ui.NewInput("the secret itself (hidden)")

	if secret, ok := s.Get(name); ok {
		f.fields[fieldName] = f.fields[fieldName].SetValue(secret.Name)
		f.fields[fieldEnv] = f.fields[fieldEnv].SetValue(secret.Env)
		f.fields[fieldDescription] = f.fields[fieldDescription].SetValue(secret.Description)
		f.fields[fieldValue] = ui.NewInput("leave empty to keep " + store.Mask(secret.Value))
		f.cursor = fieldDescription
	}
	return f.focusField()
}

func (f *formView) focusField() *formView {
	for i := range f.fields {
		f.fields[i].Focused = i == f.cursor
	}
	return f
}

func (f *formView) Capturing() bool {
	return true
}

func (f *formView) Init() tea.Cmd {
	return nil
}

func (f *formView) FocusRegions() []focus.Region {
	return []focus.Region{{ID: regionForm, Order: 1, Label: "Form", JumpKey: 'f'}}
}

func (f *formView) RegionRects(kernel.Rect) map[kernel.ID]kernel.Rect {
	return f.rects
}

func (f *formView) Update(_ registry.Context, msg tea.Msg) (registry.View, tea.Cmd) {
	next := *f
	if _, ok := msg.(saveMsg); ok {
		return next.save()
	}

	key, ok := msg.(tea.KeyMsg)
	if !ok {
		return &next, nil
	}
	switch key.String() {
	case "tab", "down":
		next.cursor = (next.cursor + 1) % fieldCount
		return next.focusField(), nil
	case "shift+tab", "up":
		next.cursor = (next.cursor + fieldCount - 1) % fieldCount
		return next.focusField(), nil
	case "enter":
		if next.cursor == fieldCount-1 {
			return next.save()
		}
		next.cursor++
		return next.focusField(), nil
	case "ctrl+r":
		next.revealed = !next.revealed
		return &next, nil
	}

	next.err = ""
	next.fields[next.cursor], _ = next.fields[next.cursor].Update(msg)
	return &next, nil
}

func (f formView) save() (registry.View, tea.Cmd) {
	name := strings.TrimSpace(f.fields[fieldName].Value())
	env := strings.TrimSpace(f.fields[fieldEnv].Value())
	description := strings.TrimSpace(f.fields[fieldDescription].Value())
	value := f.fields[fieldValue].Value()

	var err error
	if f.editing == "" {
		if _, exists := f.store.Get(name); exists {
			f.err = "A secret named " + name + " already exists. Edit it from the list instead."
			return &f, nil
		}
		_, err = f.store.Set(name, value, &env, &description)
	} else {
		_, err = f.store.Update(f.editing, store.Changes{Name: &name, Env: &env, Description: &description, Value: &value})
	}
	if err != nil {
		f.err = err.Error()
		return &f, nil
	}

	verb := "Saved "
	if f.editing != "" {
		verb = "Updated "
	}
	return &f, tea.Batch(
		registry.Notify(ui.Toast{Severity: ui.SeveritySuccess, Text: verb + name}),
		navigation.Pop(),
	)
}

func (f *formView) Render(rc render.Context) string {
	area := rc.Rect
	f.rects[regionForm] = area
	st := rc.Styles()
	body := inner(area)

	constraints := make([]layout.Constraint, 0, fieldCount*2+3)
	for range fieldCount {
		constraints = append(constraints, layout.Fixed(1), layout.Fixed(2))
	}
	constraints = append(constraints, layout.Fixed(1), layout.Fixed(1), layout.Flex(1))
	rows := layout.Rows(body, constraints...)

	blocks := make([]render.Block, 0, fieldCount+2)
	for i := range fieldCount {
		row := rows[i*2]
		labelWidth := 14
		label := st.Muted.Render(render.Fit(fieldLabels[i], labelWidth, render.Left, ""))
		if i == f.cursor {
			label = st.Accent.Render(render.Fit("› "+fieldLabels[i], labelWidth, render.Left, ""))
		}
		fieldRect := kernel.Rect{X: row.X + labelWidth, Y: row.Y, Width: max(0, row.Width-labelWidth), Height: 1}
		field := f.fields[i]
		if i == fieldValue && !f.revealed && field.Value() != "" {
			field = field.SetValue(strings.Repeat("•", len([]rune(field.Value()))))
		}
		blocks = append(blocks, render.At(row, label+field.Render(rc.For(fieldRect))))
	}

	errRow := rows[fieldCount*2]
	if f.err != "" {
		blocks = append(blocks, render.At(errRow, st.Danger.Render(render.Truncate(f.err, errRow.Width, rc.Glyphs.Ellipsis))))
	}
	helpRow := rows[fieldCount*2+1]
	help := "tab/↓ next  shift+tab/↑ previous  enter next or save  ctrl+s save  ctrl+r show value  esc cancel"
	blocks = append(blocks, render.At(helpRow, st.Subtle.Render(render.Truncate(help, helpRow.Width, rc.Glyphs.Ellipsis))))

	title := "Add secret"
	if f.editing != "" {
		title = "Edit " + f.editing
	}
	return ui.Panel{
		Title:   title,
		Focused: true,
		Footer:  []ui.Hint{{Key: "ctrl+s", Label: "Save"}, {Key: "esc", Label: "Cancel"}},
		Content: render.Compose(body, blocks...),
	}.Render(rc)
}
