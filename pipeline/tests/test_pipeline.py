"""Tests for the content pipeline: grammar matchers, readings, furigana and answers."""
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from build import answers_for, span_tags  # noqa: E402
from grammar_n5 import POINTS  # noqa: E402
from jp import furigana, ruby_segments, tokenize  # noqa: E402

BY_ID = {p["id"]: p for p in POINTS}


def blanks(pid, sentence):
    """Surface text of each blank the matcher produces for `sentence`."""
    toks = tokenize(sentence)
    return ["".join(t.s for t in toks[a:b]) for a, b, _ in BY_ID[pid]["match"](toks)]


# (point id, sentence, expected blank) — one or more positive examples per point
POSITIVE = [
    ("da", "明日は雨だ。", "だ"),
    ("desu", "これは本です。", "です"),
    ("deshita", "昨日は休みでした。", "でした"),
    ("datta", "彼女はきれいだった。", "だった"),
    ("janai", "これは私の本じゃない。", "じゃない"),
    ("janai", "私は学生ではありません。", "ではありません"),
    ("na_adj", "静かな部屋です。", "な"),
    ("wa", "私は学生です。", "は"),
    ("mo", "私も行きます。", "も"),
    ("wo", "パンを食べる。", "を"),
    ("e", "日本へ行く。", "へ"),
    ("de", "図書館で勉強する。", "で"),
    ("de", "バスで行く。", "で"),
    ("ato_de", "ご飯を食べた後で、散歩した。", "食べた後で"),
    ("kara_from", "駅から歩いた。", "から"),
    ("made", "駅まで歩いた。", "まで"),
    ("ka", "学生ですか。", "か"),
    ("ne", "いい天気ですね。", "ね"),
    ("yori", "犬は猫より大きい。", "より"),
    ("shika", "百円しかない。", "しか"),
    ("goro", "三時ごろ来ます。", "ごろ"),
    ("tachi", "子供たちが遊んでいる。", "たち"),
    ("kono", "この本は高い。", "この"),
    ("masu", "毎日コーヒーを飲みます。", "飲みます"),
    ("masen", "肉は食べません。", "食べません"),
    ("mashita", "昨日映画を見ました。", "見ました"),
    ("masendeshita", "昨日は勉強しませんでした。", "しませんでした"),
    ("mashou", "一緒に行きましょう。", "行きましょう"),
    ("mashouka", "窓を開けましょうか。", "開けましょうか"),
    ("masenka", "映画を見ませんか。", "見ませんか"),
    ("nai", "私は肉を食べない。", "食べない"),
    ("tai", "日本に行きたい。", "行きたい"),
    ("tai", "日本に行きたかったです。", "行きたかったです"),
    ("te_iru", "雨が降っている。", "降っている"),
    ("te_iru", "雨が降っています。", "降っています"),
    ("te_kudasai", "本を読んでください。", "読んでください"),
    ("naide_kudasai", "ここで写真を撮らないでください。", "撮らないでください"),
    ("o_kudasai", "水をください。", "ください"),
    ("temo_ii", "食べてもいいですか。", "食べてもいい"),
    ("tewa_ikenai", "ここで泳いではいけません。", "泳いではいけません"),
    ("tekara", "ご飯を食べてから、出かけた。", "食べてから"),
    ("ta_koto_ga_aru", "富士山に登ったことがあります。", "登ったことがあります"),
    ("tari", "本を読んだり、音楽を聞いたりします。", "読んだり"),
    ("hou_ga_ii", "早く寝たほうがいい。", "寝たほうがいい"),
    ("mae_ni", "寝る前に歯を磨く。", "寝る前に"),
    ("ni_iku", "映画を見に行きます。", "見に行きます"),
    ("nagara", "音楽を聞きながら勉強します。", "聞きながら"),
    ("nakereba", "勉強しなければなりません。", "しなければなりません"),
    ("nasai", "早く寝なさい。", "寝なさい"),
    ("kata", "漢字の書き方を教えてください。", "書き方"),
    ("i_adj_neg", "この本は高くない。", "高くない"),
    ("i_adj_past", "旅行は楽しかった。", "楽しかった"),
    ("kute", "この店は安くておいしい。", "安くて"),
    ("naru", "寒くなりました。", "寒くなりました"),
    ("hoshii", "新しい車が欲しい。", "欲しい"),
    ("suki", "猫が好きです。", "好き"),
    ("ichiban", "これが一番好きです。", "一番"),
    ("amari", "あまり高くないです。", "あまり"),
    ("kara_because", "雨だから、行かない。", "から"),
    ("node", "熱があるので、休みます。", "ので"),
    ("kedo", "行きたいけど、時間がない。", "けど"),
    ("deshou", "明日は雨でしょう。", "でしょう"),
    ("to_iu", "田中という人が来た。", "という"),
]

