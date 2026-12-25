//! Only a local, plugin transfer task can report the outcome of a file request.
use crate::exchange::PULL;
use serde_json::{Value, json};
use synra_plugin_sdk::{Outcome, host, transfers::TransferId, views::ViewError};

#[derive(Default)]
pub struct Pull {
    job: Option<TransferId>,
    source: Option<String>,
    status: Option<Value>,
}

impl Pull {
    #[cfg(test)]
    pub fn for_test(status: Value) -> Self {
        Self {
            job: None,
            source: None,
            status: Some(status),
        }
    }
    pub fn active(&self) -> bool {
        self.job.is_some()
    }

    pub fn start(&mut self, handle: &str, peer: &str) -> Result<(), ViewError> {
        if self.active() {
            return Err(ViewError::Stale);
        }
        self.source = Some(peer.into());
        let body = json!({"requestId":handle});
        let state = match host::device_send(peer, PULL, &body.to_string()) {
            Outcome::Ok(_) => {
                self.job = Some(TransferId::from_saved(handle.to_owned()));
                "waiting"
            }
            Outcome::Err(e) if e.code == "pairingRequired" => "pairing",
            Outcome::Err(e) if e.code == "capabilityDenied" => "denied",
            Outcome::Err(_) => "unavailable",
        };
        self.status = Some(json!({"state":state}));
        Ok(())
    }

    pub fn cancel(&self) -> Result<(), ViewError> {
        let job = self.job.as_ref().ok_or(ViewError::Stale)?;
        // Completion may win the race. Read the authoritative state either way.
        let _ = job.cancel();
        Ok(())
    }

    pub fn refresh(&mut self) {
        let Some(job) = &self.job else {
            return;
        };
        let status = match job.status() {
            Outcome::Ok(raw) => serde_json::from_str::<Value>(&raw).ok(),
            Outcome::Err(_) => None,
        }
        .unwrap_or_else(|| json!({"state":"unknown"}));
        if !matches!(
            status["state"].as_str(),
            Some("waiting" | "transferring" | "verifying" | "cancelling")
        ) {
            self.job = None;
        }
        self.status = Some(status);
    }

    pub fn is_from_other(&self, peer: &str) -> bool {
        self.source.as_ref().is_some_and(|id| id != peer)
    }

    pub fn progress(&self) -> Option<u64> {
        let status = self.status.as_ref()?;
        crate::files::percent(status, "received")
    }

    pub fn clear_result(&mut self) {
        if !self.active() {
            self.source = None;
            self.status = None;
        }
    }

    pub fn message(&self, en: bool) -> Option<String> {
        let t = |zh, english| if en { english } else { zh };
        let status = self.status.as_ref()?;
        let text = match status["state"].as_str() {
            Some("waiting") => t("等待电脑响应…", "Waiting for computer…"),
            Some("transferring") => t("正在接收", "Receiving"),
            Some("verifying") => t("正在校验文件…", "Verifying file…"),
            Some("completed") => t("获取完成，已保存到「我的文件」", "Saved to My files"),
            Some("cancelling") => t("正在取消…", "Cancelling…"),
            Some("cancelled") => t("已取消获取", "Request cancelled"),
            Some("expired") => t("获取超时，请重试", "Request timed out. Try again."),
            Some("pairing") => t(
                "请在两端重新配对后再获取文件",
                "Pair the devices again to request files.",
            ),
            Some("denied") => t("请检查文件传输权限", "Check file transfer permissions."),
            Some("storageFailed") => t(
                "保存失败，请检查存储空间和权限",
                "Check storage space and permissions.",
            ),
            Some("noSelection") => t(
                "请在资源管理器选中一个文件并保持窗口在前台",
                "Select one file and keep File Explorer in front.",
            ),
            Some("multiple") => t("已选中多项，请只选一个文件", "Select only one file."),
            Some("notFile") => t(
                "请选择本地普通文件，不支持文件夹或符号链接",
                "Select one regular local file, not a folder or link.",
            ),
            Some("tooLarge") => t(
                "文件过大，请选择不超过 256 MiB 的文件",
                "Select a file up to 256 MiB.",
            ),
            Some("unreadable") => t(
                "电脑无法读取该文件，请检查文件是否可用",
                "The computer could not open the file. Check access.",
            ),
            Some("unavailable") => t(
                "未收到文件，请检查连接、两端插件版本及文件权限",
                "Check the connection, plugin versions and file permissions.",
            ),
            Some("failed") => t(
                "获取失败，请检查设备连接后重试",
                "Check the connection and try again.",
            ),
            _ => t(
                "无法查询进度，请查看「我的文件」",
                "Check My files for the result.",
            ),
        };
        Some(text.to_owned())
    }
}
