//! Читання відеофайлів: тривалість, розмір кадру, звук (FFprobe) і кадр для превʼю (FFmpeg).

use crate::tools;
use serde::Serialize;
use serde_json::Value;
use std::path::Path;
use std::process::Stdio;

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VideoInfo {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    /// Співвідношення сторін, яке бачить глядач (наприклад 1,78 для 16:9).
    pub aspect: f64,
    pub has_audio: bool,
    pub audio_channels: u32,
    /// Кадр для превʼю як `data:image/jpeg;base64,…`.
    pub thumb: Option<String>,
}

fn ratio(s: Option<&str>) -> Option<f64> {
    let (a, b) = s?.split_once(['/', ':'])?;
    let (a, b): (f64, f64) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a > 0.0 && b > 0.0).then_some(a / b)
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Розбирає JSON від `ffprobe -show_format -show_streams`.
pub fn parse_probe(path: &str, json: &str) -> Result<VideoInfo, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("ffprobe повернув незрозумілу відповідь: {e}"))?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    let video = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_i64().unwrap_or(0) == 0)
        .ok_or("У файлі немає відео")?;
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");

    let duration = num(&v["format"]["duration"])
        .or_else(|| num(&video["duration"]))
        .filter(|d| d.is_finite() && *d > 0.0)
        .ok_or("Не вдалося дізнатися тривалість відео")?;

    let mut width = video["width"].as_u64().unwrap_or(0) as u32;
    let mut height = video["height"].as_u64().unwrap_or(0) as u32;
    if width == 0 || height == 0 {
        return Err("Не вдалося дізнатися розмір кадру".into());
    }
    let sar = ratio(video["sample_aspect_ratio"].as_str()).unwrap_or(1.0);
    let mut aspect = f64::from(width) * sar / f64::from(height);

    // Відео з телефона, зняте вертикально: FFmpeg сам повертає кадр.
    let rotation = video["side_data_list"]
        .as_array()
        .and_then(|l| l.iter().find_map(|d| num(&d["rotation"])))
        .or_else(|| num(&video["tags"]["rotate"]))
        .unwrap_or(0.0);
    if (rotation.abs() as i64) % 180 == 90 {
        std::mem::swap(&mut width, &mut height);
        aspect = 1.0 / aspect;
    }

    let fps = ratio(video["avg_frame_rate"].as_str())
        .or_else(|| ratio(video["r_frame_rate"].as_str()))
        .unwrap_or(0.0);
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.to_string());
    Ok(VideoInfo {
        path: path.to_string(),
        name,
        size_bytes: num(&v["format"]["size"]).unwrap_or(0.0) as u64,
        duration,
        width,
        height,
        fps: (fps * 100.0).round() / 100.0,
        aspect: (aspect * 100.0).round() / 100.0,
        has_audio: audio.is_some(),
        audio_channels: audio.and_then(|a| a["channels"].as_u64()).unwrap_or(0) as u32,
        thumb: None,
    })
}

pub fn probe(dir: Option<&Path>, path: &str) -> Result<VideoInfo, String> {
    let ffprobe = tools::resolve(dir, "ffprobe").ok_or("FFprobe не знайдено")?;
    let out = tools::command(&ffprobe)
        .args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("FFprobe не запускається: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err.lines().next().unwrap_or("").trim();
        return Err(if first.is_empty() { "Це не відеофайл або він пошкоджений".into() } else { format!("Не вдалося прочитати файл: {first}") });
    }
    let mut info = parse_probe(path, &String::from_utf8_lossy(&out.stdout))?;
    info.thumb = thumbnail(dir, path, info.duration);
    Ok(info)
}

fn thumbnail(dir: Option<&Path>, path: &str, duration: f64) -> Option<String> {
    let ffmpeg = tools::resolve(dir, "ffmpeg")?;
    let at = (duration * 0.1).min(30.0);
    let out = tools::command(&ffmpeg)
        .args(["-hide_banner", "-v", "error", "-nostdin", "-ss", &format!("{at:.2}"), "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-vf", "scale=168:-2", "-f", "image2pipe", "-c:v", "mjpeg", "-q:v", "5", "pipe:1"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    (out.status.success() && !out.stdout.is_empty()).then(|| format!("data:image/jpeg;base64,{}", base64(&out.stdout)))
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        s.push(T[(n >> 18) as usize & 63] as char);
        s.push(T[(n >> 12) as usize & 63] as char);
        s.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        s.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn parses_phone_video() {
        let j = r#"{"streams":[
          {"codec_type":"video","width":1920,"height":1080,"sample_aspect_ratio":"1:1","avg_frame_rate":"30000/1001",
           "disposition":{"attached_pic":0},"side_data_list":[{"rotation":-90}]},
          {"codec_type":"audio","channels":2}],
          "format":{"duration":"62.5","size":"1000"}}"#;
        let i = parse_probe("C:/v/clip.mp4", j).unwrap();
        assert_eq!((i.width, i.height), (1080, 1920));
        assert_eq!(i.aspect, 0.56);
        assert_eq!(i.fps, 29.97);
        assert!(i.has_audio);
        assert_eq!(i.name, "clip.mp4");
        assert_eq!(i.duration, 62.5);
    }

    #[test]
    fn rejects_audio_only() {
        let j = r#"{"streams":[{"codec_type":"audio"}],"format":{"duration":"10"}}"#;
        assert!(parse_probe("a.mp3", j).is_err());
    }
}
