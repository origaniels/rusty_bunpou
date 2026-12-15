"""Other forms of the same grammar point (をきっかけに / を契機に, 〜てしまう / 〜ちゃう), and the answer in
the other politeness (行きます / 行く).

Typing another form of the point being practised is not a mistake: the app says the sentence uses
another form and lets the learner try again. Typing the answer in the other politeness, where the
blank ends the sentence (both are grammatical there), counts as right, unless politeness is what
the point is about (ます, です, the casual forms): then it's a hint too.
"""
from __future__ import annotations

import re

from jp import Tok

# point id -> groups of spellings that are the same grammar in another form. In each answer the
# last occurrence of a member is swapped for every other member of its group; members are kana or
# kanji, as a learner may type them (kanji answers are swapped too). Longer members first wins.
FORMS: dict[str, list[tuple[str, ...]]] = {
    # ---- N5
    "kedo": [("けれども", "けれど", "けど")],
    "nakereba": [("なければなら", "なければいけ", "なきゃなら", "なきゃいけ"), ("なければなりま", "なければいけま")],
    "te_iru": [("てい", "て"), ("でい", "で")],
    "tewa_ikenai": [("てはいけ", "ちゃいけ", "てはだめ", "ちゃだめ"), ("ではいけ", "じゃいけ", "ではだめ", "じゃだめ")],
    "to_iu": [("という", "っていう")],
    "nasai": [("なさい", "な")],
    # ---- N4
    "tara_dou": [("らどう", "らいかが")],
    "kamoshirenai": [("かもしれない", "かもしれません", "かも")],
    "n_desu": [("んです", "のです"), ("んだ", "のだ")],
    "kana": [("かなあ", "かな", "かしら")],
    "te_shimau": [("てしま", "ちゃ"), ("でしま", "じゃ")],
    "te_oku": [("てお", "と"), ("でお", "ど")],
    "naito": [("ないといけない", "ないとだめ", "ないといけません")],
    "nakute_wa": [("なくてはいけない", "なくてはならない", "なくちゃいけない", "なくちゃ", "なきゃいけない", "なきゃ"),
                  ("なくてはいけません", "なくてはなりません")],
    "nakute_mo_ii": [("なくてもいい", "なくてもかまわない", "なくても構わない", "なくてもよい")],
    "temo_kamawanai": [("てもかまわない", "ても構わない", "てもかまいません", "ても構いません")],
    "cha_ikenai": [("ちゃいけ", "ちゃだめ", "ちゃダメ"), ("じゃいけ", "じゃだめ", "じゃダメ")],
    "sasete_kudasai": [("てください", "て下さい", "てもらえませんか", "ていただけませんか", "てくださいませんか")],
    "te_itadaku": [("いただけませんか", "いただけないでしょうか", "いただけますか")],
    "tame_ni": [("ために", "ため")],
    "aida": [("あいだに", "あいだ"), ("間に", "間")],
    "mama": [("ままで", "まま")],
    "nado": [("など", "なんか")],
    # ---- N3
    "wake_dewa_nai": [("わけでは", "わけじゃ")],
    "wake_ga_nai": [("わけがない", "わけはない")],
    "mono_da": [("ものだ", "もんだ")],
    "ni_yotte": [("によって", "により")],
    "ni_yoru_to": [("によると", "によれば")],
    "ni_taishite": [("にたいして", "にたいし"), ("に対して", "に対し")],
    "ni_kanshite": [("にかんして", "にかんし"), ("に関して", "に関し")],
    "ni_kurabete": [("にくらべると", "にくらべて", "にくらべ"), ("に比べると", "に比べて", "に比べ")],
    "ni_shitagatte": [("にしたがって", "にしたがい"), ("に従って", "に従い")],
    "dake_de_naku": [("だけではなく", "だけでなく", "だけじゃなく")],
    "wa_mochiron": [("はもちろんのこと", "はもちろん")],
    "kiri": [("っきり", "きり")],
    "to_iu_no_wa": [("というのは", "ってのは", "って")],
    "totan": [("とたんに", "とたん"), ("途端に", "途端")],
    "saichuu": [("さいちゅうに", "さいちゅう"), ("最中に", "最中")],
    "te_shou_ga_nai": [("てしょうがない", "てしかたがない", "て仕方がない", "てしようがない")],
    "muke": [("むけ", "むき"), ("向け", "向き")],
    # ---- N2
    "ijou_wa": [("いじょうは", "いじょう"), ("以上は", "以上")],
    "sai": [("さいに", "さいは", "さい"), ("際に", "際は", "際")],
    "ni_saishite": [("にさいして", "にさいし"), ("に際して", "に際し")],
    "ni_atatte": [("にあたって", "にあたり"), ("に当たって", "に当たり")],
    "to_sureba": [("とすれば", "としたら", "とすると")],
    "to_naru_to": [("となると", "となれば", "となったら")],
    "to_ieba": [("といえば", "というと", "といったら")],
    "kara_to_itte": [("からといって", "からって")],
    "kara_suru_to": [("からすると", "からすれば", "からみると", "からみれば")],
    "ni_shitara": [("にしてみれば", "にしたら", "にすれば")],
    "ippou": [("いっぽうでは", "いっぽうで", "いっぽう"), ("一方では", "一方で", "一方")],
    "wari_ni": [("わりには", "わりに"), ("割には", "割に")],
    "ni_shiro": [("にしろ", "にせよ")],
    "dokoro_dewa_nai": [("どころでは", "どころじゃ")],
    "bakari_da": [("いっぽうだ", "ばかりだ"), ("一方だ", "ばかりだ")],
    "ni_tomonatte": [("にともなって", "にともない"), ("に伴って", "に伴い")],
    "ni_motozuite": [("にもとづいて", "にもとづき"), ("に基づいて", "に基づき")],
    "wo_moto_ni": [("をもとにして", "をもとに")],
    "wo_tooshite": [("をとおして", "をつうじて"), ("を通して", "を通じて")],
    "wo_hajime": [("をはじめとして", "をはじめとする", "をはじめ")],
    "ni_hanshite": [("にはんして", "にはんし"), ("に反して", "に反し")],
    "ni_sakidatte": [("にさきだって", "にさきだち"), ("に先立って", "に先立ち")],
    "ni_watatte": [("にわたって", "にわたり")],
    "ni_mukete": [("にむけて", "にむけ"), ("に向けて", "に向け")],
    "wo_kikkake_ni": [("をきっかけにして", "をきっかけとして", "をきっかけに", "をけいきに", "を契機に", "をきに", "を機に")],
    "wo_nozoite": [("をのぞいて", "をのぞき"), ("を除いて", "を除き")],
    "nuki": [("ぬきにして", "ぬきでは", "ぬきには", "ぬきで", "ぬきに"), ("抜きにして", "抜きでは", "抜きには", "抜きで", "抜きに")],
    "sue_ni": [("すえに", "すえ"), ("末に", "末")],
    "ageku": [("あげくのはてに", "あげくに", "あげく")],
    "zuni_wa_irarenai": [("ずには", "ないでは")],
    "hoka_nai": [("よりほかない", "ほかはない", "ほかない")],
    "mono_nara": [("ものなら", "もんなら")],
    "mono_ka": [("ものか", "もんか")],
    "mono_dakara": [("ものだから", "もんだから", "もので")],
    "mono_dewa_nai": [("ものではない", "ものじゃない", "もんじゃない")],
    "to_iu_koto_da": [("ということ", "とのこと")],
    "dake_atte": [("だけあって", "だけのことはある")],
    # ---- N1
    "ikan": [("いかんによっては", "いかんによって", "いかんでは", "いかんで")],
    "kiwamaru": [("きわまりない", "きわまる"), ("極まりない", "極まる")],
    "gotoku": [("ごとく", "ごとき", "ごとし"), ("如く", "如き", "如し")],
    "koto_nashi_ni": [("ことなしには", "ことなしに")],
    "zu_ni_wa_okanai": [("ずには", "ないでは")],
    "zu_ni_wa_sumanai": [("ずには", "ないでは")],
    "to_ittara_nai": [("といったらありゃしない", "といったらない")],
    "tomo_naru_to": [("ともなると", "ともなれば")],
    "nagara_ni": [("ながらに", "ながらの")],
    "nashi_ni": [("なしでは", "なしに", "なしで")],
    "nari_ni": [("なりに", "なりの")],
    "n_bakari": [("んばかりに", "んばかりの", "んばかりだ")],
    "yue": [("ゆえに", "ゆえの", "ゆえ"), ("故に", "故の", "故")],
    "de_are": [("であろうと", "であれ")],
    "te_wa_kanawanai": [("てはかなわない", "ちゃかなわない")],
    "bekarazu": [("べからざる", "べからず")],
    "n_ga_tame": [("んがために", "んがための", "んがため")],
}

