use crate::address::{Address, Invitation, TOKEN_BYTES};
use crate::error::LinkError;
use data_encoding::BASE32_NOPAD;
use iroh::PublicKey;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use zeroize::Zeroizing;

pub(crate) const PREFIX: &str = "ARDIOS-LINK:2:";
const MOST_ADDRESSES: usize = 4;
const MOST_RELAYS: usize = 2;
const LONGEST: usize = 1024;
const V4: u8 = 4;
const V6: u8 = 6;

fn rank(place: &SocketAddr) -> Option<u8> {
    match place.ip() {
        IpAddr::V4(ip) if ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() => None,
        IpAddr::V4(ip) if ip.is_private() => Some(0),
        IpAddr::V4(_) => Some(1),
        IpAddr::V6(ip) if ip.is_loopback() || ip.is_unicast_link_local() || ip.is_unspecified() => {
            None
        }
        IpAddr::V6(_) => Some(2),
    }
}

fn nearest(places: &[SocketAddr]) -> Vec<SocketAddr> {
    let mut ranked: Vec<(u8, SocketAddr)> = places
        .iter()
        .filter_map(|place| rank(place).map(|rank| (rank, *place)))
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked
        .into_iter()
        .take(MOST_ADDRESSES)
        .map(|(_, place)| place)
        .collect()
}

pub(crate) fn encode(invitation: &Invitation) -> Option<Zeroizing<String>> {
    let address = &invitation.address;
    let server = address.identity().ok()?;
    let direct = nearest(&address.direct);
    let relays: Vec<&String> = address.relays.iter().take(MOST_RELAYS).collect();
    if direct.is_empty() && relays.is_empty() {
        return None;
    }
    let mut packed = Zeroizing::new(Vec::with_capacity(LONGEST));
    packed.extend_from_slice(server.as_bytes());
    packed.extend_from_slice(&invitation.token);
    packed.push(u8::try_from(relays.len()).ok()?);
    for relay in relays {
        packed.push(u8::try_from(relay.len()).ok()?);
        packed.extend_from_slice(relay.as_bytes());
    }
    for place in direct {
        match place.ip() {
            IpAddr::V4(ip) => {
                packed.push(V4);
                packed.extend_from_slice(&ip.octets());
            }
            IpAddr::V6(ip) => {
                packed.push(V6);
                packed.extend_from_slice(&ip.octets());
            }
        }
        packed.extend_from_slice(&place.port().to_be_bytes());
    }
    let body = Zeroizing::new(BASE32_NOPAD.encode(&packed));
    (body.len() <= LONGEST).then(|| Zeroizing::new(format!("{PREFIX}{}", *body)))
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], LinkError> {
        let (taken, rest) = self
            .0
            .split_at_checked(count)
            .ok_or(LinkError::BadInvitation)?;
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], LinkError> {
        self.take(N)?
            .try_into()
            .map_err(|_| LinkError::BadInvitation)
    }

    fn byte(&mut self) -> Result<u8, LinkError> {
        self.array().map(|[byte]| byte)
    }
}

