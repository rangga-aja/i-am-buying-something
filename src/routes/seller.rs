use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    models::{
        AppState, DisputeReturnRow, OrderItemRow, OrderRow, ProductRow, QrStockLogRow, ShopRow,
        VoucherRow,
    },
    routes::{
        create_notification, csv_escape, err_resp, internal_err, notify_admins, require_role,
        require_role_with_csrf, write_audit_log, ApiResult,
    },
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/dashboard", get(seller_dashboard))
        .route("/shop", put(update_shop_profile))
        .route("/products", get(list_seller_products).post(create_product))
        .route("/products/:id", put(update_product).delete(delete_product))
        .route("/vouchers", get(list_seller_vouchers).post(create_seller_voucher))
        .route("/vouchers/:id", delete(delete_seller_voucher))
        .route("/stock/scan", post(scan_qr_stock))
        .route("/stock/logs", get(list_stock_logs))
        .route("/orders", get(list_seller_orders))
        .route("/orders/export", get(export_seller_orders_csv))
        .route("/orders/:id", patch(process_seller_order))
        .route("/returns", get(list_seller_returns))
        .route("/returns/:id", patch(handle_seller_return))
}

async fn get_seller_shop(
    pool: &sqlx::SqlitePool,
    user_id: &str,
) -> Result<ShopRow, (StatusCode, Json<Value>)> {
    let shop: Option<ShopRow> = sqlx::query_as("SELECT * FROM shops WHERE owner_id = ?1 LIMIT 1")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(internal_err)?;

    shop.ok_or_else(|| {
        err_resp(
            StatusCode::NOT_FOUND,
            "Profil toko UMKM tidak ditemukan untuk akun ini.",
        )
    })
}

async fn seller_dashboard(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let revenue: i64 = sqlx::query_scalar(
        "SELECT COALESCE(SUM(total_amount), 0) FROM orders WHERE shop_id = ?1 AND payment_status = 'paid' AND order_status != 'dibatalkan'",
    )
    .bind(&shop.id)
    .fetch_one(&state.pool)
    .await
    .map_err(internal_err)?;

    let new_orders: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM orders WHERE shop_id = ?1 AND order_status IN ('diproses', 'menunggu_bayar')",
    )
    .bind(&shop.id)
    .fetch_one(&state.pool)
    .await
    .map_err(internal_err)?;

    let low_stock_products: Vec<ProductRow> = sqlx::query_as(
        "SELECT * FROM products WHERE shop_id = ?1 AND stock <= 15 ORDER BY stock ASC",
    )
    .bind(&shop.id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let total_products: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM products WHERE shop_id = ?1 AND status = 'active'")
            .bind(&shop.id)
            .fetch_one(&state.pool)
            .await
            .map_err(internal_err)?;

    let open_returns: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM disputes_returns WHERE shop_id = ?1 AND status = 'submitted'",
    )
    .bind(&shop.id)
    .fetch_one(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "shop": shop,
        "revenue": revenue,
        "new_orders": new_orders,
        "total_products": total_products,
        "open_returns": open_returns,
        "low_stock_products": low_stock_products
    })))
}

async fn list_seller_products(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let products: Vec<ProductRow> = sqlx::query_as(
        "SELECT * FROM products WHERE shop_id = ?1 ORDER BY updated_at DESC",
    )
    .bind(&shop.id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({ "products": products, "shop": shop })))
}

#[derive(Deserialize)]
pub struct VariantInput {
    pub character_option: String,
    pub side_option: Option<String>,
    pub stock: i64,
    #[serde(default)]
    pub price_delta: i64,
}

#[derive(Deserialize)]
pub struct SellerProductReq {
    pub name: String,
    pub sku: String,
    pub category: String,
    pub price: i64,
    pub stock: i64,
    pub description: String,
    pub meta_title: String,
    pub slug: String,
    pub seo_keywords: String,
    pub image_url: String,
    #[serde(default)]
    pub variants: Vec<VariantInput>,
}

