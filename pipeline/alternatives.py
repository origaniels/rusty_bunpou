"""Grammar points that can often take each other's place in a sentence (から / ので, けど / が, ...).

When the learner types another point of the same group where it fits, the answer is possible but
not what the exercise is about: the app says what nuance the expected point adds (without giving
the answer) and lets them try again.

Each member lists the endings its blank can have, with a key: an ending is only swapped for one
with the same key (polite for polite, past for past); key "" matches any. `after(prev)` says
whether the ending can follow the token just before the blank (ので needs な after a noun, not だ).
"""
from __future__ import annotations

from jp import Tok

PLAIN, POLITE, PAST, POLITE_PAST, ATTR = "plain", "polite", "past", "polite-past", "attr"


def _any(prev: Tok | None) -> bool:
    return True


def _not_after_da(prev: Tok | None) -> bool:
    return not (prev and prev.s == "だ")


def _noni_after(prev: Tok | None) -> bool:
    # 静かなのに, 行ったのに; not だのに / ですのに / ますのに, nor ののに (子供のくせに)
    return not (prev and prev.s in ("だ", "です", "ます", "の"))


def _not_after_na(prev: Tok | None) -> bool:
    return not (prev and prev.s == "な")


def _you_da_after(prev: Tok | None) -> bool:
    # verb / adjective / auxiliary, or の / な (子供のようだ, 静かなようだ); not a bare noun
    return bool(prev) and (prev.p1 in ("動詞", "形容詞", "助動詞") or prev.s in ("の", "な"))


def _verb_before(prev: Tok | None) -> bool:
    # right after a verb or an auxiliary (会うたびに, 知りつつも), not after a noun or の
    return bool(prev) and prev.p1 in ("動詞", "助動詞")


def _verb_adj_before(prev: Tok | None) -> bool:
    return bool(prev) and prev.p1 in ("動詞", "助動詞", "形容詞")


def _noun_before(prev: Tok | None) -> bool:
    # right after a noun (子供に限らず, 英語はもとより)
    return bool(prev) and prev.p1 in ("名詞", "代名詞") or bool(prev) and prev.p1 == "接尾辞" and prev.p2.startswith("名詞")


def _not_after_no_na(prev: Tok | None) -> bool:
    return not (prev and prev.s in ("の", "な"))


def _not_after_na_da(prev: Tok | None) -> bool:
    return not (prev and prev.s in ("な", "だ"))


def _mitai_after(prev: Tok | None) -> bool:
    # verb / adjective / noun directly (子供みたい), not after の / な
    return bool(prev) and prev.s not in ("の", "な") and prev.p1 in ("動詞", "形容詞", "助動詞", "名詞", "代名詞", "形状詞")


def _after_ta(prev: Tok | None) -> bool:
    # right after the past (食べたところだ: just did)
    return bool(prev) and prev.p1 == "助動詞" and prev.lemma == "た"


def _plan_after(prev: Tok | None) -> bool:
    # after a verb, not after the past (行ったつもり: "as if I had gone") nor a noun (冗談のつもり)
    return bool(prev) and prev.p1 in ("動詞", "助動詞") and prev.lemma != "た"


def _not_after_ta(prev: Tok | None) -> bool:
    return not (prev and prev.p1 == "助動詞" and prev.lemma == "た")


def _not_after_no(prev: Tok | None) -> bool:
    return not (prev and prev.s == "の")


def _plain_before(prev: Tok | None) -> bool:
    # a plain verb or adjective, or な (遅れたものだから, 静かなものだから)
    return bool(prev) and (prev.p1 in ("動詞", "助動詞", "形容詞") or prev.s == "な")


