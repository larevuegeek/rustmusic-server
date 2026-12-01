use serde::Deserialize;

/// POST /api/auth/pairing : l'adresse du serveur telle que l'utilisateur la voit
/// (celle de son navigateur), mise dans le QR code pour l'application.
#[derive(Debug, Deserialize)]
pub struct PairingRequest {
    pub server_url: String,
}

/// POST /api/auth/pairing/claim : le code scanné ou saisi dans l'application.
#[derive(Debug, Deserialize)]
pub struct PairingClaimRequest {
    pub code: String,
}
