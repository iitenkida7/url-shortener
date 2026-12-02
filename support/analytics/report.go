package analytics

import (
	"context"
	"fmt"
	"math"
	"strconv"
	"time"

	"go.laravel.com/date"
	"go.laravel.com/db"
	"go.laravel.com/model"

	"app/lang"
	"app/models"
	"app/services"
)

// Days is how far back the daily chart goes.
const Days = 30

// Decimal prints like the Rust templates did: 33.3, and 100.0 rather than 100.
type Decimal float64

func (d Decimal) String() string {
	text := strconv.FormatFloat(float64(d), 'f', -1, 64)
	for _, c := range text {
		if c == '.' || c == 'e' {
			return text
		}
	}
	return text + ".0"
}

type Bar struct {
	Label string
	Hint  string
	Count int64
	Pct   Decimal
	// Daily bars only: Today marks the last bar, Tick is its axis label, shown on narrow screens when Edge.
	Today bool
	Tick  string
	Edge  bool
}

type Item struct {
	Name  string
	Count int64
	// Pct is the bar's length (the largest = 100), Share the item's part of all clicks in percent.
	Pct   Decimal
	Share Decimal
}

// Width is the bar's length, never thinner than 2% so small items stay visible.
func (i Item) Width() any {
	if i.Pct > 2 {
		return i.Pct
	}
	return 2
}

type Report struct {
	Total     int64
	Unique    int64
	Today     int64
	Last7Days int64
	Bots      int64
	LastClick time.Time
	PeakDay   string
	PeakCount int64
	Daily     []Bar
	Hours     []Bar
	Referrers []Item
	Browsers  []Item
	OS        []Item
	Devices   []Item
	Languages []Item
	Countries []Item
}

// Top is the daily chart's scale: its busiest day, at least 1.
func (r Report) Top() int64 {
	top := int64(1)
	for _, bar := range r.Daily {
		top = max(top, bar.Count)
	}
	return top
}

func (r Report) HalfTop() int64 {
	return (r.Top() + 1) / 2
}

// HasCountries is false when no country header is configured, so every click is Unknown.
func (r Report) HasCountries(locale lang.Locale) bool {
	return len(r.Countries) > 0 && !(len(r.Countries) == 1 && r.Countries[0].Name == lang.Translate(locale, "Unknown"))
}

var languageNames = map[string]string{
	"ja": "Japanese", "en": "English", "zh": "Chinese", "ko": "Korean", "es": "Spanish", "fr": "French",
	"de": "German", "pt": "Portuguese", "it": "Italian", "ru": "Russian", "th": "Thai", "vi": "Vietnamese",
	"id": "Indonesian",
}

var weekdays = []string{"Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"}

func BuildReport(ctx context.Context, link *models.Link) (Report, error) {
	locale := lang.From(ctx)
	settings := services.From(ctx).Shortener
	now := date.Now(ctx)
	zone := settings.Zone()
	_, offset := now.In(zone).Zone()
	modifier := fmt.Sprintf("%+d seconds", offset)

	var report Report
	humans := model.Query[models.Click]().WhereEq("link_id", link.ID).WhereEq("is_bot", false)
	var err error
	if report.Total, err = count(humans.Count(ctx)); err != nil {
		return report, err
	}
	if report.Unique, err = count(humans.CountDistinct(ctx, "visitor")); err != nil {
		return report, err
	}
	if report.Bots, err = count(model.Query[models.Click]().WhereEq("link_id", link.ID).WhereEq("is_bot", true).Count(ctx)); err != nil {
		return report, err
	}
	if report.Total > 0 {
		last, err := humans.Latest("created_at").Latest("id").First(ctx)
		if err != nil {
			return report, err
		}
		report.LastClick = last.CreatedAt
	}

	if err := report.addDaily(ctx, link, locale, modifier, now.In(zone)); err != nil {
		return report, err
	}
	if err := report.addHours(ctx, link, locale, modifier); err != nil {
		return report, err
	}

	for _, breakdown := range []struct {
		into   *[]Item
		column string
		limit  int
	}{
		{&report.Referrers, "referrer", 8},
		{&report.Browsers, "browser", 6},
		{&report.OS, "os", 6},
		{&report.Devices, "device", 3},
		{&report.Languages, "language", 6},
		{&report.Countries, "country", 6},
	} {
		items, err := grouped(ctx, link.ID, locale, breakdown.column, breakdown.limit, report.Total)
		if err != nil {
			return report, err
		}
		*breakdown.into = items
	}
	return report, nil
}

func count(n int, err error) (int64, error) {
	return int64(n), err
}

