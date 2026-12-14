// Package app is the composition root. It builds the registrar, lets every
// module write into it, freezes it and hands the result to the runtime.
package app

import (
	"secrets/internal/store"
	"secrets/internal/tui/core/config"
	"secrets/internal/tui/core/registry"
	"secrets/internal/tui/core/runtime"
	"secrets/internal/tui/kernel"
	"secrets/internal/tui/shell"
	"secrets/internal/tui/theme"
	"secrets/internal/tui/theme/themes"
)

// Options configures a build.
type Options struct {
	Name    string
	Version string
	Config  config.Config
	Log     kernel.Logger
	Store   *store.Store
}

// Build assembles the application. Every failure it can detect — a duplicate
// route, a malformed binding, a keymap conflict — is reported here, before a
// single frame is drawn.
func Build(o Options) (runtime.Model, error) {
	if o.Log == nil {
		o.Log = kernel.NopLogger()
	}

	r := registry.NewRegistrar()
	registerGlobals(r)

	deps := Deps{Config: o.Config, Store: o.Store}
	for _, m := range Modules(deps) {
		m.Register(r)
	}

	reg, err := r.Freeze()
	if err != nil {
		return runtime.Model{}, err
	}

	palettes := theme.NewRegistry(themes.All()...)
	for _, t := range reg.Themes() {
		palettes.Add(t)
	}

	return runtime.New(runtime.Options{
		Registry: reg,
		Themes:   palettes,
		Chrome: shell.Chrome{
			Name:     o.Name,
			Version:  o.Version,
			Subtitle: o.Config.Path(),
		},
		Config: o.Config,
		Log:    o.Log,
	})
}
