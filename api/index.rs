use tower::ServiceBuilder;
use vercel_runtime::Error;
use vercel_runtime::axum::VercelLayer;

#[tokio::main]
async fn main() -> Result<(), Error> {
    let app = ling::app();

    // Local development: `LOCAL_API_PORT=3001 cargo run` serves the API directly;
    // Vite proxies /api to it.
    if let Ok(port) = std::env::var("LOCAL_API_PORT") {
        let addr = format!("127.0.0.1:{port}");
        let listener = tokio::net::TcpListener::bind(&addr).await?;
        println!("ling api listening on http://{addr}");
        axum::serve(listener, app).await?;
        return Ok(());
    }

    // VercelLayer drops the per-request runtime state, so put it back into the request
    // extensions; `run_after` uses it for waitUntil (background work after the response).
    let vercel = ServiceBuilder::new().layer(VercelLayer::new()).service(app);
    let service = tower::service_fn(
        move |(state, mut req): (vercel_runtime::AppState, vercel_runtime::Request)| {
            req.extensions_mut().insert(state.clone());
            let mut svc = vercel.clone();
            async move { tower::Service::call(&mut svc, (state, req)).await }
        },
    );
    vercel_runtime::run(service).await
}
