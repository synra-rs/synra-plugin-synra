//! A desktop ticket is issued by the host, never by the requesting phone.
use crate::exchange::*;
use serde_json::{Value, json};
use std::collections::VecDeque;
use synra_plugin_sdk::{Outcome, host};

struct Ticket {
    request: Request,
    local: String,
}

#[derive(Default)]
pub struct Receiver {
    queue: VecDeque<Ticket>,
    seen: VecDeque<(String, String)>,
}

fn reply(peer: &str, id: &str, status: &str, text: Option<&str>) -> Outcome {
    let mut body = json!({"requestId":id,"status":status});
    if let Some(text) = text {
        body["text"] = text.into();
    }
    host::device_send(peer, REPLY, &body.to_string())
}

impl Receiver {
    pub fn accept(&mut self, peer: &str, name: &str, body: &Value, now: u64) -> Option<Outcome> {
        let id = body["requestId"].as_str().filter(|s| valid_id(s))?;
        let kind = match name {
            PULL if body.as_object()?.len() == 1 => Kind::Pull,
            COPY if body.as_object()?.len() == 1 => Kind::Copy,
            SEND if body.as_object()?.len() == 2 && valid_text(body["text"].as_str()?) => {
                Kind::Send
            }
            _ => return None,
        };
        self.queue.retain(|t| t.request.until > now);
        if self.seen.iter().any(|(p, i)| p == peer && i == id) {
            return None;
        }
        if self.queue.len() >= 16 {
            return Some(reply(peer, id, "failed", None));
        }
        if self.seen.len() >= 64 {
            self.seen.pop_front();
        }
        self.seen.push_back((peer.into(), id.into()));
        if !host::env_can(kind.capability())
            || (kind == Kind::Pull && !host::env_can("file:transfer:send"))
        {
            return Some(reply(peer, id, "denied", None));
        }
        let result = match kind {
            Kind::Pull => host::transfer_send("foreground"),
            Kind::Copy => host::platform_read_selection(),
            Kind::Send => host::platform_write_clipboard(body["text"].as_str()?),
        };
        let local = match result {
            Outcome::Ok(id) if kind == Kind::Pull && valid_id(&id) => Some(id),
            Outcome::Ok(json) => serde_json::from_str::<Value>(&json).ok().and_then(|v| {
                v["approval"]
                    .as_str()
                    .filter(|s| valid_id(s))
                    .map(str::to_owned)
            }),
            _ => None,
        };
        let Some(local) = local else {
            return Some(reply(
                peer,
                id,
                if kind != Kind::Send {
                    "missing"
                } else {
                    "failed"
                },
                None,
            ));
        };
        self.queue.push_back(Ticket {
            request: Request {
                peer: peer.into(),
                id: id.into(),
                kind,
                until: now + 40_000,
            },
            local,
        });
        if kind == Kind::Copy && !host::env_can("platform:share-selection") {
            return Some(reply(peer, id, "review", None));
        }
        Some(Outcome::Ok(String::new()))
    }

    pub fn complete(
        &mut self,
        peer: &str,
        ticket: &str,
        body: &Value,
        now: u64,
    ) -> Option<Outcome> {
        let index = self.queue.iter().position(|t| {
            t.local == ticket
                && t.request.peer == peer
                && t.request.until > now
                && body["action"] == t.request.kind.capability()
        })?;
        let req = self.queue.remove(index)?.request;
        let (status, text) = match (req.kind, body["status"].as_str()?) {
            (Kind::Copy, "completed") => (
                "copied",
                Some(body["text"].as_str().filter(|s| valid_text(s))?),
            ),
            (Kind::Pull, "completed") => ("queued", None),
            (Kind::Pull, "failed") => ("missing", None),
            (Kind::Send, "completed") => ("written", None),
            (_, "declined") => ("denied", None),
            (Kind::Copy, "failed") => ("missing", None),
            _ => ("failed", None),
        };
        Some(reply(peer, &req.id, status, text))
    }
}
