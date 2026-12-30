use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    routing::{delete, get, patch, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    models::{
        AppState, BuyerAddressRow, CartItemView, DisputeReturnRow, OrderItemRow, OrderRow,
        ProductCatalogItem, ProductReviewRow, ProductRow, ProductVariantRow, ShopRow, VoucherRow,
    },
    routes::{
        compute_voucher_discount, create_notification, err_resp, internal_err, require_role,
        require_role_with_csrf, write_audit_log, ApiResult,
    },
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/products", get(list_products))
        .route("/products/suggestions", get(product_suggestions))
        .route("/products/:id", get(get_product_detail))
        .route("/shops/:id", get(get_public_shop))
        .route("/wishlist", get(list_wishlist))
        .route("/wishlist/:product_id", post(toggle_wishlist))
        .route("/addresses", get(list_addresses).post(create_address))
        .route("/addresses/:id", delete(delete_address))
        .route("/vouchers/validate", post(validate_voucher))
        .route("/cart", get(get_cart).post(add_to_cart))
        .route("/cart/:item_id", patch(update_cart_item).delete(delete_cart_item))
        .route("/checkout", post(checkout))
        .route("/orders", get(list_buyer_orders))
        .route("/orders/:id/confirm", post(confirm_order))
        .route("/returns", get(list_buyer_returns).post(submit_return))
}

#[derive(Deserialize)]
pub struct ProductQuery {
    pub q: Option<String>,
    pub category: Option<String>,
    pub min_price: Option<i64>,
    pub max_price: Option<i64>,
    pub min_rating: Option<f64>,
    pub city: Option<String>,
    pub sort: Option<String>,
}

async fn list_products(
    State(state): State<AppState>,
    Query(q): Query<ProductQuery>,
) -> ApiResult<Value> {
    let mut rows: Vec<ProductCatalogItem> = sqlx::query_as(
        "SELECT p.id, p.shop_id, s.name AS shop_name, s.city AS shop_city, s.verification_status AS shop_verified,
                p.sku, p.name, p.category, p.price, p.stock, p.is_locked_oversell, p.rating, p.sold_count,
                p.description, p.specs_json, p.images_json, p.meta_title, p.slug, p.seo_keywords, p.status, p.created_at
         FROM products p
         JOIN shops s ON s.id = p.shop_id
         WHERE p.status = 'active' AND s.verification_status = 'verified' AND s.owner_id IN (SELECT id FROM users WHERE is_active=1)",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    if let Some(ref term) = q.q {
        let needle = term.trim().to_lowercase();
        if !needle.is_empty() {
            rows.retain(|p| {
                p.name.to_lowercase().contains(&needle)
                    || p.category.to_lowercase().contains(&needle)
                    || p.shop_name.to_lowercase().contains(&needle)
                    || p.seo_keywords.to_lowercase().contains(&needle)
                    || p.sku.to_lowercase().contains(&needle)
            });
        }
    }

    if let Some(ref cat) = q.category {
        let cat_clean = cat.trim();
        if !cat_clean.is_empty()
            && !cat_clean.eq_ignore_ascii_case("For You")
            && !cat_clean.eq_ignore_ascii_case("Semua")
        {
            rows.retain(|p| p.category.eq_ignore_ascii_case(cat_clean));
        }
    }

    if let Some(min_p) = q.min_price {
        rows.retain(|p| p.price >= min_p);
    }
    if let Some(max_p) = q.max_price {
        if max_p > 0 {
            rows.retain(|p| p.price <= max_p);
        }
    }
    if let Some(min_r) = q.min_rating {
        rows.retain(|p| p.rating >= min_r);
    }
    if let Some(ref city) = q.city {
        let c = city.trim().to_lowercase();
        if !c.is_empty() && c != "semua" {
            rows.retain(|p| p.shop_city.to_lowercase().contains(&c));
        }
    }

    match q.sort.as_deref().unwrap_or("popular") {
        "price_asc" => rows.sort_by_key(|p| p.price),
        "price_desc" => rows.sort_by_key(|p| std::cmp::Reverse(p.price)),
        "newest" => rows.sort_by(|a, b| b.created_at.cmp(&a.created_at)),
        _ => rows.sort_by_key(|p| std::cmp::Reverse(p.sold_count)),
    }

    let cities: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT s.city FROM shops s JOIN products p ON p.shop_id = s.id WHERE p.status = 'active' AND s.verification_status = 'verified' AND s.owner_id IN (SELECT id FROM users WHERE is_active=1) ORDER BY s.city",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "products": rows,
        "cities": cities,
        "total": rows.len()
    })))
}

async fn product_suggestions(State(state): State<AppState>) -> ApiResult<Value> {
    let popular_names: Vec<String> = sqlx::query_scalar(
        "SELECT p.name FROM products p
         JOIN shops s ON s.id = p.shop_id
         WHERE p.status = 'active' AND s.verification_status = 'verified' AND s.owner_id IN (SELECT id FROM users WHERE is_active=1)
         ORDER BY p.sold_count DESC, p.created_at DESC
         LIMIT 6",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let categories: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT p.category FROM products p
         JOIN shops s ON s.id = p.shop_id
         WHERE p.status = 'active' AND s.verification_status = 'verified' AND s.owner_id IN (SELECT id FROM users WHERE is_active=1)
         ORDER BY p.category",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "keywords": popular_names,
        "categories": categories
    })))
}

