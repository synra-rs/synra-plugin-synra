use super::{Layout, Node, Page};
use crate::exchange::{Exchange, Status};
use synra_plugin_sdk::views::GroupRole;
use synra_plugin_sdk::{DeviceTarget, devices::RosterError};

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
    pub fn update(&mut self, peers: Result<Vec<DeviceTarget>, RosterError>) {
        let refresh = self.devices.refresh(peers);
        if refresh.retired() {
            self.exchange = Exchange::default();
            if self.devices.error().is_none() {
                self.exchange.status = Some(Status::Offline);
            }
            self.choose = true;
            self.switching = false;
            self.last_text = None;
            self.pull.clear_result();
        }
        if !self.choose
            && self.devices.online().is_none()
            && !self.devices.can_turn(true)
            && self.devices.visible().len() == 1
        {
            let _ = self.devices.select(0);
        }
    }

    pub(super) fn target(&self, out: &mut Layout, peer: &DeviceTarget, busy: bool) {
        let many = self.devices.visible().len() > 1
            || self.devices.can_turn(true)
            || self.devices.can_turn(false);
        out.group(43, GroupRole::Device, |row| {
            row.push(Node::text(2, label(peer)));
            row.push(Node::status(3, self.t("在线", "Online")));
            if many {
                row.push(Node::button(
                    5,
                    self.t("切换", "Switch"),
                    "change",
                    !busy && !self.pull.active(),
                ));
            }
        });
    }

    pub(super) fn picker(&self, out: &mut Layout) {
        if let Some(error) = self.devices.error() {
            out.push(Node::text(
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
                out.push(Node::button(
                    29,
                    self.t("刷新设备", "Refresh devices"),
                    "retryDevices",
                    true,
                ));
            }
        } else if self.devices.is_empty() {
            out.push(Node::text(
                2,
                self.t("请先在「设备」中配对电脑", "Pair a computer first"),
            ));
        } else {
            out.group(42, GroupRole::Section, |section| {
                section.push(Node::text(2, self.t("选择电脑", "Choose a computer")));
                for (index, peer) in self.devices.visible().iter().enumerate() {
                    let index = index as u32;
                    let current = self.devices.online().is_some_and(|old| old.id == peer.id);
                    let state = if current {
                        self.t("当前电脑", "Selected")
                    } else if peer.online {
                        self.t("在线", "Online")
                    } else {
                        self.t("离线", "Offline")
                    };
                    let suffix = peer.id.get(28..).unwrap_or_default();
                    section.group(60 + index, GroupRole::Device, |row| {
                        row.push(Node::button(10 + index, label(peer), "select", peer.online));
                        row.push(Node::text(70 + index, format!("{state} · {suffix}")));
                    });
                }
            });
            if self.devices.can_turn(false) {
                out.push(Node::button(16, self.t("上一页", "Previous"), "prev", true));
            }
            if self.devices.can_turn(true) {
                out.push(Node::button(17, self.t("下一页", "Next"), "next", true));
            }
            if self.switching {
                out.push(Node::button(
                    18,
                    self.t("取消切换", "Cancel"),
                    "cancelChange",
                    true,
                ));
            }
        }
        if !self.switching
            && let Some(status) = self.exchange.status
        {
            out.push(Node::feedback(4, self.message(status)));
        }
    }
}
