package cli

import (
	"errors"
	"fmt"
	"io"
	"strings"
	"text/tabwriter"

	"secrets/internal/store"
)

type IO struct {
	Stdin       io.Reader
	Stdout      io.Writer
	Stderr      io.Writer
	StdinTTY    bool
	StdoutTTY   bool
	ReadHidden  func(prompt string) (string, error)
	OpenStore   func() (*store.Store, error)
	ProgramName string
}

const (
	exitOK    = 0
	exitError = 1
	exitUsage = 2
)

func Handles(args []string) bool {
	if len(args) == 0 {
		return false
	}
	switch args[0] {
	case "list", "ls", "get", "set", "show", "rm", "remove", "help", "-h", "--help", "path":
		return true
	}
	return !strings.HasPrefix(args[0], "-")
}

func Run(args []string, io IO) int {
	if len(args) == 0 {
		return usage(io, exitUsage)
	}
	command, rest := args[0], args[1:]
	if command == "help" || command == "-h" || command == "--help" {
		return usage(io, exitOK)
	}

	s, err := io.OpenStore()
	if err != nil {
		return fail(io, err)
	}

	switch command {
	case "list", "ls":
		return list(io, s)
	case "get":
		return get(io, s, rest)
	case "set":
		return set(io, s, rest)
	case "show":
		return show(io, s, rest)
	case "rm", "remove":
		return remove(io, s, rest)
	case "path":
		_, _ = fmt.Fprintln(io.Stdout, s.Path())
		return exitOK
	}
	_, _ = fmt.Fprintf(io.Stderr, "unknown command %q\n\n", command)
	return usage(io, exitUsage)
}

func list(io IO, s *store.Store) int {
	secrets := s.List()
	if len(secrets) == 0 {
		_, _ = fmt.Fprintf(io.Stderr, "No secrets stored. Add one with: %s set NAME\n", io.ProgramName)
		return exitOK
	}
	w := tabwriter.NewWriter(io.Stdout, 0, 0, 2, ' ', 0)
	_, _ = fmt.Fprintln(w, "NAME\tENV\tUPDATED\tDESCRIPTION")
	for _, secret := range secrets {
		_, _ = fmt.Fprintf(w, "%s\t%s\t%s\t%s\n", secret.Name, orDash(secret.Env), stamp(secret.UpdatedAt.Local().Format("2006-01-02 15:04"), secret.UpdatedAt.IsZero()), secret.Description)
	}
	_ = w.Flush()
	return exitOK
}

func get(io IO, s *store.Store, args []string) int {
	if len(args) != 1 {
		return usageError(io, "get NAME")
	}
	secret, ok := s.Get(args[0])
	if !ok {
		return fail(io, fmt.Errorf("%w: %s", store.ErrNotFound, args[0]))
	}
	_, _ = fmt.Fprint(io.Stdout, secret.Value)
	if io.StdoutTTY {
		_, _ = fmt.Fprintln(io.Stdout)
	}
	return exitOK
}

func set(io IO, s *store.Store, args []string) int {
	var name string
	var env, description *string
	for i := 0; i < len(args); i++ {
		switch args[i] {
		case "-e", "--env", "-d", "--description":
			if i+1 >= len(args) {
				return usageError(io, "set NAME [-e VAR] [-d TEXT]")
			}
			value := args[i+1]
			if args[i] == "-e" || args[i] == "--env" {
				env = &value
			} else {
				description = &value
			}
			i++
		default:
			if name != "" {
				return usageError(io, "set NAME [-e VAR] [-d TEXT]")
			}
			name = args[i]
		}
	}
	if name == "" {
		return usageError(io, "set NAME [-e VAR] [-d TEXT]")
	}
	if err := store.ValidName(name); err != nil {
		return fail(io, err)
	}

	value, err := readValue(io, name)
	if err != nil {
		return fail(io, err)
	}
	secret, err := s.Set(name, value, env, description)
	if err != nil {
		return fail(io, err)
	}
	_, _ = fmt.Fprintf(io.Stderr, "saved %s (%s)\n", secret.Name, store.Mask(secret.Value))
	return exitOK
}

func readValue(io IO, name string) (string, error) {
	if !io.StdinTTY {
		data, err := readAll(io.Stdin)
		return strings.TrimRight(data, "\r\n"), err
	}
	value, err := io.ReadHidden(fmt.Sprintf("Value for %s (hidden): ", name))
	if err != nil {
		return "", err
	}
	if value == "" {
		return "", errors.New("value is empty, nothing saved")
	}
	return value, nil
}

func readAll(r io.Reader) (string, error) {
	var b strings.Builder
	_, err := io.Copy(&b, r)
	return b.String(), err
}

func show(io IO, s *store.Store, args []string) int {
	if len(args) != 1 {
		return usageError(io, "show NAME")
	}
	secret, ok := s.Get(args[0])
	if !ok {
		return fail(io, fmt.Errorf("%w: %s", store.ErrNotFound, args[0]))
	}
	w := tabwriter.NewWriter(io.Stdout, 0, 0, 2, ' ', 0)
	rows := [][2]string{
		{"Name", secret.Name},
		{"Env var", orDash(secret.Env)},
		{"Description", orDash(secret.Description)},
		{"Value", store.Mask(secret.Value)},
		{"Created", stamp(secret.CreatedAt.Local().Format("2006-01-02 15:04:05"), secret.CreatedAt.IsZero())},
		{"Updated", stamp(secret.UpdatedAt.Local().Format("2006-01-02 15:04:05"), secret.UpdatedAt.IsZero())},
	}
	for _, row := range rows {
		_, _ = fmt.Fprintf(w, "%s\t%s\n", row[0], row[1])
	}
	_ = w.Flush()
	return exitOK
}

func remove(io IO, s *store.Store, args []string) int {
	if len(args) != 1 {
		return usageError(io, "rm NAME")
	}
	if err := s.Remove(args[0]); err != nil {
		return fail(io, err)
	}
	_, _ = fmt.Fprintf(io.Stderr, "removed %s\n", args[0])
	return exitOK
}

func usage(io IO, code int) int {
	out := io.Stdout
	if code != exitOK {
		out = io.Stderr
	}
	p := io.ProgramName
	_, _ = fmt.Fprintf(out, `%[1]s: named secrets with an env var, a description and timestamps

Usage:
  %[1]s                                open the manager (add, edit, copy, delete)
  %[1]s list                           names, env vars, last update, descriptions
  %[1]s get NAME                       print the value, e.g. export X=$(%[1]s get NAME)
  %[1]s set NAME [-e VAR] [-d TEXT]    add or replace; value from stdin or a hidden prompt
  %[1]s show NAME                      details with a masked value
  %[1]s rm NAME                        delete one secret
  %[1]s path                           print the storage file

Storage: $DOTFILES_DATA_DIR/secrets/secrets.json (default ~/.dotfiles), mode 600, never in the repo.
`, p)
	return code
}

func usageError(io IO, form string) int {
	_, _ = fmt.Fprintf(io.Stderr, "usage: %s %s\n", io.ProgramName, form)
	return exitUsage
}

func fail(io IO, err error) int {
	_, _ = fmt.Fprintf(io.Stderr, "%s: %v\n", io.ProgramName, err)
	return exitError
}

func orDash(s string) string {
	if s == "" {
		return "-"
	}
	return s
}

func stamp(formatted string, zero bool) string {
	if zero {
		return "-"
	}
	return formatted
}
