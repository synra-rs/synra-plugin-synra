//! File navigation is local. Never resolve a click by reading a fresh list at the same index.
mod records;

use super::{Layout, Node, Page, ViewTree};
use serde_json::Value;
use synra_plugin_sdk::{
    Outcome,
    files::{self, FileId},
    host,
    transfers::{self, TransferId},
    views::{GroupRole, Interaction, ViewControl, ViewEffect, ViewError},
};

pub(super) fn toolbar(tree: &mut ViewTree, en: bool) {
    if let Some(ViewControl::Column(ids)) = tree
        .nodes
        .iter_mut()
        .find(|n| n.id == tree.root)
        .map(|n| &mut n.control)
    {
        ids.insert(0, 1000);
        tree.nodes.push(Node::header_action(
            1000,
            if en { "My files" } else { "我的文件" },
            "openFiles",
            true,
        ));
    }
}

#[derive(Default)]
pub(super) struct Library {
    tasks: bool,
    cursors: Vec<String>,
    next: Option<String>,
    selected: Option<FileId>,
    confirm: bool,
    notice: Option<(&'static str, &'static str)>,
    displayed: Vec<(u32, String)>,
}

impl Page {
    pub(super) fn library_action(&mut self, event: Interaction) -> Result<ViewEffect, ViewError> {
        let binding = event.binding.as_str();
        if self.library.is_none() && (event.node, binding) == (1000, "openFiles") {
            self.library = Some(Library::default());
            return Ok(ViewEffect::Refresh);
        }
        let lib = self.library.as_mut().ok_or(ViewError::Stale)?;
        lib.notice = None;
        match (event.node, binding) {
            (1015, "library") if lib.confirm => lib.confirm = false,
            (1014, "library") if lib.selected.is_some() && !lib.confirm => lib.selected = None,
            (1001, "library") if lib.selected.is_none() => self.library = None,
            (1002 | 1003, "library") => lib.tasks = event.node == 1003,
            (1004, "library") if !lib.cursors.is_empty() => {
                lib.cursors.pop();
            }
            (1005, "library") => lib.cursors.push(lib.next.take().ok_or(ViewError::Stale)?),
            (1006, "library") => {}
            (1010, "library") => {
                let id = lib.selected.as_ref().ok_or(ViewError::Stale)?;
                if matches!(
                    if self.mobile {
                        id.export()
                    } else {
                        id.reveal()
                    },
                    Outcome::Err(_)
                ) {
                    lib.notice = Some((
                        "文件不可用，请刷新",
                        "File unavailable. Refresh and try again.",
                    ));
                }
            }
            (1011, "library") if lib.selected.is_some() => lib.confirm = true,
            (1012, "library") if lib.confirm => {
                let id = lib.selected.take().ok_or(ViewError::Stale)?;
                lib.confirm = false;
                lib.notice = Some(match id.remove() {
                    Outcome::Ok(result) if result == "cleanupPending" => (
                        "副本已移除，稍后释放空间",
                        "Copy removed. Cleanup is pending.",
                    ),
                    Outcome::Ok(_) => ("已删除应用内副本", "Private copy deleted"),
                    Outcome::Err(_) => (
                        "无法删除，请刷新后重试",
                        "Could not delete. Refresh and try again.",
                    ),
                });
            }
            (node, "fileMenu") if !lib.tasks => {
                lib.selected = Some(FileId::from_saved(lib.displayed_id(node)?))
            }
            (node, "cancelTask") if lib.tasks => {
                let id = TransferId::from_saved(lib.displayed_id(node)?);
                if matches!(id.cancel(), Outcome::Err(_)) {
                    lib.notice = Some((
                        "任务已结束或权限已变化",
                        "Task ended or permissions changed",
                    ));
                }
            }
            _ => return Err(ViewError::Stale),
        }
        Ok(ViewEffect::Refresh)
    }
}

fn read(outcome: Outcome) -> Option<Value> {
    match outcome {
        Outcome::Ok(text) => serde_json::from_str(&text).ok(),
        Outcome::Err(_) => None,
    }
}

fn t(en: bool, zh: &'static str, english: &'static str) -> &'static str {
    if en { english } else { zh }
}

