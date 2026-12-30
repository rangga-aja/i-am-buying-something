use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{delete, get, patch, post},
    Json, Router,
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    models::{
        AppState, AuditLogRow, DisputeReturnRow, OrderRow, PaymentWebhookRow, ProductRow,
        QrStockLogRow, ShopRow, VoucherRow,
    },
    routes::{
        create_notification, csv_escape, err_resp, internal_err, require_role,
        require_role_with_csrf, write_audit_log, ApiResult,
    },
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(system_health))
        .route("/moderation", get(get_moderation_queue))
        .route("/users/:id", patch(set_user_status))
        .route("/shops/:id/verify", patch(verify_shop))
        .route("/products/:id/moderate", patch(moderate_product))
        .route("/disputes/:id/resolve", patch(resolve_dispute))
        .route("/payments", get(list_payments))
        .route("/payments/:webhook_id/reconcile", post(reconcile_payment))
        .route("/vouchers", get(list_admin_vouchers).post(create_admin_voucher))
        .route("/vouchers/:id", delete(delete_admin_voucher))
        .route("/orders/export", get(export_admin_orders_csv))
        .route("/stock-control", get(stock_control_overview))
        .route("/stock-control/:product_id/lock", post(toggle_lock_oversell))
        .route("/stock-control/:product_id/sync", post(sync_central_stock))
}

async fn system_health(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let _admin = require_role(&state, &headers, &["admin"]).await?;
    let uptime_secs = (Utc::now() - state.started_at).num_seconds().max(0);
    let db_ok = sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.pool)
        .await
        .is_ok();
    let (shops,payments,stock,chat):(i64,i64,i64,i64)=sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM shops WHERE verification_status='pending'),
                (SELECT COUNT(*) FROM payment_webhooks WHERE status IN ('timeout','failed')),
                (SELECT COUNT(*) FROM products WHERE status='active' AND b2b_stock_expected<>stock),
                (SELECT COUNT(*) FROM support_messages WHERE id IN
                    (SELECT MAX(id) FROM support_messages GROUP BY buyer_id) AND buyer_id=sender_id)"
    ).fetch_one(&state.pool).await.map_err(internal_err)?;

    let security_logs: Vec<AuditLogRow> = sqlx::query_as(
        "SELECT * FROM audit_logs ORDER BY created_at DESC LIMIT 20",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let metrics = state.metrics.read().await;
    Ok(Json(json!({
        "queue": {"shops":shops, "payments":payments,"stock":stock,"chat":chat},
        "uptime_seconds": uptime_secs,
        "total_requests": metrics.total_requests,
        "error_count": metrics.error_count,
        "avg_latency_ms": metrics.avg_latency_ms(),
        "db_status": if db_ok { "SQLite WAL Terhubung" } else { "Gangguan Koneksi DB" },
        "security_logs": security_logs
    })))
}

