//! Paquets mDNS / DNS-SD (RFC 6762, RFC 6763) de l'annonce du serveur :
//! lecture des questions, écriture des réponses. Aucune entrée-sortie ici.
//!
//! Le serveur s'annonce comme le service `_rustmusic._tcp.local` :
//!
//! ```text
//! _rustmusic._tcp.local          PTR  RustMusic-1a2b3c4d._rustmusic._tcp.local
//! RustMusic-1a2b3c4d._rustmusic… SRV  0 0 <port> rustmusic-1a2b3c4d.local
//! RustMusic-1a2b3c4d._rustmusic… TXT  id=<uuid> name=<nom> api=<version>
//! rustmusic-1a2b3c4d.local       A    <adresse de la carte qui mène au client>
//! ```
//!
//! Le nom d'instance dérive de l'identifiant du serveur : il ne change pas
//! quand l'administrateur renomme le serveur, et deux serveurs du même nom
//! ne se marchent pas dessus. Le nom affiché est dans le TXT (`name`).

use std::net::Ipv4Addr;

/// Le type de service des serveurs RustMusic.
pub const SERVICE: &str = "_rustmusic._tcp.local";

/// Méta-requête DNS-SD : « quels types de services y a-t-il ? »
const SERVICES_META: &str = "_services._dns-sd._udp.local";

const TYPE_A: u16 = 1;
const TYPE_PTR: u16 = 12;
const TYPE_TXT: u16 = 16;
const TYPE_SRV: u16 = 33;
const TYPE_ANY: u16 = 255;

const CLASS_IN: u16 = 1;
/// Bit « cache-flush » (RFC 6762 §10.2) : ces enregistrements sont à nous seuls.
const CACHE_FLUSH: u16 = 0x8000;
/// Bit « réponse en unicast » d'une question (RFC 6762 §5.4).
const UNICAST_RESPONSE: u16 = 0x8000;

/// Durées de vie recommandées (RFC 6762 §10) : 75 min pour les noms de
/// service, 2 min pour ce qui dépend de l'adresse.
const TTL_SERVICE: u32 = 4500;
const TTL_HOST: u32 = 120;
/// Plafond des réponses à un client « legacy » (port source ≠ 5353, §6.7).
const TTL_LEGACY: u32 = 10;

/// Ce que le serveur annonce.
#[derive(Debug, Clone, PartialEq)]
pub struct Advert {
    /// Identifiant stable du serveur (UUID).
    pub id: String,
    /// Nom affiché du serveur.
    pub name: String,
    /// Port HTTP du serveur.
    pub port: u16,
    /// Version de l'API des applications.
    pub api: u32,
}

impl Advert {
    fn short_id(&self) -> String {
        let short: String = self.id.chars().filter(char::is_ascii_alphanumeric).take(8).collect();
        short.to_ascii_lowercase()
    }

    /// `RustMusic-1a2b3c4d._rustmusic._tcp.local`
    pub fn instance(&self) -> String {
        format!("RustMusic-{}.{SERVICE}", self.short_id())
    }

    /// `rustmusic-1a2b3c4d.local` : un nom d'hôte à nous, pour ne pas
    /// répondre à la place du système sur le sien.
    pub fn host(&self) -> String {
        format!("rustmusic-{}.local", self.short_id())
    }

    fn txt(&self) -> Vec<String> {
        vec![
            format!("id={}", self.id),
            format!("name={}", truncate(&self.name, 200)),
            format!("api={}", self.api),
        ]
    }
}

/// Une question d'une requête mDNS.
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    /// Nom en minuscules, sans point final.
    pub name: String,
    pub qtype: u16,
    /// Le demandeur accepte une réponse en unicast.
    pub unicast: bool,
}

/// Une requête mDNS lue.
#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    pub id: u16,
    pub questions: Vec<Question>,
}

/// Lit une requête. `None` pour une réponse, un autre opcode ou un paquet abîmé.
pub fn parse_query(p: &[u8]) -> Option<Query> {
    if p.len() < 12 {
        return None;
    }

    let id = u16::from_be_bytes([p[0], p[1]]);
    let flags = u16::from_be_bytes([p[2], p[3]]);

    //QR = 1 : c'est une réponse ; opcode ≠ 0 : pas une requête standard
    if flags & 0x8000 != 0 || flags & 0x7800 != 0 {
        return None;
    }

    let qdcount = u16::from_be_bytes([p[4], p[5]]);
    let mut pos = 12;
    let mut questions = Vec::new();

    for _ in 0..qdcount {
        let (name, next) = read_name(p, pos)?;
        let fields = p.get(next..next + 4)?;
        let qtype = u16::from_be_bytes([fields[0], fields[1]]);
        let qclass = u16::from_be_bytes([fields[2], fields[3]]);
        pos = next + 4;

        questions.push(Question { name, qtype, unicast: qclass & UNICAST_RESPONSE != 0 });
    }

    Some(Query { id, questions })
}

