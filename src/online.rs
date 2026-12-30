use windows::{
    core::*, Data::Json::JsonArray, Web::Http::HttpClient, Win32::System::WinRT::*,
};
pub fn key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
pub fn clean(s: &str) -> String {
    let mut t = s
        .trim()
        .replace('（', "(")
        .replace('）', ")")
        .replace('’', "'");
    for tag in [
        "(Explicit)",
        "(Clean)",
        "(Explicit Version)",
        "(伴奏版无歌词)",
    ] {
        if t.to_lowercase().ends_with(&tag.to_lowercase()) {
            t.truncate(t.len() - tag.len());
        }
    }
    t.trim().to_owned()
}

/// Removes bracketed aliases/notes such as "(브레이브걸스)" or "（Jay Chou）".
fn strip_brackets(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for c in s.chars() {
        let open = matches!(c, '(' | '[' | '{' | '<' | '（' | '［' | '【' | '〔' | '｛' | '《' | '〈' | '「' | '『');
        let close = matches!(c, ')' | ']' | '}' | '>' | '）' | '］' | '】' | '〕' | '｝' | '》' | '〉' | '」' | '』');
        if open {
            depth += 1;
        } else if close {
            depth = depth.saturating_sub(1);
        } else if depth == 0 {
            out.push(c);
        }
    }
    out
}
/// Splits an artist credit into individual names ("A / B", "A、B", "A feat. B" ...).
/// Bracketed aliases are dropped so "Brave Girls (브레이브걸스)" matches "Brave Girls".
pub fn artist_names(s: &str) -> Vec<String> {
    let base = strip_brackets(s);
    let src = if base.trim().is_empty() { s } else { base.as_str() };
    let mut t = src.to_lowercase();
    for sep in [" feat. ", " feat ", " ft. ", " ft ", " featuring ", " with "] {
        t = t.replace(sep, " / ");
    }
    t.split(['/', '、', '&', ',', '，', ';', '；', '|', '·'])
        .map(|x| x.trim().to_owned())
        .filter(|x| !x.is_empty())
        .collect()
}
pub fn artist_keys(s: &str) -> Vec<String> {
    artist_names(s)
        .iter()
        .map(|n| key(n))
        .filter(|k| !k.is_empty())
        .collect()
}