async fn get_product_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let product: Option<ProductCatalogItem> = sqlx::query_as(
        "SELECT p.id, p.shop_id, s.name AS shop_name, s.city AS shop_city, s.verification_status AS shop_verified,
                p.sku, p.name, p.category, p.price, p.stock, p.is_locked_oversell, p.rating, p.sold_count,
                p.description, p.specs_json, p.images_json, p.meta_title, p.slug, p.seo_keywords, p.status, p.created_at
         FROM products p
         JOIN shops s ON s.id = p.shop_id
         WHERE (p.id = ?1 OR p.slug = ?1) AND p.status = 'active' AND s.verification_status = 'verified' AND s.owner_id IN (SELECT id FROM users WHERE is_active=1)",
    )
    .bind(&id)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal_err)?;

    let product = match product {
        Some(p) => p,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Produk tidak ditemukan.")),
    };

    let variants: Vec<ProductVariantRow> = sqlx::query_as(
        "SELECT * FROM product_variants WHERE product_id = ?1 ORDER BY character_option, side_option",
    )
    .bind(&product.id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let reviews: Vec<ProductReviewRow> = sqlx::query_as(
        "SELECT * FROM product_reviews WHERE product_id = ?1 ORDER BY created_at DESC LIMIT 20",
    )
    .bind(&product.id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let review_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM product_reviews WHERE product_id = ?1")
            .bind(&product.id)
            .fetch_one(&state.pool)
            .await
            .map_err(internal_err)?;

    let shop_description: String =
        sqlx::query_scalar("SELECT description FROM shops WHERE id = ?1")
            .bind(&product.shop_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?
            .unwrap_or_default();

    Ok(Json(json!({
        "product": product,
        "variants": variants,
        "reviews": reviews,
        "review_count": review_count,
        "shop_description": shop_description
    })))
}

async fn get_public_shop(
    State(state): State<AppState>,
    Path(shop_id): Path<String>,
) -> ApiResult<Value> {
    let shop: Option<ShopRow> =
        sqlx::query_as("SELECT * FROM shops WHERE id = ?1 AND verification_status = 'verified' AND owner_id IN (SELECT id FROM users WHERE is_active=1)")
            .bind(&shop_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

    let shop = match shop {
        Some(s) => s,
        None => {
            return Err(err_resp(
                StatusCode::NOT_FOUND,
                "Toko tidak ditemukan atau belum terverifikasi.",
            ))
        }
    };

    let products: Vec<ProductCatalogItem> = sqlx::query_as(
        "SELECT p.id, p.shop_id, s.name AS shop_name, s.city AS shop_city, s.verification_status AS shop_verified,
                p.sku, p.name, p.category, p.price, p.stock, p.is_locked_oversell, p.rating, p.sold_count,
                p.description, p.specs_json, p.images_json, p.meta_title, p.slug, p.seo_keywords, p.status, p.created_at
         FROM products p
         JOIN shops s ON s.id = p.shop_id
         WHERE p.shop_id = ?1 AND p.status = 'active'
         ORDER BY p.sold_count DESC, p.created_at DESC",
    )
    .bind(&shop.id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let total_products = products.len() as i64;
    let total_sold: i64 = products.iter().map(|p| p.sold_count).sum();
    let avg_rating = if products.is_empty() {
        5.0
    } else {
        let sum: f64 = products.iter().map(|p| p.rating).sum();
        (sum / products.len() as f64 * 10.0).round() / 10.0
    };

    Ok(Json(json!({
        "shop": {
            "id": shop.id,
            "name": shop.name,
            "city": shop.city,
            "description": shop.description,
            "verification_status": shop.verification_status,
            "created_at": shop.created_at
        },
        "stats": {
            "total_products": total_products,
            "total_sold": total_sold,
            "avg_rating": avg_rating
        },
        "products": products
    })))
}

async fn list_wishlist(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["buyer"]).await?;
    let items: Vec<ProductCatalogItem> = sqlx::query_as(
        "SELECT p.id, p.shop_id, s.name AS shop_name, s.city AS shop_city, s.verification_status AS shop_verified,
                p.sku, p.name, p.category, p.price, p.stock, p.is_locked_oversell, p.rating, p.sold_count,
                p.description, p.specs_json, p.images_json, p.meta_title, p.slug, p.seo_keywords, p.status, p.created_at
         FROM wishlists w
         JOIN products p ON p.id = w.product_id
         JOIN shops s ON s.id = p.shop_id
         WHERE w.user_id = ?1 AND p.status = 'active' AND s.verification_status = 'verified' AND s.owner_id IN (SELECT id FROM users WHERE is_active=1)
         ORDER BY w.created_at DESC",
    )
    .bind(&session.user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let product_ids: Vec<String> = items.iter().map(|p| p.id.clone()).collect();
    let count = items.len() as i64;
    Ok(Json(json!({
        "items": items,
        "product_ids": product_ids,
        "count": count
    })))
}

async fn toggle_wishlist(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<String>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    let exists_product: Option<String> =
        sqlx::query_scalar("SELECT id FROM products WHERE id = ?1 AND status = 'active'")
            .bind(&product_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;
    if exists_product.is_none() {
        return Err(err_resp(StatusCode::NOT_FOUND, "Produk tidak ditemukan."));
    }

    let existing: Option<String> =
        sqlx::query_scalar("SELECT id FROM wishlists WHERE user_id = ?1 AND product_id = ?2")
            .bind(&session.user_id)
            .bind(&product_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

    let wishlisted = if let Some(wid) = existing {
        sqlx::query("DELETE FROM wishlists WHERE id = ?1")
            .bind(wid)
            .execute(&state.pool)
            .await
            .map_err(internal_err)?;
        false
    } else {
        sqlx::query(
            "INSERT INTO wishlists (id, user_id, product_id, created_at) VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(format!("wl-{}", Uuid::new_v4()))
        .bind(&session.user_id)
        .bind(&product_id)
        .bind(Utc::now().to_rfc3339())
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;
        true
    };

    let product_ids: Vec<String> = sqlx::query_scalar(
        "SELECT w.product_id FROM wishlists w
         JOIN products p ON p.id = w.product_id
         WHERE w.user_id = ?1 AND p.status = 'active'",
    )
    .bind(&session.user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "wishlisted": wishlisted,
        "count": product_ids.len(),
        "product_ids": product_ids,
        "message": if wishlisted { "Ditambahkan ke Favorit." } else { "Dihapus dari Favorit." }
    })))
}

async fn list_addresses(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["buyer"]).await?;
    let addresses: Vec<BuyerAddressRow> = sqlx::query_as(
        "SELECT * FROM buyer_addresses WHERE user_id = ?1 ORDER BY is_default DESC, created_at DESC",
    )
    .bind(&session.user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({ "addresses": addresses })))
}

#[derive(Deserialize)]
pub struct CreateAddressReq {
    pub label: String,
    pub recipient_name: String,
    pub phone: String,
    pub full_address: String,
    #[serde(default)]
    pub is_default: bool,
}

async fn create_address(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateAddressReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    if req.label.trim().is_empty()
        || req.recipient_name.trim().is_empty()
        || req.phone.trim().len() < 6
        || req.full_address.trim().len() < 8
    {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Lengkapi label, nama penerima, nomor telepon, dan alamat lengkap (min. 8 karakter).",
        ));
    }

    if req.is_default {
        sqlx::query("UPDATE buyer_addresses SET is_default = 0 WHERE user_id = ?1")
            .bind(&session.user_id)
            .execute(&state.pool)
            .await
            .map_err(internal_err)?;
    }

    let id = format!("addr-{}", Uuid::new_v4());
    sqlx::query(
        "INSERT INTO buyer_addresses (id, user_id, label, recipient_name, phone, full_address, is_default, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(&id)
    .bind(&session.user_id)
    .bind(req.label.trim())
    .bind(req.recipient_name.trim())
    .bind(req.phone.trim())
    .bind(req.full_address.trim())
    .bind(if req.is_default { 1 } else { 0 })
    .bind(Utc::now().to_rfc3339())
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "id": id,
        "message": "Alamat pengiriman berhasil disimpan."
    })))
}