func (report *Report) addDaily(ctx context.Context, link *models.Link, locale lang.Locale, modifier string, today time.Time) error {
	start := today.AddDate(0, 0, -(Days - 1))
	type day struct {
		D string
		C int64
	}
	rows, err := db.Select[day](ctx,
		"SELECT date(created_at, ?) AS d, COUNT(*) AS c FROM clicks WHERE link_id = ? AND is_bot = 0 AND date(created_at, ?) >= ? GROUP BY d",
		modifier, link.ID, modifier, start.Format(time.DateOnly))
	if err != nil {
		return err
	}
	byDay := map[string]int64{}
	for _, row := range rows {
		byDay[row.D] = row.C
	}

	weekStart := today.AddDate(0, 0, -6).Format(time.DateOnly)
	for d, c := range byDay {
		if d >= weekStart {
			report.Last7Days += c
		}
	}

	for at := start; ; at = at.AddDate(0, 0, 1) {
		label := fmt.Sprintf("%d/%d", at.Month(), at.Day())
		weekday := lang.Translate(locale, weekdays[at.Weekday()])
		report.Daily = append(report.Daily, Bar{
			Label: label,
			Hint:  lang.Trans(locale, ":date (:weekday)", "date", label, "weekday", weekday),
			Count: byDay[at.Format(time.DateOnly)],
		})
		if at.Format(time.DateOnly) >= today.Format(time.DateOnly) {
			break
		}
	}
	for i := range report.Daily {
		bar := &report.Daily[i]
		bar.Today = i == len(report.Daily)-1
		bar.Edge = i == 0 || bar.Today
		switch {
		case bar.Today:
			bar.Tick = lang.Translate(locale, "Today")
		case i%5 == 0:
			bar.Tick = bar.Label
		}
	}
	report.Today = report.Daily[len(report.Daily)-1].Count

	for _, bar := range report.Daily {
		if bar.Count > 0 && bar.Count >= report.PeakCount {
			report.PeakDay, report.PeakCount = bar.Hint, bar.Count
		}
	}
	scale(report.Daily)
	return nil
}

func (report *Report) addHours(ctx context.Context, link *models.Link, locale lang.Locale, modifier string) error {
	type hour struct {
		H int64
		C int64
	}
	rows, err := db.Select[hour](ctx,
		"SELECT CAST(strftime('%H', created_at, ?) AS INTEGER) AS h, COUNT(*) AS c FROM clicks WHERE link_id = ? AND is_bot = 0 GROUP BY h",
		modifier, link.ID)
	if err != nil {
		return err
	}
	var byHour [24]int64
	for _, row := range rows {
		if row.H >= 0 && row.H < 24 {
			byHour[row.H] = row.C
		}
	}
	for h, c := range byHour {
		report.Hours = append(report.Hours, Bar{
			Label: strconv.Itoa(h),
			Hint:  lang.Trans(locale, ":hour:00", "hour", h),
			Count: c,
		})
	}
	scale(report.Hours)
	return nil
}

func grouped(ctx context.Context, linkID int64, locale lang.Locale, column string, limit int, total int64) ([]Item, error) {
	type group struct {
		K string
		C int64
	}
	rows, err := db.Select[group](ctx,
		fmt.Sprintf("SELECT COALESCE(%s, '') AS k, COUNT(*) AS c FROM clicks WHERE link_id = ? AND is_bot = 0 GROUP BY k ORDER BY c DESC LIMIT %d", column, limit),
		linkID)
	if err != nil {
		return nil, err
	}

	items := []Item{}
	top := int64(1)
	for _, row := range rows {
		items = append(items, Item{Name: label(locale, column, row.K), Count: row.C})
		top = max(top, row.C)
	}
	total = max(total, 1)
	for i := range items {
		items[i].Pct = Decimal(math.Round(float64(items[i].Count) / float64(top) * 100))
		items[i].Share = Decimal(math.Round(float64(items[i].Count)/float64(total)*1000) / 10)
	}
	return items, nil
}

// label turns a stored key, such as mobile, into its translated display name.
func label(locale lang.Locale, column, raw string) string {
	name := raw
	switch {
	case raw == "" && column == "referrer":
		name = "Direct / app"
	case raw == "" && (column == "country" || column == "language"):
		name = "Unknown"
	case raw == "":
		name = "Other"
	case column == "device" && raw == "mobile":
		name = "Mobile"
	case column == "device" && raw == "desktop":
		name = "Desktop"
	case column == "device" && raw == "tablet":
		name = "Tablet"
	case column == "language" && languageNames[raw] != "":
		name = languageNames[raw]
	}
	return lang.Translate(locale, name)
}

func scale(bars []Bar) {
	var top int64
	for _, bar := range bars {
		top = max(top, bar.Count)
	}
	if top == 0 {
		return
	}
	for i := range bars {
		bars[i].Pct = Decimal(math.Round(float64(bars[i].Count) / float64(top) * 100))
	}
}
