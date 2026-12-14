package app

import (
	"secrets/internal/modules/vault"
	"secrets/internal/store"
	"secrets/internal/tui/core/config"
	"secrets/internal/tui/core/registry"
)

type Deps struct {
	Config config.Config
	Store  *store.Store
}

func Modules(deps Deps) []registry.Module {
	return []registry.Module{
		vault.New(deps.Store),
	}
}
