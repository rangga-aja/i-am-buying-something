use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, SqlitePool};
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::config::AppConfig;
use crate::security::RateLimiter;

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub config: Arc<AppConfig>,
    pub started_at: DateTime<Utc>,
    pub metrics: Arc<RwLock<SystemMetrics>>,
    pub rate_limiter: RateLimiter,
}

#[derive(Clone, Debug)]
pub struct SessionContext {
    pub session_id: String,
    pub user_id: String,
    pub role: String,
    pub name: String,
    pub email: String,
    pub csrf_token: String,
}

#[derive(Default, Debug)]
pub struct SystemMetrics {
    pub total_requests: u64,
    pub error_count: u64,
    pub recent_latencies_ms: VecDeque<f64>,
}

impl SystemMetrics {
    pub fn record_request(&mut self, latency_ms: f64, is_error: bool) {
        self.total_requests += 1;
        if is_error {
            self.error_count += 1;
        }
        if self.recent_latencies_ms.len() >= 100 {
            self.recent_latencies_ms.pop_front();
        }
        self.recent_latencies_ms.push_back(latency_ms);
    }

    pub fn avg_latency_ms(&self) -> f64 {
        if self.recent_latencies_ms.is_empty() {
            return 0.0;
        }
        let sum: f64 = self.recent_latencies_ms.iter().sum();
        (sum / self.recent_latencies_ms.len() as f64 * 100.0).round() / 100.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct UserRow {
    pub id: String,
    pub name: String,
    pub email: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub role: String,
    pub is_active: i64,
    #[allow(dead_code)]
    #[serde(skip_serializing)]
    pub two_fa_code: Option<String>,
    pub failed_2fa_attempts: i64,
    pub locked_until: Option<String>,
    #[allow(dead_code)]
    #[serde(skip_serializing)]
    pub remember_token: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ShopRow {
    pub id: String,
    pub owner_id: String,
    pub name: String,
    pub city: String,
    pub description: String,
    pub verification_status: String,
    pub revision_note: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ProductRow {
    pub id: String,
    pub shop_id: String,
    pub sku: String,
    pub name: String,
    pub category: String,
    pub price: i64,
    pub stock: i64,
    pub b2b_stock_expected: i64,
    pub is_locked_oversell: i64,
    pub rating: f64,
    pub sold_count: i64,
    pub description: String,
    pub specs_json: String,
    pub images_json: String,
    pub meta_title: String,
    pub slug: String,
    pub seo_keywords: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ProductCatalogItem {
    pub id: String,
    pub shop_id: String,
    pub shop_name: String,
    pub shop_city: String,
    pub shop_verified: String,
    pub sku: String,
    pub name: String,
    pub category: String,
    pub price: i64,
    pub stock: i64,
    pub is_locked_oversell: i64,
    pub rating: f64,
    pub sold_count: i64,
    pub description: String,
    pub specs_json: String,
    pub images_json: String,
    pub meta_title: String,
    pub slug: String,
    pub seo_keywords: String,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ProductVariantRow {
    pub id: String,
    pub product_id: String,
    pub character_option: String,
    pub side_option: String,
    pub sku_variant: String,
    pub stock: i64,
    pub price_delta: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct CartItemView {
    pub id: String,
    pub user_id: String,
    pub product_id: String,
    pub variant_id: Option<String>,
    pub quantity: i64,
    pub product_name: String,
    pub shop_id: String,
    pub shop_name: String,
    pub shop_city: String,
    pub unit_price: i64,
    pub available_stock: i64,
    pub is_locked_oversell: i64,
    pub product_status: String,
    pub image_url: String,
    pub character_option: Option<String>,
    pub side_option: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct OrderRow {
    pub id: String,
    pub order_code: String,
    pub buyer_id: String,
    pub shop_id: String,
    pub shipping_address: String,
    pub courier: String,
    pub shipping_cost: i64,
    pub subtotal: i64,
    pub total_amount: i64,
    pub payment_method: String,
    pub payment_status: String,
    pub order_status: String,
    pub escrow_status: String,
    pub tracking_number: Option<String>,
    pub buyer_review: Option<String>,
    pub buyer_rating: Option<i64>,
    pub voucher_code: Option<String>,
    pub discount_amount: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct OrderItemRow {
    pub id: String,
    pub order_id: String,
    pub product_id: String,
    pub variant_id: Option<String>,
    pub product_name: String,
    pub variant_label: String,
    pub unit_price: i64,
    pub quantity: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct QrStockLogRow {
    pub id: String,
    pub product_id: String,
    pub shop_id: String,
    pub actor_id: String,
    pub sku_scanned: String,
    pub scan_method: String,
    pub previous_stock: i64,
    pub new_stock: i64,
    pub b2b_discrepancy: i64,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct PaymentWebhookRow {
    pub id: String,
    pub order_id: String,
    pub order_code: String,
    pub provider: String,
    pub event_type: String,
    pub status: String,
    pub payload_json: String,
    pub retry_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct DisputeReturnRow {
    pub id: String,
    pub order_id: String,
    pub buyer_id: String,
    pub shop_id: String,
    pub reason: String,
    pub evidence_url: String,
    pub status: String,
    pub seller_note: Option<String>,
    pub admin_resolution: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct AuditLogRow {
    pub id: String,
    pub actor_id: Option<String>,
    pub actor_role: String,
    pub action: String,
    pub target_type: String,
    pub target_id: String,
    pub details: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct VoucherRow {
    pub id: String,
    pub code: String,
    pub shop_id: Option<String>,
    pub discount_type: String,
    pub discount_value: i64,
    pub min_spend: i64,
    pub max_discount: Option<i64>,
    pub quota: i64,
    pub used_count: i64,
    pub expires_at: Option<String>,
    pub is_active: i64,
    pub created_by: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct BuyerAddressRow {
    pub id: String,
    pub user_id: String,
    pub label: String,
    pub recipient_name: String,
    pub phone: String,
    pub full_address: String,
    pub is_default: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ProductReviewRow {
    pub id: String,
    pub order_id: String,
    pub product_id: String,
    pub buyer_id: String,
    pub buyer_name: String,
    pub rating: i64,
    pub comment: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct NotificationRow {
    pub id: String,
    pub user_id: String,
    pub title: String,
    pub message: String,
    pub kind: String,
    pub is_read: i64,
    pub created_at: String,
}
