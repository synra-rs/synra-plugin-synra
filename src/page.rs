mod desktop;
mod devices;
mod interaction;
mod library;
mod messages;
mod mobile;
#[cfg(test)]
mod tests;

use crate::exchange::{Exchange, Kind};
use synra_plugin_sdk::{
    devices::DesktopPicker,
    host,
    views::{ViewNode as Node, ViewTree},
};

#[derive(Default)]
pub struct Page {
    pub id: u64,
    pub mobile: bool,
    pub en: bool,
    pub exchange: Exchange,
    revision: u64,
    library: Option<library::Library>,
    devices: DesktopPicker,
    choose: bool,
    switching: bool,
    last_text: Option<Kind>,
    pub(crate) pull: crate::pull::Pull,
    pub(crate) files: crate::files::Files,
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

    pub fn tree(&mut self) -> ViewTree {
        if let Some(library) = &mut self.library {
            return library.tree(self.en, self.mobile);
        }
        let mut tree = if self.mobile {
            self.update(host::device_list().map_err(Into::into));
            self.pull.refresh();
            self.exchange.expire(host::env_monotonic_ms());
            self.mobile_tree()
        } else {
            self.desktop_tree(host::env_can)
        };
        library::toolbar(&mut tree, self.en);
        tree
    }
}

/// Keep nesting explicit while preserving the stable IDs used for dispatch.
#[derive(Default)]
struct Layout {
    nodes: Vec<Node>,
    children: Vec<u32>,
}

impl Layout {
    fn push(&mut self, node: Node) {
        self.children.push(node.id);
        self.nodes.push(node);
    }

    fn group(
        &mut self,
        id: u32,
        role: synra_plugin_sdk::views::GroupRole,
        build: impl FnOnce(&mut Layout),
    ) {
        let mut inner = Self::default();
        build(&mut inner);
        self.nodes.extend(inner.nodes);
        self.push(Node::group(id, role, inner.children));
    }

    fn finish(mut self) -> ViewTree {
        self.nodes.push(Node::column(1, self.children));
        ViewTree {
            root: 1,
            nodes: self.nodes,
        }
    }
}