/// A parsed song title. `base` drops bracketed edition/OST notes and trailing
/// edition suffixes; `variant` keeps the edition markers (live, remix, part 2...)
/// so a live version is never matched to a studio version.
#[derive(Clone, Debug)]
pub struct Title {
    pub clean: String,
    pub base: String,
    pub full_key: String,
    pub base_key: String,
    pub variant: Vec<String>,
}
fn brackets(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '（' | '【' | '［' | '〔' | '｛' | '《' | '「' | '『' => '(',
            '）' | '】' | '］' | '〕' | '｝' | '》' | '」' | '』' => ')',
            other => other,
        })
        .collect()
}
fn variant_tags(seg: &str) -> Vec<String> {
    let low = seg.to_lowercase();
    let tokens: Vec<&str> = low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    let mut tags: Vec<String> = vec![];
    let mut add = |t: &str| {
        if !tags.iter().any(|x| x == t) {
            tags.push(t.to_owned());
        }
    };
    for (needle, tag) in [
        ("现场", "live"),
        ("演唱会", "live"),
        ("纯音乐", "inst"),
        ("伴奏", "inst"),
        ("消音", "inst"),
        ("和声", "inst"),
        ("混音", "remix"),
        ("翻唱", "cover"),
        ("重制", "remaster"),
        ("重置", "remaster"),
        ("不插电", "acoustic"),
        ("清唱", "acapella"),
        ("降调", "pitch"),
        ("升调", "pitch"),
        ("加速", "speed"),
        ("降速", "slowed"),
        ("变速", "speed"),
        ("串烧", "mashup"),
        ("片段", "cut"),
        ("铃声", "ringtone"),
        ("钢琴", "piano"),
        ("吉他", "guitar"),
    ] {
        if low.contains(needle) {
            add(tag);
        }
    }
    let has = |w: &str| tokens.iter().any(|t| *t == w);
    let has_seq = |a: &str, b: &str| tokens.windows(2).any(|w| w[0] == a && w[1] == b);
    if has("live") || low.contains("live版") {
        add("live");
    }
    if has("instrumental") || has("inst") || has("karaoke") || has("ktv") || has("offvocal") {
        add("inst");
    }
    for w in ["remix", "dj", "cover", "demo", "acoustic", "unplugged", "remaster", "remastered", "slowed", "nightcore"] {
        if has(w) {
            add(if w == "unplugged" { "acoustic" } else if w == "remastered" { "remaster" } else if w == "nightcore" { "speed" } else { w });
        }
    }
    if has_seq("speed", "up") || has("sped") || has("speedup") || low.contains("加速版") {
        add("speed");
    }
    if has_seq("speed", "down") {
        add("slowed");
    }
    for (i, t) in tokens.iter().enumerate() {
        if matches!(*t, "part" | "pt" | "vol" | "chapter") {
            if let Some(n) = tokens.get(i + 1).filter(|n| n.chars().all(|c| c.is_ascii_digit())) {
                add(&format!("part{n}"));
            }
        }
    }
    tags.sort();
    tags.dedup();
    tags
}
pub fn title_info(s: &str) -> Title {
    let full_clean = clean(s);
    let low = brackets(&full_clean.to_lowercase());
    let mut outside = String::new();
    let mut inside: Vec<String> = vec![];
    let mut cur = String::new();
    let mut depth = 0usize;
    for ch in low.chars() {
        match ch {
            '(' | '[' | '{' => {
                if depth == 0 {
                    cur.clear();
                } else {
                    cur.push(' ');
                }
                depth += 1;
            }
            ')' | ']' | '}' => {
                if depth > 0 {
                    depth -= 1;
                    if depth == 0 {
                        inside.push(cur.trim().to_owned());
                    } else {
                        cur.push(' ');
                    }
                }
            }
            _ => {
                if depth > 0 {
                    cur.push(ch);
                } else {
                    outside.push(ch);
                }
            }
        }
    }
    if !cur.trim().is_empty() {
        inside.push(cur.trim().to_owned());
    }
    let mut tags: Vec<String> = vec![];
    for seg in &inside {
        tags.extend(variant_tags(seg));
    }
    let mut base = outside.trim().to_owned();
    // Trailing edition suffixes such as " - Live", " Live版", " 伴奏".
    const TAILS: [(&str, &str); 32] = [
        (" sped up", "speed"),
        (" speed up", "speed"),
        (" slowed", "slowed"),
        (" nightcore", "speed"),
        (" acoustic", "acoustic"),
        (" unplugged", "acoustic"),
        (" remastered", "remaster"),
        (" remaster", "remaster"),
        (" - remastered", "remaster"),
        (" live版", "live"),
        (" - live版", "live"),
        (" 现场版", "live"),
        (" - live", "live"),
        (" live", "live"),
        (" - remix", "remix"),
        (" remix版", "remix"),
        (" remix", "remix"),
        (" - dj版", "dj"),
        (" dj版", "dj"),
        (" - dj", "dj"),
        (" dj", "dj"),
        (" - 伴奏版", "inst"),
        (" 伴奏版", "inst"),
        (" - 伴奏", "inst"),
        (" 伴奏", "inst"),
        (" 纯音乐", "inst"),
        (" - demo", "demo"),
        (" demo版", "demo"),
        (" - cover", "cover"),
        (" cover版", "cover"),
        (" 加速版", "speed"),
        (" 降速版", "slowed"),
    ];
    let mut tails: Vec<(&str, &str)> = TAILS.to_vec();
    tails.sort_by(|a, b| b.0.chars().count().cmp(&a.0.chars().count()));
    loop {
        let mut hit = false;
        for (suffix, tag) in &tails {
            if base.ends_with(suffix) && base.chars().count() > suffix.chars().count() {
                base.truncate(base.len() - suffix.len());
                if !tags.iter().any(|x| x == tag) {
                    tags.push((*tag).to_owned());
                }
                base = base.trim().to_owned();
                hit = true;
                break;
            }
        }
        if !hit {
            break;
        }
    }
    base = base
        .trim_end_matches(|c: char| c.is_whitespace() || "-–—|/·:：,，".contains(c))
        .trim()
        .to_owned();
    if key(&base).is_empty() {
        base = full_clean.to_lowercase();
    }
    tags.sort();
    tags.dedup();
    Title {
        full_key: key(&full_clean),
        base_key: key(&base),
        clean: full_clean,
        base,
        variant: tags,
    }
}
/// 0 for an exact title, 4 for the same song with different edition/OST notes.
/// Different edition markers (live vs studio, part 1 vs part 2) never match.
pub fn title_match(want: &Title, got_raw: &str) -> Option<f64> {
    let got = title_info(got_raw);
    if want.full_key.is_empty() || got.full_key.is_empty() {
        return None;
    }
    if want.full_key == got.full_key {
        return Some(0.);
    }
    if !want.base_key.is_empty() && want.base_key == got.base_key && want.variant == got.variant {
        return Some(4.);
    }
    None
}
fn enc(s: &str) -> String {
    s.bytes()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                (c as char).to_string()
            } else {
                format!("%{c:02X}")
            }
        })
        .collect()
}
pub fn search(title: &str, artist: &str, duration: f64) -> Result<Vec<(f64, String)>> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let want = title_info(title);
    let want_artists = artist_keys(artist);
    let query_artist = artist_names(artist).into_iter().next().unwrap_or_default();
    if want.full_key.is_empty() || query_artist.is_empty() {
        return Ok(vec![]);
    }
    let client = HttpClient::new()?;
    let _ = client.DefaultRequestHeaders()?.TryAppendWithoutValidation(
        &"User-Agent".into(),
        &"StarLyric/0.8 (Windows Desktop)".into(),
    );
    let mut queries: Vec<String> = vec![];
    for q in [want.clean.clone(), want.base.clone()] {
        if !q.trim().is_empty() && !queries.contains(&q) {
            queries.push(q);
        }
    }
    let mut best = vec![];
    let mut score = f64::INFINITY;
    let mut last_err = None;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    for query in queries {
        if std::time::Instant::now() >= deadline {
            break;
        }
        let url = format!(
            "https://lrclib.net/api/search?track_name={}&artist_name={}",
            enc(&query),
            enc(&query_artist)
        );
        let data = match crate::http_get(&client, &url, 6000) {
            Ok(d) => d,
            Err(e) => {
                last_err = Some(e);
                continue;
            }
        };
        let Ok(arr) = JsonArray::Parse(&data.into()) else { continue };
        for i in 0..arr.Size()? {
            let obj = arr.GetObjectAt(i)?;
            let get = |k: &str| {
                obj.GetNamedStringOrDefault(&k.into(), &HSTRING::new())
                    .unwrap_or_default()
                    .to_string()
            };
            let raw_name = get("trackName");
            let Some(tq) = title_match(&want, &raw_name) else {
                continue;
            };
            let got_artists = artist_keys(&get("artistName"));
            let overlap = want_artists
                .iter()
                .filter(|n| got_artists.contains(n))
                .count();
            if !want_artists.is_empty() && overlap == 0 {
                continue;
            }
            let seconds = obj.GetNamedNumberOrDefault(&"duration".into(), 0.)?;
            let diff = if duration > 0. && seconds > 0. {
                (seconds - duration).abs()
            } else {
                0.
            };
            if duration > 0. && seconds > 0. && diff > 6. {
                continue;
            }
            if tq > 0. && duration > 0. && seconds > 0. && diff > 3. {
                continue;
            }
            let rows = crate::lrc(&get("syncedLyrics"));
            if rows.is_empty() {
                continue;
            }
            let bilingual = rows.iter().any(|(_, s)| !crate::pair(s, "").1.is_empty());
            let rank = tq + diff
                + 2.0 * want_artists.len().saturating_sub(overlap) as f64
                - if bilingual { 2. } else { 0. };
            if rank < score {
                best = rows;
                score = rank
            }
        }
    }
    if best.is_empty() {
        if let Some(e) = last_err {
            return Err(e);
        }
    }
    Ok(best)
}