async fn create_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SellerProductReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    if shop.verification_status != "verified" {
        return Err(err_resp(
            StatusCode::FORBIDDEN,
            "Toko Anda belum diverifikasi Admin Platform. Tunggu persetujuan sebelum menambah produk.",
        ));
    }

    if req.name.trim().len() < 3 {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Nama produk minimal 3 karakter."));
    }
    if req.sku.trim().len() < 3 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Kode SKU wajib diisi (min. 3 karakter).",
        ));
    }
    if req.price <= 0 {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Harga harus lebih dari Rp 0."));
    }
    if req.stock < 0 {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Stok tidak boleh negatif."));
    }
    if req.meta_title.trim().is_empty() || req.slug.trim().is_empty() {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Field SEO On-Page (Meta Title dan Slug URL) wajib diisi.",
        ));
    }
    let img = req.image_url.trim();
    if !img.starts_with("/uploads/") {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Wajib mengunggah foto produk (JPG, PNG, atau WebP) terlebih dahulu.",
        ));
    }

    let clean_slug = req
        .slug
        .trim()
        .to_lowercase()
        .replace(' ', "-");
    let clean_sku = req.sku.trim().to_uppercase();

    let exists: Option<String> = sqlx::query_scalar("SELECT id FROM products WHERE sku = ?1 OR slug = ?2")
        .bind(&clean_sku)
        .bind(&clean_slug)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    if exists.is_some() {
        return Err(err_resp(
            StatusCode::CONFLICT,
            "SKU atau Slug URL sudah digunakan produk lain.",
        ));
    }

    let prod_id = format!("prod-{}", Uuid::new_v4());
    let now_str = Utc::now().to_rfc3339();
    let imgs_json = json!([img]).to_string();
    let specs_json = json!([
        format!("SKU: {}", clean_sku),
        format!("Kategori: {}", req.category.trim()),
        format!("Dikirim dari: {}", shop.city)
    ])
    .to_string();

    let mut tx = state.pool.begin().await.map_err(internal_err)?;

    sqlx::query(
        "INSERT INTO products (id, shop_id, sku, name, category, price, stock, b2b_stock_expected, is_locked_oversell, rating, sold_count, description, specs_json, images_json, meta_title, slug, seo_keywords, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, 0, 5.0, 0, ?8, ?9, ?10, ?11, ?12, ?13, 'active', ?14, ?14)",
    )
    .bind(&prod_id)
    .bind(&shop.id)
    .bind(&clean_sku)
    .bind(req.name.trim())
    .bind(req.category.trim())
    .bind(req.price)
    .bind(req.stock)
    .bind(req.description.trim())
    .bind(specs_json)
    .bind(imgs_json)
    .bind(req.meta_title.trim())
    .bind(&clean_slug)
    .bind(req.seo_keywords.trim())
    .bind(&now_str)
    .execute(&mut *tx)
    .await
    .map_err(internal_err)?;

    for (idx, v) in req.variants.iter().enumerate() {
        if v.character_option.trim().is_empty() || v.stock < 0 {
            continue;
        }
        let vid = format!("var-{}", Uuid::new_v4());
        let side = v.side_option.as_deref().unwrap_or("").trim().to_string();
        let sku_var = format!("{}-V{}", clean_sku, idx + 1);
        sqlx::query(
            "INSERT INTO product_variants (id, product_id, character_option, side_option, sku_variant, stock, price_delta)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )
        .bind(&vid)
        .bind(&prod_id)
        .bind(v.character_option.trim())
        .bind(&side)
        .bind(&sku_var)
        .bind(v.stock)
        .bind(v.price_delta)
        .execute(&mut *tx)
        .await
        .map_err(internal_err)?;
    }

    tx.commit().await.map_err(internal_err)?;

    write_audit_log(
        &state.pool,
        Some(&session.user_id),
        "seller",
        "SELLER_CREATE_PRODUCT",
        "product",
        &prod_id,
        &format!("Menambahkan produk '{}' (SKU {})", req.name.trim(), clean_sku),
    )
    .await;

    let created: ProductRow = sqlx::query_as("SELECT * FROM products WHERE id = ?1")
        .bind(&prod_id)
        .fetch_one(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({
        "product": created,
        "message": "Produk baru & metadata SEO berhasil disimpan ke katalog Ambust."
    })))
}