pub(crate) fn decode(body: &str) -> Result<Invitation, LinkError> {
    if body.len() > LONGEST {
        return Err(LinkError::BadInvitation);
    }
    let packed = BASE32_NOPAD
        .decode(body.as_bytes())
        .map(Zeroizing::new)
        .map_err(|_| LinkError::BadInvitation)?;
    let mut reader = Reader(&packed);
    let server = PublicKey::from_bytes(&reader.array()?).map_err(|_| LinkError::BadInvitation)?;
    let token = Zeroizing::new(reader.take(TOKEN_BYTES)?.to_vec());
    let relays = (0..reader.byte()?)
        .map(|_| {
            let length = usize::from(reader.byte()?);
            std::str::from_utf8(reader.take(length)?)
                .map(str::to_owned)
                .map_err(|_| LinkError::BadInvitation)
        })
        .collect::<Result<Vec<_>, LinkError>>()?;
    let mut direct = Vec::new();
    while !reader.0.is_empty() {
        let ip = match reader.byte()? {
            V4 => IpAddr::V4(Ipv4Addr::from(reader.array::<4>()?)),
            V6 => IpAddr::V6(Ipv6Addr::from(reader.array::<16>()?)),
            _ => return Err(LinkError::BadInvitation),
        };
        direct.push(SocketAddr::new(ip, u16::from_be_bytes(reader.array()?)));
    }
    let address = Address {
        server: server.to_string(),
        relays,
        direct,
    };
    address.endpoint()?;
    Ok(Invitation { address, token })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use iroh::SecretKey;
    use proptest::prelude::*;

    fn invitation(relays: usize, direct: &[&str]) -> Invitation {
        Invitation {
            address: Address {
                server: SecretKey::from_bytes(&[7; 32]).public().to_string(),
                relays: vec!["https://euc1-1.relay.n0.iroh-canary.iroh.link./".into(); relays],
                direct: direct.iter().map(|place| place.parse().unwrap()).collect(),
            },
            token: Zeroizing::new(vec![9; TOKEN_BYTES]),
        }
    }

    #[test]
    fn a_short_code_carries_everything_a_phone_needs() {
        let whole = invitation(1, &["192.168.1.4:4433", "[2001:db8::7]:4433"]);
        let code = whole.encode_short();
        assert!(code.starts_with(PREFIX));
        assert_eq!(Invitation::decode(&code).unwrap(), whole);
        assert!(Invitation::looks_like_one(&code));
    }

    #[test]
    fn a_busy_computer_still_makes_a_small_code() {
        let busy = invitation(
            1,
            &[
                "[2001:db8::1]:50000",
                "[2001:db8::2]:50000",
                "[2001:db8::3]:50000",
                "[2001:db8::4]:50000",
                "[2001:db8::5]:50000",
                "[2001:db8::6]:50000",
                "[fe80::1]:50000",
                "127.0.0.1:50000",
                "203.0.113.9:50000",
                "100.64.0.9:50000",
                "192.168.1.4:50000",
            ],
        );
        let code = busy.encode_short();
        assert!(code.len() * 2 < busy.encode().len());
        assert!(code.len() <= 279);
        let kept = Invitation::decode(&code).unwrap().address.direct;
        assert_eq!(kept.len(), MOST_ADDRESSES);
        assert_eq!(kept.first().unwrap().to_string(), "192.168.1.4:50000");
        assert!(kept.iter().all(|place| rank(place).is_some()));
    }

    #[test]
    fn a_code_that_cant_be_short_stays_whole() {
        let mut long = invitation(1, &["192.168.1.4:4433"]);
        long.address.relays = vec![format!("https://{}.example/", "a".repeat(300))];
        assert_eq!(long.encode_short(), long.encode());
        let alone = invitation(0, &["127.0.0.1:4433"]);
        assert_eq!(alone.encode_short(), alone.encode());
    }

    #[test]
    fn a_cut_or_padded_code_is_refused() {
        let code = invitation(1, &["192.168.1.4:4433"]).encode_short();
        for end in PREFIX.len()..code.len() {
            let read = Invitation::decode(code.get(..end).unwrap());
            assert!(read.is_err() || read.unwrap().address.direct.is_empty());
        }
        assert!(Invitation::decode(&format!("{}A", *code)).is_err());
    }

    proptest! {
        #[test]
        fn reading_a_short_code_never_crashes(bytes in prop::collection::vec(any::<u8>(), 0..300)) {
            let _ = decode(&BASE32_NOPAD.encode(&bytes));
            let mut started = SecretKey::from_bytes(&[7; 32]).public().as_bytes().to_vec();
            started.extend(bytes);
            let _ = decode(&BASE32_NOPAD.encode(&started));
        }
    }
}
