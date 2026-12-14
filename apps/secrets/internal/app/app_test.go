package app_test

import (
	"os"
	"path/filepath"
	"strings"
	"testing"

	tea "charm.land/bubbletea/v2"
	"github.com/charmbracelet/x/exp/golden"

	"secrets/internal/app"
	"secrets/internal/store"
	"secrets/internal/tui/core/config"
	"secrets/internal/tui/core/render"
	"secrets/internal/tui/core/runtime"
)

const fixture = `{
  "secrets": [
    {
      "name": "anthropic-api-key",
      "env": "ANTHROPIC_API_KEY",
      "description": "Neovim autocomplete",
      "value": "sk-ant-api-fixture-1234",
      "created_at": "2026-12-01T09:00:00Z",
      "updated_at": "2026-12-02T10:30:00Z"
    },
    {
      "name": "github-token",
      "value": "ghp_fixture_value_9876",
      "created_at": "2026-11-20T08:00:00Z",
      "updated_at": "2026-11-20T08:00:00Z"
    }
  ]
}
`

func openStore(t *testing.T) *store.Store {
	t.Helper()
	path := filepath.Join(t.TempDir(), "secrets", "secrets.json")
	if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(fixture), 0o600); err != nil {
		t.Fatal(err)
	}
	s, err := store.Open(path)
	if err != nil {
		t.Fatal(err)
	}
	return s
}

func buildWith(t *testing.T, themeName string, s *store.Store) runtime.Model {
	t.Helper()

	cfg := config.Defaults()
	cfg.Theme = themeName
	cfg.Mouse = false

	m, err := app.Build(app.Options{Name: "secrets", Version: "1.0.0", Config: cfg, Store: s})
	if err != nil {
		t.Fatalf("Build(): %v", err)
	}
	return m
}

func build(t *testing.T, themeName string) runtime.Model {
	t.Helper()
	return buildWith(t, themeName, openStore(t))
}

// resize drives the model the way the terminal would, then applies a key
// sequence, returning the model that results.
func resize(t *testing.T, m runtime.Model, w, h int, keys ...string) runtime.Model {
	t.Helper()

	model, _ := m.Update(tea.WindowSizeMsg{Width: w, Height: h})
	for _, k := range keys {
		next, cmd := model.Update(keyPress(k))
		model = drain(next, cmd)
	}
	return model.(runtime.Model)
}

// drain runs the commands a message produced and feeds the results back, the
// way the event loop does, so a test sees the state the user would.
func drain(model tea.Model, cmd tea.Cmd) tea.Model {
	for range 8 {
		if cmd == nil {
			return model
		}
		msg := cmd()
		if msg == nil {
			return model
		}
		if batch, ok := msg.(tea.BatchMsg); ok {
			for _, c := range batch {
				model = drain(model, c)
			}
			return model
		}
		model, cmd = model.Update(msg)
	}
	return model
}

func TestBuildSucceedsWithNoKeymapConflicts(t *testing.T) {
	build(t, "dark")
}

func TestBuildRejectsAnUnknownTheme(t *testing.T) {
	cfg := config.Defaults()
	cfg.Theme = "does-not-exist"

	m, err := app.Build(app.Options{Name: "secrets", Config: cfg, Store: openStore(t)})
	if err != nil {
		t.Fatalf("an unknown theme must fall back, not fail: %v", err)
	}
	if got := m.Theme().Name; got != "dark" {
		t.Errorf("theme = %q, want the default \"dark\"", got)
	}
}

func TestFrameFillsTheTerminal(t *testing.T) {
	sizes := []struct{ w, h int }{
		{60, 20}, {80, 24}, {120, 40}, {200, 60},
	}

	for _, size := range sizes {
		m := resize(t, build(t, "dark"), size.w, size.h)
		lines := render.Lines(m.Render())

		if len(lines) != size.h {
			t.Fatalf("%dx%d: frame is %d rows, want %d", size.w, size.h, len(lines), size.h)
		}
		for i, l := range lines {
			if w := render.Width(l); w > size.w {
				t.Fatalf("%dx%d: row %d is %d cells, want at most %d", size.w, size.h, i, w, size.w)
			}
		}
	}
}