async fn update_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<SellerProductReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let existing: Option<ProductRow> =
        sqlx::query_as("SELECT * FROM products WHERE id = ?1 AND shop_id = ?2")
            .bind(&id)
            .bind(&shop.id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

    let existing = match existing {
        Some(p) => p,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Produk toko tidak ditemukan.")),
    };

    if req.price <= 0 || req.stock < 0 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Harga harus > 0 dan stok >= 0.",
        ));
    }

    let imgs_json = if req.image_url.trim().starts_with("/uploads/") {
        json!([req.image_url.trim()]).to_string()
    } else {
        existing.images_json
    };

    let now_str = Utc::now().to_rfc3339();
    let clean_slug = req.slug.trim().to_lowercase().replace(' ', "-");

    sqlx::query(
        "UPDATE products SET name = ?1, category = ?2, price = ?3, stock = ?4, description = ?5, images_json = ?6, meta_title = ?7, slug = ?8, seo_keywords = ?9, updated_at = ?10 WHERE id = ?11 AND shop_id = ?12",
    )
    .bind(req.name.trim())
    .bind(req.category.trim())
    .bind(req.price)
    .bind(req.stock)
    .bind(req.description.trim())
    .bind(imgs_json)
    .bind(req.meta_title.trim())
    .bind(&clean_slug)
    .bind(req.seo_keywords.trim())
    .bind(&now_str)
    .bind(&id)
    .bind(&shop.id)
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    let updated: ProductRow = sqlx::query_as("SELECT * FROM products WHERE id = ?1")
        .bind(&id)
        .fetch_one(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({
        "product": updated,
        "message": "Produk & SEO On-Page berhasil diperbarui."
    })))
}

#[derive(Deserialize)]
pub struct QrStockScanReq {
    pub scan_method: Option<String>,
    pub sku: String,
    pub new_stock: i64,
    pub note: Option<String>,
}

async fn scan_qr_stock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<QrStockScanReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    if req.new_stock < 0 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Nilai stok baru harus >= 0.",
        ));
    }

    let sku_upper = req.sku.trim().to_uppercase();
    let product: Option<ProductRow> =
        sqlx::query_as("SELECT * FROM products WHERE UPPER(sku) = ?1 AND shop_id = ?2")
            .bind(&sku_upper)
            .bind(&shop.id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

    let product = match product {
        Some(p) => p,
        None => {
            return Err(err_resp(
                StatusCode::NOT_FOUND,
                format!("Kode SKU '{}' tidak ditemukan di toko Anda.", sku_upper),
            ));
        }
    };

    let now_str = Utc::now().to_rfc3339();
    let discrepancy = req.new_stock - product.b2b_stock_expected;

    sqlx::query("UPDATE products SET stock = ?1, updated_at = ?2 WHERE id = ?3 AND shop_id = ?4")
        .bind(req.new_stock)
        .bind(&now_str)
        .bind(&product.id)
        .bind(&shop.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    let log_id = format!("qrl-{}", Uuid::new_v4());
    let note = req
        .note
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Pembaruan stok SKU oleh Penjual".to_string());

    sqlx::query(
        "INSERT INTO qr_stock_logs (id, product_id, shop_id, actor_id, sku_scanned, scan_method, previous_stock, new_stock, b2b_discrepancy, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?11, ?6, ?7, ?8, ?9, ?10)",
    )
    .bind(&log_id)
    .bind(&product.id)
    .bind(&shop.id)
    .bind(&session.user_id)
    .bind(&sku_upper)
    .bind(product.stock)
    .bind(req.new_stock)
    .bind(discrepancy)
    .bind(&note)
    .bind(&now_str)
    .bind(if req.scan_method.as_deref() == Some("qr_camera") { "qr_camera" } else { "manual_sku" })
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "message": "Stok berhasil disinkronkan",
        "sku": sku_upper,
        "previous_stock": product.stock,
        "new_stock": req.new_stock,
        "b2b_discrepancy": discrepancy
    })))
}

async fn list_stock_logs(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let logs: Vec<QrStockLogRow> = sqlx::query_as(
        "SELECT * FROM qr_stock_logs WHERE shop_id = ?1 ORDER BY created_at DESC LIMIT 30",
    )
    .bind(&shop.id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({ "logs": logs })))
}