# (point id, sentence) — things a matcher must NOT pick up
NEGATIVE = [
    ("ya", "今や有名店ですね。"),  # 今や = nowadays
    ("ya", "外国語は１年やそこらで身につけられるものではない。"),  # やそこら = or so
    ("ya", "母はその先生のことやぶ医者だって思ってる。"),  # やぶ医者 = quack doctor
    ("kute", "遅くても来ないよりまし。"),  # くても = even if
    ("to_iu", "問題はお金がないということです。"),  # ということ = the fact that (N3)
    ("mo", "食べてもいい。"),             # ても is not "also"
    ("mo", "何も食べない。"),             # 何も is its own expression
    ("wa", "ここで泳いではいけない。"),    # ては is not the topic marker
    ("de", "私は学生ではありません。"),    # では of the copula
    ("de", "熱があるので、休みます。"),    # ので
    ("ni", "先生になりたい。"),           # になる (become)
    ("kore", "どれくらいかかりますか。"),  # どれくらい = how long
    ("to", "なんとか間に合った。"),        # なんとか
    ("ta", "食べたことがある。"),          # not sentence-final past
    ("nai", "食べないでください。"),       # ないでください has its own point
    ("masu", "食べています。"),            # ています belongs to ている
    ("shika", "しかし、行かない。"),       # しかし (however)
    ("amari", "あまりにも高い。"),         # no negative
    ("tari", "本を読んだりする。"),        # needs two たり
    ("ka", "何か食べる？"),
    ("deshita", "私のことでしたらご心配なく。"),   # でしたら is conditional, not "was"
    ("datta", "暇だったら来てください。"),
    ("mashita", "着きましたら電話します。"),
    ("i_adj_past", "高かったら買わない。"),               # not a sentence-final question marker after です/ます
]


@pytest.mark.parametrize("pid,sentence,expected", POSITIVE)
def test_matcher_finds_blank(pid, sentence, expected):
    assert expected in blanks(pid, sentence), f"{pid}: {blanks(pid, sentence)}"


@pytest.mark.parametrize("pid,sentence", NEGATIVE)
def test_matcher_rejects(pid, sentence):
    assert blanks(pid, sentence) == []


def test_every_point_has_a_positive_example():
    covered = {pid for pid, _, _ in POSITIVE}
    # points whose matcher is a plain particle lookup are covered via the bundled content tests
    allowed_missing = {"ga", "no", "ni", "to", "ya", "yo", "dake", "gurai", "kore", "koko", "ta", "aru", "iru",
                       "ga_but", "toki"}
    missing = {p["id"] for p in POINTS} - covered - allowed_missing
    assert not missing, missing


def test_points_metadata():
    ids = [p["id"] for p in POINTS]
    assert len(ids) == len(set(ids))
    for p in POINTS:
        assert p["title"] and p["meaning"] and p["structure"]
        assert len(p["explanation"]) > 60, p["id"]


