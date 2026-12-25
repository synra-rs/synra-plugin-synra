use super::Page;
use crate::exchange::Status;

impl Page {
    pub(super) fn message(&self, status: Status) -> &'static str {
        match status {
            Status::Waiting => self.t("等待电脑响应…", "Waiting for computer…"),
            Status::Sent => self.t("已复制到电脑", "Copied to computer"),
            Status::Copied => self.t("已复制到手机", "Copied to phone"),
            Status::Empty => self.t("请先在手机上复制文字", "Copy some text on your phone first"),
            Status::TooLong => self.t(
                "文字超过 1 KiB，请缩短后重试",
                "Text exceeds 1 KiB. Try a shorter selection.",
            ),
            Status::NoSelection => self.t(
                "无法读取选区，请保持窗口在前台，选中文字不超过 1 KiB",
                "Keep the window in front and select up to 1 KiB of text",
            ),
            Status::Denied => self.t(
                "操作未获允许，请检查两端权限",
                "Check permissions on both devices",
            ),
            Status::Failed => self.t(
                "操作失败，请检查剪切板和连接",
                "Check your clipboard and connection",
            ),
            Status::Offline => self.t("电脑已离线或移除", "Computer disconnected"),
            Status::Timeout => self.t(
                "未收到回复，请检查电脑是否启用了 Synra 插件",
                "No reply. Check that Synra is enabled on your computer.",
            ),
            Status::Review => self.t("请在电脑上确认分享", "Approve sharing on your computer"),
            Status::PasteSent => self.t(
                "已写入剪贴板并发送粘贴快捷键",
                "Copied and sent paste shortcut",
            ),
            Status::ClipboardOnly => self.t(
                "已写入剪贴板，未确认粘贴，请检查电脑",
                "Copied. Check the computer before pasting manually.",
            ),
        }
    }
}
