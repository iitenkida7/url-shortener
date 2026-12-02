package rooms

import (
	"slices"
	"strings"
)

type suggestion struct {
	words []string
	ids   [3]string
}

var suggestions = []suggestion{
	{[]string{"誕", "birthday", "bday", "おめでと", "祝", "congrats"}, [3]string{"guestbook", "cracker", "letter"}},
	{[]string{"卒業", "寄せ書き", "ありがと", "thank", "送別", "引退"}, [3]string{"guestbook", "letter", "countdown"}},
	{[]string{"打ち上げ", "どっち", "which", "vote", "投票", "決め", "席", "おごり", "party"}, [3]string{"poll", "amida", "guestbook"}},
	{[]string{"くじ", "抽選", "lottery", "罰ゲーム", "当番", "あみだ", "amida"}, [3]string{"amida", "poll", "guestbook"}},
	{[]string{"占", "運勢", "おみくじ", "fortune", "相性", "love"}, [3]string{"amida", "affinity", "quiz"}},
	{[]string{"クイズ", "quiz", "わたしのこと", "私のこと", "知ってる"}, [3]string{"quiz", "affinity", "poll"}},
	{[]string{"まで", "カウント", "countdown", "ライブ", "live", "受験", "テスト", "旅行"}, [3]string{"countdown", "guestbook", "poll"}},
	{[]string{"秘密", "ひみつ", "secret", "告白", "好き", "手紙", "letter", "へ"}, [3]string{"letter", "voice", "musicbox"}},
	{[]string{"声", "ボイス", "voice", "歌", "曲", "song", "music", "メロディ"}, [3]string{"voice", "musicbox", "letter"}},
}

// Suggest picks three things to place from the words in a room's name.
func Suggest(code string) [3]string {
	code = strings.ToLower(code)
	for _, s := range suggestions {
		for _, word := range s.words {
			if strings.Contains(code, word) {
				return s.ids
			}
		}
	}
	return [3]string{"letter", "poll", "guestbook"}
}

// CatalogFor is the catalog with the room's three suggestions first.
func CatalogFor(code string) []Info {
	picks := Suggest(code)
	rank := func(id string) int {
		if i := slices.Index(picks[:], id); i >= 0 {
			return i
		}
		return len(picks)
	}
	list := Catalog()
	slices.SortStableFunc(list, func(a, b Info) int { return rank(a.ID) - rank(b.ID) })
	return list
}
