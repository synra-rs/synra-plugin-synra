use crate::exchange::{Exchange, Kind, SELECTION, Status, WRITE};
use synra_plugin_sdk::{
    DeviceTarget,
    devices::{DesktopPicker, RosterError},
    host,
    views::{Interaction, ViewEffect, ViewError, ViewInput, ViewNode as Node, ViewTree},
};

#[derive(Default)]
pub struct Page {
    pub id: u64,
    pub mobile: bool,
    pub en: bool,
    pub exchange: Exchange,
    revision: u64,
    devices: DesktopPicker,
    choose: bool,
    pub(crate) files: crate::files::Files,
}

fn label(peer: &DeviceTarget) -> String {
    let name: String = peer.name.chars()
        .filter(|c| !c.is_control() && !matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .take(24)
        .collect();
    if name.trim().is_empty() {
        peer.id.chars().take(8).collect()
    } else {
        name
    }
}

impl Page {
    pub fn new(id: u64, mobile: bool, en: bool) -> Self {
        Self {
            id,
            mobile,
            en,
            ..Default::default()
        }
    }

    fn t(&self, zh: &'static str, en: &'static str) -> &'static str {
        if self.en { en } else { zh }
    }

    pub fn update(&mut self, peers: Result<Vec<DeviceTarget>, RosterError>) {
        let refresh = self.devices.refresh(peers);
        if refresh.retired() {
            self.exchange = Exchange::default();
            if self.devices.error().is_none() {
                self.exchange.status = Some(Status::Offline);
            }
            self.choose = true;
        }
        if !self.choose
            && self.devices.online().is_none()
            && !self.devices.can_turn(true)
            && self.devices.visible().len() == 1
        {
            let _ = self.devices.select(0);
        }
    }

    pub fn tree(&mut self) -> ViewTree {
        let mut nodes = if self.mobile {
            self.update(host::device_list().map_err(Into::into));
            self.exchange.expire(host::env_monotonic_ms());
            self.controls()
        } else {
            let status = if !host::env_can(SELECTION) || !host::env_can(WRITE) {
                self.t(
                    "部分功能不可用，请检查剪切板和选区权限。",
                    "Check clipboard and selection permissions.",
                )
            } else if !host::env_can("platform:paste-clipboard") {
                self.t(
                    "自动粘贴已关闭，收到文字后请手动粘贴。",
                    "Auto-paste is off. Paste received text manually.",
                )
            } else if !host::env_can("platform:share-selection") {
                self.t(
                    "手机复制选中文字时，需要在电脑上确认。",
                    "Approve selection requests on this computer.",
                )
            } else {
                self.t(
                    "在电脑上选中文字或一个文件，或点进输入框接收手机文字。",
                    "Select text or a file, or focus a text field to paste.",
                )
            };
            vec![Node::text(2, status)]
        };
        if let Some(status) = self.exchange.status {
            nodes.push(Node::text(4, self.message(status)));
        }
        nodes.push(Node::column(
            1,
            nodes.iter().map(|n| n.id).collect::<Vec<_>>(),
        ));
        ViewTree { root: 1, nodes }
    }

    pub fn controls(&mut self) -> Vec<Node> {
        let busy = self.exchange.pending.is_some();
        let mut nodes = Vec::new();
        if let Some(peer) = self.devices.online() {
            let many = self.devices.visible().len() > 1
                || self.devices.can_turn(true)
                || self.devices.can_turn(false);
            if many {
                nodes.push(Node::button(
                    5,
                    format!(
                        "{} · {}",
                        label(peer),
                        self.t("切换电脑", "Change computer")
                    ),
                    "change",
                    !busy,
                ));
            } else {
                nodes.push(Node::status(2, label(peer)));
            }
            nodes.push(Node::button(
                20,
                self.t("复制电脑选中", "Copy from computer"),
                "copy",
                !busy,
            ));
            nodes.push(Node::button(
                21,
                self.t("发送复制内容", "Send clipboard text"),
                "send",
                !busy,
            ));
            nodes.push(Node::button(
                22,
                self.t("获取电脑选中文件", "Get selected file"),
                "pull",
                !busy,
            ));
            self.files.controls(&mut nodes, &peer.id, self.en, busy);
        } else if let Some(error) = self.devices.error() {
            nodes.push(Node::text(
                2,
                match error {
                    RosterError::Unavailable => self.t(
                        "暂时无法读取设备，请刷新",
                        "Devices unavailable. Refresh to retry.",
                    ),
                    RosterError::Denied => self.t("请检查设备权限", "Check device permissions"),
                },
            ));
            if error == RosterError::Unavailable {
                nodes.push(Node::button(
                    29,
                    self.t("刷新设备", "Refresh devices"),
                    "retryDevices",
                    true,
                ));
            }
        } else if self.devices.is_empty() {
            nodes.push(Node::text(
                2,
                self.t("请先配对电脑", "Pair a computer first"),
            ));
        } else {
            nodes.push(Node::text(2, self.t("选择电脑", "Choose a computer")));
            for (index, peer) in self.devices.visible().iter().enumerate() {
                let state = if peer.online {
                    ""
                } else {
                    self.t(" · 离线", " · Offline")
                };
                let suffix = peer.id.get(28..).unwrap_or_default();
                nodes.push(Node::button(
                    10 + index as u32,
                    format!("{} · {suffix}{state}", label(peer)),
                    "select",
                    peer.online,
                ));
            }
            if self.devices.can_turn(false) {
                nodes.push(Node::button(16, self.t("上一页", "Previous"), "prev", true));
            }
            if self.devices.can_turn(true) {
                nodes.push(Node::button(17, self.t("下一页", "Next"), "next", true));
            }
        }
        nodes
    }

    pub fn interact(&mut self, event: Interaction) -> Result<ViewEffect, ViewError> {
        if event.id != self.id || event.request <= self.revision {
            return Err(ViewError::Stale);
        }
        if self.mobile
            && self.devices.error() == Some(RosterError::Unavailable)
            && (event.node, event.binding.as_str()) == (29, "retryDevices")
            && matches!(event.input, ViewInput::Press)
        {
            self.revision = event.request;
            return Ok(ViewEffect::Refresh);
        }
        if !self.mobile || self.exchange.pending.is_some() {
            return Err(ViewError::Rejected);
        }
        self.revision = event.request;
        self.exchange.status = None;
        if let (23, "pickFile", ViewInput::Attachment(handle)) =
            (event.node, event.binding.as_str(), &event.input)
        {
            let peer = self.devices.online().ok_or(ViewError::Stale)?;
            self.files.send(handle, &peer.id)?;
            return Ok(ViewEffect::Refresh);
        }
        if !matches!(event.input, ViewInput::Press) {
            return Err(ViewError::Rejected);
        }
        match (event.node, event.binding.as_str(), self.devices.online()) {
            (10..=15, "select", None) => {
                self.devices.select((event.node - 10) as usize)?;
            }
            (16, "prev", None) => self.devices.turn(false)?,
            (17, "next", None) => self.devices.turn(true)?,
            (5, "change", Some(_)) => {
                self.devices.deselect();
                self.choose = true;
            }
            (20, "copy", Some(peer)) => self.exchange.start(&peer.id, Kind::Copy),
            (22, "pull", Some(peer)) => self.exchange.start(&peer.id, Kind::Pull),
            (25, "cancelFile", Some(peer)) => self.files.cancel(&peer.id)?,
            (27, "refreshFile", Some(_)) => {}
            (28, "forgetFile", Some(_)) => self.files.forget()?,
            (21, "send", Some(peer)) => self.exchange.start(&peer.id, Kind::Send),
            _ => return Err(ViewError::Rejected),
        }
        Ok(match &self.exchange.pending {
            Some(req) => ViewEffect::RefreshSchedule(vec![req.until, req.until + 34_000]),
            None => ViewEffect::Refresh,
        })
    }

    fn message(&self, status: Status) -> &'static str {
        match status {
            Status::FileQueued => self.t("请在文件收件箱接收", "Accept the file in your inbox"),
            Status::NoFile => self.t(
                "请在资源管理器中选中一个本地文件，并保持窗口在前台",
                "Select one local file and keep File Explorer in front",
            ),
            Status::FileFailed => self.t(
                "文件请求失败，请检查两端插件版本、连接和所选文件",
                "File request failed. Check plugin versions, connection and file.",
            ),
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