async fn get_moderation_queue(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let _admin = require_role(&state, &headers, &["admin"]).await?;

    let shops: Vec<ShopRow> = sqlx::query_as(
        "SELECT * FROM shops ORDER BY CASE WHEN verification_status = 'pending' THEN 0 ELSE 1 END, created_at DESC",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let products: Vec<ProductRow> = sqlx::query_as("SELECT * FROM products ORDER BY updated_at DESC")
        .fetch_all(&state.pool)
        .await
        .map_err(internal_err)?;

    let disputes: Vec<DisputeReturnRow> = sqlx::query_as(
        "SELECT * FROM disputes_returns ORDER BY CASE WHEN status = 'escalated_admin' THEN 0 ELSE 1 END, created_at DESC",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let users:Vec<(String,String,String,i64)>=sqlx::query_as(
        "SELECT id,name,role,is_active FROM users WHERE role IN ('buyer','seller') ORDER BY name"
    ).fetch_all(&state.pool).await.map_err(internal_err)?;

    Ok(Json(json!({
        "users": users.into_iter().map(|(id,name,role,active)|json!({"id":id, "name":name,"role":role,"active":active==1})).collect::<Vec<_>>(),
        "shops": shops,
        "products": products,
        "disputes": disputes
    })))
}

#[derive(Deserialize)]
pub struct VerifyShopReq {
    pub status: String,
    pub revision_note: Option<String>,
}

async fn verify_shop(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(shop_id): Path<String>,
    Json(req): Json<VerifyShopReq>,
) -> ApiResult<Value> {
    let admin = require_role_with_csrf(&state, &headers, &["admin"]).await?;
    if !["verified", "rejected", "suspended"].contains(&req.status.as_str()) {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Status verifikasi tidak valid.",
        ));
    }
    if req.status == "rejected" && req.revision_note.as_deref().unwrap_or("").trim().is_empty() {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Catatan revisi wajib diisi saat menolak pendaftaran toko UMKM.",
        ));
    }

    let updated = sqlx::query("UPDATE shops SET verification_status = ?1, revision_note = ?2 WHERE id = ?3")
        .bind(&req.status)
        .bind(&req.revision_note)
        .bind(&shop_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    if updated.rows_affected() == 0 {
        return Err(err_resp(StatusCode::NOT_FOUND, "Toko tidak ditemukan."));
    }

    write_audit_log(
        &state.pool,
        Some(&admin.user_id),
        "admin",
        "ADMIN_VERIFY_SHOP",
        "shop",
        &shop_id,
        &format!("Status toko diubah menjadi '{}'", req.status),
    )
    .await;

    if let Ok(Some(owner_id)) =
        sqlx::query_scalar::<_, String>("SELECT owner_id FROM shops WHERE id = ?1")
            .bind(&shop_id)
            .fetch_optional(&state.pool)
            .await
    {
        let (title, msg, kind) = if req.status == "verified" {
            (
                "Toko Diverifikasi",
                "Selamat! Toko UMKM Anda telah diverifikasi Admin dan siap berjualan.",
                "success",
            )
        } else {
            (
                "Status Verifikasi Toko",
                req.revision_note
                    .as_deref()
                    .unwrap_or("Status verifikasi toko Anda diperbarui."),
                "info",
            )
        };
        create_notification(&state.pool, &owner_id, title, msg, kind).await;
    }

    Ok(Json(json!({
        "message": format!("Status verifikasi toko diperbarui menjadi '{}'.", req.status)
    })))
}

#[derive(Deserialize)]
pub struct ModerateProductReq {
    pub action: String,
    pub reason: Option<String>,
}