/// Un enregistrement d'une réponse.
#[derive(Debug, Clone, PartialEq)]
enum Record {
    Ptr { name: String, target: String },
    Srv { name: String, port: u16, target: String },
    Txt { name: String, entries: Vec<String> },
    A { name: String, ip: Ipv4Addr },
}

impl Record {
    fn ptr(advert: &Advert) -> Self {
        Record::Ptr { name: SERVICE.to_string(), target: advert.instance() }
    }

    fn srv(advert: &Advert) -> Self {
        Record::Srv { name: advert.instance(), port: advert.port, target: advert.host() }
    }

    fn txt(advert: &Advert) -> Self {
        Record::Txt { name: advert.instance(), entries: advert.txt() }
    }

    fn a(advert: &Advert, ip: Ipv4Addr) -> Self {
        Record::A { name: advert.host(), ip }
    }
}

/// Comment répondre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reply {
    /// Réponse mDNS ordinaire (identifiant 0, pas de questions).
    Multicast,
    /// Client « legacy » (port source ≠ 5353) : identifiant et questions
    /// renvoyés, durées de vie plafonnées.
    Legacy,
}

/// La réponse à une requête, `None` si elle ne nous concerne pas. `ip` est
/// l'adresse de la carte qui mène au demandeur.
pub fn answer(query: &Query, advert: &Advert, ip: Ipv4Addr, reply: Reply) -> Option<Vec<u8>> {
    let instance = advert.instance().to_ascii_lowercase();
    let host = advert.host().to_ascii_lowercase();

    let mut answers: Vec<Record> = Vec::new();
    let mut additional: Vec<Record> = Vec::new();
    let mut asked: Vec<&Question> = Vec::new();

    for question in &query.questions {
        let wants = |t: u16| question.qtype == t || question.qtype == TYPE_ANY;
        let before = answers.len();

        if question.name == SERVICE && wants(TYPE_PTR) {
            answers.push(Record::ptr(advert));
            additional.extend([Record::srv(advert), Record::txt(advert), Record::a(advert, ip)]);
        } else if question.name == SERVICES_META && wants(TYPE_PTR) {
            answers.push(Record::Ptr { name: SERVICES_META.to_string(), target: SERVICE.to_string() });
        } else if question.name == instance {
            if wants(TYPE_SRV) {
                answers.push(Record::srv(advert));
            }
            if wants(TYPE_TXT) {
                answers.push(Record::txt(advert));
            }
            additional.push(Record::a(advert, ip));
        } else if question.name == host && wants(TYPE_A) {
            answers.push(Record::a(advert, ip));
        }

        if answers.len() > before {
            asked.push(question);
        }
    }

    if answers.is_empty() {
        return None;
    }

    dedup(&mut answers);
    additional.retain(|record| !answers.contains(record));
    dedup(&mut additional);

    Some(match reply {
        Reply::Multicast => encode(0, &[], &answers, &additional, None),
        Reply::Legacy => encode(query.id, &asked, &answers, &additional, Some(TTL_LEGACY)),
    })
}

/// Annonce spontanée (au démarrage, après un renommage) : tous nos
/// enregistrements, avec `ip` pour la carte par laquelle elle part.
pub fn announcement(advert: &Advert, ip: Ipv4Addr) -> Vec<u8> {
    let answers = [Record::ptr(advert), Record::srv(advert), Record::txt(advert), Record::a(advert, ip)];
    encode(0, &[], &answers, &[], None)
}

fn dedup(records: &mut Vec<Record>) {
    let mut seen: Vec<Record> = Vec::new();
    records.retain(|record| {
        if seen.contains(record) {
            false
        } else {
            seen.push(record.clone());
            true
        }
    });
}

// ─── Écriture ───

fn encode(id: u16, questions: &[&Question], answers: &[Record], additional: &[Record], ttl_cap: Option<u32>) -> Vec<u8> {
    let mut out = Vec::with_capacity(512);

    out.extend_from_slice(&id.to_be_bytes());
    //QR (réponse) + AA (faisant autorité)
    out.extend_from_slice(&0x8400u16.to_be_bytes());
    out.extend_from_slice(&(questions.len() as u16).to_be_bytes());
    out.extend_from_slice(&(answers.len() as u16).to_be_bytes());
    out.extend_from_slice(&0u16.to_be_bytes());
    out.extend_from_slice(&(additional.len() as u16).to_be_bytes());

    for question in questions {
        write_name(&mut out, &question.name);
        out.extend_from_slice(&question.qtype.to_be_bytes());
        out.extend_from_slice(&CLASS_IN.to_be_bytes());
    }

    for record in answers.iter().chain(additional) {
        write_record(&mut out, record, ttl_cap);
    }

    out
}