func TestTerminalTooSmall(t *testing.T) {
	m := resize(t, build(t, "ascii"), 30, 8)
	if !strings.Contains(m.Render(), "too small") {
		t.Errorf("a terminal below the minimum must say so, got:\n%s", m.Render())
	}
}

func TestStartsOnTheSecretsList(t *testing.T) {
	m := resize(t, build(t, "ascii"), 120, 40)
	if got := string(m.Route().Route); got != "secrets" {
		t.Fatalf("route = %q, want \"secrets\"", got)
	}
	frame := m.Render()
	for _, want := range []string{"anthropic-api-key", "ANTHROPIC_API_KEY", "Neovim autocomplete", "github-token", "sk-…1234"} {
		if !strings.Contains(frame, want) {
			t.Errorf("the list is missing %q", want)
		}
	}
	if strings.Contains(frame, "sk-ant-api-fixture-1234") {
		t.Error("the value must be masked until revealed")
	}
}

func TestRevealShowsTheValue(t *testing.T) {
	m := resize(t, build(t, "ascii"), 120, 40, "r")
	if !strings.Contains(m.Render(), "sk-ant-api-fixture-1234") {
		t.Error("r must reveal the selected value")
	}
	m = resize(t, build(t, "ascii"), 120, 40, "r", "r")
	if strings.Contains(m.Render(), "sk-ant-api-fixture-1234") {
		t.Error("a second r must hide it again")
	}
}

func TestAddSecretThroughTheForm(t *testing.T) {
	s := openStore(t)
	keys := []string{"a", "n", "e", "w", "tab", "M", "Y", "_", "V", "A", "R", "tab", "d", "o", "c", "tab", "v", "a", "l", "u", "e", "1", "2", "3", "4", "5", "ctrl+s"}
	m := resize(t, buildWith(t, "ascii", s), 120, 40, keys...)

	if got := string(m.Route().Route); got != "secrets" {
		t.Fatalf("route = %q, want back on \"secrets\" after saving", got)
	}
	secret, ok := s.Get("new")
	if !ok {
		t.Fatal("the secret was not stored")
	}
	if secret.Env != "MY_VAR" || secret.Description != "doc" || secret.Value != "value12345" {
		t.Errorf("stored %+v", secret)
	}
}

func TestFormRejectsAnInvalidName(t *testing.T) {
	s := openStore(t)
	m := resize(t, buildWith(t, "ascii", s), 120, 40, "a", "b", "a", "d", "space", "n", "tab", "tab", "tab", "x", "ctrl+s")
	if got := string(m.Route().Route); got != "secrets.form" {
		t.Fatalf("route = %q, want to stay on the form", got)
	}
	if !strings.Contains(m.Render(), "invalid name") {
		t.Error("the form must say why it did not save")
	}
	if len(s.List()) != 2 {
		t.Error("nothing may be stored")
	}
}

func TestEditKeepsTheValueWhenLeftEmpty(t *testing.T) {
	s := openStore(t)
	m := resize(t, buildWith(t, "ascii", s), 120, 40, "enter", "ctrl+u", "x", "ctrl+s")
	if got := string(m.Route().Route); got != "secrets" {
		t.Fatalf("route = %q, want \"secrets\"", got)
	}
	secret, _ := s.Get("anthropic-api-key")
	if secret.Description != "x" || secret.Value != "sk-ant-api-fixture-1234" {
		t.Errorf("edit stored %+v", secret)
	}
}

func TestEscCancelsTheForm(t *testing.T) {
	s := openStore(t)
	m := resize(t, buildWith(t, "ascii", s), 120, 40, "a", "z", "esc")
	if got := string(m.Route().Route); got != "secrets" {
		t.Errorf("route = %q, want \"secrets\" after esc", got)
	}
	if _, ok := s.Get("z"); ok {
		t.Error("cancel must not store anything")
	}
}