async fn moderate_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<String>,
    Json(req): Json<ModerateProductReq>,
) -> ApiResult<Value> {
    let admin = require_role_with_csrf(&state, &headers, &["admin"]).await?;
    let prod: Option<ProductRow> = sqlx::query_as("SELECT * FROM products WHERE id = ?1")
        .bind(&product_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    let prod = match prod {
        Some(p) => p,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Produk tidak ditemukan.")),
    };

    let now_str = Utc::now().to_rfc3339();
    let msg = match req.action.as_str() {
        "takedown" => {
            sqlx::query("UPDATE products SET status = 'takedown', updated_at = ?1 WHERE id = ?2")
                .bind(&now_str)
                .bind(&prod.id)
                .execute(&state.pool)
                .await
                .map_err(internal_err)?;
            "Produk berhasil di-takedown dari katalog Pembeli."
        }
        "restore" => {
            sqlx::query("UPDATE products SET status = 'active', updated_at = ?1 WHERE id = ?2")
                .bind(&now_str)
                .bind(&prod.id)
                .execute(&state.pool)
                .await
                .map_err(internal_err)?;
            "Produk dipulihkan dan tampil kembali di katalog."
        }
        "suspend_seller" => {
            sqlx::query("UPDATE products SET status = 'takedown', updated_at = ?1 WHERE id = ?2")
                .bind(&now_str)
                .bind(&prod.id)
                .execute(&state.pool)
                .await
                .map_err(internal_err)?;
            sqlx::query(
                "UPDATE shops SET verification_status = 'suspended', revision_note = ?1 WHERE id = ?2",
            )
            .bind(
                req.reason
                    .as_deref()
                    .unwrap_or("Pelanggaran kebijakan platform"),
            )
            .bind(&prod.shop_id)
            .execute(&state.pool)
            .await
            .map_err(internal_err)?;
            "Produk ditakedown dan akun toko disuspend."
        }
        _ => return Err(err_resp(StatusCode::BAD_REQUEST, "Aksi moderasi tidak valid.")),
    };

    write_audit_log(
        &state.pool,
        Some(&admin.user_id),
        "admin",
        "ADMIN_MODERATE_PRODUCT",
        "product",
        &prod.id,
        msg,
    )
    .await;

    Ok(Json(json!({ "message": msg })))
}

#[derive(Deserialize)]
pub struct ResolveDisputeReq {
    pub resolution: String,
    pub note: String,
}

async fn resolve_dispute(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(dispute_id): Path<String>,
    Json(req): Json<ResolveDisputeReq>,
) -> ApiResult<Value> {
    let admin = require_role_with_csrf(&state, &headers, &["admin"]).await?;
    let disp: Option<DisputeReturnRow> = sqlx::query_as("SELECT * FROM disputes_returns WHERE id = ?1")
        .bind(&dispute_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    let disp = match disp {
        Some(d) => d,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Tiket sengketa tidak ditemukan.")),
    };

    if !["resolved_refund", "resolved_rejected"].contains(&req.resolution.as_str()) {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Keputusan sengketa tidak valid."));
    }

    let now_str = Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE disputes_returns SET status = ?1, admin_resolution = ?2, updated_at = ?3 WHERE id = ?4",
    )
    .bind(&req.resolution)
    .bind(req.note.trim())
    .bind(&now_str)
    .bind(&disp.id)
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    if req.resolution == "resolved_refund" {
        sqlx::query(
            "UPDATE orders SET payment_status = 'refunded', escrow_status = 'refunded', updated_at = ?1 WHERE id = ?2",
        )
        .bind(&now_str)
        .bind(&disp.order_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;
    } else {
        sqlx::query(
            "UPDATE orders SET order_status = 'selesai', escrow_status = 'released', updated_at = ?1 WHERE id = ?2",
        )
        .bind(&now_str)
        .bind(&disp.order_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;
    }

    write_audit_log(
        &state.pool,
        Some(&admin.user_id),
        "admin",
        "ADMIN_RESOLVE_DISPUTE",
        "dispute",
        &disp.id,
        &format!("Sengketa diputuskan: {} ({})", req.resolution, req.note.trim()),
    )
    .await;

    let decision_msg = if req.resolution == "resolved_refund" {
        "Admin memutuskan sengketa: refund dikembalikan ke Pembeli."
    } else {
        "Admin memutuskan sengketa: retur ditolak & dana escrow dilepas ke Penjual."
    };
    create_notification(
        &state.pool,
        &disp.buyer_id,
        "Keputusan Sengketa Retur",
        decision_msg,
        "info",
    )
    .await;
    if let Ok(Some(owner_id)) =
        sqlx::query_scalar::<_, String>("SELECT owner_id FROM shops WHERE id = ?1")
            .bind(&disp.shop_id)
            .fetch_optional(&state.pool)
            .await
    {
        create_notification(
            &state.pool,
            &owner_id,
            "Keputusan Sengketa Retur",
            decision_msg,
            "info",
        )
        .await;
    }

    Ok(Json(json!({ "message": "Keputusan sengketa berhasil diterapkan." })))
}

#[derive(Deserialize)]
pub struct AdminCreateVoucherReq {
    pub code: String,
    pub discount_type: String,
    pub discount_value: i64,
    #[serde(default)]
    pub min_spend: i64,
    pub max_discount: Option<i64>,
    pub quota: i64,
    pub expires_at: Option<String>,
}

async fn list_admin_vouchers(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let _admin = require_role(&state, &headers, &["admin"]).await?;
    let vouchers: Vec<VoucherRow> =
        sqlx::query_as("SELECT * FROM vouchers ORDER BY CASE WHEN shop_id IS NULL THEN 0 ELSE 1 END, created_at DESC")
            .fetch_all(&state.pool)
            .await
            .map_err(internal_err)?;

    Ok(Json(json!({ "vouchers": vouchers })))
}

async fn create_admin_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<AdminCreateVoucherReq>,
) -> ApiResult<Value> {
    let admin = require_role_with_csrf(&state, &headers, &["admin"]).await?;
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
            format!("Kode voucher '{}' sudah terdaftar.", code),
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
         VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, ?7, 0, ?8, 1, ?9, ?10)",
    )
    .bind(&id)
    .bind(&code)
    .bind(&req.discount_type)
    .bind(req.discount_value)
    .bind(req.min_spend)
    .bind(req.max_discount.filter(|&m| m > 0))
    .bind(req.quota)
    .bind(exp)
    .bind(&admin.user_id)
    .bind(Utc::now().to_rfc3339())
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "id": id,
        "code": code,
        "message": format!("Voucher platform '{}' berhasil dibuat.", code)
    })))
}