async fn delete_address(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    sqlx::query("DELETE FROM buyer_addresses WHERE id = ?1 AND user_id = ?2")
        .bind(&id)
        .bind(&session.user_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({ "message": "Alamat dihapus." })))
}

#[derive(Deserialize)]
pub struct ValidateVoucherReq {
    pub code: String,
    pub subtotal: Option<i64>,
}

fn check_voucher_validity(v: &VoucherRow) -> Result<(), (StatusCode, Json<Value>)> {
    if v.is_active == 0 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Voucher sedang tidak aktif.",
        ));
    }
    if v.used_count >= v.quota {
        return Err(err_resp(
            StatusCode::CONFLICT,
            "Kuota voucher sudah habis.",
        ));
    }
    if let Some(ref exp) = v.expires_at {
        if !exp.trim().is_empty() {
            let expired = DateTime::parse_from_rfc3339(exp)
                .map(|dt| dt.with_timezone(&Utc) <= Utc::now())
                .unwrap_or(false);
            if expired {
                return Err(err_resp(
                    StatusCode::BAD_REQUEST,
                    "Masa berlaku voucher sudah berakhir.",
                ));
            }
        }
    }
    Ok(())
}

async fn validate_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ValidateVoucherReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    let code = req.code.trim().to_uppercase();
    if code.is_empty() {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Masukkan kode voucher terlebih dahulu.",
        ));
    }

    let voucher: Option<VoucherRow> =
        sqlx::query_as("SELECT * FROM vouchers WHERE UPPER(code) = ?1")
            .bind(&code)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;
    let v = match voucher {
        Some(v) => v,
        None => {
            return Err(err_resp(
                StatusCode::NOT_FOUND,
                "Kode voucher tidak ditemukan.",
            ))
        }
    };
    check_voucher_validity(&v)?;

    let cart_items: Vec<CartItemView> = sqlx::query_as(
        "SELECT c.id, c.user_id, c.product_id, c.variant_id, c.quantity,
                p.name AS product_name, p.shop_id, s.name AS shop_name, s.city AS shop_city,
                (p.price + COALESCE(v.price_delta, 0)) AS unit_price,
                CASE WHEN v.id IS NOT NULL THEN MIN(p.stock, v.stock) ELSE p.stock END AS available_stock,
                p.is_locked_oversell, CASE WHEN s.verification_status='verified' AND s.owner_id IN (SELECT id FROM users WHERE is_active=1)
                     THEN p.status ELSE 'unavailable' END AS product_status,
                p.images_json AS image_url,
                v.character_option, v.side_option
         FROM cart_items c
         JOIN products p ON p.id = c.product_id
         JOIN shops s ON s.id = p.shop_id
         LEFT JOIN product_variants v ON v.id = c.variant_id
         WHERE c.user_id = ?1",
    )
    .bind(&session.user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let applicable_subtotal: i64 = if !cart_items.is_empty() {
        match v.shop_id {
            Some(ref sid) => cart_items
                .iter()
                .filter(|i| &i.shop_id == sid)
                .map(|i| i.unit_price * i.quantity)
                .sum(),
            None => cart_items.iter().map(|i| i.unit_price * i.quantity).sum(),
        }
    } else {
        req.subtotal.unwrap_or(0).max(0)
    };

    if applicable_subtotal <= 0 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Voucher ini tidak berlaku untuk produk di keranjang Anda.",
        ));
    }
    if applicable_subtotal < v.min_spend {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            format!(
                "Minimal belanja untuk voucher {} adalah Rp {}.",
                v.code, v.min_spend
            ),
        ));
    }

    // Checkout applies a platform voucher to the largest shop invoice.
    let mut invoices = std::collections::HashMap::new();
    for item in &cart_items {
        *invoices.entry(&item.shop_id).or_insert(0_i64) += item.unit_price * item.quantity;
    }
    let discount_amount = compute_voucher_discount(
        &v.discount_type,
        v.discount_value,
        v.max_discount,
        applicable_subtotal,
    ).min(invoices.into_values().max().unwrap_or(applicable_subtotal));

    Ok(Json(json!({
        "valid": true,
        "code": v.code,
        "discount_type": v.discount_type,
        "discount_value": v.discount_value,
        "discount_amount": discount_amount,
        "scope": if v.shop_id.is_some() { "shop" } else { "platform" },
        "message": format!("Voucher {} berhasil diterapkan!", v.code)
    })))
}

