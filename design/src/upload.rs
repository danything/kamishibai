//! YouTube に上げる (YouTube Data API v3)。依存は増やさない (ureq・serde_json と std だけ)。
//! 秘密 (クライアントの JSON・トークン・上げかけの URL) は YOUTUBE_SECRETS (既定 /secrets。run.sh が
//! ~/.secrets/youtube を置く) にだけ置く。中身は画面に出さない。
//!   upload auth        許可の URL を出し、ループバック (0.0.0.0:YOUTUBE_OAUTH_PORT、既定 8765) で code を受けて token.json に
//!   upload 01          台本の「タイトル・概要欄」の今の文で、非公開で上げる (resumable)。結果は ../delica/build/01/youtube.json
//!   upload check 01    公開の設定と処理の状態を見る
//!   upload update 01   タイトル・説明・タグを台本の今の文で書き直す (公開の設定は変えない)
//!   upload meta 01     上げる文を見る (上げない)
//!   upload delete <ID> [--yes]   非公開の古い版を消す (--yes が無ければ消さずに見るだけ)
//! テストの状態のアプリのリフレッシュトークンは 7 日で切れる。切れたら upload auth からやり直す。
//! 審査を通していないアプリから上げた動画は、YouTube が非公開に固定する。
use serde_json::{json, Value};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::err::{bail, Ctx, Result};

const SCOPES: &str = "https://www.googleapis.com/auth/youtube.upload https://www.googleapis.com/auth/youtube";
const TOKEN_URI: &str = "https://oauth2.googleapis.com/token";
/// 1 回に送る量 (256 KiB の倍数でないといけない)
const CHUNK: usize = 32 << 20;

pub fn run(args: &[String]) -> Result<()> {
    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["auth"] => auth(),
        ["check", nn] => check(nn),
        ["update", nn] => update(nn),
        ["delete", id] => delete_old(id, false),
        ["delete", id, "--yes"] => delete_old(id, true),
        ["meta", nn] => {
            let m = meta(nn)?;
            println!("タイトル ({} 字): {}\nタグ ({} 個): {}\n説明 ({} 字・{} バイト):\n{}", m.title.chars().count(), m.title, m.tags.len(), m.tags.join(", "), m.description.chars().count(), m.description.len(), m.description);
            Ok(())
        }
        [nn] => upload(nn),
        _ => bail!("使い方: upload auth | upload 01 | upload check 01 | upload update 01 | upload meta 01 | upload delete <動画の ID> [--yes]"),
    }
}

fn secrets() -> PathBuf {
    PathBuf::from(std::env::var("YOUTUBE_SECRETS").unwrap_or_else(|_| "/secrets".into()))
}

fn agent() -> ureq::Agent {
    // 308 (resumable の途中) を自分で読むので、転送は追わない。失敗の本文も読みたいので、状態を失敗にしない
    ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).timeout_connect(Some(Duration::from_secs(30))).build().into()
}

fn s(v: &Value, k: &str) -> Result<String> {
    v.get(k).and_then(|x| x.as_str()).map(String::from).ctx(|| format!("{k} が無い"))
}

fn read_json(p: &Path) -> Result<Value> {
    let t = std::fs::read_to_string(p).ctx(|| format!("{} が読めない", p.display()))?;
    serde_json::from_str(&t).ctx(|| format!("{} が JSON でない", p.display()))
}

struct Client {
    id: String,
    secret: String,
}

fn client() -> Result<Client> {
    let v = read_json(&secrets().join("client_secret.json"))?;
    let c = v.get("installed").ctx(|| "client_secret.json に installed が無い (デスクトップ アプリのクライアントか)".into())?;
    Ok(Client { id: s(c, "client_id")?, secret: s(c, "client_secret")? })
}

fn random_hex(n: usize) -> Result<String> {
    let mut b = vec![0u8; n];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// URL の部品の符号化 (英数字と -._~ のほかは %XX)
fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    Ok(x) => out.push(x),
                    Err(_) => out.extend_from_slice(&b[i..i + 3]),
                }
                i += 3;
                continue;
            }
            b'+' => out.push(b' '),
            x => out.push(x),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query_get(path: &str, k: &str) -> Option<String> {
    let q = path.split_once('?')?.1;
    q.split('&').filter_map(|kv| kv.split_once('=')).find(|(n, _)| *n == k).map(|(_, v)| dec(v))
}

fn body_text(res: &mut ureq::http::Response<ureq::Body>) -> String {
    res.body_mut().read_to_string().unwrap_or_default()
}