@pytest.mark.parametrize("sentence,word,reading", [
    ("私は学生です。", "私", "わたし"), ("日本に行く。", "日本", "にほん"), ("明日は休みだ。", "明日", "あした"),
    ("夕食は何時か。", "何時", "なんじ"), ("何時ですか。", "何時", "なんじ"), ("今何時でしょうか。", "何時", "なんじ"),
    ("ジョンが来次第出発しよう。", "来", "き"), ("来年また来ます。", "来年", "らいねん"),
])
def test_readings(sentence, word, reading):
    """The reading of `word` (possibly split over several tokens) is what a learner expects."""
    toks = tokenize(sentence)
    start = sentence.index(word)
    covered = [t for t in toks if t.start >= start and t.end <= start + len(word)]
    assert "".join(t.kana for t in covered) == reading


def test_nani_before_particles_nan_otherwise():
    assert tokenize("何か食べる。")[0].kana == "なに"
    assert tokenize("何を食べる？")[0].kana == "なに"


def test_itta_is_iku_not_okonau():
    t = next(t for t in tokenize("学校に行った。") if t.s.startswith("行"))
    assert (t.base, t.kana) == ("行く", "いっ")


def test_ruby_segments_split_okurigana():
    t = next(t for t in tokenize("本を読んだ。") if t.s == "読ん")
    assert ruby_segments(t) == [["読", "よ"], ["ん", ""]]
    t = tokenize("明かりをつけた。")[0]
    assert ruby_segments(t) == [["明", "あ"], ["かり", ""]]


def test_furigana_rebuilds_sentence():
    s = "私は毎朝コーヒーを飲みます。"
    segs = furigana(tokenize(s))
    assert "".join(x[0] for x in segs) == s
    assert all(r == "" or all("ぁ" <= c <= "ゖ" or c == "ー" for c in r) for _, r in segs)


def test_answers_accept_kana_and_kanji_variants():
    toks = tokenize("本を読んでください。")
    span = toks[2:5]
    ans = answers_for(span)
    assert "読んでください" in ans and "よんでください" in ans and "読んで下さい" in ans
    toks = tokenize("これは本じゃない。")
    a, b, _ = BY_ID["janai"]["match"](toks)[0]
    assert {"じゃない", "ではない"} <= set(answers_for(toks[a:b]))


def test_span_tags():
    toks = tokenize("昨日映画を見ませんでした。")
    a, b, _ = BY_ID["masendeshita"]["match"](toks)[0]
    assert span_tags(toks[a:b]) == ["polite", "past", "negative"]


def test_dictionary_words_for_lookups():
    from build import dictionary_words
    cases = {
        "タクシーを呼んでもらえませんか。": ["タクシー", "呼ぶ"],            # てもらう is grammar
        "日本語を勉強して、公園で遊んでいる。": ["日本語", "勉強", "公園", "遊ぶ"],  # 公園で ≠ て-form
        "私がお金を返すように頼むと、彼は聞こえないふりをします。": ["私", "お金", "返す", "頼む", "彼", "聞こえる", "ふり"],
        "この問題は複雑すぎる。": ["問題", "複雑"],
    }
    for ja, words in cases.items():
        assert dictionary_words(tokenize(ja)) == words, ja


def test_answer_parts_mark_particles_and_conjugations():
    from build import answer_parts
    ts = tokenize("学校には行きませんでした。")
    parts = answer_parts(ts[1:-1])  # に は 行き ませ ん でし た
    assert ["に", "p"] in parts and ["は", "p"] in parts
    assert all(k == "v" for kana, k in parts if kana not in ("に", "は"))
    # でした is a conjugation, not the particle で
    parts = answer_parts(tokenize("元気でした")[1:])
    assert all(k == "v" for _, k in parts), parts


