package plugins

import (
	"encoding/json"
	"html/template"
	"math/rand/v2"
	"slices"
	"strconv"
	"strings"

	"app/rooms"
)

// Amida is an amidakuji: pick a line, follow the ladder down, and the result is where it lands. It took over
// the lucky draw (who pays, who sits where) and fortune slips (today's luck).
//
// With one line per person (the default) a picked line is gone and everyone sees the results. With "anyone,
// any line" everyone picks freely, like fortune slips, and sees only their own result. The rungs are drawn at
// random when placed and kept in data.rungs, so everyone sees the same ladder; the server traces each pick and
// keeps the goal's index in the entry's body.
type Amida struct{ rooms.Base }

const (
	maxLines     = 8
	maxGoalChars = 20
	ladderRows   = 9
)

func (Amida) ID() string           { return "amida" }
func (Amida) Icon() string         { return "🪜" }
func (Amida) Name() string         { return "Amidakuji" }
func (Amida) Action() string       { return "Make an amidakuji" }
func (Amida) Gated() bool          { return false }
func (Amida) AcceptsEntries() bool { return true }
func (Amida) Closable() bool       { return true }
func (Amida) Tagline() string {
	return "Pick a line and follow it down. Who pays, who sits where, today's fortune…"
}

func (Amida) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	title, err := rooms.CheckText(in.Text("amida_title"), 40, false)
	if err != nil {
		return rooms.Placed{}, err
	}
	goals := in.List("goals")
	goals = goals[:min(len(goals), maxLines)]
	if len(goals) < 2 {
		return rooms.Placed{}, rooms.Problem("Add at least 2 results.")
	}
	for _, g := range goals {
		if len([]rune(g)) > maxGoalChars || rooms.ContainsURL(g) {
			return rooms.Placed{}, rooms.Problem("Each result can be up to 20 characters.")
		}
	}
	return rooms.Placed{Data: map[string]any{
		"title": nullable(title),
		"goals": goals,
		"free":  in.Text("mode") == "free",
		"rows":  ladderRows,
		"rungs": ladder(len(goals), rand.New(rand.NewPCG(rand.Uint64(), rand.Uint64()))),
	}}, nil
}

func (Amida) Entry(data map[string]any, in rooms.Input, ctx rooms.EntryCtx) (rooms.NewEntry, error) {
	lines := int64(len(stringsOf(data["goals"])))
	free, _ := data["free"].(bool)
	start, ok := in.Number("line")
	if !ok || start < 0 || start >= lines {
		return rooms.NewEntry{}, rooms.Problem("Pick a line.")
	}
	if !free {
		picked := 0
		for _, c := range ctx.Counts {
			if c > 0 {
				picked++
			}
		}
		if int64(picked) >= lines {
			return rooms.NewEntry{}, rooms.Problem("Every line has been picked!")
		}
		if start < int64(len(ctx.Counts)) && ctx.Counts[start] > 0 {
			return rooms.NewEntry{}, rooms.Problem("Someone already picked that line. Choose another!")
		}
	}
	goal := strconv.Itoa(trace(rungsOf(data), int(start)))
	name, err := rooms.CheckText(in.Text("entry_name"), rooms.MaxNameChars, false)
	if err != nil {
		return rooms.NewEntry{}, err
	}
	return rooms.NewEntry{Name: optionalText(name), Value: &start, Body: &goal}, nil
}

// ladder draws the rungs as [row, left line] pairs. Rungs never touch on one row, and every pair of
// neighboring lines gets at least one.
func ladder(lines int, rng *rand.Rand) [][2]int {
	var rungs [][2]int
	for row := range ladderRows {
		for col := 0; col+1 < lines; {
			if rng.Float64() < 0.45 {
				rungs = append(rungs, [2]int{row, col})
				col += 2
			} else {
				col++
			}
		}
	}
	for col := range max(lines-1, 0) {
		if slices.ContainsFunc(rungs, func(r [2]int) bool { return r[1] == col }) {
			continue
		}
		for row := range ladderRows {
			blocked := slices.ContainsFunc(rungs, func(r [2]int) bool {
				return r[0] == row && (r[1]+1 == col || r[1] == col+1 || r[1] == col)
			})
			if !blocked {
				rungs = append(rungs, [2]int{row, col})
				break
			}
		}
	}
	slices.SortFunc(rungs, func(a, b [2]int) int {
		if a[0] != b[0] {
			return a[0] - b[0]
		}
		return a[1] - b[1]
	})
	return rungs
}

// trace follows line start from the top to the bottom and returns the line it ends on.
func trace(rungs [][2]int, start int) int {
	col := start
	for row := range ladderRows {
		if slices.Contains(rungs, [2]int{row, col}) {
			col++
		} else if col > 0 && slices.Contains(rungs, [2]int{row, col - 1}) {
			col--
		}
	}
	return col
}

