use super::*;
use axum::extract::Query;
use serde::Deserialize;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/support", get(read).post(send))
        .route("/support/inbox", get(inbox))
}

#[derive(Deserialize)]
struct Conversation {
    buyer: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    buyer: Option<String>,
    text: String,
}

fn recipient(
    session: &SessionContext,
    id: Option<String>,
) -> Result<String, (StatusCode, Json<Value>)> {
    if session.role == "buyer" {
        return Ok(session.user_id.clone());
    }
    id.ok_or_else(|| err_resp(StatusCode::BAD_REQUEST, "Pilih pembeli."))
}

async fn inbox(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    require_role(&state, &headers, &["admin"]).await?;
    let rows:Vec<(String,String,i64)>=sqlx::query_as("SELECT u.id,u.name,max(m.id) FROM users u JOIN support_messages m ON u.id=m.buyer_id GROUP BY u.id ORDER BY max(m.id) DESC")
        .fetch_all(&state.pool).await.map_err(internal_err)?;
    Ok(Json(json!(rows
        .into_iter()
        .map(|(id, name, last)| json!({"id":id,"name":name,"last":last}))
        .collect::<Vec<_>>())))
}

async fn read(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<Conversation>,
) -> ApiResult<Value> {
    let session = require_role(&state, &headers, &["buyer", "admin"]).await?;
    let buyer = recipient(&session, q.buyer)?;
    let rows:Vec<(i64,String,String,String)>=sqlx::query_as("SELECT id,sender_id,body,created_at FROM support_messages WHERE buyer_id=? ORDER BY id DESC LIMIT 100")
        .bind(buyer).fetch_all(&state.pool).await.map_err(internal_err)?;
    Ok(Json(json!(rows.into_iter().rev().map(|(id,sender,body,at)|json!({"id":id,"mine":sender==session.user_id,"body":body,"at":at})).collect::<Vec<_>>())))
}

async fn send(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<Message>,
) -> ApiResult<Value> {
    let session = require_role_with_csrf(&state, &headers, &["buyer", "admin"]).await?;
    let buyer = recipient(&session, req.buyer)?;
    let text = req.text.trim();
    if !(1..=1200).contains(&text.chars().count()) {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Pesan harus berisi 1 hingga 1.200 karakter.",
        ));
    }
    let result=sqlx::query("INSERT INTO support_messages(buyer_id,sender_id,body,created_at) SELECT id,?,?,? FROM users WHERE id=? AND role='buyer'")
        .bind(session.user_id).bind(text).bind(Utc::now().to_rfc3339()).bind(buyer).execute(&state.pool).await.map_err(internal_err)?;
    if result.rows_affected() == 0 {
        return Err(err_resp(StatusCode::NOT_FOUND, "Pembeli tidak ditemukan."));
    }
    Ok(Json(json!({"sent":true})))
}
