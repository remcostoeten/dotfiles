package app_test

import (
	"bytes"
	"testing"
	"time"

	"github.com/charmbracelet/x/exp/teatest/v2"
)

func TestProgramBootsAndQuits(t *testing.T) {
	tm := teatest.NewTestModel(t, build(t, "ascii"), teatest.WithInitialTermSize(120, 40))

	teatest.WaitFor(t, tm.Output(), func(out []byte) bool {
		return bytes.Contains(out, []byte("anthropic-api-key"))
	}, teatest.WithDuration(5*time.Second))

	tm.Send(keyPress("q"))
	tm.WaitFinished(t, teatest.WithFinalTimeout(5*time.Second))
}