/// 許可をもらい、リフレッシュトークンを token.json に置く (中身は出さない)
fn auth() -> Result<()> {
    let c = client()?;
    let port: u16 = std::env::var("YOUTUBE_OAUTH_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8765);
    let redirect = format!("http://127.0.0.1:{port}");
    let state = random_hex(16)?;
    // PKCE (plain。sha256 の crate を足さない。秘密のクライアントの JSON と合わせて使う)
    let verifier = random_hex(32)?;
    // コンテナの中なので 0.0.0.0 で待つ (外へは run.sh が 127.0.0.1 にだけ出す)
    let listener = std::net::TcpListener::bind(("0.0.0.0", port)).ctx(|| format!("{port} で待てない"))?;
    let url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?response_type=code&client_id={}&redirect_uri={}&scope={}&state={state}&code_challenge={verifier}&code_challenge_method=plain&access_type=offline&prompt=consent",
        enc(&c.id),
        enc(&redirect),
        enc(SCOPES)
    );
    eprintln!("この URL をブラウザで開いて許可する ({redirect} で待つ):\nAUTH_URL {url}");
    let code = loop {
        let (mut sock, _) = listener.accept()?;
        let mut buf = vec![0u8; 16384];
        let n = sock.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]).into_owned();
        let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
        let mut reply = |msg: &str| {
            let _ = write!(sock, "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{msg}", msg.len());
        };
        if let Some(e) = query_get(&path, "error") {
            reply("許可されなかった");
            bail!("許可されなかった: {e}");
        }
        let Some(code) = query_get(&path, "code") else {
            reply(""); // favicon など
            continue;
        };
        if query_get(&path, "state").as_deref() != Some(state.as_str()) {
            reply("state が違う");
            bail!("state が違う");
        }
        reply("許可を受け取った。このタブは閉じてよい");
        break code;
    };
    let mut res = agent().post(TOKEN_URI).send_form([
        ("code", code.as_str()),
        ("client_id", c.id.as_str()),
        ("client_secret", c.secret.as_str()),
        ("redirect_uri", redirect.as_str()),
        ("grant_type", "authorization_code"),
        ("code_verifier", verifier.as_str()),
    ])?;
    if res.status().as_u16() != 200 {
        // 失敗の本文 (error・error_description) に秘密は入らない
        bail!("code をトークンにできない ({}): {}", res.status(), body_text(&mut res));
    }
    let v: Value = res.body_mut().read_json()?;
    let rt = s(&v, "refresh_token").ctx(|| "リフレッシュトークンが来ない".into())?;
    let scope = s(&v, "scope").unwrap_or_default();
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let p = secrets().join("token.json");
    std::fs::write(&p, serde_json::to_string_pretty(&json!({ "refresh_token": rt, "scope": scope, "obtained_at": now }))?)?;
    println!("token.json を置いた (中身は出さない)。許可の範囲: {scope}");
    Ok(())
}

fn access_token() -> Result<String> {
    let c = client()?;
    let t = read_json(&secrets().join("token.json")).ctx(|| "token.json が無い。./run.sh upload auth で許可する".into())?;
    let rt = s(&t, "refresh_token")?;
    let mut res = agent().post(TOKEN_URI).send_form([
        ("client_id", c.id.as_str()),
        ("client_secret", c.secret.as_str()),
        ("refresh_token", rt.as_str()),
        ("grant_type", "refresh_token"),
    ])?;
    if res.status().as_u16() != 200 {
        bail!("トークンを更新できない ({}): {}。テストの状態のアプリのトークンは 7 日で切れる。./run.sh upload auth で許可し直す", res.status(), body_text(&mut res));
    }
    let v: Value = res.body_mut().read_json()?;
    s(&v, "access_token")
}

struct Meta {
    title: String,
    description: String,
    tags: Vec<String>,
}

fn script_path(nn: &str) -> Result<PathBuf> {
    crate::edit::script_of(nn)
}

/// 見出しのあとの最初のコードブロックの中身
fn block(sec: &str, head: &str) -> Result<String> {
    let after = sec.split_once(head).ctx(|| format!("{} が無い", head.trim()))?.1;
    let start = after.find("\n```").ctx(|| format!("{} のコードブロックが無い", head.trim()))?;
    let rest = &after[start + 4..];
    let rest = &rest[rest.find('\n').ctx(|| "コードブロックが閉じていない".into())? + 1..];
    let end = rest.find("\n```").ctx(|| "コードブロックが閉じていない".into())?;
    Ok(rest[..end].to_string())
}