# spellings that are the same thing: accepted as right (not just a hint)
SAME: dict[str, list[tuple[str, ...]]] = {
    "gurai": [("くらい", "ぐらい")],
    "hodo_nai": [("くらい", "ぐらい")],
    "goro": [("ごろ", "ころ")],
    # 得る reads うる or える after these (ありえる, なしうる, されうる); not 考ええる
    "eru": [("りうる", "りえる"), ("しうる", "しえる"), ("れうる", "れえる")],
    "you_ga": [("うと", "うが")],
}


def _swap_last(a: str, m: str, n: str) -> str:
    i = a.rfind(m)
    return a[:i] + n + a[i + len(m):]


def _swaps(groups: list[tuple[str, ...]], answers: list[str]) -> list[str]:
    out: list[str] = []
    for a in answers:
        for group in groups:
            members = sorted(group, key=len, reverse=True)
            m = next((m for m in members if m in a), None)
            if m is None:
                continue
            for n in group:
                if n != m:
                    v = _swap_last(a, m, n)
                    if v not in out:
                        out.append(v)
    return out


def variants(pid: str, answers: list[str]) -> list[str]:
    """The answers written with another form of the point (not already accepted)."""
    return [v for v in _swaps(FORMS.get(pid, []), answers) if v not in answers]