fn write_record(out: &mut Vec<u8>, record: &Record, ttl_cap: Option<u32>) {
    //Les enregistrements partagés (PTR) n'ont pas le bit cache-flush ; une
    //réponse legacy non plus (§6.7)
    let unique = ttl_cap.is_none();

    let (name, rtype, class, ttl, rdata) = match record {
        Record::Ptr { name, target } => {
            let mut rdata = Vec::new();
            write_name(&mut rdata, target);
            (name, TYPE_PTR, CLASS_IN, TTL_SERVICE, rdata)
        }
        Record::Srv { name, port, target } => {
            let mut rdata = Vec::new();
            rdata.extend_from_slice(&0u16.to_be_bytes()); //priorité
            rdata.extend_from_slice(&0u16.to_be_bytes()); //poids
            rdata.extend_from_slice(&port.to_be_bytes());
            write_name(&mut rdata, target);
            (name, TYPE_SRV, flush(unique), TTL_HOST, rdata)
        }
        Record::Txt { name, entries } => {
            let mut rdata = Vec::new();
            for entry in entries {
                let bytes = entry.as_bytes();
                let len = bytes.len().min(255);
                rdata.push(len as u8);
                rdata.extend_from_slice(&bytes[..len]);
            }
            (name, TYPE_TXT, flush(unique), TTL_SERVICE, rdata)
        }
        Record::A { name, ip } => (name, TYPE_A, flush(unique), TTL_HOST, ip.octets().to_vec()),
    };

    write_name(out, name);
    out.extend_from_slice(&rtype.to_be_bytes());
    out.extend_from_slice(&class.to_be_bytes());
    out.extend_from_slice(&ttl_cap.map_or(ttl, |cap| ttl.min(cap)).to_be_bytes());
    out.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
    out.extend_from_slice(&rdata);
}

fn flush(unique: bool) -> u16 {
    if unique { CLASS_IN | CACHE_FLUSH } else { CLASS_IN }
}

/// Un nom en étiquettes (sans compression). Une étiquette est bornée à 63 octets.
fn write_name(out: &mut Vec<u8>, name: &str) {
    for label in name.split('.').filter(|label| !label.is_empty()) {
        let label = truncate(label, 63);
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
    }
    out.push(0);
}

