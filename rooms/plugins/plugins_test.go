package plugins

import (
	"math/rand/v2"
	"slices"
	"strings"
	"testing"

	"app/rooms"
)

func TestTheCatalogKeepsTheRustOrderAndHidesRetiredPlugins(t *testing.T) {
	var ids []string
	for _, info := range rooms.Catalog() {
		ids = append(ids, info.ID)
	}
	if strings.Join(ids, ",") != "letter,affinity,voice,quiz,guestbook,poll,amida,cracker,countdown,musicbox,url" {
		t.Errorf("got %v", ids)
	}
	if rooms.Find("lottery") == nil || rooms.FindListed("omikuji") != nil {
		t.Error("retired plugins still show but can't be placed")
	}
	for _, id := range []string{"guestbook", "poll", "quiz", "amida", "lottery"} {
		if !rooms.Find(id).Closable() {
			t.Errorf("%s should be closable", id)
		}
	}
}

func TestEveryLineReachesADifferentGoal(t *testing.T) {
	for seed := range uint64(200) {
		lines := 2 + int(seed)%(maxLines-1)
		rungs := ladder(lines, rand.New(rand.NewPCG(seed, seed)))

		var goals []int
		for start := range lines {
			goals = append(goals, trace(rungs, start))
		}
		slices.Sort(goals)
		for i, goal := range goals {
			if goal != i {
				t.Fatalf("seed %d: goals %v", seed, goals)
			}
		}
		for _, r := range rungs {
			if slices.Contains(rungs, [2]int{r[0], r[1] + 1}) {
				t.Fatalf("seed %d: rungs touch at %v", seed, r)
			}
		}
	}
}

func TestLaddersUsuallyJoinEveryPairOfLines(t *testing.T) {
	// Like the Rust ladder, a pair gets its extra rung only when some row has room for it, which nearly always holds...
	gaps := 0
	for seed := range uint64(200) {
		lines := 2 + int(seed)%(maxLines-1)
		rungs := ladder(lines, rand.New(rand.NewPCG(seed, seed)))
		for col := range lines - 1 {
			if !slices.ContainsFunc(rungs, func(r [2]int) bool { return r[1] == col }) {
				gaps++
			}
		}
	}
	if gaps > 2 {
		t.Errorf("%d of 200 ladders leave two lines unjoined", gaps)
	}
}

func TestTracesAcrossRungs(t *testing.T) {
	if got := trace([][2]int{{0, 0}, {1, 1}}, 0); got != 2 {
		t.Errorf("got %d", got)
	}
	if got := trace([][2]int{{0, 0}, {1, 1}}, 2); got != 1 {
		t.Errorf("got %d", got)
	}
	if got := trace(nil, 1); got != 1 {
		t.Errorf("got %d", got)
	}
}

func TestAffinityScoresAreStableAndSymmetric(t *testing.T) {
	if AffinityScore("ゆい", "Mio") != AffinityScore("mio ", "ゆい") {
		t.Error("order, case and spaces don't matter")
	}
	if got := AffinityScore("ゆい", "mio"); got != 74 {
		t.Errorf("the Rust app scores this pair 74, got %d", got)
	}
	for _, pair := range [][2]string{{"a", "b"}, {"x", "y"}, {"", ""}} {
		if s := AffinityScore(pair[0], pair[1]); s < 1 || s > 100 {
			t.Errorf("score %d out of range", s)
		}
	}
}

func TestValidatesNotes(t *testing.T) {
	for _, preset := range musicPresets {
		if !validNotes(preset.notes) {
			t.Errorf("preset %s", preset.id)
		}
	}
	if !validNotes("C4 D#5 - G6") {
		t.Error("valid melody")
	}
	for _, notes := range []string{"", "H4", "C9", strings.Repeat("C4 ", 97)} {
		if validNotes(notes) {
			t.Errorf("%q should be rejected", notes)
		}
	}
}

func TestOmikujiTablesHaveAHundredSlots(t *testing.T) {
	for _, luck := range []string{"normal", "lucky", "cursed"} {
		if len(omikujiTable(luck)) != 100 {
			t.Errorf("%s has %d slots", luck, len(omikujiTable(luck)))
		}
	}
	for _, rank := range omikujiTable("cursed") {
		if rank < 5 {
			t.Error("cursed draws only curses")
		}
	}
}

func TestPollsShowRoundedShares(t *testing.T) {
	shown := rooms.Shown{Data: map[string]any{"choices": []any{"A", "B", "C"}}}
	shown.Counts = []int64{1, 2}
	shown.HasEntry = true
	detail := Poll{}.Present(shown).(pollDetail)
	if detail.Choices[0].Width != "33.0" || detail.Choices[1].Percent != 67 || detail.Choices[2].Width != "0.0" {
		t.Errorf("got %+v", detail.Choices)
	}
}
