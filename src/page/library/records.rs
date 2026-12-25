use super::{GroupRole, Layout, Library, Node, Value, t};
use synra_plugin_sdk::host;

impl Library {
    pub(super) fn rows(&mut self, out: &mut Layout, rows: &[Value], en: bool) {
        if rows.is_empty() {
            let message = if self.tasks {
                t(en, "暂无传输记录", "No transfers yet")
            } else {
                t(
                    en,
                    "暂无文件。接收后可在这里查看和管理。",
                    "Received files will appear here.",
                )
            };
            out.push(Node::text(1020, message));
            return;
        }
        let cancel = self.tasks && host::env_can("file:transfer:cancel");
        out.group(1030, GroupRole::ItemList, |list| {
            for (index, item) in rows.iter().take(48).enumerate() {
                let n = 1100 + index as u32 * 6;
                let Some(id) = item["id"].as_str() else {
                    continue;
                };
                list.group(n, GroupRole::ActionRow, |row| {
                    row.push(Node::text(n + 1, item["name"].as_str().unwrap_or("—")));
                    if self.tasks {
                        row.push(Node::status(n + 2, task(item, en)));
                        let count = if item["direction"] == "send" {
                            "acknowledged"
                        } else {
                            "received"
                        };
                        if item["state"] == "transferring"
                            && let Some(percent) = crate::files::percent(item, count)
                        {
                            row.push(Node::progress(n + 3, percent as u8));
                        }
                        if cancel && item["cancellable"] == true {
                            self.displayed.push((n + 4, id.into()));
                            let label = if item["state"] == "pending" {
                                t(en, "拒收", "Decline")
                            } else {
                                t(en, "取消任务", "Cancel")
                            };
                            row.push(Node::button(n + 4, label, "cancelTask", true));
                        }
                    } else {
                        row.push(Node::status(n + 2, description(item, en)));
                        self.displayed.push((n + 4, id.into()));
                        row.push(Node::button(
                            n + 4,
                            t(en, "管理", "Manage"),
                            "fileMenu",
                            true,
                        ));
                    }
                });
            }
        });
    }
}

fn size(bytes: u64) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{:.1} KiB", bytes as f64 / 1024.),
        _ => format!("{:.1} MiB", bytes as f64 / 1_048_576.),
    }
}

pub(super) fn description(file: &Value, en: bool) -> String {
    let bytes = size(file["bytes"].as_u64().unwrap_or_default());
    let source = file["source"]
        .as_str()
        .and_then(|id| id.get(28..))
        .unwrap_or_else(|| t(en, "本机", "Local"));
    let date = file["createdUtc"].as_str().unwrap_or("—");
    format!("{bytes} · {source} · {date}")
}

fn task(job: &Value, en: bool) -> String {
    let direction = match job["direction"].as_str() {
        Some("send") => t(en, "发送", "Send"),
        Some("pull") => t(en, "获取", "Request"),
        Some("import") => t(en, "导入", "Import"),
        _ => t(en, "接收", "Receive"),
    };
    let state = match job["state"].as_str() {
        Some("pending") => t(en, "等待确认", "Awaiting approval"),
        Some("waiting" | "queued") => t(en, "等待中", "Waiting"),
        Some("transferring") => t(en, "传输中", "Transferring"),
        Some("verifying") => t(en, "校验中", "Verifying"),
        Some("unconfirmed") => t(en, "送达未确认", "Delivery unconfirmed"),
        Some("completed") => t(en, "已完成", "Completed"),
        Some("cancelled") => t(en, "已取消", "Cancelled"),
        Some("cancelling") => t(en, "取消中", "Cancelling"),
        Some("declined" | "peer_rejected") => t(en, "已拒收", "Declined"),
        Some("expired") => t(en, "已过期", "Expired"),
        Some("plugin_missing") => t(en, "对方未安装插件", "Plugin missing"),
        Some("plugin_unavailable") => t(en, "对方插件不可用", "Plugin unavailable"),
        Some("plugin_denied") => t(en, "对方未授权", "Permission denied"),
        Some("file_quota") => t(en, "空间已满", "Storage full"),
        _ => t(en, "失败", "Failed"),
    };
    let bytes = size(job["total"].as_u64().unwrap_or_default());
    format!("{direction} · {state} · {bytes}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn selection_references_the_displayed_record_even_when_new_files_arrive() {
        let mut library = Library::default();
        let items = [
            json!({"id":"a","name":"same.pdf"}),
            json!({"id":"b","name":"same.pdf"}),
        ];
        library.rows(&mut Layout::default(), &items, false);
        assert_eq!(library.displayed_id(1104).ok().as_deref(), Some("a"));
        assert_eq!(library.displayed_id(1110).ok().as_deref(), Some("b"));
        assert!(library.displayed_id(1103).is_err());
    }

    #[test]
    fn a_complete_byte_count_does_not_override_an_unconfirmed_receipt() {
        let info = task(
            &json!({"direction":"send","total":1024,"acknowledged":1024,"state":"unconfirmed"}),
            false,
        );
        assert!(info.contains("未确认") && info.contains("1.0 KiB"));
    }
}