/// Les `max` premiers octets de `text`, sans couper un caractère.
fn truncate(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

// ─── Lecture ───

/// Un nom (pointeurs de compression suivis), en minuscules, et la position
/// qui suit le nom dans le paquet.
fn read_name(p: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut labels: Vec<String> = Vec::new();
    let mut end = None;
    let mut jumps = 0;

    loop {
        let len = *p.get(pos)? as usize;

        if len == 0 {
            end.get_or_insert(pos + 1);
            break;
        }

        if len & 0xC0 == 0xC0 {
            //Pointeur : on saute, en bornant les sauts (boucle malveillante)
            jumps += 1;
            if jumps > 16 {
                return None;
            }
            let offset = ((len & 0x3F) << 8) | *p.get(pos + 1)? as usize;
            end.get_or_insert(pos + 2);
            pos = offset;
            continue;
        }

        if len > 63 {
            return None;
        }

        let label = p.get(pos + 1..pos + 1 + len)?;
        labels.push(String::from_utf8_lossy(label).to_ascii_lowercase());
        pos += 1 + len;
    }

    Some((labels.join("."), end?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn advert() -> Advert {
        Advert { id: "1A2B3C4D-0000-4000-8000-000000000000".into(), name: "Salon".into(), port: 3000, api: 1 }
    }

    fn query(id: u16, questions: &[(&str, u16, bool)]) -> Vec<u8> {
        let mut p = Vec::new();
        p.extend_from_slice(&id.to_be_bytes());
        p.extend_from_slice(&0u16.to_be_bytes());
        p.extend_from_slice(&(questions.len() as u16).to_be_bytes());
        p.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        for (name, qtype, unicast) in questions {
            write_name(&mut p, name);
            p.extend_from_slice(&qtype.to_be_bytes());
            p.extend_from_slice(&(if *unicast { CLASS_IN | UNICAST_RESPONSE } else { CLASS_IN }).to_be_bytes());
        }
        p
    }

    fn counts(p: &[u8]) -> (u16, u16, u16) {
        let n = |i: usize| u16::from_be_bytes([p[i], p[i + 1]]);
        (n(4), n(6), n(10))
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn names_derive_from_the_id() {
        assert_eq!(advert().instance(), "RustMusic-1a2b3c4d._rustmusic._tcp.local");
        assert_eq!(advert().host(), "rustmusic-1a2b3c4d.local");
    }

    #[test]
    fn reads_questions_case_insensitively() {
        let q = parse_query(&query(7, &[("_RustMusic._TCP.local", TYPE_PTR, true)])).unwrap();
        assert_eq!(q.id, 7);
        assert_eq!(q.questions, vec![Question { name: SERVICE.into(), qtype: TYPE_PTR, unicast: true }]);
    }

    #[test]
    fn ignores_responses_and_broken_packets() {
        let mut response = query(0, &[(SERVICE, TYPE_PTR, false)]);
        response[2] = 0x84;
        assert!(parse_query(&response).is_none());

        let truncated = query(0, &[(SERVICE, TYPE_PTR, false)]);
        assert!(parse_query(&truncated[..truncated.len() - 2]).is_none());
        assert!(parse_query(&[0; 5]).is_none());
    }

    #[test]
    fn follows_compression_pointers_but_not_loops() {
        //Question dont le nom pointe sur lui-même
        let mut p = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        p.extend_from_slice(&[0xC0, 12, 0, 12, 0, 1]);
        assert!(parse_query(&p).is_none());

        //« local » écrit une fois, repris par pointeur
        let mut p = vec![0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0];
        write_name(&mut p, "a.local");
        p.extend_from_slice(&[0, 1, 0, 1]);
        p.extend_from_slice(&[1, b'b', 0xC0, 14, 0, 1, 0, 1]);
        let q = parse_query(&p).unwrap();
        assert_eq!(q.questions[1].name, "b.local");
    }

    #[test]
    fn answers_a_browse_with_everything_needed_to_connect() {
        let q = parse_query(&query(0, &[(SERVICE, TYPE_PTR, false)])).unwrap();
        let p = answer(&q, &advert(), Ipv4Addr::new(192, 168, 1, 20), Reply::Multicast).unwrap();

        //1 réponse (PTR), 3 additionnels (SRV, TXT, A)
        assert_eq!(counts(&p), (0, 1, 3));
        assert!(contains(&p, b"name=Salon"));
        assert!(contains(&p, b"api=1"));
        assert!(contains(&p, &[192, 168, 1, 20]));
        assert!(contains(&p, &3000u16.to_be_bytes()));
    }

    #[test]
    fn answers_service_enumeration_and_resolution() {
        let meta = parse_query(&query(0, &[(SERVICES_META, TYPE_PTR, false)])).unwrap();
        let p = answer(&meta, &advert(), Ipv4Addr::LOCALHOST, Reply::Multicast).unwrap();
        assert_eq!(counts(&p), (0, 1, 0));

        let instance = advert().instance();
        let resolve = parse_query(&query(0, &[(&instance, TYPE_ANY, false)])).unwrap();
        let p = answer(&resolve, &advert(), Ipv4Addr::LOCALHOST, Reply::Multicast).unwrap();
        assert_eq!(counts(&p), (0, 2, 1));

        let host = advert().host();
        let a = parse_query(&query(0, &[(&host, TYPE_A, false)])).unwrap();
        assert_eq!(counts(&answer(&a, &advert(), Ipv4Addr::LOCALHOST, Reply::Multicast).unwrap()), (0, 1, 0));
    }

    #[test]
    fn stays_silent_for_other_services() {
        let q = parse_query(&query(0, &[("_airplay._tcp.local", TYPE_PTR, false), ("salon.local", TYPE_A, false)])).unwrap();
        assert!(answer(&q, &advert(), Ipv4Addr::LOCALHOST, Reply::Multicast).is_none());
    }

    #[test]
    fn a_legacy_reply_echoes_the_question_with_short_ttls() {
        let q = parse_query(&query(0x1234, &[("_airplay._tcp.local", TYPE_PTR, false), (SERVICE, TYPE_PTR, false)])).unwrap();
        let p = answer(&q, &advert(), Ipv4Addr::LOCALHOST, Reply::Legacy).unwrap();

        assert_eq!(&p[..2], &0x1234u16.to_be_bytes());
        assert_eq!(counts(&p), (1, 1, 3));
        assert!(!contains(&p, &TTL_SERVICE.to_be_bytes()));
    }

    #[test]
    fn an_announcement_carries_all_records() {
        let p = announcement(&advert(), Ipv4Addr::new(10, 0, 0, 2));
        assert_eq!(counts(&p), (0, 4, 0));
        assert!(contains(&p, &[10, 0, 0, 2]));
    }

    #[test]
    fn long_names_are_cut_on_a_character() {
        assert_eq!(truncate("ééé", 3), "é");
        let mut out = Vec::new();
        write_name(&mut out, &"x".repeat(80));
        assert_eq!(out[0], 63);
    }
}
