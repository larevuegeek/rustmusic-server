//! Échecs AirPlay dits à l'interface : un code stable, qu'elle traduit, et le message français.

use karbon_audio::output::airplay::AirplayFailure;

pub fn message(failure: AirplayFailure) -> (&'static str, &'static str) {
    match failure {
        AirplayFailure::Unreachable => ("airplay_unreachable", "L'appareil AirPlay ne répond pas : vérifiez qu'il est allumé et sur le même réseau."),
        AirplayFailure::Busy => ("airplay_busy", "L'appareil AirPlay est déjà utilisé par un autre appareil."),
        AirplayFailure::PasswordRequired => ("airplay_password", "L'appareil AirPlay demande un mot de passe : RustMusic ne sait pas encore le donner."),
        AirplayFailure::Lost => ("airplay_lost", "La connexion avec l'appareil AirPlay a été coupée."),
        AirplayFailure::PairingRequired => ("airplay_pairing_required", "L'appareil demande à être associé avec un code."),
        AirplayFailure::WrongCode => ("airplay_wrong_code", "Code incorrect."),
        AirplayFailure::ClockRefused => (
            "airplay_clock_refused",
            "L'appareil n'a pas pu se régler sur l'horloge de RustMusic. Vérifiez que le pare-feu du serveur autorise RustMusic (UDP entrant). Certains appareils (Sonos Era, Samsung) ne sont pas encore pris en charge.",
        ),
        _ => ("airplay_refused", "L'appareil AirPlay a refusé la lecture."),
    }
}

/// Pendant une association : un refus n'a rien à voir avec la lecture (trop d'essais, le plus souvent).
pub fn pairing_message(failure: AirplayFailure) -> (&'static str, &'static str) {
    match failure {
        AirplayFailure::Refused => ("airplay_pairing_refused", "L'appareil refuse l'association pour l'instant. Attendez quelques minutes ou redémarrez-le, puis réessayez."),
        other => message(other),
    }
}
