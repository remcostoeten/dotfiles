package store

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"time"
)

type Secret struct {
	Name        string    `json:"name"`
	Env         string    `json:"env,omitempty"`
	Description string    `json:"description,omitempty"`
	Value       string    `json:"value"`
	CreatedAt   time.Time `json:"created_at"`
	UpdatedAt   time.Time `json:"updated_at"`
}

type Changes struct {
	Name        *string
	Env         *string
	Description *string
	Value       *string
}

var ErrNotFound = errors.New("no such secret")

var namePattern = regexp.MustCompile(`^[A-Za-z0-9._-]+$`)

type file struct {
	Secrets []Secret `json:"secrets"`
}

type Store struct {
	path    string
	secrets []Secret
	version int
	now     func() time.Time
}

func DefaultPath() string {
	base := os.Getenv("DOTFILES_DATA_DIR")
	if base == "" {
		home, _ := os.UserHomeDir()
		base = filepath.Join(home, ".dotfiles")
	}
	return filepath.Join(base, "secrets", "secrets.json")
}

func Open(path string) (*Store, error) {
	s := &Store{path: path, now: time.Now}
	if err := os.MkdirAll(filepath.Dir(path), 0o700); err != nil {
		return nil, err
	}
	if err := os.Chmod(filepath.Dir(path), 0o700); err != nil {
		return nil, err
	}

	data, err := os.ReadFile(path)
	if errors.Is(err, os.ErrNotExist) {
		return s, nil
	}
	if err != nil {
		return nil, err
	}
	if err := os.Chmod(path, 0o600); err != nil {
		return nil, err
	}
	if len(strings.TrimSpace(string(data))) == 0 {
		return s, nil
	}

	var parsed file
	if err := json.Unmarshal(data, &parsed); err != nil {
		return nil, fmt.Errorf("read %s: %w", path, err)
	}
	s.secrets = parsed.Secrets
	return s, nil
}

func (s *Store) Path() string {
	return s.path
}

func (s *Store) Version() int {
	return s.version
}

func (s *Store) List() []Secret {
	out := slices.Clone(s.secrets)
	slices.SortFunc(out, func(a, b Secret) int { return strings.Compare(a.Name, b.Name) })
	return out
}

func (s *Store) Get(name string) (Secret, bool) {
	index := s.index(name)
	if index < 0 {
		return Secret{}, false
	}
	return s.secrets[index], true
}

func (s *Store) Set(name, value string, env, description *string) (Secret, error) {
	if err := ValidName(name); err != nil {
		return Secret{}, err
	}
	if value == "" {
		return Secret{}, errors.New("value is empty")
	}

	stamp := s.now()
	next := slices.Clone(s.secrets)
	index := s.index(name)
	if index < 0 {
		next = append(next, Secret{Name: name, Value: value, CreatedAt: stamp, UpdatedAt: stamp})
		index = len(next) - 1
	} else {
		next[index].Value = value
		next[index].UpdatedAt = stamp
	}
	if env != nil {
		next[index].Env = strings.TrimSpace(*env)
	}
	if description != nil {
		next[index].Description = strings.TrimSpace(*description)
	}
	if err := s.save(next); err != nil {
		return Secret{}, err
	}
	return next[index], nil
}

func (s *Store) Update(name string, changes Changes) (Secret, error) {
	index := s.index(name)
	if index < 0 {
		return Secret{}, fmt.Errorf("%w: %s", ErrNotFound, name)
	}

	next := slices.Clone(s.secrets)
	target := next[index]
	before := target

	if changes.Name != nil && *changes.Name != target.Name {
		if err := ValidName(*changes.Name); err != nil {
			return Secret{}, err
		}
		if s.index(*changes.Name) >= 0 {
			return Secret{}, fmt.Errorf("a secret named %q already exists", *changes.Name)
		}
		target.Name = *changes.Name
	}
	if changes.Env != nil {
		target.Env = strings.TrimSpace(*changes.Env)
	}
	if changes.Description != nil {
		target.Description = strings.TrimSpace(*changes.Description)
	}
	if changes.Value != nil && *changes.Value != "" {
		target.Value = *changes.Value
	}
	if target == before {
		return target, nil
	}

	target.UpdatedAt = s.now()
	next[index] = target
	if err := s.save(next); err != nil {
		return Secret{}, err
	}
	return target, nil
}

func (s *Store) Remove(name string) error {
	index := s.index(name)
	if index < 0 {
		return fmt.Errorf("%w: %s", ErrNotFound, name)
	}
	return s.save(slices.Delete(slices.Clone(s.secrets), index, index+1))
}

func (s *Store) index(name string) int {
	return slices.IndexFunc(s.secrets, func(secret Secret) bool { return secret.Name == name })
}

func (s *Store) save(secrets []Secret) error {
	if secrets == nil {
		secrets = []Secret{}
	}
	data, err := json.MarshalIndent(file{Secrets: secrets}, "", "  ")
	if err != nil {
		return err
	}

	if previous, err := os.ReadFile(s.path); err == nil {
		if err := os.WriteFile(s.path+".bak", previous, 0o600); err != nil {
			return err
		}
		if err := os.Chmod(s.path+".bak", 0o600); err != nil {
			return err
		}
	}

	temp, err := os.CreateTemp(filepath.Dir(s.path), ".secrets-*.tmp")
	if err != nil {
		return err
	}
	defer func() { _ = os.Remove(temp.Name()) }()
	if err := temp.Chmod(0o600); err != nil {
		_ = temp.Close()
		return err
	}
	if _, err := temp.Write(append(data, '\n')); err != nil {
		_ = temp.Close()
		return err
	}
	if err := temp.Close(); err != nil {
		return err
	}
	if err := os.Rename(temp.Name(), s.path); err != nil {
		return err
	}

	s.secrets = secrets
	s.version++
	return nil
}

func ValidName(name string) error {
	if !namePattern.MatchString(name) {
		return fmt.Errorf("invalid name %q: use letters, digits, '.', '-' or '_'", name)
	}
	return nil
}

func Mask(value string) string {
	runes := []rune(value)
	if len(runes) <= 8 {
		return strings.Repeat("•", len(runes))
	}
	return string(runes[:3]) + "…" + string(runes[len(runes)-4:])
}