impl Library {
    fn displayed_id(&self, node: u32) -> Result<String, ViewError> {
        self.displayed
            .iter()
            .find(|(id, _)| *id == node)
            .map(|(_, id)| id.clone())
            .ok_or(ViewError::Stale)
    }

    pub(super) fn tree(&mut self, en: bool, mobile: bool) -> ViewTree {
        let mut out = Layout::default();
        self.displayed.clear();
        let (back, title) = if self.confirm {
            (1015, t(en, "确认删除", "Confirm deletion"))
        } else if self.selected.is_some() {
            (1014, t(en, "文件详情", "File details"))
        } else {
            (1001, t(en, "我的文件", "My files"))
        };
        out.push(Node::back(back, title, "library"));
        if let Some((zh, english)) = self.notice {
            out.push(Node::feedback(1007, t(en, zh, english)));
        }
        if let Some(id) = &self.selected {
            self.detail(&mut out, id, en, mobile);
        } else {
            out.nodes.push(Node::button(
                1002,
                t(en, "已接收", "Received"),
                "library",
                self.tasks,
            ));
            out.nodes.push(Node::button(
                1003,
                t(en, "传输记录", "Transfers"),
                "library",
                !self.tasks,
            ));
            out.push(Node::grid(1008, 2, vec![1002, 1003]));
            if self.tasks {
                self.history(&mut out, en);
            } else {
                self.received(&mut out, en);
            }
            out.push(Node::button(
                1006,
                t(en, "刷新", "Refresh"),
                "library",
                true,
            ));
        }
        out.finish()
    }

    fn received(&mut self, out: &mut Layout, en: bool) {
        self.next = None;
        let Some(page) = read(files::list(self.cursors.last().map(String::as_str))) else {
            out.push(Node::text(
                1020,
                t(
                    en,
                    "无法读取文件，请检查文件列表权限。",
                    "Check the permission to list private files.",
                ),
            ));
            return;
        };
        self.next = page["next"].as_str().map(String::from);
        let rows = page["items"].as_array().map_or(&[][..], Vec::as_slice);
        self.rows(out, rows, en);
        if !self.cursors.is_empty() {
            out.push(Node::button(
                1004,
                t(en, "上一页", "Previous"),
                "library",
                true,
            ));
        }
        if self.next.is_some() {
            out.push(Node::button(1005, t(en, "下一页", "Next"), "library", true));
        }
    }

    fn history(&mut self, out: &mut Layout, en: bool) {
        let Some(Value::Array(rows)) = read(transfers::list()) else {
            out.push(Node::text(
                1020,
                t(
                    en,
                    "无法查询传输记录，请检查任务读取权限。",
                    "Check the permission to read transfers.",
                ),
            ));
            return;
        };
        self.rows(out, &rows, en);
    }

    fn detail(&self, out: &mut Layout, id: &FileId, en: bool, mobile: bool) {
        let Some(file) = read(id.info()) else {
            out.push(Node::text(
                1020,
                t(
                    en,
                    "文件已移除或没有读取权限。",
                    "This copy is unavailable.",
                ),
            ));
            return;
        };
        out.push(Node::text(1021, file["name"].as_str().unwrap_or("—")));
        out.push(Node::status(1022, records::description(&file, en)));
        out.group(1023, GroupRole::Menu, |menu| {
            if self.confirm {
                menu.push(Node::text(
                    1024,
                    t(
                        en,
                        "仅删除 Synra 插件中的副本。已另存的文件不受影响。",
                        "Only the private copy will be deleted. Exported files are kept.",
                    ),
                ));
                menu.push(Node::button(
                    1012,
                    t(en, "确认删除副本", "Delete copy"),
                    "library",
                    true,
                ));
            } else {
                let (permission, label) = if mobile {
                    ("file:private:export", t(en, "另存为…", "Save as…"))
                } else {
                    (
                        "file:private:reveal",
                        t(en, "在文件夹中显示", "Show in folder"),
                    )
                };
                menu.push(Node::button(
                    1010,
                    label,
                    "library",
                    host::env_can(permission),
                ));
                menu.push(Node::button(
                    1011,
                    t(en, "删除副本…", "Delete copy…"),
                    "library",
                    host::env_can("file:private:remove"),
                ));
            }
        });
    }
}
