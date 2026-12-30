use ambust::{build_app, build_state, demo, models::AppState};
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

// Every fixture has a separate in-memory database, including the demo accounts.
async fn setup() -> (AppState, Router) {
    let mut config = demo::config();
    config.database_url = "sqlite::memory:".to_string();
    config.upload_dir = std::env::temp_dir().join("ambust-flow-tests");
    let state = build_state(config).await.unwrap();
    demo::seed(&state.pool).await.unwrap();
    let app = build_app(state.clone());
    (state, app)
}

struct Client {
    app: Router,
    cookie: String,
    csrf: String,
}

impl Client {
    async fn new(app: &Router) -> Self {
        let mut client = Self {
            app: app.clone(),
            cookie: String::new(),
            csrf: String::new(),
        };
        let (_, csrf) = client.send("GET", "/auth/csrf", Value::Null).await;
        client.csrf = csrf["csrf_token"].as_str().unwrap().to_owned();
        client.cookie = format!("ambust_csrf={}", client.csrf);
        client
    }

    async fn send(&mut self, method: &str, path: &str, body: Value) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api{path}"))
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::COOKIE, &self.cookie)
            .header("X-CSRF-Token", &self.csrf)
            .body(Body::from(body.to_string()))
            .unwrap();
        let res = self.app.clone().oneshot(request).await.unwrap();
        let status = res.status();
        let cookies = res
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .map(|v| v.to_str().unwrap().split(';').next().unwrap())
            .collect::<Vec<_>>()
            .join("; ");
        let value: Value =
            serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
        if cookies.contains("ambust_session=") {
            self.cookie = cookies;
            self.csrf = value["csrf_token"].as_str().unwrap().to_owned();
        }
        (status, value)
    }

    async fn login(&mut self, name: &str, otp: Option<String>) -> StatusCode {
        self.send(
            "POST",
            "/auth/login",
            json!({"email":format!("{name}@ambust.test"),"password":"AmbustDemo26","otp":otp}),
        )
        .await
        .0
    }
}

#[tokio::test]
async fn checkout_matches_two_shop_estimate_and_rejects_invalid_input() {
    let (_state, app) = setup().await;
    let mut buyer = Client::new(&app).await;
    assert_eq!(buyer.login("pembeli", None).await, StatusCode::OK);
    for item in [
        json!({"product_id":"demo-1","quantity":2}),
        json!({"product_id":"demo-4","quantity":1,"variant_id":"AMB-001-0"}),
    ] {
        assert_eq!(
            buyer.send("POST", "/cart", item).await.0,
            StatusCode::BAD_REQUEST
        );
    }
    for item in [
        json!({"product_id":"demo-1","quantity":2,"variant_id":"AMB-001-0"}),
        json!({"product_id":"demo-4","quantity":1}),
    ] {
        assert_eq!(buyer.send("POST", "/cart", item).await.0, StatusCode::OK);
    }
    let mut checkout = json!({"shipping_address":"Alamat uji Medan","courier":"JNE Reguler","payment_method":"E-Wallet","shipping_cost":0,"voucher_code":"AMBUST50"});
    assert_eq!(
        buyer.send("POST", "/checkout", checkout.clone()).await.0,
        StatusCode::BAD_REQUEST
    );
    checkout["shipping_cost"] = json!(15000);
    let (status, result) = buyer.send("POST", "/checkout", checkout).await;
    assert_eq!(status, StatusCode::OK);
    let orders = result["orders"].as_array().unwrap();
    assert_eq!(orders.len(), 2);
    assert_eq!(
        orders
            .iter()
            .map(|o| o["total_amount"].as_i64().unwrap())
            .sum::<i64>(),
        1027000
    );
    let path = format!("/orders/{}/confirm", orders[0]["id"].as_str().unwrap());
    assert_eq!(
        buyer
            .send("POST", &path, json!({"rating":5,"review":"Belum dikirim"}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test]
async fn support_is_private_and_suspension_revokes_session() {
    let (state, app) = setup().await;
    let mut buyer = Client::new(&app).await;
    let mut seller = Client::new(&app).await;
    let mut admin = Client::new(&app).await;
    assert_eq!(buyer.login("pembeli", None).await, StatusCode::OK);
    assert_eq!(seller.login("penjual", None).await, StatusCode::OK);
    assert_eq!(
        buyer
            .send(
                "POST",
                "/support",
                json!({"text":"Cek resi","buyer":"penjual"})
            )
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        seller
            .send("GET", "/support?buyer=pembeli", Value::Null)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        buyer.send("GET", "/support/inbox", Value::Null).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(admin.login("admin", None).await, StatusCode::UNAUTHORIZED);
    let secret: String = sqlx::query_scalar("SELECT two_fa_code FROM users WHERE id='admin'")
        .fetch_one(&state.pool)
        .await
        .unwrap();
    let key = totp_rs::Secret::Encoded(secret).to_bytes().unwrap();
    let totp = totp_rs::TOTP::new(totp_rs::Algorithm::SHA1, 6, 0, 30, key).unwrap();
    let otp = totp.generate_current().unwrap();
    assert_eq!(
        admin.login("admin", Some(otp.clone())).await,
        StatusCode::OK
    );
    let mut replay = Client::new(&app).await;
    assert_eq!(
        replay.login("admin", Some(otp)).await,
        StatusCode::UNAUTHORIZED
    );
    let (_, inbox) = admin.send("GET", "/support/inbox", Value::Null).await;
    assert_eq!(inbox[0]["id"], "pembeli");
    assert_eq!(
        admin
            .send("PATCH", "/admin/users/penjual", json!({"active":false}))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        seller.send("GET", "/auth/me", Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
    let (_, items) = buyer
        .send("GET", "/products?category=Elektronik", Value::Null)
        .await;
    assert_eq!(items["total"], 0);
}

#[tokio::test]
async fn recovery_token_is_single_use_and_invalidates_old_sessions() {
    use sha2::{Digest, Sha256};
    let (state, app) = setup().await;
    let mut buyer = Client::new(&app).await;
    assert_eq!(buyer.login("pembeli", None).await, StatusCode::OK);
    let mut other = Client::new(&app).await;
    let token = Uuid::new_v4().simple().to_string();
    let reset = json!({"code":token,"password":"AkunBaru2026"});
    for (expiry, expected) in [(-1, StatusCode::BAD_REQUEST), (900, StatusCode::OK)] {
        sqlx::query("INSERT OR REPLACE INTO recovery_codes VALUES ('pembeli',?,?)")
            .bind(hex::encode(Sha256::digest(&token)))
            .bind(chrono::Utc::now().timestamp() + expiry)
            .execute(&state.pool)
            .await
            .unwrap();
        assert_eq!(
            other.send("POST", "/auth/reset", reset.clone()).await.0,
            expected
        );
    }
    assert_eq!(
        buyer.send("GET", "/auth/me", Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        other.send("POST", "/auth/reset", reset).await.0,
        StatusCode::BAD_REQUEST
    );
}
