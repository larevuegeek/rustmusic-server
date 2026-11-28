use axum::{
    extract::State,
    Json,
};

use crate::AppState;



pub async fn get_tracks(
    State(state): State<AppState>,
) -> Json<Vec<String>> {

    
    let row: Vec<String> = vec![
        "toto".to_string(),
        "tata".to_string(),
    ];

    Json(row)
}