type Rows = Vec<(f64, String)>;
use windows::Data::Json::JsonObject;
fn text(o: &JsonObject, k: &str) -> String {
    o.GetNamedStringOrDefault(&k.into(), &HSTRING::new())
        .unwrap_or_default()
        .to_string()
}
fn number(o: &JsonObject, k: &str) -> f64 {
    o.GetNamedNumberOrDefault(&k.into(), 0.).unwrap_or_default()
}
fn fetch(c: &HttpClient, url: String) -> Result<JsonObject> {
    JsonObject::Parse(&crate::http_get(c, &url, 6000)?.into())
}
fn matches(songs: JsonArray, want: &Title, artists: &[String], duration: f64) -> Result<Vec<(f64, u64)>> {
    let mut list = vec![];
    for i in 0..songs.Size()? {
        let s = songs.GetObjectAt(i)?;
        let id = number(&s, "id") as u64;
        let name = text(&s, "name");
        if id == 0 {
            continue;
        }
        let Some(tq) = title_match(want, &name) else {
            continue;
        };
        let mut got: Vec<String> = vec![];
        if let Ok(people) = s.GetNamedArray(&"artists".into()) {
            for j in 0..people.Size()? {
                for n in artist_keys(&text(&people.GetObjectAt(j)?, "name")) {
                    if !got.contains(&n) {
                        got.push(n);
                    }
                }
            }
        }
        let overlap = artists.iter().filter(|n| got.contains(n)).count();
        if !artists.is_empty() && overlap == 0 {
            continue;
        }
        let seconds = number(&s, "duration") / 1000.;
        let diff = if duration > 0. && seconds > 0. {
            (duration - seconds).abs()
        } else {
            0.
        };
        if duration > 0. && seconds > 0. && diff > 6. {
            continue;
        }
        if tq > 0. && duration > 0. && seconds > 0. && diff > 3. {
            continue;
        }
        let rank = tq + diff + 2.0 * artists.len().saturating_sub(overlap) as f64;
        list.push((rank, id))
    }
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(list)
}
fn parse_dual(o: &JsonObject) -> Rows {
    let rows = |k: &str| {
        o.GetNamedObject(&k.into())
            .map(|v| crate::lrc(&text(&v, "lyric")))
            .unwrap_or_default()
    };
    let mut original = rows("lrc");
    crate::merge_translation(&mut original, &rows("tlyric"));
    original
}
pub fn extra(title: &str, artist: &str, duration: f64) -> Result<Rows> {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let want = title_info(title);
    let people = artist_keys(artist);
    let names = artist_names(artist);
    if want.full_key.is_empty() || people.is_empty() {
        return Ok(vec![]);
    }
    let first = names.first().cloned().unwrap_or_default();
    let c = HttpClient::new()?;
    let _ = c
        .DefaultRequestHeaders()?
        .TryAppendWithoutValidation(&"Referer".into(), &"https://music.163.com/".into());
    let mut terms: Vec<String> = vec![];
    let mut push = |t: String| {
        if !t.trim().is_empty() && !terms.contains(&t) {
            terms.push(t);
        }
    };
    push(format!("{} {}", want.clean, first));
    push(want.clean.clone());
    if want.base_key != want.full_key {
        push(format!("{} {}", want.base, first));
        push(want.base.clone());
    }
    let mut fallback = vec![];
    let mut last_err = None;
    let mut answered = false;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    for term in terms {
        if std::time::Instant::now() >= deadline {
            break;
        }
        let o = match fetch(
            &c,
            format!(
                "https://music.163.com/api/search/get/web?s={}&type=1&offset=0&limit=20",
                enc(&term)
            ),
        ) {
            Ok(o) => o,
            Err(e) => {
                last_err = Some(e);
                continue;
            }
        };
        if number(&o, "code") != 200. {
            last_err = Some(Error::from(HRESULT(0x80004005u32 as i32)));
            continue;
        }
        answered = true;
        let Ok(result) = o.GetNamedObject(&"result".into()) else {
            continue;
        };
        let Ok(songs) = result.GetNamedArray(&"songs".into()) else {
            continue;
        };
        let ids = matches(songs, &want, &people, duration)?;
        if ids.is_empty() {
            continue;
        }
        for (_, id) in ids.into_iter().take(2) {
            if std::time::Instant::now() >= deadline {
                break;
            }
            let o = fetch(
                &c,
                format!("https://music.163.com/api/song/lyric?id={id}&lv=-1&tv=-1&kv=-1"),
            )?;
            let rows = parse_dual(&o);
            if rows.iter().any(|(_, s)| !crate::pair(s, "").1.is_empty()) {
                return Ok(rows);
            }
            if fallback.is_empty() && rows.iter().any(|(_, s)| !s.is_empty()) {
                fallback = rows
            }
            if crate::chinese(title) && !fallback.is_empty() {
                break;
            }
        }
        if !fallback.is_empty() {
            break;
        }
    }
    if fallback.is_empty() && !answered {
        if let Some(e) = last_err {
            return Err(e);
        }
    }
    Ok(fallback)
}
#[test]
fn dual_fixture() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let obj=JsonObject::Parse(&r#"{"lrc":{"lyric":"[00:02.1]Morning\n[00:05]Rain"},"tlyric":{"lyric":"[00:02.26]清晨\n[00:05]雨"}} "#.into()).unwrap();
    let rows = parse_dual(&obj);
    assert_eq!(rows[0].1, "Morning\n清晨");
    assert_eq!(rows[1].1, "Rain\n雨");
    let songs=JsonArray::Parse(&r#"[{"name":"虚构测试","id":21,"artists":[{"name":"甲"}],"duration":201000},{"name":"虚构测试","id":22,"artists":[{"name":"乙"}],"duration":200000}]"#.into()).unwrap();
    let want = title_info("虚构测试");
    let names = artist_keys("甲");
    assert_eq!(
        matches(songs, &want, &names, 200.).unwrap(),
        vec![(1., 21)]
    );
}
#[test]
fn titles_match_across_editions() {
    let want = title_info("晴天");
    assert_eq!(title_match(&want, "晴天"), Some(0.));
    assert_eq!(title_match(&want, "晴天（电视剧《某某》主题曲）"), Some(4.));
    assert_eq!(title_match(&want, "晴天 (Live)"), None);
    assert_eq!(title_match(&title_info("晴天 (Live)"), "晴天 (Live版)"), Some(4.));
    assert_eq!(title_match(&title_info("晴天 (Live)"), "晴天"), None);
    assert_eq!(title_match(&title_info("后来 (Part 1)"), "后来 (Part 2)"), None);
    assert_eq!(title_match(&title_info("A - Live"), "A (Live)"), Some(0.));
    assert_eq!(title_match(&title_info("A (Official Audio)"), "A"), Some(4.));
}
#[test]
fn artists_split_and_match() {
    assert_eq!(artist_keys("周杰伦、费玉清"), vec!["周杰伦", "费玉清"]);
    assert_eq!(artist_keys("A feat. B"), vec!["a", "b"]);
    assert_eq!(artist_keys("Brave Girls (브레이브걸스)"), vec!["bravegirls"]);
    assert_eq!(artist_keys("周杰伦（Jay Chou） / 费玉清"), vec!["周杰伦", "费玉清"]);
    assert_eq!(artist_names("A (B / C) feat. D"), vec!["a", "d"]);
    let got = artist_keys("费玉清 / 周杰伦");
    let want = artist_keys("周杰伦、费玉清");
    assert_eq!(want.iter().filter(|n| got.contains(n)).count(), 2);
}
