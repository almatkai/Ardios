use crate::error::LinkError;
use crate::short;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use iroh::{EndpointAddr, PublicKey, RelayUrl, TransportAddr};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::SocketAddr;
use zeroize::Zeroizing;

const PREFIX: &str = "ardios-link:1:";
const MOST_ADDRESSES: usize = 16;
const MOST_RELAYS: usize = 4;
const LONGEST: usize = 4096;
pub(crate) const TOKEN_BYTES: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Address {
    pub server: String,
    #[serde(default)]
    pub relays: Vec<String>,
    #[serde(default)]
    pub direct: Vec<SocketAddr>,
}

impl Address {
    #[cfg(feature = "server")]
    pub(crate) fn of(endpoint: &EndpointAddr) -> Address {
        let mut address = Address {
            server: endpoint.id.to_string(),
            relays: Vec::new(),
            direct: Vec::new(),
        };
        for place in &endpoint.addrs {
            match place {
                TransportAddr::Relay(url) if address.relays.len() < MOST_RELAYS => {
                    address.relays.push(url.to_string());
                }
                TransportAddr::Ip(ip) if address.direct.len() < MOST_ADDRESSES => {
                    address.direct.push(*ip);
                }
                _ => {}
            }
        }
        address
    }

    pub fn identity(&self) -> Result<PublicKey, LinkError> {
        self.server.parse().map_err(|_| LinkError::BadInvitation)
    }

    pub fn endpoint_is_usable(&self) -> bool {
        self.endpoint().is_ok()
    }

    pub(crate) fn relay_urls(&self) -> Result<Vec<RelayUrl>, LinkError> {
        if self.relays.len() > MOST_RELAYS {
            return Err(LinkError::BadInvitation);
        }
        self.relays
            .iter()
            .map(|relay| {
                url::Url::parse(relay)
                    .ok()
                    .filter(|url| url.scheme() == "https" && url.username().is_empty())
                    .map(RelayUrl::from)
                    .ok_or(LinkError::BadInvitation)
            })
            .collect()
    }

    pub(crate) fn endpoint(&self) -> Result<EndpointAddr, LinkError> {
        if self.direct.len() > MOST_ADDRESSES {
            return Err(LinkError::BadInvitation);
        }
        let relays = self.relay_urls()?.into_iter().map(TransportAddr::Relay);
        let direct = self.direct.iter().copied().map(TransportAddr::Ip);
        Ok(EndpointAddr::from_parts(
            self.identity()?,
            relays.chain(direct),
        ))
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Invitation {
    pub address: Address,
    pub(crate) token: Zeroizing<Vec<u8>>,
}

impl fmt::Debug for Invitation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Invitation")
            .field("server", &self.address.server)
            .finish_non_exhaustive()
    }
}

#[derive(Serialize, Deserialize)]
struct Written {
    a: Address,
    t: String,
}

impl Invitation {
    pub fn encode(&self) -> Zeroizing<String> {
        let written = Written {
            a: self.address.clone(),
            t: URL_SAFE_NO_PAD.encode(&*self.token),
        };
        let json = Zeroizing::new(serde_json::to_vec(&written).unwrap_or_default());
        Zeroizing::new(format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(&*json)))
    }

    pub fn encode_short(&self) -> Zeroizing<String> {
        short::encode(self).unwrap_or_else(|| self.encode())
    }

    pub fn looks_like_one(text: &str) -> bool {
        let text = text.trim();
        text.starts_with(PREFIX) || text.starts_with(short::PREFIX)
    }

    pub fn decode(text: &str) -> Result<Invitation, LinkError> {
        let text = text.trim();
        if let Some(body) = text.strip_prefix(short::PREFIX) {
            return short::decode(body);
        }
        let body = text
            .strip_prefix(PREFIX)
            .filter(|body| body.len() <= LONGEST)
            .ok_or(LinkError::BadInvitation)?;
        let json = URL_SAFE_NO_PAD
            .decode(body)
            .map(Zeroizing::new)
            .map_err(|_| LinkError::BadInvitation)?;
        let written: Written =
            serde_json::from_slice(&json).map_err(|_| LinkError::BadInvitation)?;
        let token = URL_SAFE_NO_PAD
            .decode(&written.t)
            .map(Zeroizing::new)
            .map_err(|_| LinkError::BadInvitation)?;
        if token.len() != TOKEN_BYTES {
            return Err(LinkError::BadInvitation);
        }
        written.a.endpoint()?;
        Ok(Invitation {
            address: written.a,
            token,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use iroh::SecretKey;
    use proptest::prelude::*;

    fn invitation() -> Invitation {
        Invitation {
            address: Address {
                server: SecretKey::from_bytes(&[7; 32]).public().to_string(),
                relays: vec!["https://relay.example/".into()],
                direct: vec!["192.168.1.4:4433".parse().unwrap()],
            },
            token: Zeroizing::new(vec![9; TOKEN_BYTES]),
        }
    }

    #[test]
    fn an_invitation_survives_its_code_and_hides_its_token() {
        let invitation = invitation();
        assert_eq!(
            Invitation::decode(&invitation.encode()).unwrap(),
            invitation
        );
        assert!(!format!("{invitation:?}").contains("token"));
    }

    #[test]
    fn a_relay_is_only_reached_over_tls() {
        let mut invitation = invitation();
        invitation.address.relays = vec!["http://relay.example/".into()];
        assert_eq!(
            Invitation::decode(&invitation.encode()),
            Err(LinkError::BadInvitation)
        );
    }

    proptest! {
        #[test]
        fn reading_a_code_never_crashes(text in ".{0,300}") {
            let _ = Invitation::decode(&text);
            let _ = Invitation::decode(&format!("{PREFIX}{text}"));
        }
    }
}