async fn fetch_cart_response(
    pool: &sqlx::SqlitePool,
    user_id: &str,
) -> Result<Value, (StatusCode, Json<Value>)> {
    let items: Vec<CartItemView> = sqlx::query_as(
        "SELECT c.id, c.user_id, c.product_id, c.variant_id, c.quantity,
                p.name AS product_name, p.shop_id, s.name AS shop_name, s.city AS shop_city,
                (p.price + COALESCE(v.price_delta, 0)) AS unit_price,
                CASE WHEN v.id IS NOT NULL THEN MIN(p.stock, v.stock) ELSE p.stock END AS available_stock,
                p.is_locked_oversell, CASE WHEN s.verification_status='verified' AND s.owner_id IN (SELECT id FROM users WHERE is_active=1)
                     THEN p.status ELSE 'unavailable' END AS product_status,
                p.images_json AS image_url,
                v.character_option, v.side_option
         FROM cart_items c
         JOIN products p ON p.id = c.product_id
         JOIN shops s ON s.id = p.shop_id
         LEFT JOIN product_variants v ON v.id = c.variant_id
         WHERE c.user_id = ?1
         ORDER BY c.created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await
    .map_err(internal_err)?;

    let mut total_items: i64 = 0;
    let mut subtotal: i64 = 0;
    let processed: Vec<Value> = items
        .into_iter()
        .map(|item| {
            total_items += item.quantity;
            subtotal += item.unit_price * item.quantity;
            let first_img = serde_json::from_str::<Vec<String>>(&item.image_url)
                .ok()
                .and_then(|v| v.into_iter().next())
                .unwrap_or_default();
            json!({
                "id": item.id,
                "product_id": item.product_id,
                "variant_id": item.variant_id,
                "quantity": item.quantity,
                "product_name": item.product_name,
                "shop_id": item.shop_id,
                "shop_name": item.shop_name,
                "shop_city": item.shop_city,
                "unit_price": item.unit_price,
                "available_stock": item.available_stock,
                "is_locked_oversell": item.is_locked_oversell,
                "product_status": item.product_status,
                "image_url": first_img,
                "character_option": item.character_option,
                "side_option": item.side_option
            })
        })
        .collect();

    Ok(json!({
        "items": processed,
        "total_items": total_items,
        "subtotal": subtotal
    }))
}

async fn get_cart(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["buyer"]).await?;
    let payload = fetch_cart_response(&state.pool, &session.user_id).await?;
    Ok(Json(payload))
}

#[derive(Deserialize)]
pub struct AddToCartReq {
    pub product_id: String,
    pub variant_id: Option<String>,
    pub quantity: i64,
}

