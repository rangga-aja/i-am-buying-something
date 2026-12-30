use ambust::{build_app, build_state, config::AppConfig};
use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use uuid::Uuid;

struct TestEnv {
    app: Router,
    db_path: std::path::PathBuf,
    upload_dir: std::path::PathBuf,
}

impl Drop for TestEnv {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.db_path);
        let _ = std::fs::remove_file(format!("{}-wal", self.db_path.display()));
        let _ = std::fs::remove_file(format!("{}-shm", self.db_path.display()));
        let _ = std::fs::remove_dir_all(&self.upload_dir);
    }
}

async fn setup_test_env() -> TestEnv {
    let uid = Uuid::new_v4().simple().to_string();
    let base = std::env::temp_dir().join(format!("ambust_test_{}", uid));
    let upload_dir = base.join("uploads");
    let db_path = base.join("test.db");
    std::fs::create_dir_all(&upload_dir).unwrap();

    let cfg = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_url: format!("sqlite:{}", db_path.display()),
        session_secret: "test_secret_key_that_is_at_least_32_bytes_long".to_string(),
        upload_dir: upload_dir.clone(),
        app_base_url: "http://localhost:3000".to_string(),
        admin_bootstrap_email: Some("admin-test@example.com".to_string()),
        admin_bootstrap_password: Some("SuperSecurePass123".to_string()),
    };

    let state = build_state(cfg).await.expect("build_state");
    let app = build_app(state);
    TestEnv {
        app,
        db_path,
        upload_dir,
    }
}

fn extract_cookies(headers: &axum::http::HeaderMap) -> (Option<String>, Option<String>) {
    let mut sess = None;
    let mut csrf = None;
    for val in headers.get_all(header::SET_COOKIE) {
        if let Ok(s) = val.to_str() {
            let kv = s.split(';').next().unwrap_or("");
            if kv.starts_with("ambust_session=") {
                sess = Some(kv.to_string());
            } else if kv.starts_with("ambust_csrf=") {
                csrf = Some(kv.trim_start_matches("ambust_csrf=").to_string());
            }
        }
    }
    (sess, csrf)
}

async fn body_json(resp: axum::response::Response) -> Value {
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}))
}

