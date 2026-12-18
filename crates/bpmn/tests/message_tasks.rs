use bpm_engine_bpmn::{parse, ParseError};

#[test]
fn report_unsupported_message_tasks_at_their_source() {
    for kind in ["receiveTask", "sendTask"] {
        let task = format!(r#"<{kind} id="Payment"/>"#);
        for body in [
            task.clone(),
            format!(r#"<subProcess id="Order">{task}</subProcess>"#),
        ] {
            let xml = format!(
                r#"<definitions xmlns="http://www.omg.org/spec/BPMN/20100524/MODEL">
                    <process id="Checkout">{body}</process>
                </definitions>"#
            );
            let Err(ParseError::UnknownElement(detail)) = parse(&xml) else {
                panic!("expected an unsupported element for {body}");
            };
            assert!(detail.contains(kind) && detail.contains("Payment"));
        }
    }
}

#[test]
fn extension_metadata_is_not_an_executable_task() {
    let xml = r#"<definitions xmlns:ext="urn:vendor">
        <process id="Checkout">
            <extensionElements><ext:sendTask/></extensionElements>
            <ext:receiveTask/>
            <startEvent id="Start"/>
        </process>
    </definitions>"#;
    assert!(parse(xml).unwrap().flow_nodes.contains_key("Start"));
}
