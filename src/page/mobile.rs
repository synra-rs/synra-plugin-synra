use super::{Kind, Layout, Node, Page, ViewTree};
use synra_plugin_sdk::DeviceTarget;

impl Page {
    pub(crate) fn mobile_tree(&mut self) -> ViewTree {
        let mut out = Layout::default();
        if let Some(peer) = self.devices.online().filter(|_| !self.switching) {
            if self.pull.is_from_other(&peer.id) {
                self.pull.clear_result();
            }
            let busy = self.exchange.pending.is_some();
            self.target(&mut out, peer, busy);
            self.text_section(&mut out, busy);
            let mut nodes = Vec::new();
            self.files.controls(&mut nodes, &peer.id, self.en, busy);
            out.group(41, |files| {
                files.push(Node::text(51, if self.en { "Files" } else { "文件" }));
                self.download(files, Some(peer), busy);
                files.group(47, |row| {
                    for node in nodes {
                        row.push(node);
                    }
                });
            });
        } else {
            self.picker(&mut out);
            if self.pull.active() {
                self.download(&mut out, None, true);
            }
        }
        out.finish()
    }

    fn text_section(&self, out: &mut Layout, busy: bool) {
        out.group(40, |section| {
            section.push(Node::text(50, self.t("文字", "Text")));
            for (kind, id, binding, title, hint) in [
                (
                    Kind::Copy,
                    20,
                    "copy",
                    self.t("复制到手机", "Copy to phone"),
                    self.t(
                        "复制电脑当前选中的文字",
                        "Copy the selected text from your computer",
                    ),
                ),
                (
                    Kind::Send,
                    21,
                    "send",
                    self.t("发送到电脑", "Send to computer"),
                    self.t(
                        "发送手机剪贴板文字，尝试粘贴",
                        "Send clipboard text and try to paste it",
                    ),
                ),
            ] {
                section.group(id + 24, |row| {
                    row.push(Node::button(id, title, binding, !busy));
                    if let Some(status) = self
                        .exchange
                        .status
                        .filter(|_| self.last_text == Some(kind))
                    {
                        row.push(Node::text(4, self.message(status)));
                    } else {
                        row.push(Node::text(id + 32, hint));
                    }
                });
            }
        });
    }

    fn download(&self, out: &mut Layout, peer: Option<&DeviceTarget>, busy: bool) {
        let title = if peer.is_some_and(|p| self.pull.is_from_other(&p.id)) {
            self.t(
                "正在从原电脑获取文件",
                "Getting file from original computer",
            )
        } else {
            self.t("获取电脑文件", "Get file from computer")
        };
        out.group(46, |row| {
            if let Some(peer) = peer.filter(|_| !busy && !self.pull.active()) {
                row.push(Node::request_file(22, title, &peer.id, "pull"));
            } else {
                row.push(Node::text(54, title));
            }
            if let Some(message) = self.pull.message(self.en) {
                row.push(Node::text(30, message));
            } else {
                row.push(Node::text(
                    55,
                    self.t(
                        "将电脑选中的文件存入收件箱",
                        "Save the selected file to your inbox",
                    ),
                ));
            }
            if let Some(percent) = self.pull.progress() {
                row.push(Node::status(48, format!("{percent}%")));
            }
            if self.pull.active() {
                row.push(Node::button(
                    31,
                    self.t("取消获取", "Cancel request"),
                    "cancelPull",
                    true,
                ));
            }
        });
    }
}