# group -> [(point id, [(ending, key)], after)]
GROUPS: list[list[tuple[str, list[tuple[str, str]], object]]] = [
    [  # giving a reason
        ("kara_because", [("から", "")], _not_after_na),
        ("node", [("ので", "")], _not_after_da),
    ],
    [  # but
        ("ga_but", [("が", "")], _not_after_na),
        ("kedo", [("けれども", ""), ("けれど", ""), ("けど", "")], _not_after_na),
        ("noni", [("のに", "")], _noni_after),
    ],
    [  # must
        ("nakereba", [("なければならない", PLAIN), ("なければなりません", POLITE), ("なければいけない", PLAIN),
                      ("なければいけません", POLITE)], _any),
        ("nakute_wa", [("なくてはいけない", PLAIN), ("なくてはいけません", POLITE), ("なくてはならない", PLAIN),
                       ("なくてはなりません", POLITE)], _any),
        ("naito", [("ないといけない", PLAIN), ("ないといけません", POLITE)], _any),
    ],
    [  # probably / maybe
        ("kamoshirenai", [("かもしれない", ""), ("かもしれません", "")], _any),
        ("deshou", [("でしょう", "")], _any),
        ("darou", [("だろう", "")], _any),
    ],
    [  # seems
        ("you_da", [("ようでした", POLITE_PAST), ("ようだった", PAST), ("ようです", POLITE), ("ようだ", PLAIN),
                    ("ような", ATTR)], _you_da_after),
        ("mitai", [("みたいでした", POLITE_PAST), ("みたいだった", PAST), ("みたいです", POLITE), ("みたいだ", PLAIN),
                   ("みたいな", ATTR), ("みたい", PLAIN)], _mitai_after),
        ("rashii", [("らしかった", PAST), ("らしいです", POLITE), ("らしい", PLAIN)], _mitai_after),
    ],
    [  # about
        ("ni_tsuite", [("については", "wa"), ("についての", "no"), ("について", "te")], _any),
        ("ni_kanshite", [("に関しては", "wa"), ("に関しての", "no"), ("に関して", "te"), ("にかんしては", "wa"),
                         ("にかんしての", "no"), ("にかんして", "te")], _any),
        ("wo_megutte", [("をめぐっては", "wa"), ("をめぐる", "no"), ("をめぐって", "te")], _any),
    ],
    [  # hearsay
        ("sou_hear", [("そうでした", POLITE_PAST), ("そうです", POLITE), ("そうだ", PLAIN)], _verb_adj_before),
        ("rashii", [("らしいです", POLITE), ("らしい", PLAIN)], _not_after_na_da),
        ("to_iu_koto_da", [("ということです", POLITE), ("ということだ", PLAIN), ("とのことです", POLITE),
                           ("とのことだ", PLAIN)], _verb_adj_before),
    ],
    [  # a cause, good or bad
        ("okage_de", [("おかげで", "de"), ("おかげだ", "da"), ("おかげです", "desu"), ("おかげか", "ka")], _any),
        ("sei_de", [("せいで", "de"), ("せいだ", "da"), ("せいです", "desu"), ("せいか", "ka")], _any),
    ],
    [  # while (a span of time)
        ("uchi_ni", [("うちに", "")], _any),
        ("aida", [("あいだに", "")], _any),
    ],
    [  # while doing
        ("nagara", [("ながら", "")], _verb_before),
        ("tsutsu", [("つつ", "")], _verb_before),
    ],
    [  # although
        ("nagara_mo", [("ながらも", "")], _any),
        ("tsutsu_mo", [("つつも", "")], _verb_before),
    ],
    [  # covered with
        ("darake", [("だらけ", "")], _any),
        ("mamire", [("まみれ", "")], _any),
    ],
    [  # without doing (ないで / ずに: converted in alternatives(), the verb form changes)
        ("naide", [("ないで", "")], _any),
        ("zu_ni", [("ずに", "")], _any),
    ],
    [  # every time
        ("tabi_ni", [("たびに", "")], _verb_before),
        ("goto_ni", [("ごとに", "")], _verb_before),
    ],
    [  # as one thing changes, so does another
        ("ni_tsurete", [("につれて", "te"), ("につれ", "ren")], _any),
        ("ni_shitagatte", [("にしたがって", "te"), ("にしたがい", "ren")], _any),
        ("ni_tomonatte", [("にともなって", "te"), ("にともない", "ren")], _any),
    ],
    [  # on the occasion of
        ("ni_saishite", [("にさいして", "te"), ("にさいし", "ren")], _any),
        ("ni_atatte", [("にあたって", "te"), ("にあたり", "ren")], _any),
    ],
    [  # not only ... but also
        ("dake_de_naku", [("だけでなく", ""), ("だけではなく", ""), ("ばかりでなく", "")], _any),
        ("nomi_narazu", [("のみならず", "")], _any),
        ("bakari_ka", [("ばかりか", "")], _any),
        ("ni_kagirazu", [("にかぎらず", "")], _noun_before),
        ("wa_motoyori", [("はもとより", "")], _noun_before),
        ("wa_mochiron", [("はもちろん", "")], _noun_before),
        ("mo_sarukoto_nagara", [("もさることながら", "")], _noun_before),
        ("ni_todomarazu", [("にとどまらず", "")], _noun_before),
    ],
    [  # on the other hand
        ("ippou", [("いっぽうでは", ""), ("いっぽうで", "")], _any),
        ("hanmen", [("はんめん", "")], _any),
    ],
    [  # even
        ("sae", [("でさえ", "de"), ("さえ", "bare")], _any),
        ("sura", [("ですら", "de"), ("すら", "bare")], _any),
    ],
    [  # it must be / it should be
        ("ni_chigainai", [("にちがいない", PLAIN), ("にちがいありません", POLITE)], _not_after_no_na),
        ("hazu", [("はずだ", PLAIN), ("はずです", POLITE)], _you_da_after),
    ],
    [  # about, to the extent of
        ("hodo", [("ほど", "")], _any),
        ("gurai", [("くらい", ""), ("ぐらい", "")], _any),
    ],
    [  # in the end, after all that
        ("ageku", [("あげくのはてに", "hate"), ("あげくに", "ni"), ("あげく", "bare")], _any),
        ("sue_ni", [("すえに", "ni"), ("すえ", "bare")], _any),
    ],
    [  # for, considering
        ("ni_shite_wa", [("にしては", "")], _not_after_no_na),
        ("wari_ni", [("わりには", ""), ("わりに", "")], _verb_adj_before),
    ],
    [  # although, with blame
        ("noni", [("のに", "")], _noni_after),
        ("kuse_ni", [("くせに", "")], _not_after_na_da),
    ],
    [  # now that, since (so I must)
        ("ue_wa", [("うえは", "")], _verb_before),
        ("ijou_wa", [("いじょうは", ""), ("いじょう", "")], _verb_before),
        ("kara_ni_wa", [("からには", "")], _verb_before),
    ],
    [  # regardless of
        ("ni_kakawarazu", [("にかかわらず", "")], _any),
        ("wo_towazu", [("をとわず", "")], _any),
    ],
    [  # although (contrary to what you'd expect)
        ("mono_no", [("ものの", "")], _verb_adj_before),
        ("ni_mo_kakawarazu", [("にもかかわらず", "")], _any),
    ],
    [  # have no choice but to
        ("shika_nai", [("しかない", PLAIN), ("しかありません", POLITE)], _verb_before),
        ("hoka_nai", [("ほかない", PLAIN), ("ほかありません", POLITE), ("よりほかない", PLAIN), ("ほかはない", PLAIN)], _verb_before),
    ],
    [  # unbearably, can't help (feeling)
        ("te_tamaranai", [("てたまらない", PLAIN), ("でたまらない", "de")], _any),
        ("te_shou_ga_nai", [("てしょうがない", PLAIN), ("でしょうがない", "de"), ("てしかたがない", PLAIN),
                            ("でしかたがない", "de")], _any),
    ],
    [  # there's no way that
        ("wake_ga_nai", [("わけがない", PLAIN), ("わけがありません", POLITE)], _any),
        ("hazu_ga_nai", [("はずがない", PLAIN), ("はずがありません", POLITE)], _any),
    ],
    [  # it must be, surely
        ("ni_chigainai", [("にちがいない", PLAIN), ("にちがいありません", POLITE)], _not_after_no_na),
        ("ni_kimatte_iru", [("にきまっている", PLAIN), ("にきまってる", PLAIN), ("にきまっています", POLITE)], _not_after_no_na),
    ],
    [  # even if, whether
        ("ni_shite_mo", [("にしても", "")], _any),
        ("ni_shiro", [("にしろ", ""), ("にせよ", "")], _any),
    ],
    [  # in line with, based on
        ("ni_sotte", [("にそって", "te"), ("にそった", "ta")], _any),
        ("ni_soku_shite", [("にそくして", "te"), ("にそくした", "ta")], _any),
        ("ni_motozuite", [("にもとづいて", "te"), ("にもとづいた", "ta"), ("にもとづく", "ta")], _any),
        ("wo_moto_ni", [("をもとにして", "te"), ("をもとに", "te"), ("をもとにした", "ta")], _any),
    ],
    [  # from the standpoint of
        ("ni_totte", [("にとっては", "wa"), ("にとって", "")], _noun_before),
        ("ni_shitara", [("にしてみれば", ""), ("にしたら", ""), ("にすれば", "")], _noun_before),
    ],
    [  # when it comes to
        ("to_naru_to", [("となると", ""), ("となれば", "")], _any),
        ("tomo_naru_to", [("ともなると", ""), ("ともなれば", "")], _any),
    ],
    [  # unless
        ("nai_kagiri", [("ないかぎり", "")], _any),
        ("nai_koto_ni_wa", [("ないことには", "")], _any),
    ],
    [  # without
        ("nashi_ni", [("なしに", "ni"), ("なしでは", "wa"), ("なしで", "de")], _noun_before),
        ("naku_shite", [("なくしては", "wa"), ("なくして", "ni")], _noun_before),
        ("nuki", [("ぬきでは", "wa"), ("ぬきで", "de"), ("ぬきに", "ni")], _noun_before),
    ],
    [  # without doing
        ("koto_naku", [("ことなく", "")], _verb_before),
        ("koto_nashi_ni", [("ことなしに", "")], _verb_before),
    ],
    [  # as soon as
        ("ya_ina_ya", [("やいなや", "")], _verb_before),
        ("ga_hayai_ka", [("がはやいか", "")], _verb_before),
        ("nari", [("なり", "")], _verb_before),
    ],
    [  # in order to
        ("tame_ni", [("ために", "")], _verb_before),
        ("beku", [("べく", "")], _verb_before),
    ],
    [  # you should
        ("beki", [("べきだ", PLAIN), ("べきです", POLITE)], _verb_before),
        ("koto_da", [("ことだ", PLAIN), ("ことです", POLITE)], _verb_before),
    ],
    [  # worth
        ("ni_atai_suru", [("にあたいする", "")], _any),
        ("ni_taru", [("にたる", "")], _any),
    ],
    # ---- groups added in the second pass; some only work one way (see _swap_ok)
    [  # just did
        ("tabakari", [("ばかりでした", POLITE_PAST), ("ばかりだった", PAST), ("ばかりです", POLITE), ("ばかりだ", PLAIN),
                      ("ばかり", "bare")], _after_ta),
        ("tokoro_da", [("ところでした", POLITE_PAST), ("ところだった", PAST), ("ところです", POLITE), ("ところだ", PLAIN),
                       ("ところ", "bare")], _after_ta),
    ],
    [  # start to (only some verbs take 出す: see _context_ok)
        ("hajimeru", [("はじめました", "mashita"), ("はじめます", "masu"), ("はじめたら", "tara"), ("はじめた", "ta"),
                      ("はじめて", "te"), ("はじめる", "ru"), ("はじめ", "stem")], _verb_before),
        ("dasu", [("だしました", "mashita"), ("だします", "masu"), ("だしたら", "tara"), ("だした", "ta"),
                  ("だして", "te"), ("だす", "ru"), ("だし", "stem")], _verb_before),
    ],
    [  # when, on the occasion (際 is formal and only for events: one way)
        ("sai", [("さいには", "niwa"), ("さいに", "ni"), ("さいは", "wa"), ("さい", "bare")], _any),
        ("toki", [("ときには", "niwa"), ("ときに", "ni"), ("ときは", "wa"), ("とき", "bare")], _any),
    ],
    [  # as you'd expect from (だけに also "all the more because": one way)
        ("dake_atte", [("だけあって", "")], _any),
        ("dake_ni", [("だけに", "")], _any),
    ],
    [  # doing one thing while also doing another (after a noun)
        ("gatera", [("がてら", "te")], _noun_before),
        ("katagata", [("かたがた", "te")], _noun_before),
        ("wo_kanete", [("をかねて", "te"), ("をかね", "ren"), ("をかねた", "ta")], _noun_before),
    ],
    [  # the height of
        ("no_itari", [("のいたり", "")], _noun_before),
        ("no_kiwami", [("のきわみ", "")], _noun_before),
    ],
    [  # there's no need to
        ("made_mo_nai", [("までもありません", POLITE), ("までもない", PLAIN)], _not_after_ta),
        ("koto_wa_nai", [("ことはありません", POLITE), ("ことはない", PLAIN)], _not_after_ta),
    ],
    [  # plan to
        ("tsumori", [("つもりでした", POLITE_PAST), ("つもりだった", PAST), ("つもりです", POLITE), ("つもりだ", PLAIN),
                     ("つもり", "bare")], _plan_after),
        ("yotei", [("よていでした", POLITE_PAST), ("よていだった", PAST), ("よていです", POLITE), ("よていだ", PLAIN),
                   ("よてい", "bare")], _plan_after),
    ],
    [  # taking into account → based on (小説をもとに is not 小説を踏まえて: one way)
        ("wo_fumaete", [("をふまえて", "te"), ("をふまえ", "ren"), ("をふまえた", "ta")], _any),
        ("ni_motozuite", [("にもとづいて", "te"), ("にもとづいた", "ta")], _any),
        ("wo_moto_ni", [("をもとにして", "te"), ("をもとに", "te"), ("をもとにした", "ta")], _any),
    ],
    [  # if only, regret (のに → ものを only after 〜ば: see _swap_ok)
        ("mono_wo", [("ものを", "")], _plain_before),
        ("noni", [("のに", "")], _noni_after),
    ],
    [  # hard to (がたい is about what you can't bring yourself to do: one way)
        ("gatai", [("がたかった", "katta"), ("がたく", "ku"), ("がたい", "i")], _verb_before),
        ("nikui", [("にくかった", "katta"), ("にくく", "ku"), ("にくい", "i")], _verb_before),
        ("zurai", [("づらかった", "katta"), ("づらく", "ku"), ("づらい", "i")], _verb_before),
    ],
    [  # have no choice but to (ざるを得ない → しかない: the verb changes, see alternatives())
        ("zaru_wo_enai", [("ざるをえませんでした", POLITE_PAST), ("ざるをえなかった", PAST), ("ざるをえません", POLITE),
                          ("ざるをえない", PLAIN)], _any),
        ("shika_nai", [("しかありませんでした", POLITE_PAST), ("しかなかった", PAST), ("しかありません", POLITE),
                       ("しかない", PLAIN)], _verb_before),
        ("hoka_nai", [("ほかありませんでした", POLITE_PAST), ("ほかなかった", PAST), ("ほかありません", POLITE),
                      ("ほかない", PLAIN)], _verb_before),
    ],
    [  # around (a time): ごろ only for a point in time
        ("goro", [("ごろ", ""), ("ころ", "")], _any),
        ("gurai", [("ぐらい", ""), ("くらい", "")], _any),
    ],
    [  # as (gradually): とともに only for change (see _context_ok)
        ("to_tomo_ni", [("とともに", "")], _any),
        ("ni_tsurete", [("につれて", "")], _any),
        ("ni_shitagatte", [("にしたがって", "")], _any),
        ("ni_tomonatte", [("にともなって", "")], _any),
    ],
    [  # in contrast to (に対して is also "toward": one way)
        ("ni_hikikae", [("にひきかえ", "")], _noun_before),
        ("ni_taishite", [("にたいして", "")], _noun_before),
    ],
    [  # except
        ("wo_nozoite", [("をのぞいては", "wa"), ("をのぞいて", "")], _noun_before),
        ("igai", [("いがいは", "wa"), ("いがい", "")], _noun_before),
    ],
    [  # because, as an excuse (not before a request: one way)
        ("mono_dakara", [("ものだから", ""), ("もんだから", ""), ("もので", "")], _plain_before),
        ("kara_because", [("から", "")], _not_after_na),
        ("node", [("ので", "")], _not_after_da),
    ],
    [  # nothing but → only (だけ ≠ ばかり the other way: 一つばかり is "about one")
        ("bakari_only", [("ばかり", "")], _any),
        ("dake", [("だけ", "")], _any),
    ],
    [  # looking (feelings on the outside)
        ("ge", [("げな", "na"), ("げに", "ni"), ("げだ", "da"), ("げ", "bare")], _any),
        ("sou_look", [("そうな", "na"), ("そうに", "ni"), ("そうだ", "da"), ("そう", "bare")], _any),
    ],
    [  # a risk → maybe (かもしれない isn't always bad news: one way)
        ("osore_ga_aru", [("おそれがありました", POLITE_PAST), ("おそれがあった", PAST), ("おそれがあります", POLITE),
                          ("おそれがある", PLAIN)], _any),
        ("kamoshirenai", [("かもしれませんでした", POLITE_PAST), ("かもしれなかった", PAST), ("かもしれません", POLITE),
                          ("かもしれない", PLAIN)], _not_after_no),
    ],
]