async fn add_to_cart(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AddToCartReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    if req.quantity <= 0 {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Jumlah minimal adalah 1."));
    }

    let product: Option<ProductRow> = sqlx::query_as("SELECT * FROM products WHERE id = ?1")
        .bind(&req.product_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    let product = match product {
        Some(p) => p,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Produk tidak ditemukan.")),
    };

    let shop_status: String =
        sqlx::query_scalar("SELECT verification_status FROM shops WHERE id = ?1 AND owner_id IN (SELECT id FROM users WHERE is_active=1)")
            .bind(&product.shop_id)
            .fetch_one(&state.pool)
            .await
            .map_err(internal_err)?;

    if product.status != "active" || shop_status != "verified" {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Produk sedang tidak aktif atau toko belum terverifikasi.",
        ));
    }
    if product.is_locked_oversell == 1 {
        return Err(err_resp(
            StatusCode::CONFLICT,
            "Item ini sedang dikunci sementara oleh Admin untuk audit stok.",
        ));
    }

    let variant_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM product_variants WHERE product_id = ?1")
            .bind(&product.id)
            .fetch_one(&state.pool)
            .await
            .map_err(internal_err)?;

    let mut available_stock = product.stock;
    if variant_count > 0 {
        let vid = match req.variant_id.as_deref() {
            Some(v) if !v.trim().is_empty() => v,
            _ => {
                return Err(err_resp(
                    StatusCode::BAD_REQUEST,
                    "Wajib memilih varian produk terlebih dahulu.",
                ));
            }
        };
        let variant: Option<ProductVariantRow> = sqlx::query_as(
            "SELECT * FROM product_variants WHERE id = ?1 AND product_id = ?2",
        )
        .bind(vid)
        .bind(&product.id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

        match variant {
            Some(v) => available_stock = available_stock.min(v.stock),
            None => return Err(err_resp(StatusCode::BAD_REQUEST, "Varian produk tidak valid.")),
        }
    }

    if variant_count == 0 && req.variant_id.is_some() {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Produk ini tidak memiliki varian."));
    }
    let in_cart: i64=sqlx::query_scalar("SELECT COALESCE(SUM(quantity),0) FROM cart_items WHERE user_id=? AND product_id=?")
        .bind(&session.user_id).bind(&product.id).fetch_one(&state.pool).await.map_err(internal_err)?;
    if req.quantity > product.stock - in_cart {
        return Err(err_resp(StatusCode::CONFLICT, "Jumlah semua varian melebihi stok produk."));
    }
    if available_stock <= 0 {
        return Err(err_resp(StatusCode::CONFLICT, "Stok produk ini telah habis."));
    }

    let existing: Option<(String, i64)> = if let Some(ref vid) = req.variant_id {
        sqlx::query_as("SELECT id, quantity FROM cart_items WHERE user_id = ?1 AND product_id = ?2 AND variant_id = ?3")
            .bind(&session.user_id)
            .bind(&product.id)
            .bind(vid)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?
    } else {
        sqlx::query_as("SELECT id, quantity FROM cart_items WHERE user_id = ?1 AND product_id = ?2 AND variant_id IS NULL")
            .bind(&session.user_id)
            .bind(&product.id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?
    };

    let now_str = Utc::now().to_rfc3339();
    if let Some((cid, old_qty)) = existing {
        let new_qty = old_qty + req.quantity;
        if new_qty > available_stock {
            return Err(err_resp(
                StatusCode::CONFLICT,
                format!("Jumlah melebihi stok tersedia (Maksimal: {}).", available_stock),
            ));
        }
        sqlx::query("UPDATE cart_items SET quantity = ?1, updated_at = ?2 WHERE id = ?3")
            .bind(new_qty)
            .bind(&now_str)
            .bind(&cid)
            .execute(&state.pool)
            .await
            .map_err(internal_err)?;
    } else {
        if req.quantity > available_stock {
            return Err(err_resp(
                StatusCode::CONFLICT,
                format!("Jumlah melebihi stok tersedia (Maksimal: {}).", available_stock),
            ));
        }
        let cid = format!("cart-{}", Uuid::new_v4());
        sqlx::query(
            "INSERT INTO cart_items (id, user_id, product_id, variant_id, quantity, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
        )
        .bind(&cid)
        .bind(&session.user_id)
        .bind(&product.id)
        .bind(&req.variant_id)
        .bind(req.quantity)
        .bind(&now_str)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;
    }

    let payload = fetch_cart_response(&state.pool, &session.user_id).await?;
    Ok(Json(payload))
}

#[derive(Deserialize)]
pub struct UpdateCartQtyReq {
    pub quantity: i64,
}

async fn update_cart_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(item_id): Path<String>,
    Json(req): Json<UpdateCartQtyReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    if req.quantity <= 0 {
        sqlx::query("DELETE FROM cart_items WHERE id = ?1 AND user_id = ?2")
            .bind(&item_id)
            .bind(&session.user_id)
            .execute(&state.pool)
            .await
            .map_err(internal_err)?;
        let payload = fetch_cart_response(&state.pool, &session.user_id).await?;
        return Ok(Json(payload));
    }

    let row: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT product_id, variant_id FROM cart_items WHERE id = ?1 AND user_id = ?2",
    )
    .bind(&item_id)
    .bind(&session.user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal_err)?;

    let (product_id, variant_id) = match row {
        Some(r) => r,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Item keranjang tidak ditemukan.")),
    };

    let product: ProductRow = sqlx::query_as("SELECT * FROM products WHERE id = ?1")
        .bind(&product_id)
        .fetch_one(&state.pool)
        .await
        .map_err(internal_err)?;

    let other_qty: i64=sqlx::query_scalar("SELECT COALESCE(SUM(quantity),0) FROM cart_items WHERE user_id=? AND product_id=? AND id<>?")
        .bind(&session.user_id).bind(&product.id).bind(&item_id).fetch_one(&state.pool).await.map_err(internal_err)?;
    let mut available = (product.stock - other_qty).max(0);
    if let Some(ref vid) = variant_id {
        let v_stock: Option<i64> =
            sqlx::query_scalar("SELECT stock FROM product_variants WHERE id = ?1")
                .bind(vid)
                .fetch_optional(&state.pool)
                .await
                .map_err(internal_err)?;
        if let Some(vs) = v_stock {
            available = available.min(vs);
        }
    }

    if req.quantity > available {
        return Err(err_resp(
            StatusCode::CONFLICT,
            format!("Stok real-time hanya tersisa {} unit.", available),
        ));
    }

    sqlx::query("UPDATE cart_items SET quantity = ?1, updated_at = ?2 WHERE id = ?3 AND user_id = ?4")
        .bind(req.quantity)
        .bind(Utc::now().to_rfc3339())
        .bind(&item_id)
        .bind(&session.user_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    let payload = fetch_cart_response(&state.pool, &session.user_id).await?;
    Ok(Json(payload))
}

async fn delete_cart_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(item_id): Path<String>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    sqlx::query("DELETE FROM cart_items WHERE id = ?1 AND user_id = ?2")
        .bind(&item_id)
        .bind(&session.user_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    let payload = fetch_cart_response(&state.pool, &session.user_id).await?;
    Ok(Json(payload))
}

#[derive(Deserialize)]
pub struct CheckoutReq {
    pub shipping_address: String,
    pub courier: String,
    pub shipping_cost: i64,
    pub payment_method: String,
    pub voucher_code: Option<String>,
}