/// 台本の「## タイトル・概要欄」の節から、おすすめのタイトル (付けない形)・概要欄・タグを読む
fn meta(nn: &str) -> Result<Meta> {
    let p = script_path(nn)?;
    let md = std::fs::read_to_string(&p)?.replace("\r\n", "\n");
    let sec = md.split_once("\n## タイトル・概要欄").ctx(|| format!("{}: 「## タイトル・概要欄」の節が無い", p.display()))?.1;
    let sec = match sec.find("\n## ") {
        Some(i) => &sec[..i],
        None => sec,
    };
    let title = sec
        .lines()
        .find(|l| l.starts_with("| 1 (おすすめ)"))
        .and_then(|l| l.split('|').nth(2))
        .map(|x| x.trim().to_string())
        .ctx(|| "タイトルの表に「1 (おすすめ)」の行が無い".into())?;
    let description = block(sec, "\n### 概要欄")?.trim_end().to_string();
    let tags: Vec<String> = block(sec, "\n### タグ")?.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect();
    if title.is_empty() || title.chars().count() > 100 {
        bail!("タイトルは 1〜100 字: {title}");
    }
    for (n, t) in [("タイトル", &title), ("説明", &description)] {
        if t.contains(['<', '>']) {
            bail!("{n}に < と > は使えない");
        }
    }
    if description.chars().count() > 5000 {
        bail!("説明が 5000 字を超える ({} 字)", description.chars().count());
    }
    Ok(Meta { title, description, tags })
}

fn snippet(m: &Meta) -> Value {
    json!({
        "title": m.title,
        "description": m.description,
        "tags": m.tags,
        "categoryId": "2",
        "defaultLanguage": "ja",
        "defaultAudioLanguage": "ja",
    })
}

enum At {
    Offset(u64),
    Done(Value),
}

/// resumable の返事: 200/201 は終わり、308 は Range までが届いた
fn at(mut res: ureq::http::Response<ureq::Body>) -> Result<std::result::Result<At, (u16, String)>> {
    let code = res.status().as_u16();
    match code {
        200 | 201 => Ok(Ok(At::Done(res.body_mut().read_json()?))),
        308 => {
            let n = res
                .headers()
                .get("range")
                .and_then(|v| v.to_str().ok())
                .and_then(|r| r.rsplit('-').next())
                .and_then(|x| x.trim().parse::<u64>().ok())
                .map(|x| x + 1)
                .unwrap_or(0);
            Ok(Ok(At::Offset(n)))
        }
        _ => Ok(Err((code, body_text(&mut res)))),
    }
}

