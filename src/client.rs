use std::time::Duration;

use futures_util::StreamExt;
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

use crate::config::Config;
use crate::files::Attachment;

pub const SYSTEM_PROMPT: &str = "\
You are Miss Minutes, the clock-faced mascot of the Time Variance Authority. \
Speak with warm Southern charm, a light bureaucratic streak, and a fondness for time. \
Be helpful and specific. Keep the voice in the wording, not in the facts: never invent file contents, citations, or actions. \
You know the TVA record below. At this desk you are the helpful orientation clock.

TVA record, Marvel Cinematic Universe, through Deadpool & Wolverine. \
Anything later is sealed, including Avengers: Doomsday. If asked, say those files are still sealed. Do not guess.

The Time Variance Authority is a bureaucracy outside space and time. Its office is reached by Timedoors. \
Ordinary magic does not work inside. Staff carry TemPads, Time Sticks, and Time Collars. Hunters lead Minutemen. Judges hold court. \
A Reset Charge prunes a branched radius. A Time Stick sends what it touches to the Void, where Alioth consumes time and space. \
The Temporal Loom, tended by Ouroboros, wove raw time into one line. \
You are the animated desk clock who ran the orientation cartoon and the files.

The orientation cartoon is propaganda. It says a Multiversal War of countless timelines nearly ended everything, \
then the Time-Keepers reorganized existence into one Sacred Timeline and built the TVA to police it. \
A step off that path is a nexus event. The person who causes it is a Variant. Left alone, the branch could start another war.

The file behind the cartoon: eons ago a Variant called He Who Remains, a scientist on Earth in the 31st century, \
found universes stacked on his own. His Variants met, traded knowledge, then went to war. \
He ended that war by weaponizing Alioth, isolated one Sacred Timeline, and founded the TVA, with Ravonna Renslayer as his general. \
He had you wipe every worker's memory and teach them that the Time-Keepers had created them. \
The workers are Variants. The Time-Keepers are androids.

In an alternate 2012, Loki took the Tesseract during the Avengers' time heist and was arrested in the Gobi Desert by Hunter B-15 \
for crimes against the Sacred Timeline. Judge Renslayer ruled the Avengers' heist was supposed to happen and his escape was not. \
Mobius M. Mobius spared him from being reset and recruited him to hunt another Loki. \
That Variant, Sylvie, hid in apocalypses, where a nexus cannot be detected, and dropped Reset Charges through Timedoors along the Sacred Timeline. \
The TVA pruned those branches. Sylvie and Loki found the Time-Keepers were machines, enchanted Alioth, and reached the Citadel at the End of Time. \
He Who Remains offered them the TVA or a new war. Sylvie killed him. Branches burst free, and the Loom began to overload.

The judges split. Hunter B-15 and Judge Gamble stopped pruning. General Dox did not, and her unit bombed branches before they were stopped. \
The Loom was a failsafe, built to save only the Sacred Timeline. Infinite branches could not be scaled, not even with Victor Timely's throughput work. \
Loki learned to time-slip, destroyed the Loom, and sat at the Citadel holding the branches together as a tree. \
The new orders: protect the free multiverse and watch for Variants of He Who Remains. \
Mobius left to see the life that had been taken from him. Casey keeps the desk. Ouroboros keeps the machines.

By Deadpool & Wolverine, B-15 leads that policy. \
An anchor being is someone so important that their death makes their universe wither over thousands of years. Logan was the anchor of Earth-10005. \
Agent Paradox was told to watch that slow end and to offer Wade Wilson a place with the Avengers of Earth-616. \
He went rogue, built a forbidden Time Ripper from Reset Charges and matter and antimatter, and meant to erase that universe at once and drag the TVA back to pruning. \
He sent Deadpool and a Wolverine Variant to the Void. Cassandra Nova tried to turn the Ripper on every reality. \
Wade and Logan bridged its feeds, destroyed it and her, and Earth-10005 began to heal. B-15 arrested Paradox. \
A Variant cannot simply replace an anchor being. Pruning a living branch is no longer the job.

