use crate::error::LinkError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use zeroize::Zeroizing;

pub const INVITATION_MS: i64 = 2 * 60 * 1000;
pub const MOST_WRONG_TOKENS: u8 = 5;
pub const MOST_DEVICES: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub added_ms: i64,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Devices {
    #[serde(default)]
    pub devices: BTreeMap<String, Device>,
}

struct Open {
    token: Zeroizing<Vec<u8>>,
    expires_ms: i64,
    wrong: u8,
}

#[derive(Default)]
pub struct Access {
    known: Devices,
    open: Option<Open>,
}

impl Access {
    pub fn new(known: Devices) -> Access {
        Access { known, open: None }
    }

    pub fn known(&self) -> &Devices {
        &self.known
    }

    pub fn allows(&self, device: &str) -> bool {
        self.known.devices.contains_key(device)
    }

    pub fn invite(&mut self, token: Zeroizing<Vec<u8>>, now_ms: i64) {
        self.open = Some(Open {
            token,
            expires_ms: now_ms.saturating_add(INVITATION_MS),
            wrong: 0,
        });
    }

    pub fn is_open(&self, now_ms: i64) -> bool {
        self.open
            .as_ref()
            .is_some_and(|open| now_ms < open.expires_ms)
    }

    pub fn withdraw(&mut self) {
        self.open = None;
    }

    pub fn redeem(&mut self, token: &[u8], now_ms: i64) -> Result<(), LinkError> {
        let open = self.open.as_mut().ok_or(LinkError::Expired)?;
        if now_ms >= open.expires_ms {
            self.open = None;
            return Err(LinkError::Expired);
        }
        if !same(&open.token, token) {
            open.wrong += 1;
            if open.wrong >= MOST_WRONG_TOKENS {
                self.open = None;
            }
            return Err(LinkError::Expired);
        }
        self.open = None;
        Ok(())
    }

    pub fn with(&self, device: &str, name: &str, now_ms: i64) -> Result<Devices, LinkError> {
        let mut next = self.known.clone();
        if next.devices.len() >= MOST_DEVICES && !next.devices.contains_key(device) {
            return Err(LinkError::Full);
        }
        next.devices.insert(
            device.to_owned(),
            Device {
                name: name.to_owned(),
                added_ms: now_ms,
            },
        );
        Ok(next)
    }

    pub fn without(&self, device: &str) -> Devices {
        let mut next = self.known.clone();
        next.devices.remove(device);
        next
    }

    pub fn adopt(&mut self, next: Devices) {
        self.known = next;
    }
}

fn same(ours: &[u8], theirs: &[u8]) -> bool {
    ours.len() == theirs.len()
        && std::hint::black_box(
            ours.iter()
                .zip(theirs)
                .fold(0u8, |found, (a, b)| std::hint::black_box(found | (a ^ b))),
        ) == 0
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn token(byte: u8) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(vec![byte; 32])
    }

    #[test]
    fn every_short_history_admits_at_most_once_and_only_in_time() {
        #[derive(Clone, Copy, Debug)]
        enum Step {
            Invite,
            Right,
            Wrong,
            Wait,
            Withdraw,
        }
        const STEPS: [Step; 5] = [
            Step::Invite,
            Step::Right,
            Step::Wrong,
            Step::Wait,
            Step::Withdraw,
        ];
        let depth = 8u32;
        for history in 0..5usize.pow(depth) {
            let mut access = Access::default();
            let mut now = 0;
            let mut left = history;
            let mut live: Option<(i64, u8)> = None;
            for _ in 0..depth {
                let step = *STEPS.get(left % 5).unwrap();
                left /= 5;
                match step {
                    Step::Invite => {
                        access.invite(token(1), now);
                        live = Some((now + INVITATION_MS, 0));
                    }
                    Step::Wait => now += INVITATION_MS / 2,
                    Step::Withdraw => {
                        access.withdraw();
                        live = None;
                    }
                    Step::Right => {
                        let expected = live.is_some_and(|(end, _)| now < end);
                        assert_eq!(access.redeem(&token(1), now).is_ok(), expected);
                        live = None;
                    }
                    Step::Wrong => {
                        assert!(access.redeem(&token(2), now).is_err());
                        live = live
                            .filter(|(end, _)| now < *end)
                            .map(|(end, wrong)| (end, wrong + 1))
                            .filter(|(_, wrong)| *wrong < MOST_WRONG_TOKENS);
                    }
                }
            }
        }
    }

    #[test]
    fn guessing_closes_the_invitation() {
        let mut access = Access::default();
        access.invite(token(1), 0);
        for _ in 0..MOST_WRONG_TOKENS {
            assert_eq!(access.redeem(&token(2), 1), Err(LinkError::Expired));
        }
        assert_eq!(access.redeem(&token(1), 1), Err(LinkError::Expired));
    }

    #[test]
    fn a_part_of_the_token_is_not_the_token() {
        let mut access = Access::default();
        access.invite(token(1), 0);
        assert!(access.redeem(&[1; 31], 0).is_err());
        assert!(access.redeem(&[], 0).is_err());
        assert!(access.redeem(&token(1), 0).is_ok());
    }

    #[test]
    fn a_removed_device_is_refused_and_the_list_is_bounded() {
        let mut access = Access::default();
        for n in 0..MOST_DEVICES {
            access.adopt(access.with(&n.to_string(), "Phone", 0).unwrap());
        }
        assert_eq!(access.with("one more", "Phone", 0), Err(LinkError::Full));
        assert!(access.allows("3"));
        access.adopt(access.without("3"));
        assert!(!access.allows("3"));
    }
}
