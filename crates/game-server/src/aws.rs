//! Shared AWS client setup for the Lambda and the local gateway.
//!
//! Locally, `scripts/emulator.sh env` sets `AWS_ENDPOINT_URL` and friends,
//! and the SDK sends every call to AWS Emulator. On Lambda they are unset.
use aws_config::BehaviorVersion;

pub async fn dynamodb_client() -> aws_sdk_dynamodb::Client {
    let cfg = aws_config::defaults(BehaviorVersion::latest()).load().await;
    aws_sdk_dynamodb::Client::new(&cfg)
}

pub fn table_name() -> String {
    std::env::var("TABLE_NAME").unwrap_or_else(|_| "uttt-local".to_string())
}