# only one way: typing the second where the first is expected gets the hint, never the reverse
ONE_WAY = {("sai", "toki"), ("dake_atte", "dake_ni"), ("gatai", "nikui"), ("gatai", "zurai"),
           ("zaru_wo_enai", "shika_nai"), ("zaru_wo_enai", "hoka_nai"), ("ni_hikikae", "ni_taishite"),
           ("mono_dakara", "kara_because"), ("mono_dakara", "node"), ("bakari_only", "dake"),
           ("osore_ga_aru", "kamoshirenai"), ("no_itari", "no_kiwami"), ("made_mo_nai", "koto_wa_nai"),
           ("wo_fumaete", "ni_motozuite"), ("wo_fumaete", "wo_moto_ni")}

# 出す after these is "out" (思い出す, 逃げ出す), not "start"
DASU_OUT = {"おもい", "にげ", "ぬけ", "とび", "おい", "よび", "さし", "もち", "とり", "つれ", "かし", "ぬき", "いい", "ひき",
            "おし", "なげ", "ほうり", "はき", "つくり", "うみ", "みいだ", "さがし", "おもいだし"}
# がたい words that are set phrases (言いがたい "can hardly be called", 耐えがたい, 筆舌に尽くしがたい)
GATAI_SET = {"いい", "たえ", "つくし"}
# な-adjectives that take げ (most げ words are しい-adjectives: 悲しげ, 楽しげ)
GE_NA = {"ふあん", "じまん", "とくい", "まんぞく", "ふまん", "しんぱい", "たいくつ", "ふしん", "いぶかし"}
# verbs of change that とともに can follow in the sense "as"
CHANGE_VERBS = {"増える", "減る", "なる", "成る", "進む", "上がる", "下がる", "経つ", "変わる", "衰える", "伸びる", "育つ",
                "広がる", "高まる", "深まる", "近づく", "老いる", "取る"}

