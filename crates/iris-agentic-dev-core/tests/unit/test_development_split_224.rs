//! #224: some IRIS versions (2026.3 among them) split `%Development` into a resource per path.
//! The messages a refused account gets name both the old resource and the split one. What each
//! kind of instance needs is measured by `test_development_split_224_live`.

use iris_agentic_dev_core::tools::exec::MarkerError;

#[test]
fn the_terminal_denied_message_names_the_split_resource_too() {
    let m = MarkerError::TerminalDenied.message(Some("iadsvc"));
    assert!(m.contains("%Development:USE"), "{m}");
    assert!(m.contains("%Development_Shell:USE"), "{m}");
    assert!(m.contains("where IRIS splits it"), "{m}");
}
