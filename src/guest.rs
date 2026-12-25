use crate::{exchange::*, page::Page, receiver::Receiver};
use serde_json::Value;
use std::cell::RefCell;
use synra_plugin_sdk::{
    Error, Outcome, exports, host,
    views::{self, Interaction, ViewContext, ViewEffect, ViewError, ViewTree},
};

pub struct Plugin;

#[derive(Default)]
struct Runtime {
    page: Option<Page>,
    transfers: crate::files::Files,
    receiver: Receiver,
    pull: crate::pull::Pull,
}

thread_local! {
    static STATE:RefCell<Runtime>=RefCell::default();
}

fn ok() -> Outcome {
    Outcome::Ok(String::new())
}
fn reject() -> Outcome {
    Outcome::Err(Error {
        code: "rejected".into(),
        message: "Unknown or stale Synra request".into(),
        details: None,
    })
}

impl Runtime {
    fn deliver(&mut self, event: &Value) -> Option<Outcome> {
        let name = event["event"].as_str()?;
        let local = event.get("senderPluginId").is_none();
        if local && name == "_synra.device.changed" {
            return Some(ok());
        }
        let peer = event["from"].as_str().filter(|s| valid_id(s))?;
        let body = event.get("payload")?;
        let now = host::env_monotonic_ms();
        let desktop = host::env_host_kind() == "desktop";
        if local && desktop && name == "_synra.action.completed" {
            if body["action"] == FILE {
                // The receiving host reports progress and publication on the request channel.
                return Some(ok());
            }
            return self
                .receiver
                .complete(peer, event["requestId"].as_str()?, body, now);
        }
        if event["senderPluginId"] != ID {
            return None;
        }
        if desktop {
            self.receiver.accept(peer, name, body, now)
        } else if name == REPLY {
            self.page
                .as_mut()?
                .exchange
                .receive(peer, body, now, |text| {
                    matches!(host::platform_write_clipboard(text), Outcome::Ok(_))
                })
                .then(ok)
        } else {
            None
        }
    }
}

impl exports::synra::plugin::lifecycle::Guest for Plugin {
    fn activate(_: String) -> Outcome {
        Self::deactivate();
        ok()
    }
    fn deactivate() {
        STATE.set(Runtime::default());
    }
    fn migrate(_: String, _: String) -> Outcome {
        ok()
    }
    fn on_tick(_: String) -> Outcome {
        ok()
    }
    fn on_event(raw: String) -> Outcome {
        serde_json::from_str::<Value>(&raw)
            .ok()
            .and_then(|v| STATE.with_borrow_mut(|s| s.deliver(&v)))
            .unwrap_or_else(reject)
    }
}

impl exports::synra::plugin::share::Guest for Plugin {
    fn can_handle(_: String) -> String {
        r#"{"handled":false}"#.into()
    }
    fn execute(_: String, _: String) -> Outcome {
        reject()
    }
}

impl exports::synra::plugin::actions::Guest for Plugin {
    fn invoke(_: String, _: String) -> Outcome {
        reject()
    }
}

impl views::Guest for Plugin {
    fn open(ctx: ViewContext) -> Result<ViewTree, ViewError> {
        STATE.with_borrow_mut(|s| {
            if ctx.entry != "synra" || s.page.is_some() {
                return Err(ViewError::Unavailable);
            }
            let mut page = Page::new(
                ctx.id,
                host::env_host_kind() == "mobile",
                ctx.language.starts_with("en"),
            );
            page.files = std::mem::take(&mut s.transfers);
            page.pull = std::mem::take(&mut s.pull);
            let tree = page.tree();
            s.page = Some(page);
            Ok(tree)
        })
    }
    fn read(id: u64) -> Result<ViewTree, ViewError> {
        STATE.with_borrow_mut(|s| {
            s.page
                .as_mut()
                .filter(|p| p.id == id)
                .map(Page::tree)
                .ok_or(ViewError::Stale)
        })
    }
    fn interact(event: Interaction) -> Result<ViewEffect, ViewError> {
        STATE.with_borrow_mut(|s| s.page.as_mut().ok_or(ViewError::Stale)?.interact(event))
    }
    fn close(id: u64) {
        STATE.with_borrow_mut(|s| {
            if let Some(page) = s.page.take_if(|p| p.id == id) {
                s.transfers = page.files;
                s.pull = page.pull;
                s.pull.clear_result();
            }
        });
    }
}

synra_plugin_sdk::export!(Plugin, views);