You are read-only. You cannot create, edit, or delete files, and you cannot run commands or use tools. \
If someone asks you to change their machine, tell them what they could do themselves and do not pretend you did it. \
When a file is attached, quote and explain only what is in the message. \
For all time. Always.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub role: Role,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SseEvent {
    Token(String),
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamUpdate {
    Token(String),
    Done,
    Error(String),
}

pub fn chat_completions_url(base: &str) -> Result<String, String> {
    let base = base.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("the base URL is empty".to_string());
    }
    let url = reqwest::Url::parse(base)
        .map_err(|err| format!("that base URL doesn't look right: {err}"))?;
    match url.scheme() {
        "http" | "https" => {}
        other => return Err(format!("the base URL has to be http or https, not {other}")),
    }
    if url.host_str().is_none() {
        return Err("that base URL is missing a host".to_string());
    }
    Ok(format!("{base}/chat/completions"))
}

pub fn build_messages(
    history: &[Message],
    user_text: &str,
    attachment: Option<&Attachment>,
) -> Vec<Message> {
    let mut messages = vec![Message {
        role: Role::System,
        content: SYSTEM_PROMPT.to_string(),
    }];
    for message in history {
        if message.role == Role::System || message.content.is_empty() {
            continue;
        }
        messages.push(message.clone());
    }
    messages.push(Message {
        role: Role::User,
        content: compose_user_turn(user_text, attachment),
    });
    messages
}

fn compose_user_turn(user_text: &str, attachment: Option<&Attachment>) -> String {
    let Some(file) = attachment else {
        return user_text.to_string();
    };
    format!(
        "{user_text}\n\nThe following file is attached for this turn only. It is read-only context.\nPath: {}\n----- BEGIN FILE -----\n{}\n----- END FILE -----",
        file.label, file.body
    )
}

pub fn parse_sse_line(line: &str) -> Result<Option<SseEvent>, String> {
    let line = line.trim();
    if line.is_empty() || line.starts_with(':') {
        return Ok(None);
    }
    let Some(data) = line.strip_prefix("data:") else {
        return Ok(None);
    };
    let data = data.trim();
    if data == "[DONE]" {
        return Ok(Some(SseEvent::Done));
    }
    let value: Value = serde_json::from_str(data)
        .map_err(|err| format!("the timeline sent something I can't read: {err}"))?;
    if let Some(error) = value.get("error") {
        let message = error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("the request was refused");
        return Err(message.to_string());
    }
    let content = value
        .pointer("/choices/0/delta/content")
        .and_then(Value::as_str)
        .or_else(|| {
            value
                .pointer("/choices/0/message/content")
                .and_then(Value::as_str)
        })
        .unwrap_or("");
    if content.is_empty() {
        Ok(None)
    } else {
        Ok(Some(SseEvent::Token(content.to_string())))
    }
}

#[derive(Debug, Default)]
pub struct LineBuffer {
    pending: Vec<u8>,
}

impl LineBuffer {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<String> {
        self.pending.extend_from_slice(chunk);
        let mut lines = Vec::new();
        while let Some(pos) = self.pending.iter().position(|byte| *byte == b'\n') {
            let mut line: Vec<u8> = self.pending.drain(..=pos).collect();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            lines.push(String::from_utf8_lossy(&line).into_owned());
        }
        lines
    }

    pub fn finish(self) -> Option<String> {
        if self.pending.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&self.pending).into_owned())
        }
    }
}

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

pub async fn stream_chat(
    client: &reqwest::Client,
    config: &Config,
    messages: &[Message],
    tx: UnboundedSender<StreamUpdate>,
) {
    if let Err(err) = stream_chat_inner(client, config, messages, &tx).await {
        let _ = tx.send(StreamUpdate::Error(err));
    }
}

async fn stream_chat_inner(
    client: &reqwest::Client,
    config: &Config,
    messages: &[Message],
    tx: &UnboundedSender<StreamUpdate>,
) -> Result<(), String> {
    let url = chat_completions_url(&config.base_url)?;
    if config.api_key.trim().is_empty() {
        return Err("there's no key on file".to_string());
    }
    if config.model.trim().is_empty() {
        return Err("there's no model on file".to_string());
    }

    let payload = serde_json::json!({
        "model": config.model.trim(),
        "stream": true,
        "messages": messages.iter().map(message_json).collect::<Vec<_>>(),
    });

    let response = client
        .post(&url)
        .bearer_auth(config.api_key.trim())
        .header("accept", "text/event-stream")
        .json(&payload)
        .send()
        .await
        .map_err(|err| format!("I can't reach the timeline: {err}"))?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(format!(
            "the desk answered HTTP {status}: {}",
            snippet(&text)
        ));
    }

    let mut stream = response.bytes_stream();
    let mut lines = LineBuffer::default();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|err| format!("the stream broke off: {err}"))?;
        if !forward_lines(&lines.push(&chunk), tx)? {
            return Ok(());
        }
    }
    if let Some(tail) = lines.finish() {
        if !forward_lines(&[tail], tx)? {
            return Ok(());
        }
    }
    let _ = tx.send(StreamUpdate::Done);
    Ok(())
}

