use super::{Layout, Node, Page, ViewTree};
use crate::exchange::{FILE, SELECTION, WRITE};
use synra_plugin_sdk::views::GroupRole;

impl Page {
    pub(super) fn desktop_tree(&self, can: impl Fn(&str) -> bool) -> ViewTree {
        let mut out = Layout::default();
        let copy = if !can(SELECTION) {
            self.t("请允许读取选中文字", "Allow reading selected text")
        } else if !can("platform:share-selection") {
            self.t(
                "手机请求复制时，请在电脑上确认分享",
                "Approve sharing on this computer when prompted",
            )
        } else if !can("platform:simulate-keys") {
            self.t(
                "仅支持可直接读取选区的应用",
                "Only apps with a readable selection are supported",
            )
        } else {
            self.t(
                "在前台应用选中文字，手机上点「复制到手机」",
                "Select text in the foreground app, then tap Copy to phone",
            )
        };
        let paste = if !can(WRITE) {
            self.t("请允许写入剪贴板", "Allow writing to the clipboard")
        } else if !can("platform:paste-clipboard") {
            self.t(
                "自动粘贴已关闭，收到文字后请手动粘贴",
                "Auto-paste is off. Paste the received text manually.",
            )
        } else {
            self.t(
                "先点进目标输入框，手机发送文字后会尝试粘贴",
                "Focus a text field before sending text from your phone",
            )
        };
        let file = if !can(FILE) || !can("file:transfer:send") {
            self.t(
                "请允许读取所选文件和发送文件",
                "Allow file selection and sending",
            )
        } else {
            self.t(
                "在资源管理器中选中一个本地文件并保持窗口在前台",
                "Select one local file and keep File Explorer in front",
            )
        };
        out.push(Node::text(
            82,
            self.t(
                "在手机上打开「传文字和文件」并选择这台电脑。",
                "Open Transfer text and files on your phone and select this computer.",
            ),
        ));
        out.group(80, GroupRole::Section, |group| {
            group.push(Node::text(83, self.t("文字", "Text")));
            group.push(Node::status(84, self.t("复制到手机", "Copy to phone")));
            group.push(Node::text(85, copy));
            group.push(Node::status(86, self.t("发送到电脑", "Send to computer")));
            group.push(Node::text(87, paste));
        });
        out.group(81, GroupRole::Section, |group| {
            group.push(Node::text(88, self.t("文件", "Files")));
            group.push(Node::status(
                89,
                self.t("获取电脑文件", "Get file from computer"),
            ));
            group.push(Node::text(90, file));
            group.push(Node::status(
                91,
                self.t("发送手机文件", "Send file from phone"),
            ));
            group.push(Node::text(
                92,
                self.t(
                    "在接收提示中核对来源和文件名后确认",
                    "Check the sender and file name before accepting",
                ),
            ));
        });
        out.finish()
    }
}
