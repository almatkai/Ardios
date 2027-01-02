use crate::error::LinkError;
use ardia_sync_core::is_tag;
use ardia_sync_core::vault::FILE_EXTENSION;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Root,
    Chain(String),
    Scope {
        chain: String,
        scope: String,
    },
    File {
        chain: String,
        scope: String,
        id: String,
    },
}

impl Place {
    pub fn parse(path: &str) -> Result<Place, LinkError> {
        if path.is_empty() {
            return Ok(Place::Root);
        }
        let mut parts = path.split('/');
        let chain = parts.next().filter(|part| is_tag(part));
        let scope = parts.next();
        let file = parts.next();
        if parts.next().is_some() || scope.is_some_and(|scope| !is_tag(scope)) {
            return Err(LinkError::Forbidden);
        }
        match (chain, scope, file) {
            (Some(chain), None, None) => Ok(Place::Chain(chain.to_owned())),
            (Some(chain), Some(scope), None) => Ok(Place::Scope {
                chain: chain.to_owned(),
                scope: scope.to_owned(),
            }),
            (Some(chain), Some(scope), Some(file)) => {
                let id = file_id(file).ok_or(LinkError::Forbidden)?;
                Ok(Place::File {
                    chain: chain.to_owned(),
                    scope: scope.to_owned(),
                    id: id.to_owned(),
                })
            }
            _ => Err(LinkError::Forbidden),
        }
    }
}

pub fn file_id(name: &str) -> Option<&str> {
    name.strip_suffix(FILE_EXTENSION)
        .and_then(|name| name.strip_suffix('.'))
        .filter(|id| is_tag(id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const TAG: &str = "abcdefghijklmnopqrstuvwxyz";

    #[test]
    fn only_the_sealed_layout_has_a_place() {
        assert_eq!(Place::parse(""), Ok(Place::Root));
        assert_eq!(Place::parse(TAG), Ok(Place::Chain(TAG.into())));
        assert!(matches!(
            Place::parse(&format!("{TAG}/{TAG}/{TAG}.nns")),
            Ok(Place::File { .. })
        ));
        for path in [
            "..",
            "/",
            "/etc/passwd",
            ".ssh",
            "access.json",
            &format!("{TAG}/.."),
            &format!("{TAG}/"),
            &format!("{TAG}//{TAG}.nns"),
            &format!("{TAG}/{TAG}/../{TAG}.nns"),
            &format!("{TAG}/{TAG}/{TAG}"),
            &format!("{TAG}/{TAG}/{TAG}nns"),
            &format!("{TAG}/{TAG}/.{TAG}.nns.icloud"),
            &format!("{TAG}/{TAG}/{TAG}.nns/"),
            &format!("{TAG}\\{TAG}"),
            &format!("{TAG}\0"),
            &TAG.to_uppercase(),
        ] {
            assert_eq!(Place::parse(path), Err(LinkError::Forbidden), "{path:?}");
        }
    }

    proptest! {
        #[test]
        fn a_place_never_leaves_the_folder(path in ".{0,120}") {
            if Place::parse(&path).is_ok() {
                prop_assert!(!path.contains("..") && !path.starts_with('/') && !path.contains('\\'));
                prop_assert!(path.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'/' || b == b'.'));
            }
        }
    }
}