def test_alternatives_fit_the_context():
    from alternatives import alternatives

    def alts(pid, ja, blank):
        ts = tokenize(ja)
        start = ja.rindex(blank)  # the last one (テニスが…が)
        a = next(k for k, t in enumerate(ts) if t.start == start)
        b = next(k for k, t in enumerate(ts) if t.end == start + len(blank)) + 1
        return alternatives(pid, blank, ts, a, b, {blank})

    assert alts("kara_because", "雨が降っているから、出かけない。", "から") == ["ので"]
    assert alts("kara_because", "学生だから、お金がない。", "から") == [], "だので is wrong"
    assert alts("kara_because", "一人になりたくないからです。", "から") == [], "のでです is wrong"
    assert alts("ga_but", "テニスがしたいのですが。", "が") == ["けれども", "けれど", "けど"], "not ですのに"
    assert alts("you_da", "子供のようだ。", "ようだ") == [], "子供のみたいだ is wrong"
    assert alts("you_da", "まるで酔っているようだ。", "ようだ") == ["みたいだ", "みたい"], "not まるで…らしい"
    assert alts("mitai", "もう嘘みたいだったよ。", "みたい") == [], "嘘らしいだった is wrong"
    assert alts("mitai", "風邪引いたみたい。", "みたい") == ["ようだ", "らしい"]
    assert "かもしれない" not in alts("darou", "失敗したらどうなるだろう。", "だろう"), "a question"
    assert "かもしれない" in alts("darou", "彼はおそらく来るだろう。", "だろう")
    # the blank includes the verb: same politeness
    ts = tokenize("行かなければなりません。")
    assert alternatives("nakereba", "いかなければなりません", ts, 0, len(ts) - 1, set()) == [
        "いかなくてはいけません", "いかなくてはなりません", "いかないといけません"]


def test_more_alternatives_and_their_context_rules():
    from alternatives import alternatives

    def alts(pid, ja, blank, kana=None):
        ts = tokenize(ja)
        start = ja.rindex(blank)
        a = next(k for k, t in enumerate(ts) if t.start == start)
        b = next(k for k, t in enumerate(ts) if t.end == start + len(blank)) + 1
        return alternatives(pid, kana or blank, ts, a, b, {kana or blank})

    assert alts("okage_de", "先生のおかげで合格した。", "おかげで") == ["せいで"]
    assert alts("naide", "朝ご飯を食べないで出かけた。", "食べないで", "たべないで") == ["たべずに"]
    assert alts("naide", "勉強しないで遊んだ。", "しないで") == ["せずに"], "する: せずに"
    assert alts("zu_ni", "勉強せずに遊んだ。", "せずに") == ["しないで"]
    assert alts("naide", "泣かないでください。", "泣かないで", "なかないで") == [], "a request: no ずに"
    assert alts("darake", "服が泥だらけになった。", "だらけ") == ["まみれ"]
    assert alts("darake", "この作文は間違いだらけだ。", "だらけ") == [], "間違いまみれ is wrong"
    assert alts("tabi_ni", "会うたびに、彼は背が伸びている。", "たびに") == ["ごとに"]
    assert alts("tabi_ni", "会議のたびに、同じ話をする。", "たびに") == [], "会議のごとに is wrong"
    assert alts("uchi_ni", "暗くならないうちに帰ろう。", "うちに") == [], "ないあいだに is wrong"
    assert alts("uchi_ni", "若いうちに旅行したい。", "うちに") == ["あいだに"]
    assert alts("sae", "時間さえあれば行ける。", "さえ") == [], "さえ〜ば: no すら"
    assert alts("hodo", "彼ほど背が高くない。", "ほど") == [], "AほどBない: no くらい"
    assert alts("kuse_ni", "子供のくせに生意気だ。", "くせに") == [], "子供ののに is wrong"
    assert "くせに" in alts("noni", "知っているのに教えてくれない。", "のに")
    assert alts("sou_hear", "明日は雨だそうだ。", "そうだ") == ["ということだ", "とのことだ"], "雨だらしい is wrong"
    assert alts("sou_hear", "明日は雨が降るそうだ。", "そうだ") == ["らしい", "ということだ", "とのことだ"]
    assert alts("ni_kagirazu", "子供に限らず、大人も楽しめる。", "に限らず", "にかぎらず")[:2] == ["だけでなく", "だけではなく"]
    assert "にかぎらず" not in alts("dake_de_naku", "歌うだけでなく、踊りもする。", "だけでなく"), "after a verb: no に限らず"
    assert alts("gurai", "彼は君と同じくらい速く走る。", "くらい") == [], "同じほど sounds odd"
    assert alts("naide", "音を立てないで。", "立てないで", "たてないで") == [], "please don't: no ずに"
    assert alts("ni_shitagatte", "ご忠告に従って行動します。", "に従って", "にしたがって") == [], "obeying, not 'as'"
    assert alts("uchi_ni", "近いうちに会いましょう。", "うちに") == [], "近いうちに: set phrase"
    assert "ですら" not in alts("sae", "時間さえもない。", "さえ"), "さえ ↔ すら, でさえ ↔ ですら"
    assert alts("gurai", "どのくらいバスを待っているんですか。", "くらい") == [], "どのほど is wrong"
    assert alts("gurai", "そこへ着くのにどれぐらいかかりますか。", "ぐらい") == ["ほど"], "どれほど is fine"
    assert alts("ni_shitagatte", "お父さんに従いなさい。", "に従い", "にしたがい") == [], "obey"


