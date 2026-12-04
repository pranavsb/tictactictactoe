//! AWS Lambda entry point. API Gateway WebSocket routes `$connect`,
//! `$disconnect` and `$default` all invoke this function.
use anyhow::{Context, Result};
use aws_lambda_events::apigw::{ApiGatewayProxyResponse, ApiGatewayWebsocketProxyRequest};
use aws_sdk_apigatewaymanagement::primitives::Blob;
use game_server::protocol::ServerMsg;
use game_server::store::Store;
use game_server::{App, Event, Outbox, Route};
use lambda_runtime::{run, service_fn, LambdaEvent};

/// Posts frames back through the API Gateway management API.
struct GatewayOutbox {
    client: aws_sdk_apigatewaymanagement::Client,
}

impl Outbox for GatewayOutbox {
    async fn send(&self, conn: &str, msg: &ServerMsg) -> Result<()> {
        let body = serde_json::to_vec(msg)?;
        self.client
            .post_to_connection()
            .connection_id(conn)
            .data(Blob::new(body))
            .send()
            .await
            .context("post_to_connection")?;
        Ok(())
    }
}

#[tokio::main]
async fn main() -> Result<(), lambda_runtime::Error> {
    tracing_subscriber::fmt().json().with_env_filter("info").without_time().init();
    let sdk = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
    let store = Store::new(game_server::aws::dynamodb_client().await, game_server::aws::table_name());
    let sdk = &sdk;
    let store = &store;
    run(service_fn(move |ev: LambdaEvent<ApiGatewayWebsocketProxyRequest>| async move {
        let ctx = &ev.payload.request_context;
        let conn = ctx.connection_id.clone().context("no connection id")?;
        let route = match ctx.route_key.as_deref() {
            Some("$connect") => Route::Connect,
            Some("$disconnect") => Route::Disconnect,
            _ => Route::Default,
        };
        let endpoint = format!(
            "https://{}/{}",
            ctx.domain_name.as_deref().context("no domain")?,
            ctx.stage.as_deref().context("no stage")?
        );
        let mgmt = aws_sdk_apigatewaymanagement::config::Builder::from(sdk).endpoint_url(endpoint).build();
        let app = App {
            store: store.clone(),
            outbox: GatewayOutbox { client: aws_sdk_apigatewaymanagement::Client::from_conf(mgmt) },
            clock: game_server::now_secs,
        };
        app.handle(Event { route, conn: &conn, body: ev.payload.body.as_deref() }).await?;
        let mut resp = ApiGatewayProxyResponse::default();
        resp.status_code = 200;
        Ok::<_, lambda_runtime::Error>(resp)
    }))
    .await
}