def same(pid: str, answers: list[str]) -> list[str]:
    """Other spellings of the answers that are just as right."""
    return [v for v in _swaps(SAME.get(pid, []), answers) if v not in answers]


# forms to show where the members of FORMS are only pieces of words
ALSO = {
    "te_iru": ["〜てる"], "te_shimau": ["〜ちゃう", "〜じゃう"], "te_oku": ["〜とく", "〜どく"], "nasai": ["〜な"],
    "kamoshirenai": ["〜かも"], "nakereba": ["〜なければいけない", "〜なきゃ"], "tewa_ikenai": ["〜ちゃいけない", "〜てはだめ"],
    "cha_ikenai": ["〜ちゃだめ"], "n_desu": ["〜のです", "〜んだ"], "to_iu_no_wa": ["〜ってのは", "〜って"],
    "zuni_wa_irarenai": ["〜ないではいられない"], "zu_ni_wa_okanai": ["〜ないではおかない"],
    "zu_ni_wa_sumanai": ["〜ないではすまない"], "wake_dewa_nai": ["〜わけじゃない"], "dokoro_dewa_nai": ["〜どころじゃない"],
    "to_iu_koto_da": ["〜とのことだ"], "tara_dou": ["〜たらいかが"], "aida": ["〜間に"],
    "sasete_kudasai": ["〜させてもらえませんか", "〜させていただけませんか"],
    "te_itadaku": ["〜ていただけないでしょうか", "〜ていただけますか"], "yue": ["〜故に", "〜ゆえの"],
    "totan": ["〜たとたんに"], "gotoku": ["〜ごとき", "〜ごとし"], "nuki": ["〜を抜きにして", "〜抜きに", "〜抜きでは"],
    "nakute_wa": ["〜なくてはならない", "〜なくちゃ", "〜なきゃ"], "naito": ["〜ないとだめ"], "temo_kamawanai": [],
}


def _reading(m: str) -> str:
    from jp import tokenize
    return "".join(t.kana for t in tokenize(m))


def display_forms(pid: str, title: str) -> list[str]:
    """Other forms of the point to show under its title, one spelling each (kanji when there is one)."""
    if pid in ALSO:
        return list(ALSO[pid])
    # the title's forms, with and without what it has in brackets: 以上(は) is 以上 and 以上は
    seen = set()
    for t in title.split(" / "):
        t = t.strip().lstrip("〜")
        seen |= {_reading(re.sub(r"\(.*?\)", "", t)), _reading(re.sub(r"[()]", "", t))}
    members = [m for group in FORMS.get(pid, []) for m in group]
    # kanji spellings first, so their kana twins are left out
    members.sort(key=lambda m: not any("\u4e00" <= ch <= "\u9fff" for ch in m))
    out: list[str] = []
    for m in members:
        r = _reading(m)
        if r in seen:
            continue
        seen.add(r)
        out.append("〜" + m)
    # back in the order of the groups
    order = {m: i for i, m in enumerate(m for group in FORMS.get(pid, []) for m in group)}
    return sorted(out, key=lambda s: order[s[1:]])