async fn checkout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CheckoutReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    if req.shipping_address.trim().len() < 8 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Mohon isi alamat pengiriman lengkap.",
        ));
    }
    let per_shop_ship = match req.courier.trim() {
        "JNE Reguler (2-3 Hari)" | "JNE Reguler" => 15000,
        "SiCepat Express (1-2 Hari)" => 22000,
        "Pengiriman Hemat (3-5 Hari)" => 9000,
        _ => -1,
    };
    if per_shop_ship < 0 || req.shipping_cost != per_shop_ship {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Pilihan ekspedisi dan ongkos kirim tidak valid.",
        ));
    }
    if !["Transfer Bank", "E-Wallet", "COD"].contains(&req.payment_method.as_str()) {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Metode pembayaran tidak valid.",
        ));
    }

    let mut tx = state.pool.begin().await.map_err(internal_err)?;

    let cart_items: Vec<CartItemView> = sqlx::query_as(
        "SELECT c.id, c.user_id, c.product_id, c.variant_id, c.quantity,
                p.name AS product_name, p.shop_id, s.name AS shop_name, s.city AS shop_city,
                (p.price + COALESCE(v.price_delta, 0)) AS unit_price,
                CASE WHEN v.id IS NOT NULL THEN MIN(p.stock, v.stock) ELSE p.stock END AS available_stock,
                p.is_locked_oversell, CASE WHEN s.verification_status='verified' AND s.owner_id IN (SELECT id FROM users WHERE is_active=1)
                     THEN p.status ELSE 'unavailable' END AS product_status,
                p.images_json AS image_url,
                v.character_option, v.side_option
         FROM cart_items c
         JOIN products p ON p.id = c.product_id
         JOIN shops s ON s.id = p.shop_id
         LEFT JOIN product_variants v ON v.id = c.variant_id
         WHERE c.user_id = ?1",
    )
    .bind(&session.user_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(internal_err)?;

    if cart_items.is_empty() {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Keranjang Anda masih kosong.",
        ));
    }

    for item in &cart_items {
        if item.product_status != "active" {
            return Err(err_resp(
                StatusCode::CONFLICT,
                format!("Produk '{}' sedang tidak aktif.", item.product_name),
            ));
        }
        if item.is_locked_oversell == 1 {
            return Err(err_resp(
                StatusCode::CONFLICT,
                format!(
                    "Produk '{}' dikunci sementara oleh Admin untuk audit stok.",
                    item.product_name
                ),
            ));
        }
        if item.quantity > item.available_stock {
            return Err(err_resp(
                StatusCode::CONFLICT,
                format!(
                    "Stok '{}' tersisa {} unit (di keranjang: {}).",
                    item.product_name, item.available_stock, item.quantity
                ),
            ));
        }
    }

    let now_str = Utc::now().to_rfc3339();
    let mut shop_groups: std::collections::BTreeMap<String, Vec<CartItemView>> =
        std::collections::BTreeMap::new();
    for item in cart_items {
        shop_groups.entry(item.shop_id.clone()).or_default().push(item);
    }

    let mut applied_voucher: Option<(VoucherRow, String, i64)> = None; // (voucher, target_shop_id, discount)
    if let Some(ref raw_code) = req.voucher_code {
        let code = raw_code.trim().to_uppercase();
        if !code.is_empty() {
            let v: Option<VoucherRow> =
                sqlx::query_as("SELECT * FROM vouchers WHERE UPPER(code) = ?1")
                    .bind(&code)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(internal_err)?;
            let v = match v {
                Some(v) => v,
                None => {
                    return Err(err_resp(
                        StatusCode::NOT_FOUND,
                        "Kode voucher tidak ditemukan.",
                    ))
                }
            };
            check_voucher_validity(&v)?;

            let target_shop_id = match v.shop_id {
                Some(ref sid) => {
                    if !shop_groups.contains_key(sid) {
                        return Err(err_resp(
                            StatusCode::BAD_REQUEST,
                            "Voucher toko ini tidak berlaku untuk produk di keranjang Anda.",
                        ));
                    }
                    sid.clone()
                }
                None => shop_groups
                    .iter()
                    .max_by_key(|(_, list)| list.iter().map(|i| i.unit_price * i.quantity).sum::<i64>())
                    .map(|(sid, _)| sid.clone())
                    .unwrap_or_default(),
            };

            let applicable_subtotal: i64 = match v.shop_id {
                Some(_) => shop_groups
                    .get(&target_shop_id)
                    .map(|list| list.iter().map(|i| i.unit_price * i.quantity).sum())
                    .unwrap_or(0),
                None => shop_groups
                    .values()
                    .flat_map(|list| list.iter())
                    .map(|i| i.unit_price * i.quantity)
                    .sum(),
            };

            if applicable_subtotal < v.min_spend {
                return Err(err_resp(
                    StatusCode::BAD_REQUEST,
                    format!(
                        "Minimal belanja untuk voucher {} adalah Rp {}.",
                        v.code, v.min_spend
                    ),
                ));
            }

            let target_subtotal: i64 = shop_groups
                .get(&target_shop_id)
                .map(|list| list.iter().map(|i| i.unit_price * i.quantity).sum())
                .unwrap_or(0);
            let discount = compute_voucher_discount(
                &v.discount_type,
                v.discount_value,
                v.max_discount,
                applicable_subtotal,
            )
            .min(target_subtotal);

            let inc = sqlx::query(
                "UPDATE vouchers SET used_count = used_count + 1 WHERE id = ?1 AND used_count < quota AND is_active = 1",
            )
            .bind(&v.id)
            .execute(&mut *tx)
            .await
            .map_err(internal_err)?;
            if inc.rows_affected() == 0 {
                return Err(err_resp(
                    StatusCode::CONFLICT,
                    "Kuota voucher sudah habis atau tidak aktif.",
                ));
            }

            applied_voucher = Some((v, target_shop_id, discount));
        }
    }

    let mut created_orders = Vec::new();
    let mut notify_shops: Vec<(String, String, i64)> = Vec::new();

    for (shop_id, items) in shop_groups {
        let subtotal: i64 = items.iter().map(|i| i.unit_price * i.quantity).sum();
        let (v_code, discount_amount) = match applied_voucher {
            Some((ref v, ref target_sid, disc)) if *target_sid == shop_id => {
                (Some(v.code.clone()), disc)
            }
            _ => (None, 0),
        };
        let total_amount = (subtotal - discount_amount).max(0) + per_shop_ship;
        let order_id = format!("ord-{}", Uuid::new_v4());
        let short_code = &Uuid::new_v4().simple().to_string()[..6].to_uppercase();
        let order_code = format!("AMB-{}-{}", Utc::now().format("%Y%m%d"), short_code);

        sqlx::query(
            "INSERT INTO orders (id, order_code, buyer_id, shop_id, shipping_address, courier, shipping_cost, subtotal, total_amount, payment_method, payment_status, order_status, escrow_status, tracking_number, voucher_code, discount_amount, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'paid', 'diproses', 'held', NULL, ?11, ?12, ?13, ?13)",
        )
        .bind(&order_id)
        .bind(&order_code)
        .bind(&session.user_id)
        .bind(&shop_id)
        .bind(req.shipping_address.trim())
        .bind(req.courier.trim())
        .bind(per_shop_ship)
        .bind(subtotal)
        .bind(total_amount)
        .bind(&req.payment_method)
        .bind(&v_code)
        .bind(discount_amount)
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(internal_err)?;

        for item in &items {
            let label = match (&item.character_option, &item.side_option) {
                (Some(c), Some(s)) if !s.is_empty() => format!("{} · {}", c, s),
                (Some(c), _) => c.clone(),
                _ => "Standar".to_string(),
            };
            sqlx::query(
                "INSERT INTO order_items (id, order_id, product_id, variant_id, product_name, variant_label, unit_price, quantity)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )
            .bind(format!("oi-{}", Uuid::new_v4()))
            .bind(&order_id)
            .bind(&item.product_id)
            .bind(&item.variant_id)
            .bind(&item.product_name)
            .bind(&label)
            .bind(item.unit_price)
            .bind(item.quantity)
            .execute(&mut *tx)
            .await
            .map_err(internal_err)?;

            let updated = sqlx::query(
                "UPDATE products SET stock = stock - ?1, sold_count = sold_count + ?1, updated_at = ?2 WHERE id = ?3 AND stock >= ?1",
            )
            .bind(item.quantity)
            .bind(&now_str)
            .bind(&item.product_id)
            .execute(&mut *tx)
            .await
            .map_err(internal_err)?;

            if updated.rows_affected() == 0 {
                return Err(err_resp(
                    StatusCode::CONFLICT,
                    format!("Stok '{}' tidak mencukupi saat transaksi diproses.", item.product_name),
                ));
            }

            if let Some(ref vid) = item.variant_id {
                sqlx::query(
                    "UPDATE product_variants SET stock = MAX(0, stock - ?1) WHERE id = ?2",
                )
                .bind(item.quantity)
                .bind(vid)
                .execute(&mut *tx)
                .await
                .map_err(internal_err)?;
            }
        }

        let provider = match req.payment_method.as_str() {
            "E-Wallet" => "Ambust-QRIS",
            "Transfer Bank" => "Ambust-VA",
            _ => "Ambust-COD-Escrow",
        };
        let payload = json!({
            "order_code": order_code,
            "gross_amount": total_amount,
            "payment_method": req.payment_method
        })
        .to_string();

        sqlx::query(
            "INSERT INTO payment_webhooks (id, order_id, order_code, provider, event_type, status, payload_json, retry_count, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'payment.settled', 'success', ?5, 0, ?6, ?6)",
        )
        .bind(format!("wh-{}", Uuid::new_v4()))
        .bind(&order_id)
        .bind(&order_code)
        .bind(provider)
        .bind(payload)
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(internal_err)?;

        notify_shops.push((shop_id.clone(), order_code.clone(), total_amount));
        created_orders.push(json!({
            "id": order_id,
            "order_code": order_code,
            "total_amount": total_amount,
            "discount_amount": discount_amount,
            "voucher_code": v_code,
            "payment_status": "paid",
            "order_status": "diproses"
        }));
    }

    sqlx::query("DELETE FROM cart_items WHERE user_id = ?1")
        .bind(&session.user_id)
        .execute(&mut *tx)
        .await
        .map_err(internal_err)?;

    tx.commit().await.map_err(internal_err)?;

    for (sid, ocode, total) in notify_shops {
        if let Ok(Some(owner_id)) =
            sqlx::query_scalar::<_, String>("SELECT owner_id FROM shops WHERE id = ?1")
                .bind(&sid)
                .fetch_optional(&state.pool)
                .await
        {
            create_notification(
                &state.pool,
                &owner_id,
                "Pesanan Baru Masuk",
                &format!("Pesanan {} (total Rp {}) siap diproses.", ocode, total),
                "success",
            )
            .await;
        }
    }

    write_audit_log(
        &state.pool,
        Some(&session.user_id),
        &session.role,
        "BUYER_CHECKOUT",
        "order",
        created_orders
            .first()
            .and_then(|o| o.get("order_code"))
            .and_then(|v| v.as_str())
            .unwrap_or("batch"),
        "Pesanan checkout diproses melalui transaksi ACID SQLite.",
    )
    .await;

    Ok(Json(json!({
        "orders": created_orders,
        "message": "Checkout berhasil! Pesanan diteruskan ke Penjual untuk pengiriman."
    })))
}

