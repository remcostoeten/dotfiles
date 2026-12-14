package store

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func open(t *testing.T) *Store {
	t.Helper()
	s, err := Open(filepath.Join(t.TempDir(), "secrets", "secrets.json"))
	if err != nil {
		t.Fatal(err)
	}
	clock := time.Date(2026, 12, 5, 10, 0, 0, 0, time.UTC)
	s.now = func() time.Time {
		clock = clock.Add(time.Minute)
		return clock
	}
	return s
}

func ptr(s string) *string {
	return &s
}

func TestSetAddsAndReplaces(t *testing.T) {
	s := open(t)
	first, err := s.Set("api", "one", ptr("API_KEY"), ptr("demo"))
	if err != nil {
		t.Fatal(err)
	}
	second, err := s.Set("api", "two", nil, nil)
	if err != nil {
		t.Fatal(err)
	}

	if second.Value != "two" || second.Env != "API_KEY" || second.Description != "demo" {
		t.Errorf("replace lost metadata: %+v", second)
	}
	if !second.CreatedAt.Equal(first.CreatedAt) || !second.UpdatedAt.After(first.UpdatedAt) {
		t.Errorf("timestamps: created %v -> %v, updated %v -> %v", first.CreatedAt, second.CreatedAt, first.UpdatedAt, second.UpdatedAt)
	}
	if got := len(s.List()); got != 1 {
		t.Errorf("len = %d, want 1", got)
	}
}

func TestSetRejectsBadInput(t *testing.T) {
	s := open(t)
	if _, err := s.Set("bad name", "x", nil, nil); err == nil {
		t.Error("a name with a space must be rejected")
	}
	if _, err := s.Set("ok", "", nil, nil); err == nil {
		t.Error("an empty value must be rejected")
	}
}

func TestPersistsWithPrivatePermissions(t *testing.T) {
	s := open(t)
	if _, err := s.Set("a", "1", nil, nil); err != nil {
		t.Fatal(err)
	}
	if _, err := s.Set("a", "2", nil, nil); err != nil {
		t.Fatal(err)
	}

	for _, path := range []string{s.Path(), s.Path() + ".bak"} {
		info, err := os.Stat(path)
		if err != nil {
			t.Fatal(err)
		}
		if perm := info.Mode().Perm(); perm != 0o600 {
			t.Errorf("%s mode = %o, want 600", filepath.Base(path), perm)
		}
	}
	dir, _ := os.Stat(filepath.Dir(s.Path()))
	if perm := dir.Mode().Perm(); perm != 0o700 {
		t.Errorf("dir mode = %o, want 700", perm)
	}

	reopened, err := Open(s.Path())
	if err != nil {
		t.Fatal(err)
	}
	if got, ok := reopened.Get("a"); !ok || got.Value != "2" {
		t.Errorf("reopened value = %+v, %v", got, ok)
	}
}

func TestUpdateRenamesAndKeepsValueWhenEmpty(t *testing.T) {
	s := open(t)
	if _, err := s.Set("old", "secret", nil, nil); err != nil {
		t.Fatal(err)
	}
	if _, err := s.Set("taken", "x", nil, nil); err != nil {
		t.Fatal(err)
	}

	if _, err := s.Update("old", Changes{Name: ptr("taken")}); err == nil {
		t.Error("renaming onto an existing name must fail")
	}
	updated, err := s.Update("old", Changes{Name: ptr("new"), Description: ptr("d"), Value: ptr("")})
	if err != nil {
		t.Fatal(err)
	}
	if updated.Name != "new" || updated.Value != "secret" || updated.Description != "d" {
		t.Errorf("update = %+v", updated)
	}
	if _, ok := s.Get("old"); ok {
		t.Error("the old name must be gone")
	}
}

func TestUpdateWithoutChangesKeepsTimestamp(t *testing.T) {
	s := open(t)
	before, _ := s.Set("a", "1", nil, nil)
	after, err := s.Update("a", Changes{Name: ptr("a"), Value: ptr("")})
	if err != nil {
		t.Fatal(err)
	}
	if !after.UpdatedAt.Equal(before.UpdatedAt) {
		t.Error("an edit that changes nothing must not bump updated_at")
	}
}

func TestRemove(t *testing.T) {
	s := open(t)
	if _, err := s.Set("a", "1", nil, nil); err != nil {
		t.Fatal(err)
	}
	if err := s.Remove("a"); err != nil {
		t.Fatal(err)
	}
	if err := s.Remove("a"); !errors.Is(err, ErrNotFound) {
		t.Errorf("err = %v, want ErrNotFound", err)
	}
}

func TestMask(t *testing.T) {
	tests := map[string]string{
		"":                    "",
		"short":               "•••••",
		"sk-ant-api-abcd1234": "sk-…1234",
	}
	for in, want := range tests {
		if got := Mask(in); got != want {
			t.Errorf("Mask(%q) = %q, want %q", in, got, want)
		}
	}
}