func rungsOf(data map[string]any) [][2]int {
	items, _ := data["rungs"].([]any)
	var rungs [][2]int
	for _, item := range items {
		pair, _ := item.([]any)
		if len(pair) < 2 {
			continue
		}
		row, okRow := intOf(pair[0])
		col, okCol := intOf(pair[1])
		if okRow && okCol && row >= 0 && col >= 0 {
			rungs = append(rungs, [2]int{int(row), int(col)})
		}
	}
	return rungs
}

type amidaLine struct {
	Index   int
	Number  int
	IsMine  bool
	Who     *rooms.Entry
	CanPick bool
}

type amidaGoal struct {
	Text   string
	IsMine bool
	Open   bool
}

type amidaRung struct{ X1, X2, Y int }

type amidaResult struct {
	Entry rooms.Entry
	Goal  string
}

type amidaDetail struct {
	Title   string
	N       int
	Free    bool
	Left    int
	CanPick bool
	Mine    *rooms.Entry
	MyGoal  string
	Lines   []amidaLine
	Goals   []amidaGoal
	Rails   []int
	Rungs   []amidaRung
	Height  int
	Width   int
	// Ladder is the data-amida attribute the script reads to trace the picked lines.
	Ladder  template.HTMLAttr
	Results []amidaResult
}

func (Amida) Present(shown rooms.Shown) any {
	goals := stringsOf(shown.Data["goals"])
	free, _ := shown.Data["free"].(bool)
	title, _ := shown.Data["title"].(string)
	rows := ladderRows
	if r, ok := intOf(shown.Data["rows"]); ok && r != 0 {
		rows = int(r)
	}
	n := len(goals)
	mine := firstEntry(shown)

	picked := 0
	for _, c := range shown.Counts {
		if c > 0 {
			picked++
		}
	}
	d := amidaDetail{Title: title, N: n, Free: free, Left: n - picked, Mine: mine, Height: rows*30 + 30, Width: n * 100}
	d.CanPick = mine == nil && !shown.IsOwner && !shown.Closed && (free || d.Left > 0)
	if mine != nil {
		d.MyGoal = goalAt(goals, mine.Body)
	}

	for i := range n {
		line := amidaLine{Index: i, Number: i + 1, IsMine: mine != nil && mine.Value == int64(i), CanPick: d.CanPick}
		if !free {
			for _, e := range shown.Entries {
				if e.HasValue && e.Value == int64(i) {
					line.Who = &e
					break
				}
			}
		}
		d.Lines = append(d.Lines, line)
	}

	var reached []string
	for _, e := range shown.Entries {
		reached = append(reached, e.Body)
	}
	for i, goal := range goals {
		idx := strconv.Itoa(i)
		isMine := mine != nil && mine.Body == idx
		open := shown.IsOwner || isMine || (!free && slices.Contains(reached, idx)) || (!free && d.Left == 0)
		d.Goals = append(d.Goals, amidaGoal{Text: goal, IsMine: isMine, Open: open})
		d.Rails = append(d.Rails, i*100+50)
	}

	rungs := rungsOf(shown.Data)
	for _, r := range rungs {
		d.Rungs = append(d.Rungs, amidaRung{X1: r[1]*100 + 50, X2: r[1]*100 + 150, Y: r[0]*30 + 30})
	}
	d.Ladder = ladderAttr(shown, rows, rungs, free, mine)

	if !free {
		for _, e := range shown.Entries {
			d.Results = append(d.Results, amidaResult{Entry: e, Goal: goalAt(goals, e.Body)})
		}
	}
	return d
}

func ladderAttr(shown rooms.Shown, rows int, rungs [][2]int, free bool, mine *rooms.Entry) template.HTMLAttr {
	starts := []any{}
	if !free {
		for _, e := range shown.Entries {
			if e.HasValue {
				starts = append(starts, e.Value)
			} else {
				starts = append(starts, nil)
			}
		}
	}
	var myStart any
	if mine != nil && mine.HasValue {
		myStart = mine.Value
	}
	if rungs == nil {
		rungs = [][2]int{}
	}
	encoded, _ := json.Marshal(struct {
		Rows   int      `json:"rows"`
		Rungs  [][2]int `json:"rungs"`
		Starts []any    `json:"starts"`
		Mine   any      `json:"mine"`
	}{rows, rungs, starts, myStart})
	// Written as the Rust template's tojson did, inside single quotes...
	return template.HTMLAttr("data-amida='" + strings.ReplaceAll(string(encoded), "'", `'`) + "'")
}

func goalAt(goals []string, body string) string {
	i, err := strconv.Atoi(body)
	if err != nil {
		i = 0
	}
	return itemAt(goals, int64(i))
}
