use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub online: bool,
    pub players_online: u32,
    pub players_max: u32,
    pub latency_ms: u64,
    pub version: Option<String>,
    pub motd: Option<String>,
}

fn write_varint(buf: &mut Vec<u8>, mut val: i32) {
    loop {
        let mut temp = (val & 0x7F) as u8;
        val = ((val as u32) >> 7) as i32;
        if val != 0 {
            temp |= 0x80;
        }
        buf.push(temp);
        if val == 0 {
            break;
        }
    }
}

async fn read_varint<R: AsyncReadExt + Unpin>(reader: &mut R) -> Result<i32, String> {
    let mut num_read = 0;
    let mut result: i32 = 0;
    loop {
        let byte = reader
            .read_u8()
            .await
            .map_err(|e| format!("VarInt okuma hatası: {e}"))?;
        let value = (byte & 0x7F) as i32;
        result |= value << (7 * num_read);
        num_read += 1;
        if num_read > 5 {
            return Err("VarInt çok uzun".to_string());
        }
        if (byte & 0x80) == 0 {
            break;
        }
    }
    Ok(result)
}

fn parse_host_port(address: &str) -> (String, u16) {
    let trimmed = address.trim();
    if let Some((h, p)) = trimmed.rsplit_once(':') {
        if let Ok(port) = p.parse::<u16>() {
            return (h.to_string(), port);
        }
    }
    (trimmed.to_string(), 25565)
}

fn extract_motd(desc: &Value) -> String {
    match desc {
        Value::String(s) => s.clone(),
        Value::Object(map) => {
            let mut out = String::new();
            if let Some(Value::String(t)) = map.get("text") {
                out.push_str(t);
            }
            if let Some(Value::Array(extra)) = map.get("extra") {
                for part in extra {
                    out.push_str(&extract_motd(part));
                }
            }
            out
        }
        _ => String::new(),
    }
}

/// Performs a native Minecraft Server List Ping (SLP) over TCP with a 3-second timeout.
pub async fn ping_server(address: &str) -> ServerStatus {
    let offline = ServerStatus {
        online: false,
        players_online: 0,
        players_max: 0,
        latency_ms: 0,
        version: None,
        motd: None,
    };

    if address.trim().is_empty() {
        return offline;
    }

    let (host, port) = parse_host_port(address);
    let fut = async move {
        let started = Instant::now();
        let mut stream = TcpStream::connect((host.as_str(), port))
            .await
            .map_err(|e| e.to_string())?;
        let latency_ms = started.elapsed().as_millis() as u64;

        // Handshake packet (ID 0x00)
        let mut handshake = Vec::new();
        write_varint(&mut handshake, 0x00);
        write_varint(&mut handshake, -1); // Protocol -1 asks for status regardless of version
        write_varint(&mut handshake, host.len() as i32);
        handshake.extend_from_slice(host.as_bytes());
        handshake.extend_from_slice(&port.to_be_bytes());
        write_varint(&mut handshake, 1); // Next state: status

        let mut packet = Vec::new();
        write_varint(&mut packet, handshake.len() as i32);
        packet.extend_from_slice(&handshake);
        // Status request packet (length 1, packet ID 0x00)
        packet.extend_from_slice(&[0x01, 0x00]);

        stream.write_all(&packet).await.map_err(|e| e.to_string())?;

        let _packet_len = read_varint(&mut stream).await?;
        let packet_id = read_varint(&mut stream).await?;
        if packet_id != 0x00 {
            return Err("Beklenmeyen ping paketi".to_string());
        }
        let json_len = read_varint(&mut stream).await?;
        if json_len <= 0 || json_len > 256 * 1024 {
            return Err("Geçersiz ping yanıt uzunluğu".to_string());
        }

        let mut json_buf = vec![0u8; json_len as usize];
        stream
            .read_exact(&mut json_buf)
            .await
            .map_err(|e| e.to_string())?;

        let parsed: Value = serde_json::from_slice(&json_buf).map_err(|e| e.to_string())?;
        let players_online = parsed["players"]["online"].as_u64().unwrap_or(0) as u32;
        let players_max = parsed["players"]["max"].as_u64().unwrap_or(0) as u32;
        let version = parsed["version"]["name"].as_str().map(str::to_string);
        let motd = parsed.get("description").map(extract_motd);

        Ok::<ServerStatus, String>(ServerStatus {
            online: true,
            players_online,
            players_max,
            latency_ms,
            version,
            motd,
        })
    };

    match tokio::time::timeout(Duration::from_secs(3), fut).await {
        Ok(Ok(status)) => status,
        _ => offline,
    }
}
