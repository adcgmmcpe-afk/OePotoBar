//! The core's optional OePotoBar API connection: identity, visibility and player lookups.
#[cfg(test)]
use crate::valid_oepotobar_uuid;
use crate::valid_oepotobar_xuid;
use crate::{BridgeError, account::call};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The hello identity, live visibility and listed server the core sends to the API.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct OePotoBarApiConfig {
    pub client_version: String,
    pub client_build: u64,
    pub channel: String,
    pub visible: bool,
    /// Directory ID of the listed server being played, never an address; empty for none.
    pub server: String,
    /// The play began from a partner row, so it earns the server no popularity.
    pub placed: bool,
}

#[derive(Deserialize)]
struct Accepted {}

#[derive(Serialize)]
struct LookupParams<'a> {
    xuids: &'a [String],
    uuids: &'a [String],
}

/// One lookup answer and the lifetime advertised by the connected API server.
#[derive(Deserialize)]
pub struct OePotoBarLookup {
    pub oepotobar: Vec<String>,
    #[serde(default)]
    pub oepotobar_uuids: Vec<String>,
    /// The reported XUIDs and UUIDs that belong to contributors.
    #[serde(default)]
    pub contributors: Vec<String>,
    /// The reported XUIDs and UUIDs connected with a build that did not prove release CI made it.
    #[serde(default)]
    pub unverified: Vec<String>,
    pub resolved: Vec<String>,
    #[serde(default)]
    pub resolved_uuids: Vec<String>,
    pub cache_ttl_ms: u64,
}

/// Applies the identity and visibility; the core sends visibility live and reconnects on identity changes.
pub async fn configure_oepotobar_api(
    socket_dir: &Path,
    config: &OePotoBarApiConfig,
) -> Result<(), BridgeError> {
    call::<Accepted, _>(
        socket_dir,
        crate::contract::METHOD_OEPOTOBAR_API,
        Some(config),
    )
    .await?;
    Ok(())
}

/// Returns which `identities` (at most [`crate::contract::OEPOTOBAR_API_MAX_LOOKUP_XUIDS`] XUIDs and
/// UUIDs combined) are visible OePotoBar players.
pub async fn lookup_oepotobar_players(
    socket_dir: &Path,
    identities: &[String],
) -> Result<OePotoBarLookup, BridgeError> {
    let (xuids, uuids) = split_identities(identities);
    let body: OePotoBarLookup = call(
        socket_dir,
        crate::contract::METHOD_OEPOTOBAR_LOOKUP,
        Some(LookupParams {
            xuids: &xuids,
            uuids: &uuids,
        }),
    )
    .await?;
    Ok(body)
}

/// Splits lookup keys into the XUID and UUID arrays the API answers separately.
fn split_identities(identities: &[String]) -> (Vec<String>, Vec<String>) {
    identities
        .iter()
        .cloned()
        .partition(|id| valid_oepotobar_xuid(id))
}

/// Exchanges nearby watches and local playback with the core's nonblocking API connection.
pub async fn sync_oepotobar_players(
    socket_dir: &Path,
    state: &crate::contract::OePotoBarPlayerState,
) -> Result<crate::contract::OePotoBarPlayerUpdates, BridgeError> {
    call(
        socket_dir,
        crate::contract::METHOD_OEPOTOBAR_PLAYERS,
        Some(state),
    )
    .await
}

/// Final answer for one link attempt. Unknown responses fail decoding rather than implying success.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum WebsiteLinkStatus {
    Linked,
    Invalid,
    Expired,
    AlreadyLinked,
    RateLimited,
    Unavailable,
}

/// Transport the link envelope. The launcher authenticates the Windows reply before using it.
pub async fn link_website(
    socket_dir: &Path,
    params: impl Serialize,
) -> Result<serde_json::Value, BridgeError> {
    call(
        socket_dir,
        crate::contract::METHOD_OEPOTOBAR_LINK,
        Some(params),
    )
    .await
}

/// Reads the live account's marketplace hints; every install still requires signed evidence.
pub async fn oepotobar_mods(
    socket_dir: &Path,
) -> Result<crate::contract::OePotoBarModLibrary, BridgeError> {
    call::<_, ()>(socket_dir, crate::contract::METHOD_OEPOTOBAR_MODS, None).await
}

/// Queues a conditional removal of one consumed website send and returns the current snapshot.
pub async fn remove_oepotobar_mod(
    socket_dir: &Path,
    selected: &crate::contract::OePotoBarModEntry,
) -> Result<crate::contract::OePotoBarModLibrary, BridgeError> {
    #[derive(Serialize)]
    struct Params<'a> {
        remove: &'a crate::contract::OePotoBarModEntry,
    }
    call(
        socket_dir,
        crate::contract::METHOD_OEPOTOBAR_MODS,
        Some(Params { remove: selected }),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marketplace_snapshots_use_the_versioned_control_envelope() {
        let response = br#"{"jsonrpc":"2.0","id":1,"result":{"schema_version":1,"xuid":"11","mods":[{"slug":"fixture-mod","version":"1.0.0","sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","bytes":8,"sent_at":"2026-10-23T00:00:00.000Z","pulled":true}]}}"#;
        let library =
            crate::account::parse_response::<crate::contract::OePotoBarModLibrary>(response)
                .unwrap();
        assert_eq!(library.xuid, "11");
        assert_eq!(library.mods.len(), 1);
        assert!(library.mods[0].pulled);
    }

    #[test]
    fn configuration_uses_the_core_field_names() {
        let config = OePotoBarApiConfig {
            client_version: "0.1.18".into(),
            client_build: 42,
            channel: "beta".into(),
            visible: true,
            server: "islands".into(),
            placed: true,
        };
        assert_eq!(
            serde_json::to_value(config).unwrap(),
            serde_json::json!({"client_version": "0.1.18", "client_build": 42, "channel": "beta", "visible": true, "server": "islands", "placed": true})
        );
    }

    /// Mixed rosters send XUID keys and UUID keys in their own arrays.
    #[test]
    fn mixed_identities_split_by_kind() {
        let uuid = "00112233-4455-6677-8899-aabbccddeeff";
        let (xuids, uuids) = split_identities(&["11".into(), uuid.into(), "22".into()]);
        assert_eq!(
            (xuids, uuids),
            (vec!["11".into(), "22".into()], vec![uuid.into()])
        );
    }

    /// Local validation follows the pinned API schema's identifier patterns.
    #[test]
    fn identifier_validation_matches_the_pinned_schema() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../../../core/oepotobarapi/schema/v1.json"))
                .unwrap();
        assert_eq!(schema["$defs"]["Xuid"]["pattern"], "^[0-9]{1,20}$");
        assert_eq!(
            schema["$defs"]["Uuid"]["pattern"],
            "^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$"
        );
        assert!(valid_oepotobar_xuid("12345678901234567890"));
        assert!(!valid_oepotobar_xuid("123456789012345678901") && !valid_oepotobar_xuid(""));
        assert!(valid_oepotobar_uuid("00112233-4455-6677-8899-aabbccddeeff"));
        assert!(!valid_oepotobar_uuid(
            "00112233-4455-6677-8899-AABBCCDDEEFF"
        ));
        assert!(!valid_oepotobar_uuid(
            "00112233445566778899aabbccddeeff0000"
        ));
    }
}
