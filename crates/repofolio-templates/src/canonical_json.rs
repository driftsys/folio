use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub(crate) fn canonical_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, serde_json::Error> {
    fn sort(value: Value) -> Value {
        match value {
            Value::Object(object) => {
                let mut pairs: Vec<_> = object.into_iter().collect();
                pairs.sort_by(|a, b| a.0.cmp(&b.0));
                Value::Object(
                    pairs
                        .into_iter()
                        .map(|(key, value)| (key, sort(value)))
                        .collect(),
                )
            }
            Value::Array(values) => Value::Array(values.into_iter().map(sort).collect()),
            scalar => scalar,
        }
    }
    serde_json::to_vec(&sort(serde_json::to_value(value)?))
}

pub(crate) fn plan_id<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    Ok(format!("{:x}", Sha256::digest(canonical_bytes(value)?)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn canonical_json_hash_matches_independent_vector() {
        let planned = crate::model::canonical_fixture();
        assert_eq!(
            planned.plan_id(),
            "fe610b8a9a994b78ae05b61272156e2ad384a4e301c90a611f62e43317b6d307"
        );
    }
}