async fn delete_admin_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(voucher_id): Path<String>,
) -> ApiResult<Value> {
    let _admin = require_role_with_csrf(&state, &headers, &["admin"]).await?;
    sqlx::query("DELETE FROM vouchers WHERE id = ?1")
        .bind(&voucher_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({ "message": "Voucher dihapus." })))
}

async fn export_admin_orders_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<Value>)> {
    let _admin = require_role(&state, &headers, &["admin"]).await?;
    let orders: Vec<OrderRow> =
        sqlx::query_as("SELECT * FROM orders ORDER BY created_at DESC")
            .fetch_all(&state.pool)
            .await
            .map_err(internal_err)?;

    let mut csv = String::from("Kode Order,ID Toko,Tanggal,Status Order,Status Bayar,Escrow,Metode Bayar,Subtotal,Voucher,Diskon,Ongkir,Total,Resi\r\n");
    for o in orders {
        csv.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{}\r\n",
            csv_escape(&o.order_code),
            csv_escape(&o.shop_id),
            csv_escape(&o.created_at),
            csv_escape(&o.order_status),
            csv_escape(&o.payment_status),
            csv_escape(&o.escrow_status),
            csv_escape(&o.payment_method),
            o.subtotal,
            csv_escape(o.voucher_code.as_deref().unwrap_or("")),
            o.discount_amount,
            o.shipping_cost,
            o.total_amount,
            csv_escape(o.tracking_number.as_deref().unwrap_or("")),
        ));
    }

    let mut resp = (StatusCode::OK, csv).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"laporan-transaksi-ambust.csv\""),
    );
    Ok(resp)
}

async fn list_payments(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let _admin = require_role(&state, &headers, &["admin"]).await?;

    let webhooks: Vec<PaymentWebhookRow> =
        sqlx::query_as("SELECT * FROM payment_webhooks ORDER BY created_at DESC")
            .fetch_all(&state.pool)
            .await
            .map_err(internal_err)?;

    let orders: Vec<OrderRow> = sqlx::query_as("SELECT * FROM orders ORDER BY created_at DESC")
        .fetch_all(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({
        "webhooks": webhooks,
        "orders": orders
    })))
}

#[derive(Deserialize)]
pub struct ReconcilePaymentReq {
    pub action: String,
}