# nouns of gradual change: X に伴って / につれて / にしたがって all work after them (after other nouns
# にしたがって means "obeying" and に伴って "along with": no swap)
CHANGE_NOUNS = {"増加", "減少", "進歩", "発展", "変化", "上昇", "低下", "成長", "普及", "発達", "拡大", "進行", "経過",
                "増大", "悪化", "改善", "高齢化", "年齢"}

# nouns that まみれ can follow (something sticky or dirty covering you); だらけ goes with anything
MAMIRE_NOUNS = {"泥", "どろ", "汗", "あせ", "血", "ち", "ほこり", "埃", "油", "あぶら", "砂", "すな", "粉", "こな", "雪", "ゆき",
                "借金", "しゃっきん", "ゴミ", "ごみ", "傷", "きず"}

# what the expected point adds: "That could work, but here we're looking for <nuance>."
NUANCE = {
    "kara_because": ("the more direct, personal way to give a reason (also before requests and opinions)",
                     "la façon plus directe et personnelle de donner une raison (aussi avant une demande ou un avis)"),
    "node": ("the softer, more objective way to give a reason (explanations, polite excuses)",
             "la façon plus douce et objective de donner une raison (explications, excuses polies)"),
    "ga_but": ("the neutral, slightly formal \"but\" (writing, polite speech)",
               "le « mais » neutre, un peu soutenu (à l'écrit, en langage poli)"),
    "kedo": ("the conversational \"but\"",
             "le « mais » de la conversation"),
    "noni": ("a \"but\" that shows surprise or frustration: things didn't go as expected",
             "un « mais » qui exprime la surprise ou la frustration : ça ne s'est pas passé comme prévu"),
    "nakereba": ("the standard \"must\" for rules and duties, a bit formal",
                 "le « devoir » standard, pour les règles et obligations, un peu soutenu"),
    "nakute_wa": ("the spoken \"must\", a little less formal",
                  "le « devoir » de l'oral, un peu moins soutenu"),
    "naito": ("the casual spoken \"have to\", often a personal need",
              "le « il faut » familier de l'oral, souvent un besoin personnel"),
    "kamoshirenai": ("a possibility, not a likely guess (\"maybe, might\")",
                     "une simple possibilité, pas une supposition probable (« peut-être »)"),
    "deshou": ("a polite guess (\"probably\"), or asking for agreement",
               "une supposition polie (« sans doute »), ou demander l'accord"),
    "darou": ("a plain, casual guess (\"probably\"), often in thoughts or writing",
              "une supposition neutre, familière (« sans doute »), souvent en pensée ou à l'écrit"),
    "you_da": ("a judgement from what you observe yourself, a bit formal",
               "un jugement fondé sur ce qu'on observe soi-même, un peu soutenu"),
    "mitai": ("the casual, spoken \"seems / looks like\"",
              "le « on dirait » familier de l'oral"),
    "rashii": ("something you heard or read (hearsay), not your own observation",
               "une information entendue ou lue (ouï-dire), pas sa propre observation"),
    "ni_tsuite": ("the everyday \"about\"",
                  "le « à propos de » courant"),
    "ni_kanshite": ("the formal \"regarding\" (documents, announcements)",
                    "le « concernant » soutenu (documents, annonces)"),
    "sou_hear": ("passing on what you heard, plainly as hearsay (\"I hear that\")",
                 "rapporter ce qu'on a entendu, clairement comme un ouï-dire (« il paraît que »)"),
    "okage_de": ("a cause you are grateful for: it led to something good",
                 "une cause dont on est reconnaissant : elle a mené à quelque chose de bien"),
    "sei_de": ("a cause you blame: it led to something bad",
               "une cause qu'on accuse : elle a mené à quelque chose de mal"),
    "uchi_ni": ("\"while it is still so\": do it in time, before the situation changes",
                "« tant que c'est encore le cas » : le faire à temps, avant que ça change"),
    "aida": ("\"during\" a span of time, neutral, with no idea of urgency",
             "« pendant » une période, neutre, sans idée d'urgence"),
    "nagara": ("the everyday \"while doing\" (two actions at once)",
               "le « en faisant » courant (deux actions à la fois)"),
    "tsutsu": ("the written, formal \"while doing\"",
               "le « en faisant » écrit, soutenu"),
    "nagara_mo": ("the more common \"although\", after verbs, adjectives or nouns",
                  "le « bien que » plus courant, après un verbe, un adjectif ou un nom"),
    "tsutsu_mo": ("the written \"although (doing)\", often for knowing or thinking something and doing the opposite",
                  "le « tout en (faisant) » écrit, souvent : savoir ou penser une chose et faire l'inverse"),
    "darake": ("\"full of, covered in\" anything, usually unpleasant (mistakes, dust, debts)",
               "« plein de, couvert de » n'importe quoi, souvent désagréable (fautes, poussière, dettes)"),
    "mamire": ("\"smeared all over\" with something sticky or dirty (mud, sweat, blood)",
               "« tout maculé » de quelque chose de collant ou de sale (boue, sueur, sang)"),
    "naide": ("the everyday \"without doing\"",
              "le « sans faire » courant"),
    "zu_ni": ("the slightly formal, written \"without doing\"",
              "le « sans faire » un peu soutenu, écrit"),
    "tabi_ni": ("\"each time\" something happens, often with a feeling about it",
                "« chaque fois que » quelque chose arrive, souvent avec un sentiment"),
    "goto_ni": ("\"every\" regular unit or interval (every hour, every time, step by step)",
                "« à chaque » unité ou intervalle régulier (toutes les heures, à chaque fois)"),
    "ni_tsurete": ("\"as\" one thing changes, another changes naturally with it",
                   "« à mesure que » : une chose change, une autre change naturellement avec elle"),
    "ni_shitagatte": ("\"as, in step with\": a change that follows another, a bit formal",
                      "« au fur et à mesure que » : un changement qui en suit un autre, un peu soutenu"),
    "ni_tomonatte": ("\"along with\": a formal word, often for events or official changes",
                     "« avec, en même temps que » : soutenu, souvent pour des événements ou changements officiels"),
    "ni_saishite": ("\"on the occasion of\", at that very moment (formal)",
                    "« à l'occasion de », au moment même (soutenu)"),
    "ni_atatte": ("\"when starting, in preparing for\" something you undertake",
                  "« au moment d'entreprendre », en se préparant à quelque chose"),
    "dake_de_naku": ("the everyday \"not only ... but also\"",
                     "le « non seulement ... mais aussi » courant"),
    "nomi_narazu": ("the formal, written \"not only ... but also\"",
                    "le « non seulement ... mais aussi » soutenu, écrit"),
    "bakari_ka": ("\"not only ... but even\": the second thing is more surprising",
                  "« non seulement ... mais même » : la seconde chose est plus surprenante"),
    "ni_kagirazu": ("\"not limited to\": the first is just one example among many",
                    "« pas seulement » : la première chose n'est qu'un exemple parmi d'autres"),
    "wa_motoyori": ("\"not to mention\": the first is obvious, the second is the point",
                    "« sans parler de » : la première chose va de soi, la seconde compte"),
    "ippou": ("\"while, on the other hand\": two facts set side by side, neutral",
              "« alors que, d'un autre côté » : deux faits mis côte à côte, neutre"),
    "hanmen": ("\"but at the same time\": two sides of one thing, one good and one bad",
               "« mais en revanche » : deux faces d'une même chose, l'une bonne, l'autre mauvaise"),
    "sae": ("the everyday \"even\"",
            "le « même » courant"),
    "sura": ("the literary, emphatic \"even\" (written)",
             "le « même » littéraire et appuyé (à l'écrit)"),
    "ni_chigainai": ("a firm conclusion you've reached: \"it must be\"",
                     "une conclusion ferme : « ça doit être »"),
    "hazu": ("what you expect from what you know: \"it should be\"",
             "ce qu'on attend d'après ce qu'on sait : « ça devrait être »"),
    "hodo": ("\"to the extent of\", a bit formal; also for comparisons",
             "« au point de », un peu soutenu ; aussi pour comparer"),
    "gurai": ("\"about, around\", everyday; also \"at least\" or \"so much that\"",
              "« environ », courant ; aussi « au moins » ou « tellement que »"),
    "ageku": ("\"in the end, after all that\": a tiresome or bad outcome",
              "« à la fin, après tout ça » : une issue pénible ou mauvaise"),
    "sue_ni": ("\"in the end, after long effort\": often a good outcome",
               "« à la fin, après de longs efforts » : souvent une bonne issue"),
    "ni_shite_wa": ("\"for\" someone or something: compared with what you'd expect of it",
                    "« pour » quelqu'un ou quelque chose : par rapport à ce qu'on en attendrait"),
    "wari_ni": ("\"considering\" a degree or amount: more or less than you'd expect",
                "« compte tenu de » un degré ou une quantité : plus ou moins que prévu"),
    "kuse_ni": ("a \"though\" that blames or looks down on someone",
                "un « alors que » qui reproche ou méprise"),
    "ue_wa": ("the formal \"now that\" (written), often after a decision or a promise",
              "le « maintenant que » soutenu (à l'écrit), souvent après une décision ou une promesse"),
    "ijou_wa": ("\"since, given that\": a logical premise, often in rules and firm statements",
                "« du moment que » : une prémisse logique, souvent dans des règles ou des affirmations fermes"),
    "kara_ni_wa": ("the everyday \"now that (I've ...), I must\", personal resolve",
                   "le « puisque (j'ai ...), je dois » courant, une résolution personnelle"),
    "ni_kakawarazu": ("\"regardless of\", often after a pair or a range",
                      "« quel que soit », souvent après une paire ou un éventail"),
    "wo_towazu": ("\"no matter which\" category, formal",
                  "« sans distinction de » catégorie, soutenu"),
    "mono_no": ("\"although\": it's true, but things didn't follow (written)",
                "« bien que » : c'est vrai, mais la suite n'a pas suivi (à l'écrit)"),
    "ni_mo_kakawarazu": ("\"despite\" a fact, formal, often with surprise or criticism",
                         "« malgré » un fait, soutenu, souvent avec surprise ou reproche"),
    "shika_nai": ("the everyday \"have no choice but to\"",
                  "le « il n'y a plus qu'à » courant"),
    "hoka_nai": ("the formal, written \"have no choice but to\"",
                 "le « il n'y a plus qu'à » soutenu, écrit"),
    "te_tamaranai": ("an unbearable feeling or need: \"dying to, so ... I can't stand it\"",
                     "un sentiment ou un besoin insupportable : « mourir d'envie, tellement ... que c'est insupportable »"),
    "te_shou_ga_nai": ("\"so ... I can't help it\", casual and spoken",
                       "« tellement ... que je n'y peux rien », familier, oral"),
    "wake_ga_nai": ("\"there's no way\": it can't be, from reasoning",
                    "« il n'y a aucune chance que » : impossible, par raisonnement"),
    "hazu_ga_nai": ("\"it can't be\": against what you know or expect",
                    "« ça ne peut pas être » : contraire à ce qu'on sait ou attend"),
    "ni_kimatte_iru": ("\"bound to, obviously\": a strong, subjective certainty (spoken)",
                       "« forcément, évidemment » : une certitude forte et subjective (à l'oral)"),
    "ni_shite_mo": ("\"even if, even granting\", the everyday form",
                    "« même si, en admettant que », la forme courante"),
    "ni_shiro": ("\"even if, whether ... or\", more formal",
                 "« même si, que ... ou » plus soutenu"),
    "ni_sotte": ("\"along, following\" a line, a plan or someone's wishes",
                 "« le long de, selon » une ligne, un plan ou les souhaits de quelqu'un"),
    "ni_soku_shite": ("\"in accordance with\" rules or facts, very formal",
                      "« conformément à » des règles ou des faits, très soutenu"),
    "ni_motozuite": ("\"based on\" data, facts or rules (the basis)",
                     "« sur la base de » données, faits ou règles (le fondement)"),
    "wo_moto_ni": ("\"using as material\": a story, a book, an experience",
                   "« en s'inspirant de » : une histoire, un livre, une expérience"),
    "ni_totte": ("\"for, to\" someone: how it is for them (important, difficult ...)",
                 "« pour » quelqu'un : ce que c'est pour lui (important, difficile ...)"),
    "ni_shitara": ("\"from someone's standpoint\", imagining how they feel",
                   "« du point de vue de » quelqu'un, en imaginant ce qu'il ressent"),
    "to_naru_to": ("\"when it comes to, if it becomes\", neutral",
                   "« quand il s'agit de, si ça devient », neutre"),
    "tomo_naru_to": ("\"once it's (someone of that level)\": a higher position or stage",
                     "« quand on en arrive à (ce niveau) » : une position ou un stade plus élevé"),
    "nai_kagiri": ("\"unless\": as long as it doesn't happen, nothing changes",
                   "« à moins que » : tant que ça n'arrive pas, rien ne change"),
    "nai_koto_ni_wa": ("\"unless (first) ...\": without it, you can't even start",
                       "« tant qu'on n'a pas (d'abord) ... » : sans ça, on ne peut même pas commencer"),
    "nashi_ni": ("\"without\" (something normally needed), neutral",
                 "« sans » (quelque chose d'habitude nécessaire), neutre"),
    "naku_shite": ("\"without\" something essential, it couldn't happen (formal)",
                   "« sans » quelque chose d'essentiel, ce ne serait pas possible (soutenu)"),
    "nuki": ("\"leaving out, skipping\" something usual (breakfast, formalities)",
             "« en laissant de côté » quelque chose d'habituel (le petit-déjeuner, les formalités)"),
    "koto_naku": ("\"without (ever) doing\", written",
                  "« sans (jamais) faire », écrit"),
    "koto_nashi_ni": ("\"without doing\" something needed first, very formal",
                      "« sans faire » ce qu'il faudrait d'abord, très soutenu"),
    "nikui": ("\"hard to do\", the everyday form (also for things)",
              "« difficile à faire », la forme courante (aussi pour les choses)"),
    "zurai": ("\"hard to do\" because it's awkward or uncomfortable for you",
              "« difficile à faire » parce que c'est gênant ou pénible pour soi"),
    "ya_ina_ya": ("\"the instant\" something happened, written",
                  "« à l'instant même où », écrit"),
    "ga_hayai_ka": ("\"no sooner than\": so fast you could barely tell (literary)",
                    "« à peine ... que » : si vite qu'on ne voyait presque rien (littéraire)"),
    "nari": ("\"as soon as\" someone did something, then did something unexpected",
             "« dès que » quelqu'un a fait une chose, puis une chose inattendue"),
    "tame_ni": ("the everyday \"in order to\"",
                "le « pour, afin de » courant"),
    "beku": ("the literary \"in order to\" (written)",
             "le « afin de » littéraire (à l'écrit)"),
    "beki": ("\"should, ought to\": what is right or expected",
             "« devoir, falloir » : ce qui est juste ou attendu"),
    "koto_da": ("advice: \"the best thing is to\", from someone who knows",
                "un conseil : « le mieux, c'est de », de quelqu'un qui sait"),
    "ni_atai_suru": ("\"worth\" doing (reading, praise, attention)",
                     "« digne de, qui vaut » (la lecture, l'éloge, l'attention)"),
    "ni_taru": ("\"enough to, worthy of\" trust or respect (formal)",
                "« suffisant pour, digne de » confiance ou respect (soutenu)"),
    "wa_mochiron": ("\"not to mention\", everyday",
                    "« sans parler de », courant"),
    "mo_sarukoto_nagara": ("\"X, of course, but even more Y\" (formal)",
                           "« X, bien sûr, mais plus encore Y » (soutenu)"),
    "ni_todomarazu": ("\"not stopping at\": it goes beyond, wider",
                      "« sans s'arrêter à » : ça va au-delà, plus largement"),
    "to_iu_koto_da": ("passing on what you heard, a bit formal (news, messages)",
                      "rapporter ce qu'on a entendu, un peu soutenu (nouvelles, messages)"),
    "wo_megutte": ("\"over, around\" an issue people argue about",
                   "« autour de » une question qui fait débat"),
    # second pass
    "tabakari": ("\"only just\": it feels recent to the speaker, even if some time has passed",
                 "« venir juste de » : ça paraît récent à celui qui parle, même si du temps a passé"),
    "tokoro_da": ("the very moment: it has literally just happened",
                  "le moment même : ça vient tout juste de se passer"),
    "hajimeru": ("the neutral \"start to\", for anything, on purpose or not",
                 "le « commencer à » neutre, pour tout, voulu ou non"),
    "dasu": ("a sudden start, something that bursts out (crying, laughing, rain)",
             "un début soudain, quelque chose qui éclate (pleurs, rires, pluie)"),
    "sai": ("the formal \"when\", for an occasion or event (notices, announcements)",
            "le « lors de » soutenu, pour une occasion ou un événement (avis, annonces)"),
    "toki": ("the everyday \"when\"",
             "le « quand » de tous les jours"),
    "dake_atte": ("\"as you'd expect from\": praise that matches what X is",
                  "« comme on peut s'y attendre de » : un éloge qui va avec ce qu'est X"),
    "dake_ni": ("\"all the more because\", the result follows (good or bad)",
                "« d'autant plus que », la suite en découle (en bien ou en mal)"),
    "gatera": ("\"while at it\": one outing serves another purpose too (casual)",
               "« au passage » : une sortie sert aussi à autre chose (courant)"),
    "katagata": ("\"while also\": formal, mostly greetings, thanks and visits",
                 "« en même temps que » : soutenu, surtout salutations, remerciements, visites"),
    "wo_kanete": ("\"also serving as\": one thing with two purposes",
                  "« qui sert aussi de » : une chose, deux buts"),
    "no_itari": ("the height of a feeling, polite and set (honour, gratitude, embarrassment)",
                 "le comble d'un sentiment, poli et figé (honneur, gratitude, embarras)"),
    "no_kiwami": ("the extreme, the very limit of something",
                  "l'extrême, la limite même de quelque chose"),
    "made_mo_nai": ("\"it goes without (saying / doing)\": it's too obvious to bother",
                    "« inutile de » : c'est trop évident pour s'en donner la peine"),
    "koto_wa_nai": ("\"there's no need to\", often to reassure someone",
                    "« pas besoin de », souvent pour rassurer"),
    "tsumori": ("your own intention, what you mean to do",
                "son intention, ce qu'on compte faire"),
    "yotei": ("a plan or schedule that's been set",
              "un programme ou un emploi du temps fixé"),
    "wo_fumaete": ("\"taking into account\": building on what came before",
                   "« en tenant compte de » : en s'appuyant sur ce qui précède"),
    "mono_wo": ("regret about what could have been, literary (\"if only ...\")",
                "le regret de ce qui aurait pu être, littéraire (« si seulement… »)"),
    "gatai": ("hard to bring yourself to: hard to accept, believe or forget",
              "difficile à se résoudre à : dur à accepter, à croire, à oublier"),
    "zaru_wo_enai": ("being forced by circumstances, against your will (formal)",
                     "être contraint par les circonstances, à contrecœur (soutenu)"),
    "goro": ("\"around\" a point in time",
             "« vers » un moment précis"),
    "to_tomo_ni": ("\"together with, as\": two things going along together (formal)",
                   "« en même temps que, avec » : deux choses qui vont ensemble (soutenu)"),
    "ni_hikikae": ("a contrast that judges: one is good, the other isn't",
                   "un contraste qui juge : l'un est bien, l'autre non"),
    "wo_nozoite": ("\"except\", a bit formal: takes X out of the group",
                   "« à l'exception de », un peu soutenu : on retire X du groupe"),
    "igai": ("\"other than\", everyday",
             "« à part », courant"),
    "mono_dakara": ("an excuse: explaining why it couldn't be helped",
                    "une excuse : expliquer pourquoi on n'y pouvait rien"),
    "bakari_only": ("\"nothing but\", too much of the same, often a complaint",
                    "« rien que », toujours la même chose, souvent une plainte"),
    "ge": ("written style: someone looks that way from the outside",
           "style écrit : quelqu'un a l'air ainsi, vu de l'extérieur"),
    "sou_look": ("the everyday \"looks\": how it seems at a glance",
                 "le « avoir l'air » courant : comme ça paraît au premier coup d'œil"),
    "osore_ga_aru": ("a risk of something bad, formal (news, warnings)",
                     "un risque de quelque chose de mauvais, soutenu (infos, avertissements)"),
}