# --- the verb given as a hint is the one in the answer, endings that make a new verb included
import json  # noqa: E402

import build  # noqa: E402

ALL = {p["id"]: p for p in build.all_points()}


def hint_for(pid, sentence):
    toks = tokenize(sentence)
    (a, b, h), = ALL[pid]["match"](toks)
    word, _, a2 = build.hint_verb(toks, a, b, h, build.OWNED.get(pid, set()))
    return word, "".join(t.s for t in toks[a2:b])


@pytest.mark.parametrize("pid, sentence, hint, blank", [
    # the user's case: 食べる was given for 食べすぎない限り
    ("nai_kagiri", "食べすぎないかぎり、何を食べてもかまわない。", "食べすぎる", "食べすぎないかぎり"),
    ("tara", "名前が呼ばれたら返事をしろ。", "呼ばれる", "呼ばれたら"),
    ("sou_look", "雨が降り出しそうだ。", "降り出す", "降り出しそう"),
    ("zu_ni", "彼女は両親に知らせずに結婚した。", "知らせる", "知らせずに"),
    # the ending is what the point is about: the plain verb
    ("sugiru", "昨日は食べ過ぎた。", "食べる", "食べ過ぎた"),
    ("passive", "私は祖母に育てられた。", "育てる", "育てられた"),
    ("causative", "母は弟に野菜を食べさせた。", "食べる", "食べさせた"),
    # humble お〜できる: the お goes in the blank, 話しできる alone isn't a word
    ("te_yokatta", "昨日はお会いできてよかったです。", "お会いできる", "お会いできてよかった"),
])
def test_hint_is_the_verb_of_the_answer(pid, sentence, hint, blank):
    assert hint_for(pid, sentence) == (hint, blank)


def test_built_hints_match_their_answers():
    """Every hint in the built content: the verb the blank starts with, with its endings (see
    test_hint_is_the_verb_of_the_answer), as the pipeline computes it now."""
    content = json.loads((Path(__file__).resolve().parents[2] / "data/build/content.json").read_text())
    bad = []
    for p in content["points"]:
        for s in p["sentences"]:
            hint = (s.get("hint") or "").split(" · ")[0].split("（")[0]
            a, b = s["cloze"]
            blank = s["ja"][a:b]
            for ending in ("すぎ", "過ぎ", "出し", "始め", "終わ", "続け"):
                stem = blank.split(ending)[0]
                if hint and ending in blank and p["id"] not in ("sugiru", "dasu", "hajimeru", "owaru", "tsuzukeru") \
                        and stem and hint.startswith(stem) and not hint.startswith(stem + ending[0]):
                    bad.append((p["id"], s["ja"], hint))
    assert not bad, bad