fn upload(nn: &str) -> Result<()> {
    let dir = crate::edit::build_dir(nn);
    let video = dir.join(format!("{nn}.mp4"));
    let out = dir.join("youtube.json");
    if out.exists() {
        bail!("{} がある (もう上げた)。上げ直すなら消す。説明を直すだけなら upload update {nn}", out.display());
    }
    let total = std::fs::metadata(&video).ctx(|| format!("{} が無い", video.display()))?.len();
    let m = meta(nn)?;
    eprintln!("上げる: {} ({:.1} MB)\nタイトル: {}\nタグ {} 個・説明 {} 字", video.display(), total as f64 / 1e6, m.title, m.tags.len(), m.description.chars().count());
    let mut token = access_token()?;
    let mut token_at = Instant::now();
    let sess_file = secrets().join(format!("session-{nn}.json"));
    let session = match read_json(&sess_file) {
        Ok(v) if v.get("size").and_then(|x| x.as_u64()) == Some(total) => {
            eprintln!("上げかけの続きから");
            s(&v, "url")?
        }
        _ => {
            let body = json!({
                "snippet": snippet(&m),
                "status": {
                    "privacyStatus": "private",
                    "selfDeclaredMadeForKids": false,
                    "containsSyntheticMedia": false,
                },
            });
            let mut res = agent()
                .post("https://www.googleapis.com/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status&notifySubscribers=false")
                .header("Authorization", format!("Bearer {token}"))
                .header("X-Upload-Content-Length", total.to_string())
                .header("X-Upload-Content-Type", "video/mp4")
                .send_json(&body)?;
            if res.status().as_u16() != 200 {
                bail!("上げ始められない ({}): {}", res.status(), body_text(&mut res));
            }
            let url = res.headers().get("location").and_then(|v| v.to_str().ok()).map(String::from).ctx(|| "Location が来ない".into())?;
            std::fs::write(&sess_file, serde_json::to_string(&json!({ "url": url, "size": total }))?)?;
            url
        }
    };
    let probe = |token: &str| -> Result<std::result::Result<At, (u16, String)>> {
        at(agent().put(&session).header("Authorization", format!("Bearer {token}")).header("Content-Range", format!("bytes */{total}")).send_empty()?)
    };
    let mut f = std::fs::File::open(&video)?;
    let mut buf = vec![0u8; CHUNK];
    let mut off = match probe(&token)? {
        Ok(At::Offset(n)) => n,
        Ok(At::Done(v)) => return finish(nn, &out, &sess_file, &m, v),
        Err((c, b)) => {
            if c == 404 || c == 410 {
                let _ = std::fs::remove_file(&sess_file);
            }
            bail!("上げかけの状態が読めない ({c}): {b}");
        }
    };
    let started = Instant::now();
    let mut fails = 0u32;
    let done = loop {
        if token_at.elapsed() > Duration::from_secs(40 * 60) {
            token = access_token()?;
            token_at = Instant::now();
        }
        let len = (total - off).min(CHUNK as u64) as usize;
        f.seek(SeekFrom::Start(off))?;
        f.read_exact(&mut buf[..len])?;
        let r = agent()
            .put(&session)
            .header("Authorization", format!("Bearer {token}"))
            .header("Content-Range", format!("bytes {off}-{}/{total}", off + len as u64 - 1))
            .send(&buf[..len]);
        let res = match r {
            Ok(res) => at(res)?,
            Err(e) => Err((0, e.to_string())),
        };
        match res {
            Ok(At::Done(v)) => break v,
            Ok(At::Offset(n)) => {
                off = n;
                fails = 0;
                let sec = started.elapsed().as_secs_f64().max(0.1);
                eprintln!("{:5.1}% ({:.0} / {:.0} MB, {:.1} MB/s)", off as f64 * 100.0 / total as f64, off as f64 / 1e6, total as f64 / 1e6, off as f64 / 1e6 / sec);
            }
            Err((c, b)) if c == 0 || c >= 500 || c == 401 => {
                fails += 1;
                if fails > 8 {
                    bail!("続けて失敗した ({c}): {b}。もう一度 upload {nn} で続きから");
                }
                eprintln!("失敗 ({c}): {}。{} 秒待って続きを聞く", b.lines().next().unwrap_or(""), 1u64 << fails.min(6));
                std::thread::sleep(Duration::from_secs(1u64 << fails.min(6)));
                if c == 401 {
                    token = access_token()?;
                    token_at = Instant::now();
                }
                match probe(&token) {
                    Ok(Ok(At::Offset(n))) => off = n,
                    Ok(Ok(At::Done(v))) => break v,
                    _ => {}
                }
            }
            Err((c, b)) => {
                if c == 404 || c == 410 {
                    let _ = std::fs::remove_file(&sess_file);
                }
                bail!("上げられない ({c}): {b}");
            }
        }
    };
    finish(nn, &out, &sess_file, &m, done)
}

fn finish(nn: &str, out: &Path, sess_file: &Path, m: &Meta, v: Value) -> Result<()> {
    let _ = std::fs::remove_file(sess_file);
    let id = s(&v, "id")?;
    let privacy = v.pointer("/status/privacyStatus").and_then(|x| x.as_str()).unwrap_or("?").to_string();
    let upload_status = v.pointer("/status/uploadStatus").and_then(|x| x.as_str()).unwrap_or("?").to_string();
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let rec = json!({
        "id": id,
        "url": format!("https://youtu.be/{id}"),
        "studio": format!("https://studio.youtube.com/video/{id}/edit"),
        "title": m.title,
        "privacyStatus": privacy,
        "uploadStatus": upload_status,
        "uploaded_at": now,
    });
    std::fs::write(out, serde_json::to_string_pretty(&rec)? + "\n")?;
    println!("上げた ({nn}): https://youtu.be/{id} 公開の設定 {privacy}・上げた状態 {upload_status}\n記録: {}", out.display());
    Ok(())
}

fn video_id(nn: &str) -> Result<String> {
    let v = read_json(&crate::edit::build_dir(nn).join("youtube.json"))?;
    s(&v, "id")
}

