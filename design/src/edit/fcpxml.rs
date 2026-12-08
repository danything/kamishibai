//! FCPXML 1.11 を書く (DaVinci Resolve 18.6 から読める版。公式の 18.6 New Features Guide)。
//! 主の列 (spine) に背景を 1 枚置き、その上に lane で重ねる: lane 1 = V2 (絵)・2 = V3 (章)・3 = V4 (クレジット)・4 = V5 (字幕)、
//! lane -1 = A1 (声)・-2 = A2 (BGM の置き場)・-3 = A3 (効果音)。時刻はすべてフレームの整数で持ち、「N/fps s」で書く。
//! 字幕のフェードは不透明度 (adjust-blend の amount) のキーフレームで書く。時刻はクリップの中の時刻 (start="0s" から)。
//! XML は小さく形が決まっているので自分で書く (エスケープは esc の 4 つ)。
use std::path::{Path, PathBuf};

use super::timeline::{AudioTrack, Timeline};
use crate::js::num;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

enum Clip<'a> {
    Still(&'a super::timeline::Still),
    Audio(&'a super::timeline::Audio),
}

impl Clip<'_> {
    fn start(&self) -> i64 {
        match self {
            Clip::Still(s) => s.start,
            Clip::Audio(a) => a.start,
        }
    }
    fn lane(&self) -> i64 {
        match self {
            Clip::Still(s) => s.track as i64,
            Clip::Audio(a) => a.track as i64,
        }
    }
}

pub fn fcpxml(tl: &Timeline, url: &dyn Fn(&Path) -> String) -> String {
    let fps = num(tl.fps);
    let t = |f: i64| if f == 0 { "0s".to_string() } else { format!("{f}/{fps}s") };
    let mut assets: Vec<(PathBuf, String, String)> = Vec::new();
    let mut asset = |file: &Path, name: &str, audio: Option<(usize, u32)>| -> String {
        if let Some(a) = assets.iter().find(|a| a.0 == file) {
            return a.1.clone();
        }
        let id = format!("r{}", assets.len() + 2);
        let xml = match audio {
            Some((samples, rate)) => format!(
                "<asset id=\"{id}\" name=\"{}\" start=\"0s\" duration=\"{samples}/{rate}s\" hasAudio=\"1\" audioSources=\"1\" audioChannels=\"1\" audioRate=\"{rate}\"><media-rep kind=\"original-media\" src=\"{}\"/></asset>",
                esc(name),
                esc(&url(file))
            ),
            None => format!(
                "<asset id=\"{id}\" name=\"{}\" start=\"0s\" duration=\"0s\" hasVideo=\"1\" videoSources=\"1\" format=\"r1\"><media-rep kind=\"original-media\" src=\"{}\"/></asset>",
                esc(name),
                esc(&url(file))
            ),
        };
        assets.push((file.to_path_buf(), id.clone(), xml));
        id
    };
    let bg = asset(&tl.background, "background", None);
    // 出る順・同じ時刻なら上のトラックから (前と同じ並べ方。並べ替えは安定)
    let mut all: Vec<Clip> = tl.stills.iter().map(Clip::Still).chain(tl.audio.iter().map(Clip::Audio)).collect();
    all.sort_by(|x, y| x.start().cmp(&y.start()).then(y.lane().cmp(&x.lane())));
    let clips: Vec<String> = all
        .iter()
        .map(|c| match c {
            Clip::Audio(a) => {
                let id = asset(&a.file, &a.name, Some((a.samples, a.rate)));
                format!(
                    "          <asset-clip ref=\"{id}\" lane=\"{}\" offset=\"{}\" name=\"{}\" start=\"0s\" duration=\"{}\" audioRole=\"{}\"/>",
                    a.track as i64,
                    t(a.start),
                    esc(&a.name),
                    t(a.dur),
                    match a.track { AudioTrack::Voice => "dialogue", AudioTrack::Effect => "effects", AudioTrack::Music => "music" }
                )
            }
            Clip::Still(s) => {
                let id = asset(&s.file, &s.name, None);
                let open = format!(
                    "          <video ref=\"{id}\" lane=\"{}\" offset=\"{}\" name=\"{}\" start=\"0s\" duration=\"{}\"",
                    s.track as i64,
                    t(s.start),
                    esc(&s.name),
                    t(s.dur)
                );
                let fi = s.fade_in.min(s.dur);
                let fo = s.fade_out.min(s.dur - fi);
                // Ken Burns は拡大だけを書く (横の動きは render だけ。Resolve で読むかは確かめていない)
                let kb = s.kb.map(|k| {
                    format!(
                        "<adjust-transform><param name=\"scale\"><keyframeAnimation><keyframe time=\"0s\" value=\"{a} {a}\"/><keyframe time=\"{}\" value=\"{b} {b}\"/></keyframeAnimation></param></adjust-transform>",
                        t(s.dur),
                        a = num(k.s0),
                        b = num(k.s1)
                    )
                });
                if fi == 0 && fo == 0 {
                    return match kb {
                        Some(k) => format!("{open}>{k}</video>"),
                        None => format!("{open}/>"),
                    };
                }
                let mut keys: Vec<(i64, i64)> = Vec::new();
                if fi > 0 {
                    keys.extend([(0, 0), (fi, 1)]);
                } else {
                    keys.push((0, 1));
                }
                if fo > 0 {
                    keys.extend([(s.dur - fo, 1), (s.dur, 0)]);
                }
                let kf: String = keys.iter().map(|(f, v)| format!("<keyframe time=\"{}\" value=\"{v}\"/>", t(*f))).collect();
                format!("{open}>{}<adjust-blend amount=\"1\"><param name=\"amount\"><keyframeAnimation>{kf}</keyframeAnimation></param></adjust-blend></video>", kb.unwrap_or_default())
            }
        })
        .collect();
    let fmt_name = format!("FFVideoFormat{}p{fps}", tl.height);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE fcpxml>\n<fcpxml version=\"1.11\">\n  <resources>\n    <format id=\"r1\" name=\"{fmt_name}\" frameDuration=\"1/{fps}s\" width=\"{}\" height=\"{}\" colorSpace=\"1-1-1 (Rec. 709)\"/>\n    {}\n  </resources>\n  <library>\n    <event name=\"{}\">\n      <project name=\"{}\">\n        <sequence format=\"r1\" duration=\"{}\" tcStart=\"0s\" tcFormat=\"NDF\" audioLayout=\"stereo\" audioRate=\"48k\">\n          <spine>\n        <video ref=\"{bg}\" offset=\"0s\" name=\"background\" start=\"0s\" duration=\"{}\">\n{}\n        </video>\n          </spine>\n        </sequence>\n      </project>\n    </event>\n  </library>\n</fcpxml>\n",
        tl.width,
        tl.height,
        assets.iter().map(|a| a.2.as_str()).collect::<Vec<_>>().join("\n    "),
        esc(&tl.event),
        esc(&tl.name),
        t(tl.total),
        t(tl.total),
        clips.join("\n")
    )
}