QUESTION_WORDS = {"何", "なに", "なん", "どう", "どんな", "どの", "どこ", "どれ", "誰", "だれ", "いつ", "なぜ", "どうして", "いくら", "いくつ"}


def alternatives(pid: str, answer_kana: str, ts: list[Tok], a: int, b: int, accepted: set[str]) -> list[str]:
    """Answers (kana) using another point of `pid`'s group instead, that fit in the sentence `ts`
    whose blank is the tokens [a, b)."""
    prev = ts[a - 1] if a > 0 else None
    nxt = ts[b] if b < len(ts) else None
    text = "".join(t.s for t in ts)
    # a question (どうなるだろう, いないんでしょう？): かもしれない can't ask
    question = any(t.s in QUESTION_WORDS for t in ts[:a]) or text.rstrip("。").endswith(("？", "?", "か"))
    out: list[str] = []
    for group in GROUPS:
        ids = [m[0] for m in group]
        if pid not in ids:
            continue
        me = group[ids.index(pid)]
        ending = next(((e, k) for e, k in me[1] if answer_kana.endswith(e)), None)
        if ending is None:
            continue
        stem = answer_kana[: len(answer_kana) - len(ending[0])]
        if not _context_ok(pid, ending[0], stem, ts, a, b, text):
            continue
        # bare みたい followed by だった / です / な / に: らしい or ようだ can't take its place
        if ending[0] == "みたい" and nxt is not None and (nxt.p1 == "助動詞" or nxt.s in ("な", "に")):
            return []
        # からです is fine, のでです / けどです are not
        if ending[0] in ("から", "ので", "が", "けど", "けれど", "けれども", "のに") and nxt is not None and nxt.p1 == "助動詞":
            return []
        for other, endings, after in group:
            # the token before the ending matters only when the blank is the ending alone
            if other == pid or (not stem and not after(prev)):
                continue
            # でしょうか / だろうか, but not かもしれないか; not んかもしれない either
            if other == "kamoshirenai" and (question or (nxt is not None and nxt.s == "か") or (not stem and prev is not None and prev.s == "ん")):
                continue
            # まるで goes with ようだ / みたい, not らしい
            if other == "rashii" and "まるで" in text:
                continue
            if (other, pid) in ONE_WAY:
                continue
            if not _swap_ok(pid, other, stem, prev, nxt, ts, a, b):
                continue
            base = stem
            if pid == "zaru_wo_enai":  # 行かざるを得ない → 行くしかない: the verb's dictionary form
                base = _dictionary_form(stem, ts, a, b)
                if not base:
                    continue
            if {pid, other} == {"naide", "zu_ni"}:
                alt = _without(answer_kana, to_zu=(other == "zu_ni"))
                if alt and alt not in accepted and alt not in out:
                    out.append(alt)
                continue
            for e, k in endings:
                if any("\u4e00" <= ch <= "\u9fff" for ch in e):  # kana only: the learner types kana
                    continue
                if ending[1] and k and k != ending[1]:
                    continue
                alt = base + e
                if alt not in accepted and alt not in out:
                    out.append(alt)
    return out


