package vault

import (
	"fmt"

	tea "charm.land/bubbletea/v2"

	"secrets/internal/clipboard"
	"secrets/internal/store"
	"secrets/internal/tui/command"
	"secrets/internal/tui/core/registry"
	"secrets/internal/tui/core/render"
	"secrets/internal/tui/input"
	navigation "secrets/internal/tui/navigation"
	"secrets/internal/tui/shell/overlay"
	"secrets/internal/tui/ui"
)

const (
	routeList navigation.RouteID = "secrets"
	routeForm navigation.RouteID = "secrets.form"
)

type state struct {
	selected string
	revealed string
}

type Module struct {
	store *store.Store
	state *state
	copy  func(string) error
}

func New(s *store.Store) *Module {
	return &Module{store: s, state: &state{}, copy: clipboard.Copy}
}

func (m *Module) ID() registry.ModuleID {
	return "vault"
}

func (m *Module) Register(r *registry.Registrar) {
	r.Route(navigation.Route{ID: routeList, Title: "Secrets", Order: 10},
		func(registry.Context) registry.View { return newList(m.store, m.state) })
	r.Route(navigation.Route{ID: routeForm, Title: "Edit", Order: 11, Hidden: true, Ephemeral: true},
		func(ctx registry.Context) registry.View { return newForm(m.store, ctx.Route.Params.Get("name")) })

	onList := command.OnRoute(string(routeList))
	onForm := command.OnRoute(string(routeForm))
	hasSelection := func(command.Scope) bool { return m.current() != nil }

	commands := []command.Command{
		{
			ID: "secrets.add", Title: "Add Secret", Category: "Secrets",
			Description: "Store a new named secret", Keywords: []string{"new", "create"},
			When: onList,
			Run: func(command.Scope) tea.Cmd {
				return navigation.Push(routeForm, nil)
			},
		},
		{
			ID: "secrets.edit", Title: "Edit Secret", Category: "Secrets",
			Description: "Change the name, env var, description or value",
			When:        command.And(onList, hasSelection),
			Run: func(command.Scope) tea.Cmd {
				return navigation.Push(routeForm, navigation.Params{"name": m.state.selected})
			},
		},
		{
			ID: "secrets.copy", Title: "Copy Value", Category: "Secrets",
			Description: "Copy the selected value to the clipboard",
			When:        command.And(onList, hasSelection),
			Run: func(command.Scope) tea.Cmd {
				return m.copyCmd(false)
			},
		},
		{
			ID: "secrets.copy.env", Title: "Copy as ENV=value", Category: "Secrets",
			Description: "Copy an export-ready line using the secret's env var",
			When:        command.And(onList, hasSelection),
			Run: func(command.Scope) tea.Cmd {
				return m.copyCmd(true)
			},
		},
		{
			ID: "secrets.reveal", Title: "Reveal / Hide Value", Category: "Secrets",
			Description: "Toggle showing the selected value in full",
			When:        command.And(onList, hasSelection),
			Run: func(command.Scope) tea.Cmd {
				if m.state.revealed == m.state.selected {
					m.state.revealed = ""
				} else {
					m.state.revealed = m.state.selected
				}
				return nil
			},
		},
		{
			ID: "secrets.delete", Title: "Delete Secret", Category: "Secrets",
			Description: "Remove the selected secret",
			When:        command.And(onList, hasSelection),
			Dangerous:   true,
			Run: func(command.Scope) tea.Cmd {
				return overlay.Ask("Delete "+m.state.selected, "The value is gone for good (a .bak of the previous file is kept).", "secrets.delete.confirmed", true)
			},
		},
		{
			ID: "secrets.delete.confirmed", Title: "Delete Secret (confirmed)", Category: "Secrets",
			When: command.And(onList, hasSelection),
			Run: func(command.Scope) tea.Cmd {
				name := m.state.selected
				if err := m.store.Remove(name); err != nil {
					return registry.Notify(ui.Toast{Severity: ui.SeverityDanger, Text: err.Error()})
				}
				return registry.Notify(ui.Toast{Severity: ui.SeveritySuccess, Text: "Deleted " + name})
			},
		},
		{
			ID: "secrets.form.save", Title: "Save", Category: "Secrets",
			When: onForm,
			Run: func(command.Scope) tea.Cmd {
				return func() tea.Msg { return saveMsg{} }
			},
		},
		{
			ID: "secrets.form.cancel", Title: "Cancel", Category: "Secrets",
			When: onForm,
			Run: func(command.Scope) tea.Cmd {
				return navigation.Pop()
			},
		},
	}
	for _, c := range commands {
		r.Command(c)
	}

	listKeys := []struct {
		key, command, hint string
		priority           int
	}{
		{"a", "secrets.add", "Add", 99},
		{"enter", "secrets.edit", "Edit", 98},
		{"e", "secrets.edit", "", 0},
		{"y", "secrets.copy", "Copy", 97},
		{"c", "secrets.copy.env", "Copy env", 96},
		{"r", "secrets.reveal", "Reveal", 95},
		{"d", "secrets.delete", "Delete", 94},
	}
	for _, k := range listKeys {
		r.Bind(input.LayerScreen, input.Binding{
			Keys: []string{k.key}, Command: command.ID(k.command),
			When: onList, Hint: k.hint, Priority: k.priority,
		})
	}
	r.Bind(input.LayerCapture, input.Binding{
		Keys: []string{"ctrl+s"}, Command: "secrets.form.save",
		When: onForm, Hint: "Save", Priority: 90,
	})
	r.Bind(input.LayerCapture, input.Binding{
		Keys: []string{"esc"}, Command: "secrets.form.cancel",
		When: onForm, Hint: "Cancel", Priority: 80,
	})

	r.StatusItem(registry.StatusItem{
		Slot: registry.SlotRight, Order: 10,
		Render: func(rc render.Context) string {
			return rc.Styles().StatusLabel.Render(fmt.Sprintf("%d stored", len(m.store.List())))
		},
	})
}

func (m *Module) current() *store.Secret {
	if m.state.selected == "" {
		return nil
	}
	secret, ok := m.store.Get(m.state.selected)
	if !ok {
		return nil
	}
	return &secret
}

func (m *Module) copyCmd(asEnv bool) tea.Cmd {
	secret := m.current()
	if secret == nil {
		return nil
	}
	text, label := secret.Value, "value of "+secret.Name
	if asEnv {
		if secret.Env == "" {
			return registry.Notify(ui.Toast{Severity: ui.SeverityWarning, Text: secret.Name + " has no env var; edit it to add one"})
		}
		text, label = secret.Env+"="+secret.Value, secret.Env+"=…"
	}
	copyFn := m.copy
	return func() tea.Msg {
		if err := copyFn(text); err != nil {
			return registry.ToastMsg{Toast: ui.Toast{Severity: ui.SeverityDanger, Text: err.Error()}}
		}
		return registry.ToastMsg{Toast: ui.Toast{Severity: ui.SeveritySuccess, Text: "Copied " + label}}
	}
}