async fn list_seller_orders(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let orders: Vec<OrderRow> = sqlx::query_as(
        "SELECT * FROM orders WHERE shop_id = ?1 ORDER BY created_at DESC",
    )
    .bind(&shop.id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let mut result = Vec::new();
    for ord in orders {
        let items: Vec<OrderItemRow> = sqlx::query_as("SELECT * FROM order_items WHERE order_id = ?1")
            .bind(&ord.id)
            .fetch_all(&state.pool)
            .await
            .map_err(internal_err)?;
        let buyer_name: Option<String> = sqlx::query_scalar("SELECT name FROM users WHERE id = ?1")
            .bind(&ord.buyer_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

        result.push(json!({
            "order": ord,
            "items": items,
            "buyer_name": buyer_name.unwrap_or_else(|| "Pembeli".to_string())
        }));
    }

    Ok(Json(json!({ "orders": result })))
}

#[derive(Deserialize)]
pub struct ProcessOrderReq {
    pub action: String,
    pub tracking_number: Option<String>,
}

async fn process_seller_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(order_id): Path<String>,
    Json(req): Json<ProcessOrderReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let order: Option<OrderRow> =
        sqlx::query_as("SELECT * FROM orders WHERE id = ?1 AND shop_id = ?2")
            .bind(&order_id)
            .bind(&shop.id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

    let order = match order {
        Some(o) => o,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Pesanan toko tidak ditemukan.")),
    };

    let now_str = Utc::now().to_rfc3339();
    if order.order_status != "diproses" || order.payment_status != "paid" || order.escrow_status != "held" {
        return Err(err_resp(StatusCode::CONFLICT, "Status pembayaran atau pesanan tidak dapat diproses."));
    }
    if req.action == "ship" {
        let resi = req
            .tracking_number
            .as_deref()
            .unwrap_or("")
            .trim()
            .to_string();
        if resi.len() < 5 {
            return Err(err_resp(
                StatusCode::BAD_REQUEST,
                "Nomor resi pengiriman wajib diisi (minimal 5 karakter).",
            ));
        }

        sqlx::query(
            "UPDATE orders SET order_status = 'dikirim', tracking_number = ?1, updated_at = ?2 WHERE id = ?3 AND shop_id = ?4",
        )
        .bind(&resi)
        .bind(&now_str)
        .bind(&order.id)
        .bind(&shop.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

        create_notification(
            &state.pool,
            &order.buyer_id,
            "Pesanan Dikirim",
            &format!(
                "Pesanan {} telah dikirim oleh {} dengan resi {}.",
                order.order_code, shop.name, resi
            ),
            "success",
        )
        .await;

        return Ok(Json(json!({
            "message": format!("Pesanan {} dikonfirmasi & resi '{}' diterbitkan.", order.order_code, resi)
        })));
    } else if req.action == "cancel" {
        sqlx::query(
            "UPDATE orders SET order_status = 'dibatalkan', payment_status = 'refunded', escrow_status = 'refunded', updated_at = ?1 WHERE id = ?2 AND shop_id = ?3",
        )
        .bind(&now_str)
        .bind(&order.id)
        .bind(&shop.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

        create_notification(
            &state.pool,
            &order.buyer_id,
            "Pesanan Dibatalkan",
            &format!(
                "Pesanan {} dibatalkan oleh {} dan dana dikembalikan.",
                order.order_code, shop.name
            ),
            "info",
        )
        .await;

        return Ok(Json(json!({
            "message": "Pesanan dibatalkan & dana dikembalikan ke Pembeli."
        })));
    }

    Err(err_resp(StatusCode::BAD_REQUEST, "Aksi pesanan tidak dikenali."))
}

async fn list_seller_returns(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let returns: Vec<DisputeReturnRow> = sqlx::query_as(
        "SELECT * FROM disputes_returns WHERE shop_id = ?1 ORDER BY created_at DESC",
    )
    .bind(&shop.id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({ "returns": returns })))
}

#[derive(Deserialize)]
pub struct HandleReturnReq {
    pub action: String,
    pub note: String,
}

async fn handle_seller_return(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(return_id): Path<String>,
    Json(req): Json<HandleReturnReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let ret: Option<DisputeReturnRow> =
        sqlx::query_as("SELECT * FROM disputes_returns WHERE id = ?1 AND shop_id = ?2")
            .bind(&return_id)
            .bind(&shop.id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

    let ret = match ret {
        Some(r) => r,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Tiket komplain tidak ditemukan.")),
    };

    let now_str = Utc::now().to_rfc3339();
    if req.action == "approve_refund" {
        sqlx::query(
            "UPDATE disputes_returns SET status = 'resolved_refund', seller_note = ?1, updated_at = ?2 WHERE id = ?3 AND shop_id = ?4",
        )
        .bind(req.note.trim())
        .bind(&now_str)
        .bind(&ret.id)
        .bind(&shop.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

        sqlx::query(
            "UPDATE orders SET payment_status = 'refunded', escrow_status = 'refunded', updated_at = ?1 WHERE id = ?2",
        )
        .bind(&now_str)
        .bind(&ret.order_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

        create_notification(
            &state.pool,
            &ret.buyer_id,
            "Retur Disetujui",
            "Penjual menyetujui pengajuan retur Anda dan dana refund diproses.",
            "success",
        )
        .await;

        return Ok(Json(json!({ "message": "Komplain disetujui & dana refund diteruskan ke Pembeli." })));
    } else if req.action == "escalate_admin" {
        sqlx::query(
            "UPDATE disputes_returns SET status = 'escalated_admin', seller_note = ?1, updated_at = ?2 WHERE id = ?3 AND shop_id = ?4",
        )
        .bind(req.note.trim())
        .bind(&now_str)
        .bind(&ret.id)
        .bind(&shop.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

        write_audit_log(
            &state.pool,
            Some(&session.user_id),
            "seller",
            "SELLER_ESCALATE_DISPUTE",
            "dispute",
            &ret.id,
            &format!("Penjual mengeskalasi sengketa: {}", req.note.trim()),
        )
        .await;

        create_notification(
            &state.pool,
            &ret.buyer_id,
            "Sengketa Dieskalasi",
            "Tiket retur Anda diteruskan ke Admin Platform untuk mediasi.",
            "info",
        )
        .await;
        notify_admins(
            &state.pool,
            "Sengketa Retur Baru",
            &format!("Toko {} mengeskalasi sengketa retur ({}).", shop.name, ret.id),
            "info",
        )
        .await;

        return Ok(Json(json!({ "message": "Sengketa berhasil dieskalasi ke Admin Platform." })));
    }

    Err(err_resp(StatusCode::BAD_REQUEST, "Aksi komplain tidak valid."))
}

#[derive(Deserialize)]
pub struct UpdateShopProfileReq {
    pub name: String,
    pub city: String,
    pub description: String,
}

async fn update_shop_profile(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpdateShopProfileReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;
    let name = req.name.trim();
    let city = req.city.trim();
    if name.len() < 3 || city.len() < 2 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Nama toko minimal 3 karakter dan kota minimal 2 karakter.",
        ));
    }

    sqlx::query("UPDATE shops SET name = ?1, city = ?2, description = ?3 WHERE id = ?4")
        .bind(name)
        .bind(city)
        .bind(req.description.trim())
        .bind(&shop.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({
        "message": "Profil toko berhasil diperbarui.",
        "shop": {
            "id": shop.id,
            "name": name,
            "city": city,
            "description": req.description.trim()
        }
    })))
}

async fn delete_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<String>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let exists: Option<String> =
        sqlx::query_scalar("SELECT id FROM products WHERE id = ?1 AND shop_id = ?2")
            .bind(&product_id)
            .bind(&shop.id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;
    if exists.is_none() {
        return Err(err_resp(
            StatusCode::NOT_FOUND,
            "Produk tidak ditemukan di toko Anda.",
        ));
    }

    let order_refs: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM order_items WHERE product_id = ?1")
            .bind(&product_id)
            .fetch_one(&state.pool)
            .await
            .map_err(internal_err)?;

    if order_refs > 0 {
        sqlx::query(
            "UPDATE products SET status = 'takedown', stock = 0, updated_at = ?1 WHERE id = ?2 AND shop_id = ?3",
        )
        .bind(Utc::now().to_rfc3339())
        .bind(&product_id)
        .bind(&shop.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

        Ok(Json(json!({
            "mode": "archived",
            "message": "Produk sudah memiliki riwayat pesanan sehingga diarsipkan dari katalog."
        })))
    } else {
        sqlx::query("DELETE FROM products WHERE id = ?1 AND shop_id = ?2")
            .bind(&product_id)
            .bind(&shop.id)
            .execute(&state.pool)
            .await
            .map_err(internal_err)?;

        Ok(Json(json!({
            "mode": "deleted",
            "message": "Produk berhasil dihapus permanen."
        })))
    }
}

#[derive(Deserialize)]
pub struct CreateVoucherReq {
    pub code: String,
    pub discount_type: String,
    pub discount_value: i64,
    #[serde(default)]
    pub min_spend: i64,
    pub max_discount: Option<i64>,
    pub quota: i64,
    pub expires_at: Option<String>,
}

async fn list_seller_vouchers(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;
    let vouchers: Vec<VoucherRow> =
        sqlx::query_as("SELECT * FROM vouchers WHERE shop_id = ?1 ORDER BY created_at DESC")
            .bind(&shop.id)
            .fetch_all(&state.pool)
            .await
            .map_err(internal_err)?;

    Ok(Json(json!({ "vouchers": vouchers })))
}

async fn create_seller_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateVoucherReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;

    let code = req.code.trim().to_uppercase();
    if code.len() < 3
        || code.len() > 24
        || !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Kode voucher harus 3–24 karakter alfanumerik.",
        ));
    }
    if !["percent", "fixed"].contains(&req.discount_type.as_str()) {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Tipe diskon harus 'percent' atau 'fixed'.",
        ));
    }
    if req.discount_value <= 0
        || (req.discount_type == "percent" && req.discount_value > 100)
        || req.quota <= 0
        || req.min_spend < 0
    {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Nilai diskon, minimal belanja, atau kuota tidak valid.",
        ));
    }

    let dup: Option<String> = sqlx::query_scalar("SELECT id FROM vouchers WHERE UPPER(code) = ?1")
        .bind(&code)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;
    if dup.is_some() {
        return Err(err_resp(
            StatusCode::CONFLICT,
            format!("Kode voucher '{}' sudah digunakan.", code),
        ));
    }

    let id = format!("vch-{}", Uuid::new_v4());
    let exp = req
        .expires_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());

    sqlx::query(
        "INSERT INTO vouchers (id, code, shop_id, discount_type, discount_value, min_spend, max_discount, quota, used_count, expires_at, is_active, created_by, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, 1, ?10, ?11)",
    )
    .bind(&id)
    .bind(&code)
    .bind(&shop.id)
    .bind(&req.discount_type)
    .bind(req.discount_value)
    .bind(req.min_spend)
    .bind(req.max_discount.filter(|&m| m > 0))
    .bind(req.quota)
    .bind(exp)
    .bind(&session.user_id)
    .bind(Utc::now().to_rfc3339())
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "id": id,
        "code": code,
        "message": format!("Voucher toko '{}' berhasil dibuat.", code)
    })))
}