def _context_ok(pid: str, ending: str, stem: str, ts: list[Tok], a: int, b: int, text: str) -> bool:
    """Whether this sentence's blank can take another point of the group at all."""
    # さえ〜ば (if only): すら can't
    if pid == "sae" and any(t.s in ("ば", "たら", "れば") for t in ts[b:]):
        return False
    # AほどBない (not as ... as): くらい would change the meaning
    if pid in ("hodo", "gurai") and any(t.lemma in ("ない", "無い", "ず") or t.s.startswith("ませ") for t in ts[b:]):
        return False
    # 〜につれて after a noun: only nouns of change (ご忠告に従って means "obeying")
    if pid in ("ni_tsurete", "ni_shitagatte", "ni_tomonatte") and a > 0 and ts[a - 1].p1 in ("名詞", "代名詞", "接尾辞") \
            and ts[a - 1].s not in CHANGE_NOUNS:
        return False
    # に従いなさい: the verb "obey"
    if pid == "ni_shitagatte" and b < len(ts) and ts[b].p1 in ("助動詞", "動詞"):
        return False
    # 近いうちに (soon), 今のうちに (while you can): set phrases
    if pid == "uchi_ni" and a > 0 and (ts[a - 1].s == "近い" or (a > 1 and ts[a - 1].s == "の" and ts[a - 2].s == "今")):
        return False
    # 一方である (keeps ...ing) is another point
    if pid == "ippou" and b < len(ts) and ts[b].lemma in ("ある", "有る"):
        return False
    # 出す as "out": 思い出す, 逃げ出す (a verb of its own, not "start")
    if pid == "dasu" and (stem.endswith(tuple(DASU_OUT)) or (b < len(ts) and ts[b].s.startswith("っ"))):
        return False
    # 兼ねている: "serves also as", not a purpose
    if pid == "wo_kanete" and any(t.lemma in ("居る", "いる") for t in ts[b:b + 2]):
        return False
    # ことはない as "never" (二度と会うことはない), not "no need"
    if pid in ("koto_wa_nai", "made_mo_nai") and any(w in text for w in ("二度と", "決して", "けっして", "めったに")):
        return False
    # 若気の至り: a set phrase
    if pid == "no_itari" and a > 0 and ts[a - 1].s == "若気":
        return False
    # とともに as "as (it changes)": after a noun or a verb of change only, not "together with"
    if pid == "to_tomo_ni" and not (a > 0 and (ts[a - 1].s in CHANGE_NOUNS or ts[a - 1].lemma in CHANGE_VERBS
                                               or (a > 1 and ts[a - 1].p1 == "助動詞" and ts[a - 2].lemma in CHANGE_VERBS))):
        return False
    # sentence-final ないで (please don't): a request, ずに can't
    if pid == "naide" and (b >= len(ts) or ts[b].s in ("。", "！", "!", "？", "?", "ね", "よ")):
        return False
    # ないでください / ないでくれ / ないでほしい: a request, ずに can't
    if pid == "naide" and any(t.s in ("ください", "下さい", "くれ", "くれる", "ほしい", "欲しい", "くださ") for t in ts[b:b + 2]):
        return False
    return True


