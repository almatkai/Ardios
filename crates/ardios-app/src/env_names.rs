use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};

const ARDIOS: &str = "ARDIOS_";
const ARDIA: &str = "ARDIA_";

fn missing(variables: &BTreeMap<OsString, OsString>) -> Vec<(OsString, &OsStr)> {
    variables
        .iter()
        .filter_map(|(name, value)| {
            let name = name.to_str()?.strip_prefix(ARDIOS)?;
            let read = OsString::from(format!("{ARDIA}{name}"));
            (!name.is_empty() && !variables.contains_key(&read))
                .then_some((read, value.as_os_str()))
        })
        .collect()
}

pub fn accept_ardios_names() {
    for (name, value) in missing(&std::env::vars_os().collect()) {
        unsafe { std::env::set_var(name, value) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn added(variables: &[(&str, &str)]) -> Vec<(String, String)> {
        let variables = variables
            .iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        missing(&variables)
            .into_iter()
            .map(|(name, value)| {
                (
                    name.into_string().unwrap(),
                    value.to_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    #[test]
    fn a_variable_named_after_ardios_is_read_under_ardias_name() {
        assert_eq!(
            added(&[("ARDIOS_DATA_DIR", "/tmp/a b"), ("HOME", "/h")]),
            [("ARDIA_DATA_DIR".to_owned(), "/tmp/a b".to_owned())]
        );
    }

    #[test]
    fn a_variable_set_under_ardias_name_is_never_replaced() {
        assert!(added(&[("ARDIA_DATA_DIR", "/scratch"), ("ARDIOS_DATA_DIR", "/real")]).is_empty());
        assert!(added(&[("ARDIA_BACKGROUND", ""), ("ARDIOS_BACKGROUND", "1")]).is_empty());
    }

    #[test]
    fn other_names_are_left_alone() {
        assert!(added(&[("ARDIOS_", "1"), ("MY_ARDIOS_X", "1"), ("ardios_x", "1")]).is_empty());
    }
}
