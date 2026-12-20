#[cfg(feature = "forbidden-api")]
pub use ostiary::app_client::AppConnection;
pub use ostiary::wire::{AppHostMessage, AppMessage, BrowserChallenge};

#[cfg(test)]
mod tests {
    use ostiary::app_admission::AppHello;
    use ostiary::frame::read_cbor_message;

    #[test]
    fn installed_hello_decodes_from_native_endian_reference_frame() {
        let body = b"\xa3\x63app\x69turnstone\x65route\x67custody\x66schema\x78\x23mere.graphshell/app-broker-hello/v2";
        let mut frame = (body.len() as u32).to_ne_bytes().to_vec();
        frame.extend_from_slice(body);
        let hello: AppHello = read_cbor_message(&mut frame.as_slice()).unwrap().unwrap();
        let request = hello.accept().unwrap();
        assert_eq!(request.route.as_str(), "custody");
    }
}
