// QQ 音乐歌词：开放接口，不需要登录，也不依赖客户端。搜索命中后再取 LRC。
// SMTC 只负责提供歌名、歌手、时长与播放进度。
use super::online::{artist_keys, artist_names, title_info, title_match, Title};
use windows::Data::Json::JsonObject;
use windows::{
    core::*, Data::Json::JsonArray, Web::Http::HttpClient,
    Win32::System::WinRT::*,
};
fn encode(s: &str) -> String {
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
fn decode(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let Some(end) = rest.find(';') else {
            out.push_str(rest);
            return out;
        };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => {
                let n = if let Some(h) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
                    u32::from_str_radix(h, 16).ok()
                } else {
                    ent.strip_prefix('#').and_then(|d| d.parse::<u32>().ok())
                };
                n.and_then(char::from_u32)
            }
        };
        if let Some(c) = ch {
            out.push(c);
            rest = &rest[end + 1..];
        } else {
            out.push('&');
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}
fn b64(s: &str) -> String {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for b in s.bytes() {
        let v = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a') as u32 + 26,
            b'0'..=b'9' => (b - b'0') as u32 + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            _ => continue,
        };
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn field(o: &windows::Data::Json::JsonObject, k: &str) -> String {
    o.GetNamedStringOrDefault(&k.into(), &HSTRING::new())
        .unwrap_or_default()
        .to_string()
}
fn fetch(c: &HttpClient, url: String) -> Result<windows::Data::Json::JsonObject> {
    windows::Data::Json::JsonObject::Parse(&crate::http_get(c, &url, 6000)?.into())
}
type Rows = Vec<(f64, String)>;

/// 从搜索结果里挑出与原曲对得上的条目，返回 (误差分数, songmid)，越小越好。
pub fn candidates(
    items: &JsonArray,
    want: &Title,
    people_want: &[String],
    duration: f64,
) -> Result<Vec<(f64, String)>> {
    let mut list = vec![];
    for i in 0..items.Size()? {
        let song = items.GetObjectAt(i)?;
        let mut mid = field(&song, "mid");
        if mid.is_empty() {
            mid = field(&song, "songmid");
        }
        if mid.is_empty() || !mid.bytes().all(|b| b.is_ascii_alphanumeric()) {
            continue;
        }
        // 歌名：优先严格相等，其次只差版本/影视说明的同曲。
        let mut title_score: Option<f64> = None;
        for k in ["name", "title", "songname"] {
            let raw = field(&song, k);
            if raw.is_empty() {
                continue;
            }
            if let Some(q) = title_match(want, &raw) {
                title_score = Some(title_score.map_or(q, |old: f64| old.min(q)));
            }
        }
        let Some(tq) = title_score else { continue };
        // 歌手：按单个名字比较，至少要知道原曲歌手之一，合作曲不会漏。
        let Ok(people) = song.GetNamedArray(&"singer".into()) else {
            continue;
        };
        let mut got: Vec<String> = vec![];
        for j in 0..people.Size()? {
            let person = people.GetObjectAt(j)?;
            for n in artist_keys(&field(&person, "name")) {
                if !got.contains(&n) {
                    got.push(n);
                }
            }
        }
        let overlap = people_want.iter().filter(|n| got.contains(n)).count();
        if !people_want.is_empty() && overlap == 0 {
            continue;
        }
        let missing = if people_want.is_empty() {
            if got.is_empty() { 0. } else { 2. }
        } else {
            (people_want.len() - overlap) as f64
        };
        // 时长：带括号版/现场版通常和录音室版时长不同，作为区分信号。
        let sec = song.GetNamedNumberOrDefault(&"interval".into(), 0.)?;
        let diff = if sec > 0. && duration > 0. {
            (sec - duration).abs()
        } else {
            2.
        };
        if diff > 6. {
            continue;
        }
        if tq > 0. && sec > 0. && duration > 0. && diff > 3. {
            continue;
        }
        list.push((tq + diff + 2. * missing, mid));
    }
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(list)
}
pub fn parse(obj: &windows::Data::Json::JsonObject) -> Rows {
    let mut rows = crate::lrc(&decode(&field(obj, "lyric")));
    crate::merge_translation(&mut rows, &crate::lrc(&decode(&field(obj, "trans"))));
    rows
}
fn parse_musicu(obj: &JsonObject) -> Rows {
    let Ok(data) = obj
        .GetNamedObject(&"req_0".into())
        .and_then(|v| v.GetNamedObject(&"data".into()))
    else {
        return vec![];
    };
    let parts = |k: &str| {
        let raw = field(&data, k);
        crate::lrc(&decode(&b64(&raw)))
    };
    let mut rows = parts("lyric");
    crate::merge_translation(&mut rows, &parts("trans"));
    rows
}
// QQ 音乐桌面端歌词接口：原文与译文分字段返回，均为 Base64 编码。
fn fetch_musicu(c: &HttpClient, mid: &str) -> Result<Rows> {
    let payload = format!(
        r#"{{"comm":{{"ct":24,"cv":0,"format":"json"}},"req_0":{{"module":"music.musichallSong.PlayLyricInfo","method":"GetPlayLyricInfo","param":{{"songMID":"{mid}","songID":0,"ct":24,"cv":0,"lrc_t":0,"qrc":0,"trans":1,"roma":0,"crypt":0}}}}}}"#
    );
    let url = format!(
        "https://u.y.qq.com/cgi-bin/musicu.fcg?format=json&inCharset=utf-8&outCharset=utf-8&notice=0&platform=yqq.json&needNewCode=0&data={}",
        encode(&payload)
    );
    Ok(parse_musicu(&fetch(c, url)?))
}
/// 用几组从宽到窄的关键词搜索 QQ 音乐，命中后抓取 LRC。
pub fn search(title: &str, artist: &str, duration: f64) -> Result<Rows> {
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
    if let Some(second) = names.get(1) {
        if want.base_key != want.full_key {
            push(format!("{} {}", want.base, second));
        }
    }
    let c = HttpClient::new()?;
    let headers = c.DefaultRequestHeaders()?;
    let _ = headers.TryAppendWithoutValidation(&"Referer".into(), &"https://y.qq.com/".into());
    let _ = headers.TryAppendWithoutValidation(
        &"User-Agent".into(),
        &"Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36".into(),
    );
    let mut last_err = None;
    let mut answered = false;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(12);
    for term in terms {
        if std::time::Instant::now() >= deadline {
            break;
        }
        let url = format!(
            "https://c.y.qq.com/soso/fcgi-bin/client_search_cp?w={}&format=json&p=1&n=20&cr=1&new_json=1&catZhida=0",
            encode(&term)
        );
        let o = match fetch(&c, url) {
            Ok(o) => o,
            Err(e) => {
                last_err = Some(e);
                continue;
            }
        };
        if o.GetNamedNumberOrDefault(&"code".into(), -1.).unwrap_or(-1.) != 0. {
            last_err = Some(Error::from(HRESULT(0x80004005u32 as i32)));
            continue;
        }
        let Ok(data) = o.GetNamedObject(&"data".into()) else {
            continue;
        };
        let Ok(song) = data.GetNamedObject(&"song".into()) else {
            continue;
        };
        let Ok(items) = song.GetNamedArray(&"list".into()) else {
            continue;
        };
        answered = true;
        let ranked = candidates(&items, &want, &people, duration)?;
        if ranked.is_empty() {
            continue;
        }
        for (_, mid) in ranked.iter().take(2) {
            if std::time::Instant::now() >= deadline {
                break;
            }
            if let Ok(rows) = fetch_musicu(&c, mid) {
                if rows.iter().any(|(_, s)| !s.is_empty()) {
                    return Ok(rows);
                }
            }
            let url = format!(
                "https://i.y.qq.com/lyric/fcgi-bin/fcg_query_lyric_new.fcg?songmid={mid}&format=json&inCharset=utf8&outCharset=utf-8&nobase64=1&trans=1&g_tk=5381"
            );
            let o = match fetch(&c, url) {
                Ok(o) => o,
                Err(_) => continue,
            };
            let rows = parse(&o);
            if rows.iter().any(|(_, s)| !s.is_empty()) {
                return Ok(rows);
            }
        }
    }
    if !answered {
        if let Some(e) = last_err {
            return Err(e);
        }
    }
    Ok(vec![])
}
#[test]
fn duet_search() {
    let items=JsonArray::Parse(&r#"[{"songmid":"wrong","songname":"Girl","interval":200,"singer":[{"name":"丙"}]},{"songmid":"live","songname":"Girl (Live)","interval":200,"singer":[{"name":"乙"}]},{"songmid":"right","songname":"Girl (电视剧《某某》插曲)","interval":201,"singer":[{"name":"乙"}]}]"#.into()).unwrap();
    assert_eq!(
        candidates(&items, &title_info("Girl"), &artist_keys("甲 / 乙"), 200.).unwrap(),
        vec![(7.0, "right".to_owned())]
    );
    let studio = JsonArray::Parse(&r#"[{"songmid":"studio","name":"Girl","interval":200,"singer":[{"name":"甲"},{"name":"乙"}]}]"#.into()).unwrap();
    assert_eq!(
        candidates(&studio, &title_info("Girl"), &artist_keys("乙、甲"), 200.).unwrap(),
        vec![(0.0, "studio".to_owned())]
    );
}
#[test]
fn alias_paren_artist_matches() {
    let items = JsonArray::Parse(&r#"[{"songmid":"00451Z4M2RK3zK","name":"비가 내리면","title":"비가 내리면 (下雨的话)","interval":177,"singer":[{"name":"Brave Girls"}]}]"#.into()).unwrap();
    assert_eq!(
        candidates(
            &items,
            &title_info("비가 내리면 (下雨的话)"),
            &artist_keys("Brave Girls (브레이브걸스)"),
            178.
        )
        .unwrap(),
        vec![(1.0, "00451Z4M2RK3zK".to_owned())]
    );
}
#[test]
fn bilingual_parse() {
    let o=windows::Data::Json::JsonObject::Parse(&r#"{"lyric":"&#91;00:02.00&#93;Morning&#10;[00:05.00]Rain","trans":"&#91;00:02.00&#93;清晨&#10;[00:05.00]雨"}"#.into()).unwrap();
    let rows = parse(&o);
    assert_eq!(rows[0].1, "Morning\n清晨");
    assert_eq!(rows[1].1, "Rain\n雨");
    let plain = windows::Data::Json::JsonObject::Parse(
        &r#"{"lyric":"[00:02.00]Morning","trans":""}"#.into(),
    )
    .unwrap();
    assert_eq!(parse(&plain)[0].1, "Morning");
}
#[test]
fn musicu_base64_bilingual() {
    let o = JsonObject::Parse(&r#"{"code":0,"req_0":{"code":0,"data":{"lyric":"WzAwOjAyLjAwXU1vcm5pbmcKWzAwOjA1LjAwXVJhaW4=","trans":"WzAwOjAyLjAwXea4heaZqApbMDA6MDUuMDBd6Zuo"}}}"#.into())
        .unwrap();
    let rows = parse_musicu(&o);
    assert_eq!(rows[0].1, "Morning\n清晨");
    assert_eq!(rows[1].1, "Rain\n雨");
    assert_eq!(b64("5L2g5aW9"), "你好");
}
#[test]
#[ignore]
fn live_qq_search_matches_playing_song() {
    crate::media::SOURCE.store(0, std::sync::atomic::Ordering::Relaxed);
    crate::media::start();
    let mut track = None;
    for _ in 0..30 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        track = crate::media::TRACK.lock().unwrap().clone();
        if track.is_some() {
            break;
        }
    }
    let track = track.expect("an active SMTC session is required for the live test");
    let rows = search(&track.title, &track.artist, track.duration).expect("qq search");
    let translated = rows
        .iter()
        .filter(|(_, s)| !crate::pair(s, "").1.is_empty())
        .count();
    let pos = track.position_at(std::time::Instant::now());
    let idx = rows.partition_point(|l| l.0 <= pos);
    eprintln!(
        "SMTC {} - {} ({:.0}s) app={:?} playing={} id={} pos={:.1}s idx={} -> QQ rows: {} translated: {} first: {:?} last: {:?}",
        track.title,
        track.artist,
        track.duration,
        track.app,
        track.playing,
        track.id,
        pos,
        idx,
        rows.len(),
        translated,
        rows.first(),
        rows.last()
    );
    assert!(rows.len() > 5, "expected synced lyric rows from QQ");
}