async fn list_buyer_orders(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["buyer"]).await?;
    let orders: Vec<OrderRow> = sqlx::query_as(
        "SELECT * FROM orders WHERE buyer_id = ?1 ORDER BY created_at DESC",
    )
    .bind(&session.user_id)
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
        let shop: Option<ShopRow> = sqlx::query_as("SELECT * FROM shops WHERE id = ?1")
            .bind(&ord.shop_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

        result.push(json!({
            "order": ord,
            "items": items,
            "shop_name": shop.map(|s| s.name).unwrap_or_else(|| "Toko".to_string())
        }));
    }

    Ok(Json(json!({ "orders": result })))
}

#[derive(Deserialize)]
pub struct ConfirmOrderReq {
    pub rating: i64,
    pub review: String,
}

async fn confirm_order(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(order_id): Path<String>,
    Json(req): Json<ConfirmOrderReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    let order: Option<OrderRow> =
        sqlx::query_as("SELECT * FROM orders WHERE id = ?1 AND buyer_id = ?2")
            .bind(&order_id)
            .bind(&session.user_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

    let order = match order {
        Some(o) => o,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Pesanan tidak ditemukan.")),
    };

    if order.payment_status != "paid" || order.order_status != "dikirim" || order.escrow_status != "held" {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Pesanan harus sudah dibayar, dikirim, dan tidak sedang dalam sengketa.",
        ));
    }

    let rating = req.rating.clamp(1, 5);
    let review_text = if req.review.trim().is_empty() {
        "Pesanan diterima dengan baik.".to_string()
    } else {
        req.review.trim().to_string()
    };
    let now_str = Utc::now().to_rfc3339();
    let updated = sqlx::query(
        "UPDATE orders SET order_status = 'selesai', escrow_status = 'released', buyer_rating = ?1, buyer_review = ?2, updated_at = ?3 WHERE id = ?4 AND order_status='dikirim' AND escrow_status='held'",
    )
    .bind(rating)
    .bind(&review_text)
    .bind(&now_str)
    .bind(&order.id)
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    if updated.rows_affected() != 1 {
        return Err(err_resp(StatusCode::CONFLICT, "Status pesanan telah berubah."));
    }
    let product_ids: Vec<String> =
        sqlx::query_scalar("SELECT DISTINCT product_id FROM order_items WHERE order_id = ?1")
            .bind(&order.id)
            .fetch_all(&state.pool)
            .await
            .map_err(internal_err)?;

    for pid in product_ids {
        let _ = sqlx::query(
            "INSERT OR REPLACE INTO product_reviews (id, order_id, product_id, buyer_id, buyer_name, rating, comment, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )
        .bind(format!("rev-{}", Uuid::new_v4()))
        .bind(&order.id)
        .bind(&pid)
        .bind(&session.user_id)
        .bind(&session.name)
        .bind(rating)
        .bind(&review_text)
        .bind(&now_str)
        .execute(&state.pool)
        .await;

        if let Ok(Some(avg)) = sqlx::query_scalar::<_, Option<f64>>(
            "SELECT AVG(CAST(rating AS REAL)) FROM product_reviews WHERE product_id = ?1",
        )
        .bind(&pid)
        .fetch_optional(&state.pool)
        .await
        {
            if let Some(avg_val) = avg {
                let rounded = (avg_val * 10.0).round() / 10.0;
                let _ = sqlx::query("UPDATE products SET rating = ?1 WHERE id = ?2")
                    .bind(rounded)
                    .bind(&pid)
                    .execute(&state.pool)
                    .await;
            }
        }
    }

    if let Ok(Some(owner_id)) =
        sqlx::query_scalar::<_, String>("SELECT owner_id FROM shops WHERE id = ?1")
            .bind(&order.shop_id)
            .fetch_optional(&state.pool)
            .await
    {
        create_notification(
            &state.pool,
            &owner_id,
            "Pesanan Selesai & Diulas",
            &format!(
                "Pembeli mengonfirmasi pesanan {} dengan rating ★ {}. Dana escrow dilepas.",
                order.order_code, rating
            ),
            "success",
        )
        .await;
    }

    Ok(Json(json!({
        "message": "Terima kasih! Pesanan dikonfirmasi selesai dan ulasan tersimpan."
    })))
}

