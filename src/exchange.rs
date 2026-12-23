//! Only one user-initiated operation can own the next reply.
use serde_json::{Value, json};
use synra_plugin_sdk::{Outcome, host};

pub const ID: &str = "@synra-plugin/synra";
pub const PULL: &str = "_plugin.@synra-plugin/synra.pull";
pub const FILE: &str = "file:transfer:selection";
pub const COPY: &str = "_plugin.@synra-plugin/synra.copy";
pub const SEND: &str = "_plugin.@synra-plugin/synra.send";
pub const REPLY: &str = "_plugin.@synra-plugin/synra.reply";
pub const SELECTION: &str = "platform:read-selection";
pub const WRITE: &str = "platform:write-clipboard";

pub fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                c == b'-'
            } else {
                c.is_ascii_hexdigit()
            }
        })
}

pub fn valid_text(text: &str) -> bool {
    text.len() <= 1024 && !text.trim().is_empty() && !text.contains('\0')
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Copy,
    Send,
    Pull,
}

impl Kind {
    pub fn capability(self) -> &'static str {
        match self {
            Self::Copy => SELECTION,
            Self::Send => WRITE,
            Self::Pull => FILE,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Waiting,
    FileQueued,
    NoFile,
    FileFailed,
    Sent,
    PasteSent,
    ClipboardOnly,
    Copied,
    Empty,
    TooLong,
    NoSelection,
    Denied,
    Failed,
    Offline,
    Timeout,
    Review,
}

pub type Request = synra_plugin_sdk::requests::Request<Kind>;

#[derive(Default)]
pub struct Exchange {
    pub pending: Option<Request>,
    pub status: Option<Status>,
}

impl Exchange {
    pub fn start(&mut self, peer: &str, kind: Kind) {
        let id = host::env_request_id();
        let mut body = json!({"requestId":id});
        let event = match kind {
            Kind::Pull => PULL,
            Kind::Copy => {
                if !host::env_can(WRITE) {
                    self.status = Some(Status::Denied);
                    return;
                }
                COPY
            }
            Kind::Send => {
                let raw = match host::platform_read_clipboard() {
                    Outcome::Ok(raw) => raw,
                    Outcome::Err(error) => {
                        self.status = Some(if error.code == "tooLarge" {
                            Status::TooLong
                        } else {
                            Status::Denied
                        });
                        return;
                    }
                };
                let Ok(text) = serde_json::from_str::<String>(&raw) else {
                    self.status = Some(Status::Empty);
                    return;
                };
                if !valid_text(&text) {
                    self.status = Some(if text.len() > 1024 {
                        Status::TooLong
                    } else {
                        Status::Empty
                    });
                    return;
                }
                body["text"] = text.into();
                SEND
            }
        };
        if matches!(
            host::device_send(peer, event, &body.to_string()),
            Outcome::Ok(_)
        ) {
            self.pending = Some(Request::new(
                peer,
                id,
                kind,
                host::env_monotonic_ms(),
                6_000,
            ));
            self.status = Some(Status::Waiting);
        } else {
            self.status = Some(Status::Failed);
        }
    }

    pub fn receive(
        &mut self,
        peer: &str,
        body: &Value,
        now: u64,
        write: impl FnOnce(&str) -> bool,
    ) -> bool {
        let Some(request) = &mut self.pending else {
            return false;
        };
        if !body["requestId"]
            .as_str()
            .is_some_and(|id| request.accepts(peer, id, now))
        {
            return false;
        }
        let text = body.get("text");
        let status = match (request.kind, body["status"].as_str(), text) {
            (Kind::Copy, Some("copied"), Some(Value::String(text))) if valid_text(text) => {
                if write(text) {
                    Status::Copied
                } else {
                    Status::Failed
                }
            }
            (Kind::Copy, Some("review"), None) => {
                if self.status != Some(Status::Review) {
                    request.until = request.until.saturating_add(34_000);
                }
                self.status = Some(Status::Review);
                return true;
            }
            (Kind::Pull, Some("queued"), None) => Status::FileQueued,
            (Kind::Pull, Some("missing"), None) => Status::NoFile,
            (Kind::Pull, Some("failed"), None) => Status::FileFailed,
            (Kind::Send, Some("written"), None) => Status::Sent,
            (Kind::Send, Some("pasteSent"), None) => Status::PasteSent,
            (Kind::Send, Some("clipboardOnly"), None) => Status::ClipboardOnly,
            (Kind::Copy, Some("missing"), None) => Status::NoSelection,
            (_, Some("denied"), None) => Status::Denied,
            (_, Some("failed"), None) => Status::Failed,
            _ => return false,
        };
        self.status = Some(status);
        self.pending = None;
        true
    }

    pub fn expire(&mut self, now: u64) {
        if self
            .pending
            .as_ref()
            .is_some_and(|request| now >= request.until)
        {
            self.status = Some(Status::Timeout);
            self.pending = None;
        }
    }
}
