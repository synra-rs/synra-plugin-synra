use super::*;
use crate::exchange::{Request, Status};
use synra_plugin_sdk::{
    DeviceKind, DevicePlatform, DeviceTarget,
    views::{Interaction, ViewControl, ViewInput},
};

fn desk(id: &str) -> DeviceTarget {
    DeviceTarget {
        id: id.into(),
        name: id.into(),
        kind: DeviceKind::Desktop,
        platform: DevicePlatform::Desktop,
        online: true,
    }
}

fn press(page: &mut Page, node: u32, binding: &str) {
    let event = Interaction {
        id: page.id,
        request: page.revision + 1,
        node,
        binding: binding.into(),
        input: ViewInput::Press,
    };
    assert!(page.interact(event).is_ok());
}

fn children(tree: &ViewTree, id: u32) -> &[u32] {
    tree.nodes
        .iter()
        .find_map(|n| match &n.control {
            ViewControl::Group(group) if n.id == id => Some(group.children.as_slice()),
            ViewControl::Column(children) if n.id == id => Some(children.as_slice()),
            _ => None,
        })
        .unwrap_or_default()
}

#[test]
fn cancel_switch_keeps_identity_even_after_reordering() {
    let mut page = Page::new(1, true, false);
    page.update(Ok(vec![desk("home"), desk("work")]));
    press(&mut page, 10, "select");
    press(&mut page, 5, "change");
    page.update(Ok(vec![desk("work"), desk("home")]));
    let picker = page.mobile_tree();
    assert!(picker.nodes.iter().any(|n| n.id == 18));
    assert!(!picker.nodes.iter().any(|n| n.id == 23));
    press(&mut page, 18, "cancelChange");
    assert_eq!(page.devices.online().map(|p| p.id.as_str()), Some("home"));
    press(&mut page, 5, "change");
    press(&mut page, 10, "select");
    assert_eq!(page.devices.online().map(|p| p.id.as_str()), Some("work"));
}

#[test]
fn pending_text_retains_rows_but_never_offers_a_picker_or_file_request() {
    let mut page = Page::new(1, true, false);
    page.update(Ok(vec![desk("work")]));
    let idle = page.mobile_tree();
    page.exchange.pending = Some(Request::new("work", "ticket".into(), Kind::Send, 0, 10));
    page.exchange.status = Some(Status::Waiting);
    page.last_text = Some(Kind::Send);
    let busy = page.mobile_tree();
    for id in [1, 40, 41] {
        assert_eq!(children(&idle, id), children(&busy, id));
    }
    assert_eq!(children(&busy, 45), [21, 4]);
    assert_eq!(children(&busy, 44), [20, 52]);
    assert!(!busy.nodes.iter().any(|n| matches!(
        n.control,
        ViewControl::RequestFile(_) | ViewControl::SelectFile(_)
    )));
    assert!(
        busy.nodes
            .iter()
            .all(|n| !matches!(&n.control,ViewControl::Button(b) if b.enabled))
    );
}

#[test]
fn desktop_reports_simultaneous_permission_limits_without_actions() {
    let page = Page::new(1, false, true);
    let tree = page.desktop_tree(|_| false);
    let labels: Vec<_> = tree
        .nodes
        .iter()
        .filter_map(|n| match &n.control {
            ViewControl::Text(bytes) => Some(String::from_utf8_lossy(bytes)),
            _ => None,
        })
        .collect();
    for permission in [
        "reading selected text",
        "writing to the clipboard",
        "file selection",
    ] {
        assert!(labels.iter().any(|label| label.contains(permission)));
    }
    assert!(
        !tree
            .nodes
            .iter()
            .any(|n| matches!(n.control, ViewControl::Button(_)))
    );
}
