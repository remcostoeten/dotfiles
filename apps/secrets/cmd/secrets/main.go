package main

import (
	"flag"
	"fmt"
	"os"
	"path/filepath"
	"strings"

	"github.com/charmbracelet/x/term"

	"secrets/internal/app"
	"secrets/internal/cli"
	"secrets/internal/store"
	"secrets/internal/tui/core/config"
	"secrets/internal/tui/core/logging"
	"secrets/internal/tui/core/runtime"
)

const (
	name    = "secrets"
	version = "1.0.0"
)

func main() {
	if cli.Handles(os.Args[1:]) {
		os.Exit(cli.Run(os.Args[1:], cli.IO{
			Stdin:       os.Stdin,
			Stdout:      os.Stdout,
			Stderr:      os.Stderr,
			StdinTTY:    term.IsTerminal(os.Stdin.Fd()),
			StdoutTTY:   term.IsTerminal(os.Stdout.Fd()),
			ReadHidden:  readHidden,
			OpenStore:   func() (*store.Store, error) { return store.Open(store.DefaultPath()) },
			ProgramName: filepath.Base(os.Args[0]),
		}))
	}

	if err := run(); err != nil {
		runtime.RestoreTerminal()
		_, _ = fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func readHidden(prompt string) (string, error) {
	tty, err := os.OpenFile("/dev/tty", os.O_RDWR, 0)
	if err != nil {
		return "", err
	}
	defer func() { _ = tty.Close() }()
	_, _ = fmt.Fprint(tty, prompt)
	value, err := term.ReadPassword(tty.Fd())
	_, _ = fmt.Fprintln(tty)
	return strings.TrimSpace(string(value)), err
}

func run() error {
	themeName := flag.String("theme", "", "palette to start in")
	logLevel := flag.String("log-level", "", "debug, info, warn or error")
	flag.Parse()

	secrets, err := store.Open(store.DefaultPath())
	if err != nil {
		return err
	}

	cfg, err := config.Load(name)
	if err != nil {
		return err
	}
	cfg = cfg.Override(*themeName, *logLevel)

	log, _, closer, err := logging.New(logging.Options{
		Path:  filepath.Join(config.StatePath(name), "app.log"),
		Level: cfg.LogLevel,
	})
	if err != nil {
		_, _ = fmt.Fprintln(os.Stderr, "logging disabled:", err)
	}
	defer func() { _ = closer.Close() }()
	defer runtime.RestoreTerminal()

	model, err := app.Build(app.Options{Name: name, Version: version, Config: cfg, Log: log, Store: secrets})
	if err != nil {
		return err
	}
	return runtime.Run(model)
}
