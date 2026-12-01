//! Le serveur s'annonce sur le réseau local en mDNS (Bonjour, Avahi) : une
//! application RustMusic le trouve sans qu'on tape son adresse.
//!
//! Le socket écoute le port 5353 en le partageant (`SO_REUSEADDR`, et
//! `SO_REUSEPORT` sur Unix) avec le service mDNS du système, et rejoint le
//! groupe 224.0.0.251 sur chaque carte locale (pas les tunnels VPN). Le
//! serveur s'annonce au démarrage, puis répond aux recherches de
//! `_rustmusic._tcp`.
//!
//! `MDNS_ENABLED=false` coupe l'annonce. En Docker, le multicast ne traverse
//! pas le réseau « bridge » : il faut `network_mode: host`.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use socket2::{Domain, Protocol, SockRef, Socket, Type};
use tokio::net::UdpSocket;
use tracing::{debug, info, warn};

use super::mdns_packet::{Advert, Reply, announcement, answer, parse_query};
use crate::core::network_player::interfaces::{lan_ipv4, lan_ipv4s, local_ip_toward};

const MDNS_ADDR: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const MDNS_PORT: u16 = 5353;

/// L'annonce en cours : ce qu'on annonce, et le socket par lequel.
struct Running {
    advert: Arc<RwLock<Advert>>,
    socket: Arc<UdpSocket>,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// L'annonce est-elle voulue ? (`MDNS_ENABLED`, oui par défaut)
fn enabled() -> bool {
    std::env::var("MDNS_ENABLED")
        .map(|value| !matches!(value.trim().to_ascii_lowercase().as_str(), "false" | "0" | "no" | "off"))
        .unwrap_or(true)
}

/// Démarre l'annonce. Sans port 5353 disponible, le serveur tourne sans :
/// on saisit alors son adresse dans l'application.
pub async fn start(advert: Advert) {
    if !enabled() {
        info!("Annonce mDNS coupée (MDNS_ENABLED=false)");
        return;
    }

    let socket = match bind() {
        Ok(socket) => Arc::new(socket),
        Err(error) => {
            warn!("Annonce mDNS impossible (port {MDNS_PORT} : {error}) : les applications devront saisir l'adresse du serveur");
            return;
        }
    };

    let advert = Arc::new(RwLock::new(advert));

    if let Ok(mut running) = RUNNING.lock() {
        *running = Some(Running { advert: advert.clone(), socket: socket.clone() });
    }

    info!("Serveur annoncé sur le réseau local (mDNS _rustmusic._tcp)");

    tokio::spawn(announce(socket.clone(), advert.clone()));
    tokio::spawn(respond(socket, advert));
}

/// Le serveur a changé de nom : l'annonce suit (le TXT `name`).
pub fn rename(name: &str) {
    let Some((socket, advert)) = RUNNING
        .lock()
        .ok()
        .and_then(|running| running.as_ref().map(|r| (r.socket.clone(), r.advert.clone())))
    else {
        return;
    };

    if let Ok(mut current) = advert.write() {
        current.name = name.to_string();
    }

    tokio::spawn(announce(socket, advert));
}

fn bind() -> std::io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(all(unix, not(any(target_os = "solaris", target_os = "illumos", target_os = "cygwin"))))]
    socket.set_reuse_port(true)?;
    socket.bind(&SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, MDNS_PORT).into())?;
    //RFC 6762 §11 : TTL IP de 255 pour le multicast
    socket.set_multicast_ttl_v4(255)?;
    socket.set_nonblocking(true)?;

    let mut joined = 0;
    for ip in lan_ipv4s() {
        match socket.join_multicast_v4(&MDNS_ADDR, &ip) {
            Ok(()) => joined += 1,
            Err(error) => debug!("mDNS : groupe non rejoint sur {ip} ({error})"),
        }
    }
    if joined == 0 {
        socket.join_multicast_v4(&MDNS_ADDR, &Ipv4Addr::UNSPECIFIED)?;
    }

    UdpSocket::from_std(socket.into())
}

/// Annonce spontanée sur chaque carte, deux fois à une seconde d'écart
/// (RFC 6762 §8.3).
async fn announce(socket: Arc<UdpSocket>, advert: Arc<RwLock<Advert>>) {
    for round in 0..2 {
        if round > 0 {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }

        let Ok(current) = advert.read().map(|a| a.clone()) else { return };

        for ip in lan_ipv4s() {
            send_multicast(&socket, ip, &announcement(&current, ip)).await;
        }
    }
}

/// Répond aux recherches tant que le serveur tourne.
async fn respond(socket: Arc<UdpSocket>, advert: Arc<RwLock<Advert>>) {
    let mut buf = [0u8; 9000];

    loop {
        let (len, from) = match socket.recv_from(&mut buf).await {
            Ok(received) => received,
            Err(error) => {
                debug!("mDNS : réception impossible ({error})");
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };

        let Some(query) = parse_query(&buf[..len]) else { continue };
        let SocketAddr::V4(from) = from else { continue };

        //L'adresse annoncée est celle de la carte qui mène au demandeur
        let Some(ip) = local_ip_toward(*from.ip()).or_else(lan_ipv4) else { continue };
        let Ok(current) = advert.read().map(|a| a.clone()) else { return };

        //Port source ≠ 5353 : client « legacy » (§6.7), réponse à lui seul
        let legacy = from.port() != MDNS_PORT;
        let reply = if legacy { Reply::Legacy } else { Reply::Multicast };

        let Some(packet) = answer(&query, &current, ip, reply) else { continue };

        if legacy || query.questions.iter().any(|q| q.unicast) {
            let _ = socket.send_to(&packet, SocketAddr::V4(from)).await;
        } else {
            send_multicast(&socket, ip, &packet).await;
        }
    }
}

/// Envoie au groupe mDNS par la carte `ip`.
async fn send_multicast(socket: &UdpSocket, ip: Ipv4Addr, packet: &[u8]) {
    if let Err(error) = SockRef::from(socket).set_multicast_if_v4(&ip) {
        debug!("mDNS : carte {ip} indisponible ({error})");
        return;
    }

    let group = SocketAddr::new(IpAddr::V4(MDNS_ADDR), MDNS_PORT);
    if let Err(error) = socket.send_to(packet, group).await {
        debug!("mDNS : envoi impossible par {ip} ({error})");
    }
}
