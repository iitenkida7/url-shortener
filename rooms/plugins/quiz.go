package plugins

import (
	"fmt"
	"strconv"
	"strings"

	"app/rooms"
)

// Quiz is a "how well do you know me" test of 3–5 questions, with a score card and a ranking.
type Quiz struct{ rooms.Base }

const (
	maxQuestions = 5
	minQuestions = 3
)

func (Quiz) ID() string           { return "quiz" }
func (Quiz) Icon() string         { return "🎯" }
func (Quiz) Name() string         { return "Quiz" }
func (Quiz) Tagline() string      { return "“How well do you know me?” 3–5 questions with a score card." }
func (Quiz) Action() string       { return "Make a quiz about me" }
func (Quiz) AcceptsEntries() bool { return true }
func (Quiz) Closable() bool       { return true }

func (Quiz) Place(in rooms.Input, _ rooms.Ctx) (rooms.Placed, error) {
	title, err := rooms.CheckText(in.Text("quiz_title"), 40, true)
	if err != nil {
		return rooms.Placed{}, err
	}
	var questions []any
	for i := range maxQuestions {
		text, err := rooms.CheckText(in.Text(fmt.Sprintf("q%d", i)), 60, false)
		if err != nil {
			return rooms.Placed{}, err
		}
		if text == "" {
			continue
		}
		choices := in.List(fmt.Sprintf("q%d_choices", i))
		if len(choices) < 2 {
			return rooms.Placed{}, rooms.Problem("Each question needs at least 2 choices.")
		}
		for _, c := range choices {
			if len([]rune(c)) > 30 || rooms.ContainsURL(c) {
				return rooms.Placed{}, rooms.Problem("Each choice can be up to 30 characters.")
			}
		}
		answer, ok := in.Number(fmt.Sprintf("q%d_answer", i))
		if !ok {
			answer = 0
		}
		if answer < 0 || answer >= int64(len(choices)) {
			return rooms.Placed{}, rooms.Problem("Pick the right answer for each question.")
		}
		questions = append(questions, map[string]any{"text": text, "choices": choices[:min(len(choices), 4)], "answer": answer})
	}
	if len(questions) < minQuestions {
		return rooms.Placed{}, rooms.Problem("Add at least 3 questions.")
	}
	return rooms.Placed{Data: map[string]any{"title": title, "questions": questions}}, nil
}

func (Quiz) Entry(data map[string]any, in rooms.Input, _ rooms.EntryCtx) (rooms.NewEntry, error) {
	questions := quizQuestions(data)
	correct := int64(0)
	answers := make([]string, 0, len(questions))
	for i, q := range questions {
		answer, ok := in.Number(fmt.Sprintf("a%d", i))
		if !ok {
			return rooms.NewEntry{}, rooms.Problem("Answer every question.")
		}
		answers = append(answers, strconv.FormatInt(answer, 10))
		if q.hasAnswer && answer == q.Answer {
			correct++
		}
	}
	score := int64(0)
	if len(questions) > 0 {
		score = correct * 100 / int64(len(questions))
	}
	name, err := rooms.CheckText(in.Text("entry_name"), rooms.MaxNameChars, false)
	if err != nil {
		return rooms.NewEntry{}, err
	}
	body := strings.Join(answers, ",")
	return rooms.NewEntry{Name: optionalText(name), Body: &body, Value: &score}, nil
}

type quizQuestion struct {
	Text      string
	Choices   []string
	Answer    int64
	hasAnswer bool
}

// RightChoice is the text of the right answer.
func (q quizQuestion) RightChoice() string {
	return itemAt(q.Choices, q.Answer)
}

type quizDetail struct {
	Questions []quizQuestion
	Mine      *rooms.Entry
	Ranking   []rooms.Entry
}

func (Quiz) Present(shown rooms.Shown) any {
	return quizDetail{Questions: quizQuestions(shown.Data), Mine: firstEntry(shown), Ranking: byValueDesc(shown.Entries, 10)}
}

func quizQuestions(data map[string]any) []quizQuestion {
	items, _ := data["questions"].([]any)
	var questions []quizQuestion
	for _, item := range items {
		q, _ := item.(map[string]any)
		text, _ := q["text"].(string)
		answer, ok := intOf(q["answer"])
		questions = append(questions, quizQuestion{Text: text, Choices: stringsOf(q["choices"]), Answer: answer, hasAnswer: ok})
	}
	return questions
}

func optionalText(text string) *string {
	if text == "" {
		return nil
	}
	return &text
}