# ------------------------------------------------------------------ politeness

# points where politeness is the point: the other politeness gets a hint, not a pass
POLITENESS_POINTS = {"da", "desu", "deshita", "datta", "masu", "masen", "mashita", "masendeshita", "mashou",
                     "mashouka", "masenka", "nai", "ta", "volitional", "deshou", "darou", "sonkeigo_verbs", "kenjougo_verbs",
                     "o_ni_naru", "o_suru", "o_kudasai_keigo"}

# what may follow a blank that ends the sentence (both politeness levels fit there)
SENTENCE_END = {"。", "！", "!", "？", "?", "よ", "ね", "よね", "か", "わ", "な", "」", "…", "『", "』"}

_I = dict(zip("うくぐすつぬぶむる", "いきぎしちにびみり"))
_A = dict(zip("うくぐすつぬぶむる", "わかがさたなばまら"))
_TA = {"う": "った", "つ": "った", "る": "った", "く": "いた", "ぐ": "いだ", "す": "した", "ぬ": "んだ", "ぶ": "んだ", "む": "んだ"}


def _kind(ct: str) -> str:
    if ct.startswith("五段"):
        return "godan"
    if "一段" in ct or ct == "助動詞-レル":  # passive / potential られる conjugate like 食べる
        return "ichidan"
    if ct.startswith("サ行変格"):
        return "suru"
    if ct.startswith("カ行変格"):
        return "kuru"
    return ""


def conjugate(base: str, ct: str, form: str) -> str | None:
    """`base` (dictionary form, kana) in `form`: masu-stem "i", "ta", "nai" (None if unknown)."""
    k = _kind(ct)
    if not k or not base:
        return None
    if k == "suru":
        stem = base[:-2]
        return stem + {"i": "し", "ta": "した", "nai": "しない"}[form]
    if k == "kuru":
        stem = base[:-2]
        return stem + {"i": "き", "ta": "きた", "nai": "こない"}[form]
    if k == "ichidan":
        return base[:-1] + {"i": "", "ta": "た", "nai": "ない"}[form]
    last = base[-1]
    if last not in _I:
        return None
    if form == "i":
        return base[:-1] + _I[last]
    if form == "nai":
        if base.endswith("ある") and ct.startswith("五段-ラ行"):
            return None  # ない, not あらない
        return base[:-1] + _A[last] + "ない"
    if base.endswith(("いく", "ゆく")):  # 行く: 行った
        return base[:-1] + "った"
    return base[:-1] + _TA[last]


def _ends_sentence(ts: list[Tok], b: int) -> bool:
    rest = [t.s for t in ts[b:]]
    if not rest:
        return True
    head = rest[0]
    if head in ("。", "！", "!", "？", "?", "」", "…"):
        return True
    # sentence-final particles, then the end
    j = 0
    while j < len(rest) and rest[j] in SENTENCE_END:
        j += 1
    return j > 0 and (j == len(rest) or rest[j] in ("。", "！", "!", "？", "?", "」"))


def _kana(toks: list[Tok]) -> str:
    return "".join(t.kana for t in toks)