async fn list_buyer_returns(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["buyer"]).await?;
    let returns: Vec<DisputeReturnRow> = sqlx::query_as(
        "SELECT * FROM disputes_returns WHERE buyer_id = ?1 ORDER BY created_at DESC",
    )
    .bind(&session.user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({ "returns": returns })))
}

#[derive(Deserialize)]
pub struct SubmitReturnReq {
    pub order_id: String,
    pub reason: String,
    pub evidence_url: String,
}

async fn submit_return(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<SubmitReturnReq>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer"]).await?;
    if req.reason.trim().len() < 10 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Alasan pengajuan retur minimal 10 karakter.",
        ));
    }
    let evidence = req.evidence_url.trim();
    if !evidence.starts_with("/uploads/") {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Wajib mengunggah foto bukti barang (JPG, PNG, atau WebP) terlebih dahulu.",
        ));
    }

    let order: Option<OrderRow> =
        sqlx::query_as("SELECT * FROM orders WHERE id = ?1 AND buyer_id = ?2")
            .bind(&req.order_id)
            .bind(&session.user_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(internal_err)?;

    let order = match order {
        Some(o) => o,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Pesanan tidak ditemukan.")),
    };

    let ret_id = format!("ret-{}", Uuid::new_v4());
    let now_str = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO disputes_returns (id, order_id, buyer_id, shop_id, reason, evidence_url, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'submitted', ?7, ?7)",
    )
    .bind(&ret_id)
    .bind(&order.id)
    .bind(&session.user_id)
    .bind(&order.shop_id)
    .bind(req.reason.trim())
    .bind(evidence)
    .bind(&now_str)
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    sqlx::query("UPDATE orders SET order_status = 'retur', updated_at = ?1 WHERE id = ?2")
        .bind(&now_str)
        .bind(&order.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    if let Ok(Some(owner_id)) =
        sqlx::query_scalar::<_, String>("SELECT owner_id FROM shops WHERE id = ?1")
            .bind(&order.shop_id)
            .fetch_optional(&state.pool)
            .await
    {
        create_notification(
            &state.pool,
            &owner_id,
            "Pengajuan Retur Baru",
            &format!(
                "Pembeli mengajukan retur untuk pesanan {}. Silakan tinjau bukti foto.",
                order.order_code
            ),
            "info",
        )
        .await;
    }

    Ok(Json(json!({
        "id": ret_id,
        "message": "Pengajuan retur & bukti foto berhasil dikirim ke Penjual."
    })))
}
