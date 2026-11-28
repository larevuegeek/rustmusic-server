use axum::{
    extract::State,
    Json,
};

use crate::state::AppState;


pub async fn post_logout(
    State(state): State<AppState>,
) -> Json<String> {




    Json("OK".to_string())
}