@pytest.mark.parametrize("pid, sentence, blank", [
    # user reports: the blank stopped on a contracted stem and left the て / た outside
    ("nuku", "山を掘りぬいて、トンネルを作った。", "掘りぬいて"),
    ("zurai", "居づらかったから、帰ったんだ。", "居づらかった"),
    ("garu", "彼は死ぬのを怖がっている。", "怖がって"),
    # a full stem stays as it was: 食べ過ぎ|た would be wrong anyway, the point's own tail
    ("sugiru", "昨日は食べ過ぎた。", "食べ過ぎた"),
])
def test_blank_takes_the_te_or_ta_of_a_contracted_stem(pid, sentence, blank):
    toks = tokenize(sentence)
    (a, b, h), = ALL[pid]["match"](toks)
    s = build.to_sentence(0, a, b, h, {0: dict(ja=sentence, en="", owner="")}, {0: toks})
    assert sentence[slice(*s["cloze"])] == blank


def _span(ja, blank):
    ts = tokenize(ja)
    start = ja.rindex(blank)
    a = next(k for k, t in enumerate(ts) if t.start == start)
    b = next(k for k, t in enumerate(ts) if t.end == start + len(blank)) + 1
    return ts, a, b


def test_similar_points_now_give_a_nuance_hint():
    from alternatives import alternatives

    def alts(pid, ja, blank, kana=None):
        ts, a, b = _span(ja, blank)
        return alternatives(pid, kana or blank, ts, a, b, {kana or blank})

    # 上は / 以上(は) / からには: close enough to say "possible, but ..."
    assert set(alts("kara_ni_wa", "日本に来たからには、日本語を覚えたい。", "からには")) == {"うえは", "いじょうは", "いじょう"}
    assert "からには" in alts("ue_wa", "約束した上は、必ず守ります。", "上は", "うえは")
    assert "からには" in alts("ijou_wa", "引き受けた以上、最後までやります。", "以上", "いじょう")
    assert alts("wo_towazu", "経験を問わず、誰でも応募できます。", "を問わず", "をとわず") == ["にかかわらず"]
    assert alts("nikui", "この本は読みにくい。", "読みにくい", "よみにくい") == ["よみづらい"], "not がたい (emotional)"
    assert alts("shika_nai", "やるしかない。", "しかない") == ["ほかない", "よりほかない", "ほかはない"]
    assert alts("nashi_ni", "昨夜彼は休憩なしで働いた。", "なしで") == ["ぬきで"], "で for で"
    assert alts("koto_wa_nai", "二度と彼に会うことはない。", "ことはない") == [], "never: not までもない"


