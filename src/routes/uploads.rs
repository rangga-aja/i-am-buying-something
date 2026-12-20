use axum::{
    extract::{Multipart, State},
    http::{HeaderMap, StatusCode},
    routing::post,
    Json, Router,
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    models::AppState,
    routes::{err_resp, internal_err, require_session_with_csrf, ApiResult},
    security::validate_image_bytes,
};

pub fn router() -> Router<AppState> {
    Router::new().route("/", post(upload_image))
}

async fn upload_image(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult<Value> {
    let _session = require_session_with_csrf(&state, &headers).await?;

    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| err_resp(StatusCode::BAD_REQUEST, "Payload multipart tidak valid."))?
    {
        if field.name() == Some("file") {
            let data = field.bytes().await.map_err(|_| {
                err_resp(
                    StatusCode::BAD_REQUEST,
                    "Gagal membaca data gambar (maksimal 2 MB).",
                )
            })?;
            file_bytes = Some(data.to_vec());
            break;
        }
    }

    let bytes = file_bytes.ok_or_else(|| {
        err_resp(
            StatusCode::BAD_REQUEST,
            "Field 'file' wajib disertakan untuk unggah gambar.",
        )
    })?;

    let ext = validate_image_bytes(&bytes)
        .map_err(|msg| err_resp(StatusCode::BAD_REQUEST, msg))?;

    tokio::fs::create_dir_all(&state.config.upload_dir)
        .await
        .map_err(internal_err)?;

    let safe_name = format!("{}.{}", Uuid::new_v4(), ext);
    let dest_path = state.config.upload_dir.join(&safe_name);
    tokio::fs::write(&dest_path, &bytes)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({
        "url": format!("/uploads/{}", safe_name),
        "size": bytes.len(),
        "format": ext
    })))
}