async fn reconcile_payment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(webhook_id): Path<String>,
    Json(req): Json<ReconcilePaymentReq>,
) -> ApiResult<Value> {
    let admin = require_role_with_csrf(&state, &headers, &["admin"]).await?;
    let wh: Option<PaymentWebhookRow> = sqlx::query_as("SELECT * FROM payment_webhooks WHERE id = ?1")
        .bind(&webhook_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    let wh = match wh {
        Some(w) => w,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Log webhook tidak ditemukan.")),
    };

    let now_str = Utc::now().to_rfc3339();
    let msg = match req.action.as_str() {
        "retry_reconcile" => {
            let mut tx=state.pool.begin().await.map_err(internal_err)?;
            let updated=sqlx::query(
                "UPDATE payment_webhooks SET status='reconciled',retry_count=retry_count+1,updated_at=?
                 WHERE id=? AND status IN ('timeout','failed')"
            ).bind(&now_str).bind(&wh.id).execute(&mut *tx).await.map_err(internal_err)?;
            let order=sqlx::query(
                "UPDATE orders SET payment_status='paid',order_status='diproses',updated_at=?
                 WHERE id=? AND order_status='menunggu_bayar' AND payment_status IN ('pending','timeout','failed') AND escrow_status='held'"
            ).bind(&now_str).bind(&wh.order_id).execute(&mut *tx).await.map_err(internal_err)?;
            if updated.rows_affected()!=1 || order.rows_affected()!=1 {
                return Err(err_resp(StatusCode::CONFLICT,"Transaksi sudah berubah atau tidak dapat direkonsiliasi."));
            }
            tx.commit().await.map_err(internal_err)?;

            "Rekonsiliasi pembayaran berhasil disinkronkan ke status Lunas."
        }
        "hold_escrow" => {
            sqlx::query("UPDATE orders SET escrow_status = 'frozen', updated_at = ?1 WHERE id = ?2")
                .bind(&now_str)
                .bind(&wh.order_id)
                .execute(&state.pool)
                .await
                .map_err(internal_err)?;
            "Dana escrow ditahan untuk investigasi."
        }
        "cancel_fraud" => {
            sqlx::query(
                "UPDATE payment_webhooks SET status = 'duplicate_fraud', updated_at = ?1 WHERE id = ?2",
            )
            .bind(&now_str)
            .bind(&wh.id)
            .execute(&state.pool)
            .await
            .map_err(internal_err)?;
            sqlx::query(
                "UPDATE orders SET payment_status = 'failed', order_status = 'dibatalkan', escrow_status = 'refunded', updated_at = ?1 WHERE id = ?2",
            )
            .bind(&now_str)
            .bind(&wh.order_id)
            .execute(&state.pool)
            .await
            .map_err(internal_err)?;
            "Transaksi bermasalah dibatalkan."
        }
        _ => return Err(err_resp(StatusCode::BAD_REQUEST, "Aksi rekonsiliasi tidak valid.")),
    };

    write_audit_log(
        &state.pool,
        Some(&admin.user_id),
        "admin",
        "ADMIN_PAYMENT_RECONCILE",
        "webhook",
        &wh.id,
        msg,
    )
    .await;

    Ok(Json(json!({ "message": msg })))
}

async fn stock_control_overview(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let _admin = require_role(&state, &headers, &["admin"]).await?;

    let products: Vec<ProductRow> = sqlx::query_as(
        "SELECT * FROM products ORDER BY ABS(stock - b2b_stock_expected) DESC, updated_at DESC",
    )
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let qr_logs: Vec<QrStockLogRow> =
        sqlx::query_as("SELECT * FROM qr_stock_logs ORDER BY created_at DESC LIMIT 25")
            .fetch_all(&state.pool)
            .await
            .map_err(internal_err)?;

    Ok(Json(json!({
        "products": products,
        "qr_logs": qr_logs
    })))
}

async fn toggle_lock_oversell(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<String>,
) -> ApiResult<Value> {
    let admin = require_role_with_csrf(&state, &headers, &["admin"]).await?;
    let prod: Option<ProductRow> = sqlx::query_as("SELECT * FROM products WHERE id = ?1")
        .bind(&product_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    let prod = match prod {
        Some(p) => p,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Produk tidak ditemukan.")),
    };

    let new_lock = if prod.is_locked_oversell == 1 { 0 } else { 1 };
    let now_str = Utc::now().to_rfc3339();

    sqlx::query("UPDATE products SET is_locked_oversell = ?1, updated_at = ?2 WHERE id = ?3")
        .bind(new_lock)
        .bind(&now_str)
        .bind(&prod.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    let msg = if new_lock == 1 {
        format!(
            "Item {} dikunci sementara (Prevent Overselling) untuk audit stok.",
            prod.sku
        )
    } else {
        format!("Kunci overselling pada {} dibuka kembali.", prod.sku)
    };

    write_audit_log(
        &state.pool,
        Some(&admin.user_id),
        "admin",
        "ADMIN_LOCK_OVERSELL",
        "product",
        &prod.id,
        &msg,
    )
    .await;

    Ok(Json(json!({
        "is_locked_oversell": new_lock,
        "message": msg
    })))
}

async fn sync_central_stock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(product_id): Path<String>,
) -> ApiResult<Value> {
    let admin = require_role_with_csrf(&state, &headers, &["admin"]).await?;
    let prod: Option<ProductRow> = sqlx::query_as("SELECT * FROM products WHERE id = ?1")
        .bind(&product_id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    let prod = match prod {
        Some(p) => p,
        None => return Err(err_resp(StatusCode::NOT_FOUND, "Produk tidak ditemukan.")),
    };

    let now_str = Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE products SET b2b_stock_expected = stock, is_locked_oversell = 0, updated_at = ?1 WHERE id = ?2",
    )
    .bind(&now_str)
    .bind(&prod.id)
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    sqlx::query(
        "INSERT INTO qr_stock_logs (id, product_id, shop_id, actor_id, sku_scanned, scan_method, previous_stock, new_stock, b2b_discrepancy, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'admin_sync', ?6, ?6, 0, 'Sinkronisasi Stok Terpusat oleh Admin', ?7)",
    )
    .bind(format!("qrl-{}", Uuid::new_v4()))
    .bind(&prod.id)
    .bind(&prod.shop_id)
    .bind(&admin.user_id)
    .bind(&prod.sku)
    .bind(prod.stock)
    .bind(&now_str)
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    write_audit_log(
        &state.pool,
        Some(&admin.user_id),
        "admin",
        "ADMIN_SYNC_CENTRAL_STOCK",
        "product",
        &prod.id,
        &format!("Sinkronisasi terpusat {} selesai (Stok = {}).", prod.sku, prod.stock),
    )
    .await;

    Ok(Json(json!({
        "message": format!("Stok terpusat {} berhasil disinkronkan ({} unit).", prod.sku, prod.stock)
    })))
}


#[derive(Deserialize)]
struct UserStatus { active:bool }

async fn set_user_status(
    State(state):State<AppState>, headers:HeaderMap, Path(id):Path<String>, Json(req):Json<UserStatus>
) -> ApiResult<Value> {
    let admin=require_role_with_csrf(&state,&headers,&["admin"]).await?;
    let mut tx=state.pool.begin().await.map_err(internal_err)?;
    let result=sqlx::query("UPDATE users SET is_active=? WHERE id=? AND role IN ('buyer','seller') AND is_active<>?")
        .bind(req.active).bind(&id).bind(req.active).execute(&mut *tx).await.map_err(internal_err)?;
    if result.rows_affected()!=1 {
        return Err(err_resp(StatusCode::CONFLICT,"Status akun sudah berubah atau akun tidak ditemukan."));
    }
    if !req.active {
        sqlx::query("DELETE FROM sessions WHERE user_id=?").bind(&id).execute(&mut *tx).await.map_err(internal_err)?;
    }
    let message=if req.active {"Akun diaktifkan kembali."} else {"Akun ditangguhkan."};
    sqlx::query("INSERT INTO audit_logs(id,actor_id,actor_role,action,target_type,target_id,details,created_at) VALUES(?,?,'admin','USER_STATUS','user',?,?,?)")
        .bind(Uuid::new_v4().to_string()).bind(admin.user_id).bind(&id).bind(message).bind(Utc::now().to_rfc3339())
        .execute(&mut *tx).await.map_err(internal_err)?;
    tx.commit().await.map_err(internal_err)?;
    Ok(Json(json!({"message":message})))
}
