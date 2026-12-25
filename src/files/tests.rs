use super::*;

#[test]
fn lost_peer_can_be_forgotten_but_another_peer_cannot_cancel_its_job() {
    let mut files = Files {
        job: Some(("lost".into(), TransferId::from_saved("job".into()))),
        ..Default::default()
    };
    let mut nodes = Vec::new();
    files.render(&mut nodes, "desk", false, false, None);
    assert!(nodes.iter().any(|n| n.id == 28));
    assert!(files.cancel("desk").is_err());
    assert!(files.forget().is_ok());
    assert!(files.job.is_none());
}

#[test]
fn unavailable_progress_retains_the_original_job_until_a_terminal_update() {
    for end in ["completed", "failed", "cancelled", "unconfirmed"] {
        let mut files = Files {
            job: Some(("desk".into(), TransferId::from_saved("job".into()))),
            ..Default::default()
        };
        for status in [None, Some("newPhase"), Some("transferring")] {
            let mut nodes = Vec::new();
            files.render(
                &mut nodes,
                "desk",
                false,
                false,
                status
                    .map(|state| serde_json::json!({"state":state}))
                    .as_ref(),
            );
            assert!(nodes.iter().any(|n| n.id == 25));
            assert!(!nodes.iter().any(|n| n.id == 23));
            assert!(files.cancel("other").is_err());
            assert_eq!(files.job.as_ref().map(|j| j.1.as_str()), Some("job"));
        }
        let mut nodes = Vec::new();
        files.render(
            &mut nodes,
            "desk",
            false,
            false,
            Some(&serde_json::json!({"state":end})),
        );
        assert!(files.job.is_none());
        assert!(nodes.iter().any(|n| n.id == 23));
    }
}

#[test]
fn progress_requires_acknowledged_bytes_and_a_nonzero_total() {
    use serde_json::json;
    for (state, ack, total, expected) in [
        ("queued", 5, 10, None),
        ("transferring", 0, 0, None),
        ("transferring", 2, 3, Some(66)),
        ("transferring", 11, 10, Some(100)),
        ("completed", 10, 10, None),
    ] {
        assert_eq!(
            percent(
                &json!({"state":state,"acknowledged":ack,"total":total}),
                "acknowledged"
            ),
            expected
        );
    }
}
