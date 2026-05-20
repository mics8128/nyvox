use std::fs;
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{json, Value};
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{connect, Message, WebSocket};

fn main() {
    let config_dir = std::env::var_os("NYVOX_DEV_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(default_config_dir);
    let settings_path = config_dir.join("settings.json");
    let key_path = config_dir.join("dev-api-key");
    let settings = fs::read_to_string(&settings_path).expect("read settings.json");
    let key = fs::read_to_string(&key_path).expect("read dev-api-key");
    let settings: Value = serde_json::from_str(&settings).expect("parse settings.json");
    let endpoint = settings
        .get("endpoint_base_url")
        .and_then(Value::as_str)
        .unwrap_or("https://api.openai.com/v1");
    let saved_model = settings
        .get("model")
        .and_then(Value::as_str)
        .unwrap_or("gpt-4o-mini-transcribe");
    let model = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "gpt-realtime-whisper".to_owned());
    let url = realtime_url(endpoint);

    eprintln!("endpoint_host={}", host_only(endpoint));
    eprintln!("saved_model={saved_model}");
    eprintln!("probe_realtime_model={model}");
    eprintln!("realtime_host={}", host_only(&url));

    let mut request = url.into_client_request().expect("realtime request");
    let headers = request.headers_mut();
    headers.insert(
        "authorization",
        format!("Bearer {}", key.trim())
            .parse()
            .expect("auth header"),
    );
    let (mut socket, _) = connect(request).expect("connect realtime websocket");
    set_deadline(&mut socket, Duration::from_secs(8));

    let mut transcription = json!({
        "model": model,
        "language": "zh",
    });
    if transcription.get("model").and_then(Value::as_str) == Some("gpt-realtime-whisper") {
        transcription["delay"] = Value::String("minimal".to_owned());
    }
    let update = json!({
        "type": "session.update",
        "session": {
            "type": "transcription",
            "audio": {
                "input": {
                    "format": {
                        "type": "audio/pcm",
                        "rate": 24000
                    },
                    "transcription": transcription,
                    "turn_detection": null
                }
            }
        }
    });
    socket
        .send(Message::Text(update.to_string()))
        .expect("send session.update");

    if !drain_events(&mut socket, "after_update", 4) {
        return;
    }

    for chunk in pcm_probe_chunks() {
        socket
            .send(Message::Text(
                json!({
                    "type": "input_audio_buffer.append",
                    "audio": base64::engine::general_purpose::STANDARD.encode(chunk)
                })
                .to_string(),
            ))
            .expect("send append");
    }
    socket
        .send(Message::Text(
            json!({ "type": "input_audio_buffer.commit" }).to_string(),
        ))
        .expect("send commit");
    let _ = drain_events(&mut socket, "after_commit", 12);
}

fn default_config_dir() -> PathBuf {
    dirs_home().join("Library/Application Support/dev.nyvox.app")
}

fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/Users/mics"))
}

fn realtime_url(endpoint: &str) -> String {
    let mut base = endpoint.trim().trim_end_matches('/').to_owned();
    if base.ends_with("/audio/transcriptions") {
        base.truncate(base.len() - "/audio/transcriptions".len());
    }
    if !base.ends_with("/v1") {
        base.push_str("/v1");
    }
    if let Some(rest) = base.strip_prefix("https://") {
        format!("wss://{rest}/realtime?intent=transcription")
    } else if let Some(rest) = base.strip_prefix("http://") {
        format!("ws://{rest}/realtime?intent=transcription")
    } else {
        format!("wss://{base}/realtime?intent=transcription")
    }
}

fn host_only(endpoint: &str) -> String {
    endpoint
        .trim()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("wss://")
        .trim_start_matches("ws://")
        .split('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn set_deadline(socket: &mut WebSocket<MaybeTlsStream<TcpStream>>, timeout: Duration) {
    match socket.get_mut() {
        MaybeTlsStream::Plain(stream) => {
            let _ = stream.set_read_timeout(Some(timeout));
            let _ = stream.set_write_timeout(Some(timeout));
        }
        MaybeTlsStream::Rustls(stream) => {
            let _ = stream.sock.set_read_timeout(Some(timeout));
            let _ = stream.sock.set_write_timeout(Some(timeout));
        }
        _ => {}
    }
}

fn drain_events(
    socket: &mut WebSocket<MaybeTlsStream<TcpStream>>,
    label: &str,
    max: usize,
) -> bool {
    for index in 0..max {
        match socket.read() {
            Ok(Message::Text(text)) => print_event(label, index, &text),
            Ok(Message::Close(close)) => {
                eprintln!("{label}[{index}] close={close:?}");
                return false;
            }
            Ok(_) => {}
            Err(error) => {
                eprintln!("{label}[{index}] read_error={error}");
                return true;
            }
        }
    }
    true
}

fn print_event(label: &str, index: usize, text: &str) {
    match serde_json::from_str::<Value>(text) {
        Ok(value) => {
            let event_type = value.get("type").and_then(Value::as_str).unwrap_or("-");
            let item_id = value.get("item_id").and_then(Value::as_str).unwrap_or("-");
            let error = value.get("error").cloned().unwrap_or(Value::Null);
            eprintln!("{label}[{index}] type={event_type} item_id={item_id} error={error}");
        }
        Err(_) => eprintln!("{label}[{index}] non_json_text_len={}", text.len()),
    }
}

fn pcm_probe_chunks() -> Vec<Vec<u8>> {
    let sample_rate = 24_000_f32;
    let frequency = 440_f32;
    let samples = 24_000;
    let chunk_samples = 2_400;
    let mut chunks = Vec::new();
    for start in (0..samples).step_by(chunk_samples) {
        let mut bytes = Vec::with_capacity(chunk_samples * 2);
        for index in start..(start + chunk_samples).min(samples) {
            let t = index as f32 / sample_rate;
            let sample = (t * frequency * std::f32::consts::TAU).sin();
            let sample = (sample * 8000.0) as i16;
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        chunks.push(bytes);
    }
    chunks
}
