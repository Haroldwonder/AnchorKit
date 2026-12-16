//! Exercises the transport and callback-verification layers through the public
//! crate API only (issues #1655 and #1656).
#![cfg(feature = "std")]

use anchorkit::{
    verify_anchor_callback_at, AnchorTransport, CallbackError, Error, HealthStatus, MockTransport,
    TransportRequest, TransportResponse,
};
use soroban_sdk::{testutils::Address as _, Address, Env, String};

fn health_request(env: &Env) -> TransportRequest {
    TransportRequest::CheckHealth {
        endpoint: String::from_str(env, "https://anchor.example.com"),
    }
}

#[test]
fn mock_transport_is_usable_as_a_trait_object() {
    let env = Env::default();
    let response = TransportResponse::Health(HealthStatus {
        anchor: Address::generate(&env),
        latency_ms: 50,
        failure_count: 0,
        availability_percent: 9999,
    });
    let mut mock = MockTransport::new();
    mock.add_response(health_request(&env), response.clone());

    let transport: &mut dyn AnchorTransport = &mut mock;
    assert!(transport.is_available());
    assert_eq!(transport.send_request(&env, health_request(&env)), Ok(response));
}

#[test]
fn mock_transport_enforces_timeouts() {
    let env = Env::default();
    let mut transport = MockTransport::new();
    transport.set_simulate_timeout(true, 15);
    assert_eq!(
        transport.send_request_with_timeout(&env, health_request(&env), 10),
        Err(Error::transport_timeout())
    );
}

#[test]
fn anchor_callbacks_are_verified_through_the_public_api() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/anchor_callback.json")).unwrap();
    let field = |name: &str| fixture[name].as_str().unwrap();
    let headers = [("Signature", field("signature")), ("Timestamp", field("timestamp"))];
    let now = field("timestamp").parse::<u64>().unwrap() + 60;

    let verify = |body: &[u8]| {
        verify_anchor_callback_at(&headers, body, field("signing_key"), 300, now)
    };
    assert_eq!(verify(field("body").as_bytes()), Ok(()));
    assert_eq!(verify(b"tampered"), Err(CallbackError::InvalidSignature));
}

#[cfg(feature = "otel")]
#[test]
fn otel_transport_delegates_to_the_inner_transport() {
    use anchorkit::transport::otel::OtelTransport;

    let env = Env::default();
    let mut transport = OtelTransport::new(MockTransport::new());
    assert_eq!(
        transport.send_request(&env, health_request(&env)),
        Err(Error::endpoint_not_found())
    );
    assert_eq!(transport.inner().get_call_count(), 1);
}
