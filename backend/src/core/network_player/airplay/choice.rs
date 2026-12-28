//! L'appareil AirPlay choisi : trouvé par notre recherche (AirPlay 1), ou par celle de
//! karbon-audio quand AirPlay 2, à l'essai, est allumé.

use std::net::Ipv4Addr;
use std::time::Duration;

use karbon_audio::output::airplay::{Airplay2Access, Airplay2Device, AirplayEndpoint, AirplayOptions, discover_airplay_endpoints};

use super::device::AirplayDevice;
use crate::core::network_player::interfaces::local_ipv4s;

#[derive(Debug, Clone)]
pub enum AirplayChoice {
    Classic(AirplayDevice),
    Endpoint(Box<AirplayEndpoint>),
}

impl AirplayChoice {
    pub fn id(&self) -> &str {
        match self {
            Self::Classic(d) => &d.id,
            Self::Endpoint(e) => &e.id,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Classic(d) => &d.name,
            Self::Endpoint(e) => &e.name,
        }
    }

    pub fn model(&self) -> &str {
        match self {
            Self::Classic(d) => &d.model,
            Self::Endpoint(e) => &e.model,
        }
    }

    pub fn ip(&self) -> Ipv4Addr {
        match self {
            Self::Classic(d) => d.ip,
            Self::Endpoint(e) => e.ip,
        }
    }

    /// L'appareil AirPlay 2, s'il sera essayé.
    pub fn airplay2(&self) -> Option<&Airplay2Device> {
        match self {
            Self::Classic(_) => None,
            Self::Endpoint(e) => e.airplay2.as_ref(),
        }
    }

    /// Joignable aussi en AirPlay 1 ?
    pub fn has_airplay1(&self) -> bool {
        match self {
            Self::Classic(_) => true,
            Self::Endpoint(e) => e.airplay1.is_some(),
        }
    }

    /// Le même en AirPlay 1 seulement ; inchangé s'il ne l'accepte pas.
    pub fn as_airplay1(mut self) -> Self {
        if let Self::Endpoint(e) = &mut self
            && e.airplay1.is_some()
        {
            e.airplay2 = None;
        }
        self
    }
}

/// Appareils des deux générations qui répondent pendant `wait`, chacun une seule fois.
pub async fn discover_endpoints(wait: Duration) -> Vec<AirplayChoice> {
    let options = AirplayOptions { airplay2: true, ..AirplayOptions::default() };
    // Recherche bloquante : hors du moteur async.
    match tokio::task::spawn_blocking(move || discover_airplay_endpoints(wait, &local_ipv4s(), &options)).await {
        Ok(Ok(found)) => found.into_iter().map(usable).collect(),
        Ok(Err(e)) => {
            tracing::warn!("📡 Recherche AirPlay impossible : {e}");
            Vec::new()
        }
        // Panique du fil, déjà journalisée.
        Err(_) => Vec::new(),
    }
}

/// Un mot de passe AirPlay 2 n'est pas pris en charge : l'appareil reste en AirPlay 1 s'il l'accepte.
fn usable(endpoint: AirplayEndpoint) -> AirplayChoice {
    let password = endpoint.airplay2.as_ref().is_some_and(|d| d.access() == Airplay2Access::Password);
    let choice = AirplayChoice::Endpoint(Box::new(endpoint));
    if password { choice.as_airplay1() } else { choice }
}

#[cfg(test)]
mod tests {
    use super::*;
    use karbon_audio::output::airplay::{AirplayDevice as Device, AirplayDisplay, AirplayEncryption};

    fn both(flags: u64) -> AirplayEndpoint {
        let mut second = Airplay2Device::at("Salon", Ipv4Addr::LOCALHOST, 7000);
        second.flags = flags;
        let first = Device {
            id: "airplay:0011223344AA@Salon".into(),
            name: "Salon".into(),
            model: "AppleTV14,1".into(),
            ip: Ipv4Addr::LOCALHOST,
            port: 7000,
            encryption: AirplayEncryption::None,
            display: AirplayDisplay::default(),
        };
        let mut endpoint = AirplayEndpoint::from(first);
        endpoint.airplay2 = Some(second);
        endpoint
    }

    #[test]
    fn a_password_falls_back_to_airplay_1_only_when_the_device_has_it() {
        assert!(usable(both(0x4)).airplay2().is_some());
        assert!(usable(both(0x84)).airplay2().is_none());
        let mut alone = both(0x84);
        alone.airplay1 = None;
        assert!(usable(alone).airplay2().is_some());
    }

    #[test]
    fn airplay_1_can_be_forced() {
        let choice = usable(both(0x644)).as_airplay1();
        assert!(choice.airplay2().is_none() && choice.has_airplay1());
        assert_eq!(choice.id(), "airplay:0011223344AA@Salon", "l'identifiant gardé en base ne change pas");
    }
}
