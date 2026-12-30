//! Contoh untuk uji lokal. Tidak menyentuh database atau unggahan produksi.
use crate::{config::AppConfig, security::hash_password};
use chrono::Utc;
use sqlx::SqlitePool;
use uuid::Uuid;

pub const DB: &str = "sqlite:data/ambust-demo.db";

pub fn config() -> AppConfig {
    let port = std::env::var("AMBUST_DEMO_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3100);
    AppConfig {
        host: "127.0.0.1".into(),
        port,
        database_url: DB.into(),
        app_base_url: format!("http://127.0.0.1:{port}"),
        upload_dir: "data/demo-uploads".into(),
        session_secret: format!("{}{}", Uuid::new_v4(), Uuid::new_v4()),
        admin_bootstrap_email: None,
        admin_bootstrap_password: None,
    }
}

pub async fn seed(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    if sqlx::query_scalar::<_, i64>("SELECT count(*) FROM users")
        .fetch_one(&mut *tx)
        .await?
        > 0
    {
        return Ok(());
    }
    let now = Utc::now().to_rfc3339();
    let hash = hash_password("AmbustDemo26").map_err(sqlx::Error::Protocol)?;
    for (id, name, role) in [
        ("pembeli", "Rani Putri", "buyer"),
        ("penjual", "Dimas Satria", "seller"),
        ("admin", "Admin Ambust", "admin"),
        ("studio", "Nadia", "seller"),
        ("lokal", "Bayu", "seller"),
        ("baru", "Laras", "seller"),
    ] {
        sqlx::query("INSERT INTO users(id,name,email,password_hash,role,two_fa_code,created_at) VALUES(?,?,?,?,?,?,?)")
            .bind(id).bind(name).bind(format!("{id}@ambust.test")).bind(&hash).bind(role)
            .bind((role=="admin").then(crate::routes::auth::new_secret)).bind(&now).execute(&mut *tx).await?;
    }
    for (id, name, city, status) in [
        ("penjual", "MAD PIXELS", "Medan", "verified"),
        ("studio", "Ruang Studio", "Bandung", "verified"),
        ("lokal", "Dapur & Rumah", "Jakarta", "verified"),
        ("baru", "Kriya Deli", "Medan", "pending"),
    ] {
        sqlx::query("INSERT INTO shops(id,owner_id,name,city,verification_status,created_at) VALUES(?,?,?,?,?,?)")
          .bind(id).bind(id).bind(name).bind(city).bind(status).bind(&now).execute(&mut *tx).await?;
    }

    for (n,shop,name,category,price,stock,sold,rating,description,options) in [
        (1,"penjual","Headphone Wireless Aura Pro","Elektronik",489000,42,1280,4.9,"Bantalan lembut dengan peredam bising aktif untuk perjalanan dan bekerja. Baterai hingga 35 jam, termasuk kabel USB-C.","Standar|Dengan case"),
        (2,"studio","Sneakers Retro Forest","Fashion",329000,30,960,4.8,"Sepatu kasual dengan panel suede dan sol karet. Ukuran mengikuti standar EU.","38|39|40|41|42"),
        (3,"penjual","Kamera Mirrorless Retro X1","Hobi",3450000,8,870,4.9,"Kamera ringkas dengan lensa kit 16–50 mm. Paket berisi baterai, tali kamera, dan pengisi daya.",""),
        (4,"studio","Tote Bag Kanvas Olive","Fashion",119000,24,780,4.7,"Tas kanvas tebal dengan saku luar dan ruang untuk laptop hingga 14 inci. Ukuran 38 × 32 cm.",""),
        (5,"penjual","IEM Sonic Blue Clear","Elektronik",249000,14,510,4.9,"Earphone in-ear dengan kabel anyam yang bisa dilepas. Termasuk tiga ukuran eartip silikon.","3,5 mm|USB-C"),
        (6,"studio","Duo Serum Peach Glow","Kecantikan",159000,27,719,4.8,"Set serum wajah dalam dua ukuran. Botol 30 ml untuk di rumah dan 10 ml untuk bepergian.",""),
        (7,"lokal","Tumbler Ivory 900 ml","Kebutuhan Harian",129000,32,611,4.8,"Tumbler baja tahan karat dengan sedotan dan gagang. Tutup dapat dilepas untuk dibersihkan.",""),
        (8,"penjual","Smartwatch Active S2","Olahraga",379000,11,590,4.9,"Jam olahraga dengan pelacak aktivitas harian dan tali silikon yang dapat diganti.","40 mm|44 mm"),
        (9,"lokal","Keripik Balado Daun Jeruk","Kebutuhan Harian",24000,60,441,4.8,"Keripik kentang renyah berbumbu balado. Berat bersih 180 gram dalam kemasan zip.","Sedang|Pedas")
    ] {
        let id=format!("demo-{n}");
        sqlx::query("INSERT INTO products(id,shop_id,sku,name,category,price,stock,b2b_stock_expected,sold_count,rating,description,images_json,slug,created_at,updated_at) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)")
            .bind(&id).bind(shop).bind(format!("AMB-00{n}")).bind(name).bind(category).bind(price).bind(stock)
            .bind(if n==3 {10} else {stock}).bind(sold).bind(rating).bind(description)
            .bind(format!(r#"["/images/product-{n}.webp"]"#)).bind(&id).bind(&now).bind(&now).execute(&mut *tx).await?;
        for (idx,label) in options.split('|').filter(|s|!s.is_empty()).enumerate() {
            let sku=format!("AMB-00{n}-{idx}");
            sqlx::query("INSERT INTO product_variants(id,product_id,character_option,sku_variant,stock,price_delta) VALUES(?,?,?,?,?,?)")
                .bind(&sku).bind(&id).bind(label).bind(&sku).bind(stock / (1+options.matches('|').count() as i32))
                .bind(if n==1 && idx==1 {50000} else {0}).execute(&mut *tx).await?;
        }
    }
    sqlx::query("INSERT INTO vouchers(id,code,discount_type,discount_value,max_discount,quota,created_by,created_at) VALUES('promo','AMBUST50','percent',50,100000,500,'admin',?)")
        .bind(&now).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO orders(id,order_code,buyer_id,shop_id,shipping_address,courier,shipping_cost,subtotal,total_amount,payment_method,payment_status,created_at,updated_at) VALUES('pending-demo','AMB-DEMO-01','pembeli','penjual','Medan, Sumatera Utara','JNE Reguler',15000,3450000,3465000,'E-Wallet','timeout',?,?)")
        .bind(&now).bind(&now).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO order_items(id,order_id,product_id,product_name,unit_price,quantity) SELECT 'item-demo','pending-demo',id,name,price,1 FROM products WHERE id='demo-3'").execute(&mut *tx).await?;
    sqlx::query("INSERT INTO payment_webhooks(id,order_id,order_code,provider,event_type,status,payload_json,created_at,updated_at) VALUES('event-demo','pending-demo','AMB-DEMO-01','Ambust Demo','payment','timeout','{}',?,?)")
        .bind(&now).bind(&now).execute(&mut *tx).await?;
    tx.commit().await
}