def polite_swaps(ts: list[Tok], a: int, b: int) -> list[str]:
    """The answer (tokens [a, b) of `ts`, in kana) in the other politeness, when the blank ends the
    sentence: 行きます ↔ 行く, 行きました ↔ 行った, 行きません ↔ 行かない, 学生です ↔ 学生だ,
    高いです ↔ 高い. Empty when it doesn't end the sentence or the form isn't one of these."""
    if b <= a or not _ends_sentence(ts, b):
        return []
    span = ts[a:b]
    out: list[str] = []
    lem = [t.lemma for t in span]
    s = [t.s for t in span]

    def add(prefix: list[Tok], tail: str):
        v = _kana(prefix) + tail
        if v and v != _kana(span) and v not in out:
            out.append(v)

    # ---- polite -> plain
    # verb + ます / ました / ません / ませんでした / ましょう
    for i, t in enumerate(span):
        if t.lemma == "ます" and i > 0:
            v = span[i - 1]
            rest = "".join(x.s for x in span[i:])
            pre = span[:i - 1]
            base = v.base_kana
            if rest in ("ます",):
                add(pre, base)
            elif rest == "ました":
                ta = conjugate(base, v.ct, "ta")
                if ta:
                    add(pre, ta)
            elif rest == "ません":
                nai = conjugate(base, v.ct, "nai")
                if nai:
                    add(pre, nai)
                elif base.endswith("ある"):
                    add(pre, base[:-2] + "ない")
            elif rest == "ませんでした":
                nai = conjugate(base, v.ct, "nai")
                if nai:
                    add(pre, nai[:-1] + "かった")
                elif base.endswith("ある"):
                    add(pre, base[:-2] + "なかった")
            return out
    # です / でした / でしょう (after a noun, a な-adjective or an い-adjective)
    if s[-1] in ("です", "でしょう") or s[-2:] == ["でし", "た"]:
        cut = len(span) - (2 if s[-2:] == ["でし", "た"] else 1)
        pre, before = span[:cut], span[cut - 1] if cut > 0 else None
        adj = before is not None and before.p1 in ("形容詞",) or before is not None and before.lemma in ("ない", "たい", "らしい")
        if s[-1] == "です":
            add(pre, "" if adj else "だ")
        elif s[-1] == "でしょう":
            add(pre, "だろう")
        elif not adj:
            add(pre, "だった")
        return out
    # ---- plain -> polite
    last = span[-1]
    if s[-1] == "だ" and last.lemma == "だ":
        add(span[:-1], "です")
        return out
    if s[-1] == "だろう":
        add(span[:-1], "でしょう")
        return out
    if s[-2:] == ["だっ", "た"]:
        add(span[:-2], "でした")
        return out
    # 風邪みたい → みたいです
    if last.s == "みたい":
        add(span, "です")
        return out
    # い-adjective (also as an ending: やすい, にくい, っぽい; or ない / たい / らしい): + です
    if last.p1 == "形容詞" or last.ct == "形容詞" or last.lemma in ("ない", "無い", "たい", "らしい") and last.p1 in ("助動詞", "形容詞"):
        if last.cf.startswith("終止形") or last.cf.startswith("連体形"):
            # 行かない → 行きません (a verb's negative); 高くない → 高くないです
            if last.lemma in ("ない",) and len(span) > 1 and span[-2].p1 in ("動詞", "助動詞") and span[-2].p1 != "形容詞":
                v = span[-2]
                stem = conjugate(v.base_kana, v.ct, "i")
                if stem and span[-2].cf.startswith("未然形"):
                    add(span[:-2], stem + "ません")
            if last.p1 == "形容詞" and last.lemma in ("無い", "ない"):  # ない (there isn't) → ありません
                add(span[:-1], "ありません")
            add(span, "です")
        return out
    if s[-1] == "た" and len(span) > 1:
        v = span[-2]
        if v.p1 == "形容詞" or v.ct == "形容詞" or v.lemma in ("ない", "たい"):  # 高かった → 高かったです, 行かなかった → 行きませんでした
            if v.lemma == "ない" and len(span) > 2 and span[-3].p1 in ("動詞", "助動詞"):
                stem = conjugate(span[-3].base_kana, span[-3].ct, "i")
                if stem and span[-3].cf.startswith("未然形"):
                    add(span[:-3], stem + "ませんでした")
            add(span, "です")
            return out
        if v.p1 in ("動詞", "助動詞", "接尾辞") and v.ct != "*":  # 接尾辞: 嫌がった → 嫌がりました
            stem = conjugate(v.base_kana, v.ct, "i")
            if stem:
                add(span[:-2], stem + "ました")
        return out
    if last.p1 in ("動詞", "助動詞", "接尾辞") and last.cf.startswith("終止形") and last.ct != "*" and last.lemma not in ("だ", "ます", "です", "た"):
        stem = conjugate(last.base_kana, last.ct, "i")
        if stem:
            add(span[:-1], stem + "ます")
    return out
