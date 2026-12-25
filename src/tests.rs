use super::exchange::*;
use serde_json::json;

fn waiting(kind: Kind) -> Exchange {
    Exchange {
        pending: Some(Request {
            peer: "computer".into(),
            id: "request".into(),
            kind,
            until: 400,
        }),
        status: None,
    }
}

#[test]
fn paste_outcomes_distinguish_the_shortcut_from_writing() {
    for (wire, status) in [
        ("written", Status::Sent),
        ("pasteSent", Status::PasteSent),
        ("clipboardOnly", Status::ClipboardOnly),
    ] {
        let mut x = waiting(Kind::Send);
        let mut wrote = false;
        assert!(x.receive(
            "computer",
            &json!({"requestId":"request","status":wire}),
            1,
            |_| {
                wrote = true;
                false
            }
        ));
        assert!(!wrote);
        assert_eq!(x.status, Some(status));
    }
}

#[test]
fn only_matching_reply_writes_once() {
    let mut x = waiting(Kind::Copy);
    let body = json!({"requestId":"request","status":"copied","text":" 文字\nline 2 "});
    let mut writes = Vec::new();
    let mut write = |s: &str| {
        writes.push(s.to_owned());
        true
    };
    assert!(!x.receive("other", &body, 20, &mut write));
    assert!(!x.receive(
        "computer",
        &json!({"requestId":"stale","status":"copied","text":"stale"}),
        20,
        &mut write
    ));
    assert!(x.receive("computer", &body, 30, &mut write));
    assert!(!x.receive("computer", &body, 31, &mut write));
    assert_eq!(writes, [" 文字\nline 2 "]);
    assert_eq!(x.status, Some(Status::Copied));
}

#[test]
fn pull_progress_never_confuses_queued_or_verified_with_saved() {
    use crate::pull::Pull;
    let show =
        |state| Pull::for_test(json!({"state":state,"received":68,"total":100})).message(false);
    assert_eq!(show("transferring").as_deref(), Some("正在接收"));
    let pull = Pull::for_test(json!({"state":"transferring","received":68,"total":100}));
    assert_eq!(pull.progress(), Some(68));
    assert_eq!(
        show("completed").as_deref(),
        Some("获取完成，已保存到「我的文件」")
    );
    for state in [
        "queued",
        "waiting",
        "verifying",
        "failed",
        "cancelled",
        "storageFailed",
        "noSelection",
    ] {
        assert_ne!(show(state), show("completed"));
    }
    assert_ne!(show("denied"), show("noSelection"));
    let issues: std::collections::HashSet<_> = [
        "noSelection",
        "multiple",
        "notFile",
        "tooLarge",
        "unreadable",
        "unavailable",
    ]
    .map(show)
    .into_iter()
    .collect();
    assert_eq!(issues.len(), 6);
}

#[test]
fn text_replies_cannot_complete_file_requests() {
    for kind in [Kind::Copy, Kind::Send] {
        let mut exchange = waiting(kind);
        for status in ["queued", "completed"] {
            let reply = json!({"requestId":"request","status":status});
            assert!(!exchange.receive("computer", &reply, 1, |_| true));
        }
        assert!(exchange.pending.is_some());
    }
}

#[test]
fn send_does_not_accept_text_or_late_success() {
    let mut x = waiting(Kind::Send);
    assert!(!x.receive(
        "computer",
        &json!({"requestId":"request","status":"copied","text":"x"}),
        20,
        |_| true
    ));
    assert!(!x.receive(
        "computer",
        &json!({"requestId":"request","status":"written"}),
        400,
        |_| true
    ));
    x.expire(401);
    assert_eq!(x.status, Some(Status::Timeout));
}

#[test]
fn plain_text_is_bounded_by_utf8_bytes() {
    for text in ["", "  ", "a\0b", &"中".repeat(342)] {
        assert!(!valid_text(text));
    }
    assert!(valid_text(&"a".repeat(1024)));
}

#[test]
fn one_computer_needs_no_picker_but_never_switches_automatically() {
    use crate::page::Page;
    use synra_plugin_sdk::{DeviceKind, DevicePlatform, DeviceTarget};
    let desktop = |name: &str| DeviceTarget {
        id: name.to_owned(),
        name: name.to_owned(),
        kind: DeviceKind::Desktop,
        platform: DevicePlatform::Desktop,
        online: true,
    };
    let mut page = Page::new(7, true, true);
    page.update(Ok(vec![desktop("home"), desktop("work")]));
    assert!(!page.mobile_tree().nodes.iter().any(|n| n.id == 20));
    let mut page = Page::new(8, true, true);
    page.update(Ok(vec![desktop("home")]));
    assert_eq!(
        page.mobile_tree()
            .nodes
            .iter()
            .filter(|n| matches!(n.id, 2 | 20..=23))
            .map(|n| n.id)
            .collect::<Vec<_>>(),
        [2, 20, 21, 22, 23]
    );
    page.exchange = waiting(Kind::Copy);
    page.update(Err(synra_plugin_sdk::devices::RosterError::Unavailable));
    assert!(page.exchange.pending.is_some());
    assert!(page.mobile_tree().nodes.iter().any(|n| n.id == 29));
    page.update(Ok(vec![desktop("home")]));
    assert!(page.exchange.pending.is_some());
    page.update(Ok(vec![desktop("work")]));
    assert!(page.exchange.pending.is_none());
    assert!(!page.mobile_tree().nodes.iter().any(|n| n.id == 20));
}

#[test]
fn local_write_failure_never_reports_success() {
    let mut x = waiting(Kind::Copy);
    let body = json!({"requestId":"request","status":"copied","text":"test"});
    assert!(x.receive("computer", &body, 10, |_| false));
    assert_eq!(x.status, Some(Status::Failed));
    assert!(!x.receive("computer", &body, 11, |_| true));
}

#[test]
fn preview_wait_extends_the_original_deadline_only_once() {
    let mut x = waiting(Kind::Copy);
    let body = json!({"requestId":"request","status":"review"});
    assert!(x.receive("computer", &body, 300, |_| false));
    assert!(x.receive("computer", &body, 600, |_| false));
    x.expire(34_400);
    assert_eq!(x.status, Some(Status::Timeout));
}