async fn delete_seller_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(voucher_id): Path<String>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;
    sqlx::query("DELETE FROM vouchers WHERE id = ?1 AND shop_id = ?2")
        .bind(&voucher_id)
        .bind(&shop.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({ "message": "Voucher toko dihapus." })))
}

async fn export_seller_orders_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<Value>)> {
    let session = require_role(&state, &headers, &["seller"]).await?;
    let shop = get_seller_shop(&state.pool, &session.user_id).await?;
    let orders: Vec<OrderRow> =
        sqlx::query_as("SELECT * FROM orders WHERE shop_id = ?1 ORDER BY created_at DESC")
            .bind(&shop.id)
            .fetch_all(&state.pool)
            .await
            .map_err(internal_err)?;

    let mut csv = String::from("Kode Order,Tanggal,Status Order,Status Bayar,Metode Bayar,Subtotal,Voucher,Diskon,Ongkir,Total,Resi,Alamat\r\n");
    for o in orders {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{}\r\n",
            csv_escape(&o.order_code),
            csv_escape(&o.created_at),
            csv_escape(&o.order_status),
            csv_escape(&o.payment_status),
            csv_escape(&o.payment_method),
            o.subtotal,
            csv_escape(o.voucher_code.as_deref().unwrap_or("")),
            o.discount_amount,
            o.shipping_cost,
            o.total_amount,
            csv_escape(o.tracking_number.as_deref().unwrap_or("")),
            csv_escape(&o.shipping_address),
        ));
    }

    let mut resp = (StatusCode::OK, csv).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"laporan-penjualan-toko.csv\""),
    );
    Ok(resp)
}