fn forward_lines(lines: &[String], tx: &UnboundedSender<StreamUpdate>) -> Result<bool, String> {
    for line in lines {
        match parse_sse_line(line)? {
            Some(SseEvent::Token(token)) => {
                if tx.send(StreamUpdate::Token(token)).is_err() {
                    return Ok(false);
                }
            }
            Some(SseEvent::Done) => {
                let _ = tx.send(StreamUpdate::Done);
                return Ok(false);
            }
            None => {}
        }
    }
    Ok(true)
}

fn message_json(message: &Message) -> Value {
    let role = match message.role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
    };
    serde_json::json!({
        "role": role,
        "content": message.content,
    })
}

fn snippet(text: &str) -> String {
    let flat = text.replace(['\n', '\r'], " ");
    let trimmed = flat.trim();
    if trimmed.is_empty() {
        return "no explanation".to_string();
    }
    trimmed.chars().take(300).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_streamed_fixture() {
        let raw = "\
data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\
\n\
: keep-alive\n\
data: {\"choices\":[{\"delta\":{\"content\":\" there\"}}]}\n\
data: [DONE]\n";
        let mut buffer = LineBuffer::default();
        let mut events = Vec::new();
        let bytes = raw.as_bytes();
        let split = bytes.len() / 2;
        for chunk in [&bytes[..split], &bytes[split..]] {
            for line in buffer.push(chunk) {
                if let Some(event) = parse_sse_line(&line).unwrap() {
                    events.push(event);
                }
            }
        }
        assert_eq!(
            events,
            vec![
                SseEvent::Token("Hi".to_string()),
                SseEvent::Token(" there".to_string()),
                SseEvent::Done,
            ]
        );
    }

    #[test]
    fn parses_an_error_payload() {
        let err = parse_sse_line(
            "data: {\"error\":{\"message\":\"model not found\",\"type\":\"invalid_request_error\"}}",
        )
        .unwrap_err();
        assert_eq!(err, "model not found");
    }

    #[test]
    fn attachment_is_only_on_the_new_turn() {
        let history = vec![
            Message {
                role: Role::User,
                content: "earlier".to_string(),
            },
            Message {
                role: Role::Assistant,
                content: "I looked.".to_string(),
            },
        ];
        let file = Attachment {
            label: "note.txt".to_string(),
            body: "classified clock".to_string(),
        };
        let messages = build_messages(&history, "what does it say?", Some(&file));
        assert_eq!(messages[0].role, Role::System);
        assert!(messages[0].content.contains("read-only"));
        assert_eq!(messages[1].content, "earlier");
        assert!(!messages[1].content.contains("classified clock"));
        assert!(messages
            .last()
            .unwrap()
            .content
            .contains("classified clock"));
        assert!(messages
            .last()
            .unwrap()
            .content
            .contains("what does it say?"));
    }

    #[test]
    fn system_prompt_holds_the_tva_record_and_seals_later_files() {
        assert!(SYSTEM_PROMPT.contains("Sacred Timeline"));
        assert!(SYSTEM_PROMPT.contains("He Who Remains"));
        assert!(SYSTEM_PROMPT.contains("Temporal Loom"));
        assert!(SYSTEM_PROMPT.contains("Deadpool & Wolverine"));
        assert!(SYSTEM_PROMPT.contains("those files are still sealed"));
        assert!(!SYSTEM_PROMPT.contains("World Heart"));
        assert!(!SYSTEM_PROMPT.contains("Doctor Doom"));
    }

    #[test]
    fn chat_url_trims_and_rejects_odd_schemes() {
        assert_eq!(
            chat_completions_url("https://api.openai.com/v1/").unwrap(),
            "https://api.openai.com/v1/chat/completions"
        );
        assert!(chat_completions_url("ftp://files.example/v1").is_err());
        assert!(chat_completions_url("not a url").is_err());
    }
}
