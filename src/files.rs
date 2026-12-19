//! Only a host-issued selection can be sent. Retain the transfer ID, never a path.
use serde_json::Value;
use synra_plugin_sdk::{
    Outcome, host,
    views::{ViewError, ViewNode as Node},
};

#[derive(Default)]
pub struct Files {
    job: Option<(String, String)>,
    failed: bool,
}

impl Files {
    pub fn send(&mut self, handle: &str, peer: &str) -> Result<(), ViewError> {
        if self.job.is_some() {
            return Err(ViewError::Stale);
        }
        self.failed = false;
        match host::transfer_send(handle) {
            Outcome::Ok(id) => self.job = Some((peer.into(), id)),
            Outcome::Err(_) => self.failed = true,
        }
        Ok(())
    }

    pub fn cancel(&self, peer: &str) -> Result<(), ViewError> {
        let (_, id) = self
            .job
            .as_ref()
            .filter(|(p, _)| p == peer)
            .ok_or(ViewError::Stale)?;
        match host::transfer_cancel(id) {
            Outcome::Ok(_) => Ok(()),
            Outcome::Err(_) => Err(ViewError::Stale),
        }
    }

    pub fn controls(&mut self, nodes: &mut Vec<Node>, peer: &str, en: bool, busy: bool) {
        let t = |zh, english| if en { english } else { zh };
        if let Some((target, id)) = &self.job {
            let state = match host::transfer_status(id) {
                Outcome::Ok(raw) => serde_json::from_str::<Value>(&raw).ok(),
                Outcome::Err(_) => None,
            };
            let state = state.as_ref().and_then(|s| s["state"].as_str());
            let active = matches!(state, Some("queued" | "transferring" | "cancelling"));
            if target == peer {
                let message = match state {
                    Some("completed") => t("文件已送达", "File delivered"),
                    Some("cancelled") => t("文件发送已取消", "Transfer cancelled"),
                    Some("failed") => t("文件发送失败", "Transfer failed"),
                    Some("cancelling") => t("正在取消…", "Cancelling…"),
                    Some("queued" | "transferring") => {
                        t("发送中，请在电脑接收", "Accept on your computer")
                    }
                    _ => t("未确认送达，请检查收件箱", "Check the recipient’s inbox"),
                };
                nodes.push(Node::status(24, message));
                if active && state != Some("cancelling") {
                    nodes.push(Node::button(
                        25,
                        t("取消发送", "Cancel transfer"),
                        "cancelFile",
                        !busy,
                    ));
                }
            } else if active {
                nodes.push(Node::status(
                    24,
                    t(
                        "另一台电脑正在接收文件",
                        "Another computer is receiving a file",
                    ),
                ));
            }
            if active {
                return;
            }
            self.job = None;
        }
        if self.failed {
            nodes.push(Node::status(
                26,
                t(
                    "文件未发送，请检查连接和权限",
                    "Check the connection and permissions",
                ),
            ));
        }
        if !busy {
            nodes.push(Node::select_file(23, peer, "pickFile"));
        }
    }
}