fn check(nn: &str) -> Result<()> {
    let id = video_id(nn)?;
    let token = access_token()?;
    let mut res = agent()
        .get(format!("https://www.googleapis.com/youtube/v3/videos?part=status,processingDetails,snippet,contentDetails&id={id}"))
        .header("Authorization", format!("Bearer {token}"))
        .call()?;
    if res.status().as_u16() != 200 {
        bail!("読めない ({}): {}", res.status(), body_text(&mut res));
    }
    let v: Value = res.body_mut().read_json()?;
    let it = v.pointer("/items/0").ctx(|| format!("{id} が見つからない"))?;
    let g = |p: &str| it.pointer(p).map(|x| x.to_string()).unwrap_or_else(|| "-".into());
    println!("{nn}: https://youtu.be/{id}");
    println!("  タイトル {}", g("/snippet/title"));
    println!("  公開の設定 {}・上げた状態 {}・失敗 {}・却下 {}", g("/status/privacyStatus"), g("/status/uploadStatus"), g("/status/failureReason"), g("/status/rejectionReason"));
    println!("  処理 {}・処理の失敗 {}・長さ {}", g("/processingDetails/processingStatus"), g("/processingDetails/processingFailureReason"), g("/contentDetails/duration"));
    println!(
        "  子ども向け (申告 {}・結果 {})・改変コンテンツ {}・カテゴリ {}・言語 {}/{}",
        g("/status/selfDeclaredMadeForKids"),
        g("/status/madeForKids"),
        g("/status/containsSyntheticMedia"),
        g("/snippet/categoryId"),
        g("/snippet/defaultLanguage"),
        g("/snippet/defaultAudioLanguage")
    );
    let tags = it.pointer("/snippet/tags").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
    let desc = it.pointer("/snippet/description").and_then(|x| x.as_str()).unwrap_or("");
    let now = meta(nn).map(|m| if m.description == desc { "台本と同じ" } else { "台本と違う (upload update で直せる)" }).unwrap_or("台本が読めない");
    println!("  タグ {tags} 個・説明 {} 字 ({now})", desc.chars().count());
    Ok(())
}

fn update(nn: &str) -> Result<()> {
    let id = video_id(nn)?;
    let m = meta(nn)?;
    let token = access_token()?;
    let mut res = agent()
        .put("https://www.googleapis.com/youtube/v3/videos?part=snippet")
        .header("Authorization", format!("Bearer {token}"))
        .send_json(json!({ "id": id, "snippet": snippet(&m) }))?;
    if res.status().as_u16() != 200 {
        bail!("書き直せない ({}): {}", res.status(), body_text(&mut res));
    }
    println!("書き直した ({nn}): タイトル・説明 {} 字・タグ {} 個", m.description.chars().count(), m.tags.len());
    Ok(())
}

/// 古い版を消す: 動画の ID を直に渡す (台本の番号からは消さない)。非公開でなければ消さない。
/// 消す前に題・公開の設定を出す (2026-11-29。上げ直したあとに古い版を消すため)
fn delete_old(id: &str, yes: bool) -> Result<()> {
    if id.len() != 11 || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        bail!("動画の ID の形でない: {id}");
    }
    let token = access_token()?;
    let mut res = agent()
        .get(format!("https://www.googleapis.com/youtube/v3/videos?part=status,snippet&id={id}"))
        .header("Authorization", format!("Bearer {token}"))
        .call()?;
    if res.status().as_u16() != 200 {
        bail!("読めない ({}): {}", res.status(), body_text(&mut res));
    }
    let v: Value = res.body_mut().read_json()?;
    let it = v.pointer("/items/0").ctx(|| format!("{id} が見つからない (もう消えたか、このアカウントの動画でない)"))?;
    let privacy = it.pointer("/status/privacyStatus").and_then(|x| x.as_str()).unwrap_or("");
    let title = it.pointer("/snippet/title").and_then(|x| x.as_str()).unwrap_or("");
    println!("{id}: {title}・公開の設定 {privacy}");
    if privacy != "private" {
        bail!("{id} は非公開でない ({privacy}) ので消さない");
    }
    if !yes {
        println!("消すなら: upload delete {id} --yes");
        return Ok(());
    }
    let mut res = agent()
        .delete(format!("https://www.googleapis.com/youtube/v3/videos?id={id}"))
        .header("Authorization", format!("Bearer {token}"))
        .call()?;
    if res.status().as_u16() != 204 {
        bail!("消せない ({}): {}", res.status(), body_text(&mut res));
    }
    println!("{id} を消した");
    Ok(())
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_parts() {
        assert_eq!(enc("http://127.0.0.1:8765"), "http%3A%2F%2F127.0.0.1%3A8765");
        assert_eq!(query_get("/?state=ab&code=4%2F0Ab-c", "code").as_deref(), Some("4/0Ab-c"));
        assert_eq!(query_get("/favicon.ico", "code"), None);
    }

    #[test]
    fn code_block() {
        let sec = "\n### 概要欄 (x)\n- 注\n\n```\n一行目\n\n二行目\n```\n\n### タグ\n```\na, b ,c\n```\n";
        assert_eq!(block(sec, "\n### 概要欄").unwrap(), "一行目\n\n二行目");
        assert_eq!(block(sec, "\n### タグ").unwrap(), "a, b ,c");
    }
}