def _dictionary_form(stem: str, ts: list[Tok], a: int, b: int) -> str:
    """The kana before ざる (行か, せ, 受け) back to the dictionary form (行く, する, 受ける), from the
    verb token just before ざる."""
    for j in range(a, b - 1):
        if ts[j].p1 == "動詞" and ts[j + 1].s == "ざる" and stem.endswith(ts[j].kana) and ts[j].base_kana:
            return stem[: len(stem) - len(ts[j].kana)] + ts[j].base_kana
    return ""


def _swap_ok(pid: str, other: str, stem: str, prev: Tok | None, nxt: Tok | None, ts: list[Tok], a: int, b: int) -> bool:
    """Whether `other` can replace `pid` here (rules beyond the token before the blank)."""
    end = nxt is None or nxt.s in ("。", "！", "!", "…", "？", "?")
    # 来たところの人 doesn't work like 来たばかりの人
    if other == "tokoro_da" and nxt is not None and nxt.s in ("の", "な", "で"):
        return False
    # 出す as "out" (思い出す, 逃げ出す), 言い出しっぺ
    if other == "dasu" and (stem in DASU_OUT or stem.endswith("だし") or (nxt is not None and nxt.s.startswith("っ"))):
        return False
    # 光栄の至りです, 贅沢の極みだ: as the predicate only (の極みに達する isn't 至り)
    if other in ("no_itari", "no_kiwami") and not (nxt is not None and (nxt.p1 == "助動詞" or nxt.s == "で")):
        return False
    # 言うまでもない is a set phrase ("needless to say"); 言うことはない means "nothing to say"
    if other == "koto_wa_nai" and prev is not None and prev.lemma in ("言う", "云う"):
        return False
    # のに → ものを: only a regret at the end, after 〜ば (言えばいいものを)
    if other == "mono_wo" and not (end and any(t.s in ("ば", "れば", "たら") for t in ts[:a])):
        return False
    # 以外の / 以外に: を除いて can't take the particle
    if other == "wo_nozoite" and nxt is not None and nxt.s in ("の", "に", "で", "も"):
        return False
    # 3時ほど is wrong: a clock time takes ぐらい / ごろ
    if other == "hodo" and prev is not None and prev.s.endswith("時") and prev.s != "時間":
        return False
    # ぐらい → ごろ: a clock time (3時ごろ), not a length (3時間ぐらい)
    if other == "goro" and not (prev is not None and prev.s.endswith("時") and prev.s != "時間"):
        return False
    # ごろ → ぐらい: a time (3時, 5月, 2010年), not 子供のころ
    if other == "gurai" and pid == "goro" and not (prev is not None and (prev.s[-1:] in ("時", "分", "日", "月", "年", "週")
                                                                          or prev.p2 == "数詞")):
        return False
    # げ: feelings (悲しげ, 不安げ), not 若げ / 強げ, nor なさげ / よさげ (slang)
    if other == "ge" and not (ts[a].p1 in ("形容詞", "形状詞") and (stem.endswith("し") or stem in GE_NA)):
        return False
    # がたい → にくい: not in set phrases
    if pid == "gatai" and stem in GATAI_SET:
        return False
    # がてら after a verb stem (帰りがてら): かたがた / を兼ねて take a noun
    if pid == "gatera" and prev is not None and prev.s[-1:] in "いきしちにひみりぎじびぴ":
        return False
    # ものを → のに: not after the volitional (分かっていようものを)
    if other == "noni" and prev is not None and (prev.lemma in ("う", "よう") or prev.cf.startswith("意志推量形")):
        return False
    # まみれ only for something smeared on you (mud, sweat, blood), not mistakes or problems
    if other == "mamire":
        noun = stem or (prev.s if prev else "")
        return any(noun == n or (len(n) > 1 and noun.endswith(n)) for n in MAMIRE_NOUNS)
    # 同じくらい: a set phrase (同じほど sounds odd); どのくらい but not どのほど
    if other == "hodo" and prev is not None and prev.s in ("同じ", "どの", "この", "その", "あの"):
        return False
    # 〜ないうちに (before it happens): 間に can't follow a negative
    if other == "aida" and prev is not None and prev.lemma in ("ない", "無い", "ぬ", "ず"):
        return False
    return True


def _without(answer: str, to_zu: bool) -> str:
    """しないで ↔ せずに, 食べないで ↔ 食べずに, こないで ↔ こずに."""
    if to_zu:
        if not answer.endswith("ないで"):
            return ""
        stem = answer[: -len("ないで")]
        if stem.endswith("し"):  # する: しないで → せずに
            stem = stem[:-1] + "せ"
        return stem + "ずに"
    if not answer.endswith("ずに"):
        return ""
    stem = answer[: -len("ずに")]
    if stem.endswith("せ"):  # せずに → しないで
        stem = stem[:-1] + "し"
    return stem + "ないで"
