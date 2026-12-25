//! Only a host-issued selection can be sent. Retain the transfer ID, never a path.
use serde_json::Value;
use synra_plugin_sdk::{
    Outcome,
    transfers::{self, TransferId},
    views::{ViewError, ViewNode as Node},
};

#[derive(Default)]
pub struct Files {
    job: Option<(String, TransferId)>,
    result: Option<(String, &'static str)>,
}

impl Files {
    pub fn send(&mut self, handle: &str, peer: &str) -> Result<(), ViewError> {
        if self.job.is_some() {
            return Err(ViewError::Stale);
        }
        self.result = None;
        match transfers::send(handle) {
            Ok(id) => self.job = Some((peer.into(), id)),
            Err(_) => self.result = Some((peer.into(), "notSent")),
        }
        Ok(())
    }

    pub fn cancel(&self, peer: &str) -> Result<(), ViewError> {
        let (_, id) = self
            .job
            .as_ref()
            .filter(|(p, _)| p == peer)
            .ok_or(ViewError::Stale)?;
        match id.cancel() {
            Outcome::Ok(_) => Ok(()),
            Outcome::Err(_) => Err(ViewError::Stale),
        }
    }

    pub fn controls(&mut self, nodes: &mut Vec<Node>, peer: &str, en: bool, busy: bool) {
        let status = self.job.as_ref().and_then(|(_, id)| match id.status() {
            Outcome::Ok(raw) => serde_json::from_str::<Value>(&raw).ok(),
            Outcome::Err(_) => None,
        });
        self.render(nodes, peer, en, busy, status.as_ref());
    }

    pub fn forget(&mut self) -> Result<(), ViewError> {
        self.job.take().map(|_| ()).ok_or(ViewError::Stale)
    }

    fn render(
        &mut self,
        nodes: &mut Vec<Node>,
        peer: &str,
        en: bool,
        busy: bool,
        status: Option<&Value>,
    ) {
        let t = |zh, english| if en { english } else { zh };
        let state = status
            .and_then(|s| s["state"].as_str())
            .unwrap_or("unknown");
        let terminal = match state {
            "completed" => Some("completed"),
            "cancelled" => Some("cancelled"),
            "failed" | "io_error" | "digest_mismatch" | "too_large" | "idle_timeout"
            | "total_timeout" => Some("failed"),
            "plugin_missing" => Some("missing"),
            "plugin_denied" => Some("denied"),
            "plugin_unavailable" => Some("disabled"),
            "file_quota" => Some("quota"),
            "unconfirmed" => Some("unconfirmed"),
            _ => None,
        };
        if let Some(end) = terminal
            && let Some((owner, _)) = self.job.take()
        {
            self.result = Some((owner, end));
        }
        if self.job.is_none() && !busy {
            nodes.push(Node::select_file(23, peer, "pickFile"));
        } else {
            nodes.push(Node::text(56, t("选择并发送文件", "Select and send file")));
        }
        let Some((owner, _)) = &self.job else {
            if let Some((_, end)) = self.result.as_ref().filter(|(owner, _)| owner == peer) {
                let label = match *end {
                    "completed" => t("文件已送达", "File delivered"),
                    "cancelled" => t("已取消发送", "Transfer cancelled"),
                    "unconfirmed" => t(
                        "未确认送达，请检查对方的「我的文件」",
                        "Check My files on the other device",
                    ),
                    "missing" => t(
                        "请对方先安装 Synra 插件",
                        "Ask the recipient to install the Synra plugin",
                    ),
                    "disabled" => t(
                        "请对方启用 Synra 插件",
                        "Ask the recipient to enable the Synra plugin",
                    ),
                    "denied" => t(
                        "对方未授权接收文件",
                        "File reception is not permitted on the other device",
                    ),
                    "quota" => t(
                        "对方插件的文件空间已满",
                        "The recipient’s file storage is full",
                    ),
                    "notSent" => t(
                        "文件未发送，请检查连接和权限",
                        "Check your connection and permissions",
                    ),
                    _ => t(
                        "文件发送失败，请检查连接后重试",
                        "Transfer failed. Check the connection.",
                    ),
                };
                nodes.push(Node::feedback(24, label));
            } else {
                nodes.push(Node::text(
                    57,
                    t(
                        "选择一个文件，确认后发送",
                        "Choose a file and confirm to send",
                    ),
                ));
            }
            return;
        };
        let same = owner == peer;
        let unknown = !matches!(state, "queued" | "transferring" | "cancelling");
        let progress = status
            .and_then(|s| percent(s, "acknowledged"))
            .filter(|&p| p > 0);
        let message = if !same {
            t(
                "请切换回原电脑查看文件发送状态",
                "Switch back to the original computer to check progress",
            )
        } else if unknown {
            t(
                "暂时无法读取进度，文件可能仍在发送",
                "Progress unavailable. Transfer may still be running.",
            )
        } else if state == "cancelling" {
            t("正在取消…", "Cancelling…")
        } else if status.is_some_and(|s| s["acknowledged"].as_u64().is_some_and(|n| n > 0)) {
            t("正在发送", "Sending")
        } else {
            t("发送中，请在电脑上接收", "Accept on your computer")
        };
        nodes.push(Node::feedback(24, message));
        if same {
            if let Some(p) = progress {
                nodes.push(Node::progress(49, p as u8));
            }
            if unknown {
                nodes.push(Node::button(
                    27,
                    t("刷新进度", "Refresh progress"),
                    "refreshFile",
                    !busy,
                ));
            }
            if state != "cancelling" {
                nodes.push(Node::button(
                    25,
                    t("取消发送", "Cancel transfer"),
                    "cancelFile",
                    !busy,
                ));
            }
        }
        if unknown {
            // This drops only the local ID. Cancellation stays bound to the original peer.
            nodes.push(Node::button(
                28,
                t("停止跟踪（不取消发送）", "Stop tracking without cancelling"),
                "forgetFile",
                !busy,
            ));
        }
    }
}

pub(crate) fn percent(status: &Value, key: &str) -> Option<u64> {
    if status["state"] != "transferring" {
        return None;
    }
    let total = status["total"].as_u64().filter(|&n| n > 0)?;
    let done = status[key].as_u64()?.min(total);
    Some(done.saturating_mul(100) / total)
}

#[cfg(test)]
mod tests;
