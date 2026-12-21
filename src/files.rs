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
    failed: bool,
}

impl Files {
    pub fn send(&mut self, handle: &str, peer: &str) -> Result<(), ViewError> {
        if self.job.is_some() {
            return Err(ViewError::Stale);
        }
        self.failed = false;
        match transfers::send(handle) {
            Ok(id) => self.job = Some((peer.into(), id)),
            Err(_) => self.failed = true,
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
        self.render(
            nodes,
            peer,
            en,
            busy,
            status.as_ref().and_then(|s| s["state"].as_str()),
        );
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
        state: Option<&str>,
    ) {
        let t = |zh, english| if en { english } else { zh };
        if let Some((target, _)) = &self.job {
            let terminal = matches!(
                state,
                Some("completed" | "cancelled" | "failed" | "unconfirmed")
            );
            let unknown =
                !terminal && !matches!(state, Some("queued" | "transferring" | "cancelling"));
            if target == peer {
                let message = match state {
                    Some("completed") => t("文件已送达", "File delivered"),
                    Some("cancelled") => t("文件发送已取消", "Transfer cancelled"),
                    Some("failed") => t("文件发送失败", "Transfer failed"),
                    Some("cancelling") => t("正在取消…", "Cancelling…"),
                    Some("queued" | "transferring") => {
                        t("发送中，请在电脑接收", "Accept on your computer")
                    }
                    Some("unconfirmed") => {
                        t("未确认送达，请检查收件箱", "Check the recipient’s inbox")
                    }
                    _ => t(
                        "暂时无法读取进度，文件可能仍在发送",
                        "Progress unavailable. Transfer may still be running.",
                    ),
                };
                nodes.push(Node::status(24, message));
                if unknown {
                    nodes.push(Node::button(
                        27,
                        t("刷新进度", "Refresh progress"),
                        "refreshFile",
                        !busy,
                    ));
                }
                if !terminal && state != Some("cancelling") {
                    nodes.push(Node::button(
                        25,
                        t("取消发送", "Cancel transfer"),
                        "cancelFile",
                        !busy,
                    ));
                }
            } else if !terminal {
                nodes.push(Node::status(
                    24,
                    t(
                        "请切换回原电脑查看文件发送状态",
                        "Return to the original computer to check transfer status",
                    ),
                ));
            }
            if unknown {
                // This only drops the local ID. Cancellation remains bound to the original peer.
                nodes.push(Node::button(
                    28,
                    t("停止跟踪（不取消发送）", "Stop tracking without cancelling"),
                    "forgetFile",
                    !busy,
                ));
            }
            if !terminal {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lost_peer_can_be_forgotten_but_another_peer_cannot_cancel_its_job() {
        let mut files = Files {
            job: Some(("lost".into(), TransferId::from_saved("job".into()))),
            failed: false,
        };
        let mut nodes = Vec::new();
        files.render(&mut nodes, "desk", false, false, None);
        assert!(nodes.iter().any(|n| n.id == 28));
        assert!(files.cancel("desk").is_err());
        assert!(files.forget().is_ok());
        assert!(files.job.is_none());
    }

    #[test]
    fn unavailable_progress_retains_the_original_job_until_a_terminal_update() {
        for end in ["completed", "failed", "cancelled", "unconfirmed"] {
            let mut files = Files {
                job: Some(("desk".into(), TransferId::from_saved("job".into()))),
                failed: false,
            };
            for status in [None, Some("newPhase"), Some("transferring")] {
                let mut nodes = Vec::new();
                files.render(&mut nodes, "desk", false, false, status);
                assert!(nodes.iter().any(|n| n.id == 25));
                assert!(!nodes.iter().any(|n| n.id == 23));
                assert!(files.cancel("other").is_err());
                assert_eq!(files.job.as_ref().map(|j| j.1.as_str()), Some("job"));
            }
            let mut nodes = Vec::new();
            files.render(&mut nodes, "desk", false, false, Some(end));
            assert!(files.job.is_none());
            assert!(nodes.iter().any(|n| n.id == 23));
        }
    }
}