async fn get_preauth_csrf(app: &Router) -> (String, String) {
    let resp = app
        .clone()
        .oneshot(Request::builder().uri("/api/auth/csrf").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let (_, csrf_val) = extract_cookies(resp.headers());
    let token = csrf_val.expect("csrf cookie");
    (format!("ambust_csrf={}", token), token)
}

async fn register_and_cookie(
    app: &Router,
    name: &str,
    email: &str,
    role: &str,
    shop_name: Option<&str>,
) -> (String, String) {
    let (pre_cookie, pre_csrf) = get_preauth_csrf(app).await;
    let payload = json!({
        "name": name,
        "email": email,
        "password": "Password123!",
        "role": role,
        "shop_name": shop_name,
        "shop_city": "Bandung"
    });
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/register")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, pre_cookie)
                .header("X-CSRF-Token", pre_csrf)
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let (sess_kv, csrf_val) = extract_cookies(resp.headers());
    let cookie = format!("{}; ambust_csrf={}", sess_kv.unwrap(), csrf_val.as_ref().unwrap());
    (cookie, csrf_val.unwrap())
}

async fn login_and_cookie(app: &Router, email: &str, password: &str) -> (StatusCode, String, String) {
    let (pre_cookie, pre_csrf) = get_preauth_csrf(app).await;
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/login")
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, pre_cookie)
                .header("X-CSRF-Token", pre_csrf)
                .body(Body::from(json!({ "email": email, "password": password }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let (sess_kv, csrf_val) = extract_cookies(resp.headers());
    let cookie = if let (Some(s), Some(c)) = (sess_kv, &csrf_val) {
        format!("{}; ambust_csrf={}", s, c)
    } else {
        String::new()
    };
    (status, cookie, csrf_val.unwrap_or_default())
}

fn multipart_body(boundary: &str, filename: &str, bytes: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{}\"\r\nContent-Type: application/octet-stream\r\n\r\n",
            boundary, filename
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{}--\r\n", boundary).as_bytes());
    body
}

#[tokio::test]
async fn test_healthz_and_security_headers() {
    let env = setup_test_env().await;
    let resp = env
        .app
        .clone()
        .oneshot(Request::builder().uri("/healthz").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers().get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
        "nosniff"
    );
    assert_eq!(resp.headers().get(header::X_FRAME_OPTIONS).unwrap(), "DENY");
    assert!(resp.headers().contains_key("content-security-policy"));
    let body = body_json(resp).await;
    assert_eq!(body["status"], "ok");
    assert_eq!(body["db"], "ok");
}

#[tokio::test]
async fn test_auth_csrf_rate_limit_and_logout() {
    let env = setup_test_env().await;

    // 1. Bootstrapped admin can log in
    let (status, admin_cookie, admin_csrf) =
        login_and_cookie(&env.app, "admin-test@example.com", "SuperSecurePass123").await;
    assert_eq!(status, StatusCode::OK);
    assert!(admin_cookie.contains("ambust_session="));

    // 2. Missing CSRF header is rejected (403)
    let resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // 3. Logout with valid CSRF invalidates DB session
    let resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/auth/logout")
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    // Reusing old cookie fails with 401
    let resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/auth/me")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);

    // 4. Rate limiting triggers 429 after 15 login requests from same IP (1 admin login + 14 failed = 15)
    for i in 0..14 {
        let (st, _, _) = login_and_cookie(&env.app, "nobody@example.com", "WrongPass123").await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "attempt {}", i);
    }
    let (st_limited, _, _) = login_and_cookie(&env.app, "nobody@example.com", "WrongPass123").await;
    assert_eq!(st_limited, StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn test_rbac_ownership_and_image_upload() {
    let env = setup_test_env().await;
    let (_, admin_cookie, admin_csrf) =
        login_and_cookie(&env.app, "admin-test@example.com", "SuperSecurePass123").await;

    let (buyer_cookie, buyer_csrf) =
        register_and_cookie(&env.app, "Budi Pembeli", "buyer@example.com", "buyer", None).await;
    let (seller1_cookie, seller1_csrf) = register_and_cookie(
        &env.app,
        "Siti UMKM",
        "seller1@example.com",
        "seller",
        Some("Toko Satu"),
    )
    .await;
    let (seller2_cookie, seller2_csrf) = register_and_cookie(
        &env.app,
        "Andi UMKM",
        "seller2@example.com",
        "seller",
        Some("Toko Dua"),
    )
    .await;

    // Buyer blocked from Seller & Admin endpoints
    let resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/seller/dashboard")
                .header(header::COOKIE, &buyer_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    let resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/health")
                .header(header::COOKIE, &buyer_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // Invalid image bytes rejected (400)
    let boundary = "ambusttestboundary";
    let bad_body = multipart_body(boundary, "evil.png", b"NOT_A_REAL_PNG_FILE");
    let resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/uploads")
                .header(header::COOKIE, &seller1_cookie)
                .header("X-CSRF-Token", &seller1_csrf)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={}", boundary),
                )
                .body(Body::from(bad_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::BAD_REQUEST);

    // Oversized (>2 MB) PNG header rejected
    let mut big_png = vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];
    big_png.resize(2 * 1024 * 1024 + 128, 0u8);
    let big_body = multipart_body(boundary, "big.png", &big_png);
    let big_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/uploads")
                .header(header::COOKIE, &seller1_cookie)
                .header("X-CSRF-Token", &seller1_csrf)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={}", boundary),
                )
                .body(Body::from(big_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(big_resp.status(), StatusCode::BAD_REQUEST);

    // Valid PNG image succeeds (200) and is retrievable at /uploads/...
    let valid_png: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xDE,
    ];
    let good_body = multipart_body(boundary, "foto.png", valid_png);
    let resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/uploads")
                .header(header::COOKIE, &seller1_cookie)
                .header("X-CSRF-Token", &seller1_csrf)
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={}", boundary),
                )
                .body(Body::from(good_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let up_json = body_json(resp).await;
    let image_url = up_json["url"].as_str().unwrap().to_string();
    assert!(image_url.starts_with("/uploads/"));

    // Unverified Seller1 cannot create product yet
    let prod_payload = json!({
        "name": "Kopi Gayo Asli",
        "sku": "GYO-001",
        "category": "Kebutuhan Harian",
        "price": 75000,
        "stock": 10,
        "description": "Kopi arabika murni",
        "meta_title": "Kopi Gayo Asli",
        "slug": "kopi-gayo-asli",
        "seo_keywords": "kopi, gayo",
        "image_url": image_url,
        "variants": []
    });
    let resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/seller/products")
                .header(header::COOKIE, &seller1_cookie)
                .header("X-CSRF-Token", &seller1_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(prod_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::FORBIDDEN);

    // Admin fetches moderation queue and verifies Toko Satu
    let mod_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/moderation")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(mod_resp.status(), StatusCode::OK);
    let mod_json = body_json(mod_resp).await;
    let shop1_id = mod_json["shops"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "Toko Satu")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let ver_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/admin/shops/{}/verify", shop1_id))
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "status": "verified", "revision_note": "OK" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ver_resp.status(), StatusCode::OK);

    // Verified Seller1 creates product
    let create_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/seller/products")
                .header(header::COOKIE, &seller1_cookie)
                .header("X-CSRF-Token", &seller1_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(prod_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(create_resp.status(), StatusCode::OK);
    let prod_id = body_json(create_resp).await["product"]["id"]
        .as_str()
        .unwrap()
        .to_string();

    // Seller2 cannot edit Seller1's product (404 ownership enforced)
    let hijack_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri(format!("/api/seller/products/{}", prod_id))
                .header(header::COOKIE, &seller2_cookie)
                .header("X-CSRF-Token", &seller2_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(prod_payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(hijack_resp.status(), StatusCode::NOT_FOUND);

    // Buyer adds 2 units to cart & checks out atomically
    let cart_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/cart")
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "product_id": prod_id, "quantity": 2 }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cart_resp.status(), StatusCode::OK);

    let co_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/checkout")
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "shipping_address": "Jl. Merdeka No. 10, Bandung",
                        "courier": "JNE Reguler (2-3 Hari)",
                        "shipping_cost": 15000,
                        "payment_method": "E-Wallet"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(co_resp.status(), StatusCode::OK);
    let co_json = body_json(co_resp).await;
    let order_id = co_json["orders"][0]["id"].as_str().unwrap().to_string();

    // Stock decremented from 10 -> 8
    let detail_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/products/{}", prod_id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(body_json(detail_resp).await["product"]["stock"], 8);

    // Seller updates stock to 25 via SKU
    let stk_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/seller/stock/scan")
                .header(header::COOKIE, &seller1_cookie)
                .header("X-CSRF-Token", &seller1_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "sku": "GYO-001", "new_stock": 25 }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stk_resp.status(), StatusCode::OK);
    assert_eq!(body_json(stk_resp).await["new_stock"], 25);

    // Seller ships order with tracking number
    let ship_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/seller/orders/{}", order_id))
                .header(header::COOKIE, &seller1_cookie)
                .header("X-CSRF-Token", &seller1_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "action": "ship", "tracking_number": "JNE-99887766" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ship_resp.status(), StatusCode::OK);

    // Buyer confirms delivery
    let conf_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/orders/{}/confirm", order_id))
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "rating": 5, "review": "Pengiriman cepat" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conf_resp.status(), StatusCode::OK);
}

#[tokio::test]
async fn new_ecommerce_features_end_to_end() {
    let env = setup_test_env().await;

    // Login Admin
    let (admin_status, admin_cookie, admin_csrf) = login_and_cookie(
        &env.app,
        "admin-test@example.com",
        "SuperSecurePass123",
    )
    .await;
    assert_eq!(admin_status, StatusCode::OK);

    // Register & Verify Seller
    let (seller_cookie, seller_csrf) = register_and_cookie(
        &env.app,
        "Seller Fitur",
        "seller-fitur@example.com",
        "seller",
        Some("Toko Kopi Awal"),
    )
    .await;
    let dash_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/seller/dashboard")
                .header(header::COOKIE, &seller_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let shop_id = body_json(dash_resp).await["shop"]["id"].as_str().unwrap().to_string();

    let v_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/admin/shops/{}/verify", shop_id))
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "status": "verified" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(v_resp.status(), StatusCode::OK);

    // Seller updates shop profile
    let upd_shop = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PUT")
                .uri("/api/seller/shop")
                .header(header::COOKIE, &seller_cookie)
                .header("X-CSRF-Token", &seller_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "name": "Roastery Nusantara",
                        "city": "Yogyakarta",
                        "description": "Kopi single origin segar."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(upd_shop.status(), StatusCode::OK);

    // Seller creates 2 products (one to sell, one to delete permanently)
    let p1_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/seller/products")
                .header(header::COOKIE, &seller_cookie)
                .header("X-CSRF-Token", &seller_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "name": "Kopi Toraja 200g",
                        "sku": "TOR-200",
                        "category": "Kebutuhan Harian",
                        "price": 100000,
                        "stock": 10,
                        "description": "Kopi arabika",
                        "meta_title": "Kopi Toraja",
                        "slug": "kopi-toraja-200g",
                        "seo_keywords": "kopi toraja",
                        "image_url": "/uploads/test.png",
                        "variants": []
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(p1_resp.status(), StatusCode::OK);
    let p1_id = body_json(p1_resp).await["product"]["id"].as_str().unwrap().to_string();

    let p2_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/seller/products")
                .header(header::COOKIE, &seller_cookie)
                .header("X-CSRF-Token", &seller_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "name": "Produk Hapus Uji",
                        "sku": "DEL-001",
                        "category": "Hobi",
                        "price": 50000,
                        "stock": 5,
                        "description": "Sementara",
                        "meta_title": "Hapus Uji",
                        "slug": "produk-hapus-uji",
                        "seo_keywords": "hapus",
                        "image_url": "/uploads/test.png",
                        "variants": []
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(p2_resp.status(), StatusCode::OK);
    let p2_id = body_json(p2_resp).await["product"]["id"].as_str().unwrap().to_string();

    // Delete unused product permanently
    let del_p2 = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/seller/products/{}", p2_id))
                .header(header::COOKIE, &seller_cookie)
                .header("X-CSRF-Token", &seller_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_p2.status(), StatusCode::OK);
    assert_eq!(body_json(del_p2).await["mode"], "deleted");

    // Public shop storefront
    let shop_pub = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/shops/{}", shop_id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(shop_pub.status(), StatusCode::OK);
    let shop_pub_json = body_json(shop_pub).await;
    assert_eq!(shop_pub_json["shop"]["name"], "Roastery Nusantara");
    assert_eq!(shop_pub_json["stats"]["total_products"], 1);

    // Seller creates shop voucher HEMAT10 (10%, quota 1)
    let vch_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/seller/vouchers")
                .header(header::COOKIE, &seller_cookie)
                .header("X-CSRF-Token", &seller_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "code": "HEMAT10",
                        "discount_type": "percent",
                        "discount_value": 10,
                        "min_spend": 50000,
                        "max_discount": 25000,
                        "quota": 1
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(vch_resp.status(), StatusCode::OK);

    // Admin creates platform voucher
    let av_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/vouchers")
                .header(header::COOKIE, &admin_cookie)
                .header("X-CSRF-Token", &admin_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "code": "GLOBAL5K",
                        "discount_type": "fixed",
                        "discount_value": 5000,
                        "min_spend": 10000,
                        "quota": 10
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(av_resp.status(), StatusCode::OK);

    // Register Buyer
    let (buyer_cookie, buyer_csrf) = register_and_cookie(
        &env.app,
        "Buyer Fitur",
        "buyer-fitur@example.com",
        "buyer",
        None,
    )
    .await;

    // Wishlist toggle ON
    let wl_on = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/wishlist/{}", p1_id))
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(wl_on.status(), StatusCode::OK);
    assert_eq!(body_json(wl_on).await["wishlisted"], true);

    // Saved address CRUD (with formula-like prefix to verify CSV neutralization)
    let addr_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/addresses")
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "label": "Rumah",
                        "recipient_name": "Buyer Fitur",
                        "phone": "081234567890",
                        "full_address": "Jl. Malioboro No. 123, Yogyakarta",
                        "is_default": true
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(addr_resp.status(), StatusCode::OK);

    // Add to cart
    let add_cart = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/cart")
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "product_id": p1_id, "quantity": 1 }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(add_cart.status(), StatusCode::OK);

    // Validate voucher HEMAT10 (10% of 100.000 = 10.000)
    let val_v = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/vouchers/validate")
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "code": "HEMAT10" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(val_v.status(), StatusCode::OK);
    assert_eq!(body_json(val_v).await["discount_amount"], 10000);

    // Checkout with voucher HEMAT10 (formula injection test in address)
    let co_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/checkout")
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "shipping_address": "=CMD|' /C calc'!A0 Jl. Malioboro 123",
                        "courier": "JNE Reguler",
                        "shipping_cost": 15000,
                        "payment_method": "E-Wallet",
                        "voucher_code": "HEMAT10"
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(co_resp.status(), StatusCode::OK);
    let co_json = body_json(co_resp).await;
    let order_id = co_json["orders"][0]["id"].as_str().unwrap().to_string();
    assert_eq!(co_json["orders"][0]["discount_amount"], 10000);
    assert_eq!(co_json["orders"][0]["total_amount"], 105000); // 100000 - 10000 + 15000

    // Quota exhausted -> second validate returns 409 Conflict
    let val_exhausted = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/vouchers/validate")
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "code": "HEMAT10", "subtotal": 100000 }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(val_exhausted.status(), StatusCode::CONFLICT);

    let ship_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("PATCH")
                .uri(format!("/api/seller/orders/{}", order_id))
                .header(header::COOKIE, &seller_cookie)
                .header("X-CSRF-Token", &seller_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "action": "ship", "tracking_number": "JNE-99887766" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(ship_resp.status(), StatusCode::OK);

    // Confirm order -> creates verified product review
    let conf_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/orders/{}/confirm", order_id))
                .header(header::COOKIE, &buyer_cookie)
                .header("X-CSRF-Token", &buyer_csrf)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "rating": 4, "review": "Mantap aromanya!" }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(conf_resp.status(), StatusCode::OK);

    // Verify product detail returns review & updated rating
    let prod_det = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/products/{}", p1_id))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let pd_json = body_json(prod_det).await;
    assert_eq!(pd_json["review_count"], 1);
    assert_eq!(pd_json["reviews"][0]["comment"], "Mantap aromanya!");
    assert_eq!(pd_json["product"]["rating"], 4.0);

    // Delete ordered product -> archives instead of hard-deleting
    let arc_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(format!("/api/seller/products/{}", p1_id))
                .header(header::COOKIE, &seller_cookie)
                .header("X-CSRF-Token", &seller_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(arc_resp.status(), StatusCode::OK);
    assert_eq!(body_json(arc_resp).await["mode"], "archived");

    // Verify seller CSV export + formula injection neutralization
    let csv_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/seller/orders/export")
                .header(header::COOKIE, &seller_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(csv_resp.status(), StatusCode::OK);
    assert!(csv_resp.headers()[header::CONTENT_TYPE]
        .to_str()
        .unwrap()
        .contains("text/csv"));
    let csv_body = String::from_utf8(
        csv_resp.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
    .unwrap();
    assert!(csv_body.contains("\"'=CMD"));
    assert!(csv_body.contains("HEMAT10"));

    // Admin CSV export
    let admin_csv = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/orders/export")
                .header(header::COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_csv.status(), StatusCode::OK);

    // Seller notifications (verified + new order + reviewed)
    let notif_resp = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/notifications")
                .header(header::COOKIE, &seller_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(notif_resp.status(), StatusCode::OK);
    let n_json = body_json(notif_resp).await;
    assert!(n_json["unread_count"].as_i64().unwrap() >= 3);

    // Mark all read
    let read_all = env
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/notifications/read-all")
                .header(header::COOKIE, &seller_cookie)
                .header("X-CSRF-Token", &seller_csrf)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(read_all.status(), StatusCode::OK);
    assert_eq!(body_json(read_all).await["unread_count"], 0);
}