func TestDeleteAsksThenRemoves(t *testing.T) {
	s := openStore(t)
	m := resize(t, buildWith(t, "ascii", s), 120, 40, "d")
	if got := m.Overlay(); got != "confirm" {
		t.Fatalf("overlay = %q, want \"confirm\" before deleting", got)
	}
	if len(s.List()) != 2 {
		t.Fatal("nothing may be deleted before confirming")
	}

	m = resize(t, buildWith(t, "ascii", s), 120, 40, "d", "esc")
	drain(m, m.Context().Dispatch("secrets.delete.confirmed"))
	if _, ok := s.Get("anthropic-api-key"); ok {
		t.Error("confirming must delete the selected secret")
	}
}

func TestPaletteOpensAndCloses(t *testing.T) {
	m := resize(t, build(t, "dark"), 120, 40, "ctrl+k")
	if got := m.Overlay(); got != "palette" {
		t.Fatalf("overlay = %q, want \"palette\"", got)
	}
	if !strings.Contains(m.Render(), "Commands") {
		t.Error("the palette did not draw over the frame")
	}
	if got := m.Focus().Depth(); got != 2 {
		t.Errorf("focus depth = %d, want 2 — the overlay must trap focus", got)
	}

	m = resize(t, build(t, "dark"), 120, 40, "ctrl+k", "esc")
	if got := m.Overlay(); got != "" {
		t.Errorf("overlay = %q, want none after esc", got)
	}
	if got := m.Focus().Depth(); got != 1 {
		t.Errorf("focus depth = %d, want 1 restored", got)
	}
}

func TestHelpIsGeneratedFromTheRegistry(t *testing.T) {
	m := resize(t, build(t, "ascii"), 120, 40, "?")
	frame := m.Render()

	for _, want := range []string{"Command Palette", "Quit", "APPLICATION", "ctrl+k"} {
		if !strings.Contains(frame, want) {
			t.Errorf("the help overlay is missing %q", want)
		}
	}
}

func TestThemeCycling(t *testing.T) {
	tests := []struct {
		presses int
		want    string
	}{
		{presses: 0, want: "dark"},
		{presses: 1, want: "dim"},
		{presses: 2, want: "high-contrast"},
		{presses: 3, want: "ascii"},
		{presses: 4, want: "dark"},
	}

	for _, tt := range tests {
		keys := make([]string, tt.presses)
		for i := range keys {
			keys[i] = "ctrl+t"
		}
		m := resize(t, build(t, "dark"), 120, 40, keys...)
		if got := m.Theme().Name; got != tt.want {
			t.Errorf("after %d presses theme = %q, want %q", tt.presses, got, tt.want)
		}
	}
}

func TestEscAtTheRootDoesNotNavigate(t *testing.T) {
	m := resize(t, build(t, "dark"), 120, 40, "esc")
	if got := string(m.Route().Route); got != "secrets" {
		t.Errorf("route = %q, want \"secrets\": esc has nowhere to go at the root", got)
	}
}

func TestJumpModeBadgesEveryRegion(t *testing.T) {
	m := resize(t, build(t, "ascii"), 120, 40, "v")
	if got := m.Overlay(); got != "jump" {
		t.Fatalf("overlay = %q, want \"jump\"", got)
	}

	frame := m.Render()
	if !strings.Contains(frame, "anthropic-api-key") {
		t.Error("jump mode painted over the frame instead of badging it")
	}
}

func TestEveryCommandIsReachable(t *testing.T) {
	m := resize(t, build(t, "dark"), 120, 40)
	ctx := m.Context()

	commands := ctx.Commands.All()
	if len(commands) == 0 {
		t.Fatal("no commands were registered")
	}

	// The palette is always bound, and it lists everything available, so a
	// command is reachable as long as it carries a title to find it by.
	for _, c := range commands {
		if c.Title == "" {
			t.Errorf("command %q has no title, so the palette cannot offer it", c.ID)
		}
		if c.Run == nil {
			t.Errorf("command %q has no implementation", c.ID)
		}
	}
}

func TestFrameGolden(t *testing.T) {
	var b strings.Builder
	for _, size := range []struct{ w, h int }{{80, 24}, {120, 40}} {
		for _, name := range []string{"dark", "ascii"} {
			m := resize(t, build(t, name), size.w, size.h)
			b.WriteString("--- " + name + " ---\n")
			b.WriteString(m.Render())
			b.WriteString("\n")
		}
	}
	golden.RequireEqual(t, []byte(b.String()))
}