def test_second_pass_groups_and_their_limits():
    from alternatives import alternatives

    def alts(pid, ja, blank, kana=None):
        ts, a, b = _span(ja, blank)
        return alternatives(pid, kana or blank, ts, a, b, {kana or blank})

    # just did
    assert alts("tabakari", "日本に来たばかりです。", "ばかりです") == ["ところです"]
    assert alts("tokoro_da", "今、家に着いたところです。", "ところです") == ["ばかりです"]
    assert alts("tokoro_da", "これから出かけるところだ。", "ところだ") == [], "about to: not ばかり"
    assert alts("tabakari", "生まれたばかりの赤ちゃん。", "ばかり") == [], "ところの is wrong"
    # start to; 思い出す is "remember", not "start"
    assert alts("hajimeru", "雨が降り始めた。", "降り始めた", "ふりはじめた") == ["ふりだした"]
    assert alts("dasu", "赤ちゃんが泣き出した。", "泣き出した", "なきだした") == ["なきはじめた"]
    assert alts("dasu", "昔のことを思い出した。", "思い出した", "おもいだした") == []
    # one way: 際 → とき, never とき → 際 (子供の際 is wrong)
    assert alts("sai", "お降りの際は、足元にご注意ください。", "際は", "さいは") == ["ときは"]
    assert alts("toki", "子供の時は、よく遊んだ。", "時は", "ときは") == []
    assert alts("dake_atte", "プロだけあって、上手だ。", "だけあって") == ["だけに"]
    assert alts("dake_ni", "期待していただけに、がっかりした。", "だけに") == []
    # after a noun; 兼ねている is "also serves as"; 帰りがてら is a verb stem
    assert alts("gatera", "散歩がてら、本屋に寄った。", "がてら") == ["かたがた", "をかねて"]
    assert alts("wo_kanete", "この部屋は書斎を兼ねている。", "を兼ね", "をかね") == []
    assert alts("gatera", "仕事から帰りがてらスーパーに行ってきた。", "がてら") == []
    assert alts("no_itari", "お目にかかれて光栄の至りです。", "の至り", "のいたり") == ["のきわみ"]
    assert alts("no_itari", "若気の至りだった。", "の至り", "のいたり") == [], "a set phrase"
    assert alts("no_kiwami", "贅沢の極みだ。", "の極み", "のきわみ") == [], "贅沢の至り is odd"
    assert alts("made_mo_nai", "わざわざ行くまでもない。", "までもない") == ["ことはない"]
    assert alts("made_mo_nai", "言うまでもない。", "までもない") == [], "needless to say: a set phrase"
    assert alts("koto_wa_nai", "心配することはない。", "ことはない") == [], "ことはない is also 'never': one way"
    assert alts("tsumori", "来年日本へ行くつもりです。", "つもりです") == ["よていです"]
    assert alts("tsumori", "冗談のつもりだった。", "つもりだった") == [], "冗談の予定 is wrong"
    assert alts("mono_wo", "言ってくれれば手伝ったものを。", "ものを") == ["のに"]
    assert "ものを" in alts("noni", "言ってくれればよかったのに。", "のに"), "a regret after 〜ば"
    assert "ものを" not in alts("noni", "知っているのに教えてくれない。", "のに")
    assert alts("mono_wo", "分かっていようものを。", "ものを") == [], "ようのに is wrong"
    assert alts("gatai", "信じがたい話だ。", "信じがたい", "しんじがたい") == ["しんじにくい", "しんじづらい"]
    assert alts("gatai", "満足すべきものとは言いがたい。", "言いがたい", "いいがたい") == [], "a set phrase"
    # the verb goes back to its dictionary form, the tense and politeness stay
    assert alts("zaru_wo_enai", "私はそこで働かざるをえなかった。", "働かざるをえなかった", "はたらかざるをえなかった") == [
        "はたらくしかなかった", "はたらくほかなかった"]
    assert alts("zaru_wo_enai", "試合を中止せざるを得ない。", "中止せざるを得ない", "ちゅうしせざるをえない") == [
        "ちゅうしするしかない", "ちゅうしするほかない"]
    assert alts("zaru_wo_enai", "あきらめざるをえなかった。", "あきらめざるをえなかった")[0] == "あきらめるしかなかった"
    # a time: ごろ ↔ ぐらい; a length or 子供のころ: no; 3時ほど is wrong
    assert alts("goro", "３時ごろに来てください。", "ごろ") == ["ぐらい", "くらい"]
    assert alts("goro", "子供のころ、よく泳いだ。", "ころ") == []
    assert alts("gurai", "３時ぐらいに来て。", "ぐらい") == ["ごろ", "ころ"]
    assert alts("gurai", "３時間ぐらいかかる。", "ぐらい") == ["ほど"]
    assert alts("to_tomo_ni", "年を取るとともに、体が弱くなる。", "とともに") == ["につれて", "にしたがって", "にともなって"]
    assert alts("to_tomo_ni", "友達とともに旅行した。", "とともに") == [], "together with"
    assert "とともに" in alts("ni_tsurete", "時間がたつにつれて、忘れていく。", "につれて")
    assert alts("ni_hikikae", "兄にひきかえ、弟は真面目だ。", "にひきかえ") == ["にたいして"]
    assert alts("ni_taishite", "先生に対して失礼だ。", "に対して", "にたいして") == [], "toward"
    assert alts("igai", "日曜日以外は休みです。", "以外は", "いがいは") == ["をのぞいては", "をのぞいて"]
    assert alts("igai", "これ以外の方法はない。", "以外", "いがい") == [], "を除いての is wrong"
    assert alts("mono_dakara", "静かなものだから、眠ってしまった。", "ものだから") == ["ので"], "静かなから is wrong"
    assert "ものだから" not in alts("kara_because", "寒いから窓を閉めて。", "から"), "not before a request"
    assert alts("bakari_only", "彼は肉ばかり食べる。", "ばかり") == ["だけ"]
    assert alts("dake", "一つだけください。", "だけ") == [], "一つばかり is 'about one'"
    assert alts("ge", "彼女は悲しげに笑った。", "悲しげに", "かなしげに") == ["かなしそうに"]
    assert alts("sou_look", "彼女は若そうに見える。", "若そう", "わかそう") == [], "若げ is wrong"
    assert alts("sou_look", "雨が降りそうだ。", "降りそう", "ふりそう") == [], "a verb: no げ"
    assert alts("osore_ga_aru", "台風が来るおそれがある。", "おそれがある") == ["かもしれない"]
    assert alts("osore_ga_aru", "台風のおそれがある。", "おそれがある") == [], "台風のかもしれない is wrong"
    assert "おそれがある" not in alts("kamoshirenai", "明日は晴れるかもしれない。", "かもしれない"), "good news"


