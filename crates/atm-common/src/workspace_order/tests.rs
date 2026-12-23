//! The order is a list of workspace IDs in config, what isn't one left out; `.order.json` is read to be moved.

use super::WorkspaceOrder;
use crate::{ConfigValues, WorkspaceId};

fn w(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

#[test]
fn the_order_is_written_as_a_list_and_read_back() {
    let order = WorkspaceOrder::of(&[w("work"), w("default")]);
    let written = order.to_config();
    assert_eq!(written.to_text(), "order.0 = work\norder.1 = default\n");
    assert_eq!(WorkspaceOrder::from_config(&written), order);
    assert!(WorkspaceOrder::default().to_config().is_empty());
}

#[test]
fn what_isnt_a_workspace_id_is_left_out() {
    let values =
        ConfigValues::of(&[("order.0", ".x"), ("order.1", "lab"), ("other", "y")]).unwrap();
    assert_eq!(
        WorkspaceOrder::from_config(&values).workspaces(),
        [w("lab")]
    );
}

#[test]
fn a_json_file_is_read_to_be_moved() {
    let read =
        WorkspaceOrder::from_json(r#"{"version": 1, "order": ["work", 3, ".x", "default"]}"#);
    assert_eq!(read.workspaces(), [w("work"), w("default")]);
    for nothing in ["[]", "null", r#"{"order": "all"}"#, "not json"] {
        assert_eq!(
            WorkspaceOrder::from_json(nothing),
            WorkspaceOrder::default(),
            "{nothing}"
        );
    }
}