def test_other_forms_of_the_same_point():
    import forms
    assert forms.variants("wo_kikkake_ni", ["を契機に", "をけいきに"]) == [
        "をきっかけにして", "をきっかけとして", "をきっかけに", "をきに", "を機に"]
    assert "ぬきで" in forms.variants("nuki", ["抜きに", "ぬきに"])
    assert forms.variants("te_shimau", ["食べてしまった", "たべてしまった"])[-1:] == ["たべちゃった"]
    assert "たべてしまった" in forms.variants("te_shimau", ["食べちゃった", "たべちゃった"])
    assert forms.variants("te_oku", ["やっておく"]) == ["やっとく"]
    assert forms.variants("dake", ["だけ"]) == [], "no forms: nothing"
    # spellings that are just as right are accepted
    assert forms.same("gurai", ["ぐらい"]) == ["くらい"]
    # shown under the title, once each, kanji first
    assert forms.display_forms("wo_kikkake_ni", "〜をきっかけに")[-2:] == ["〜を契機に", "〜を機に"]
    assert forms.display_forms("ijou_wa", "〜以上(は)") == [], "the title says it already"


def test_short_titles_keep_the_other_forms_aside():
    import build
    assert build.short_title("〜抜きで / 〜を抜きにして") == ("〜抜きで", ["〜を抜きにして"])
    assert build.short_title("〜いかんで / いかんによって") == ("〜いかんで", ["〜いかんによって"])
    assert build.short_title("〜中 (じゅう / ちゅう)") == ("〜中 (じゅう / ちゅう)", [])


@pytest.mark.parametrize("ja,blank,swaps", [
    ("明日学校に行きます。", "行きます", ["いく"]),
    ("昨日学校に行った。", "行った", ["いきました"]),
    ("彼は来ません。", "来ません", ["こない"]),
    ("宿題をしませんでした。", "しませんでした", ["しなかった"]),
    ("日本語を勉強しています。", "しています", ["している"]),
    ("私は学生です。", "です", ["だ"]),
    ("この店は安いです。", "安いです", ["やすい"]),
    ("この本は高かった。", "高かった", ["たかかったです"]),
    ("彼は行かないよ。", "行かない", ["いきません", "いかないです"]),
    ("明日は雨でしょう。", "でしょう", ["だろう"]),
    ("会議はありません。", "ありません", ["ない"]),
    ("本を読んでしまった。", "読んでしまった", ["よんでしまいました"]),
    ("行くと思う。", "行く", []),  # not the end of the sentence: plain only
    ("行きますから、待ってください。", "行きます", []),
])
def test_the_other_politeness_at_the_end_of_a_sentence(ja, blank, swaps):
    import forms
    assert forms.polite_swaps(*_span(ja, blank)) == swaps
