use std::{net::SocketAddr, time::Duration};

use snmp2::{AsyncSession, Oid, Value};

use crate::{
    network::NetworkError,
    protocol::{STATUS_LEN, Status},
};

pub(crate) async fn query(
    address: SocketAddr,
    community: &str,
    limit: Duration,
) -> Result<(Status, bool), NetworkError> {
    let v2 = tokio::time::timeout(limit, query_version(address, community, true)).await;
    match v2 {
        Ok(Err(NetworkError::Protocol(error))) => Err(error.into()),
        Ok(Ok(status)) => Ok((status, true)),
        _ => tokio::time::timeout(limit, query_version(address, community, false))
            .await
            .map_err(|_| NetworkError::Timeout("SNMP-Statusabfrage (UDP 161)"))?
            .map(|status| (status, false)),
    }
}

pub(crate) async fn query_version(
    address: SocketAddr,
    community: &str,
    v2: bool,
) -> Result<Status, NetworkError> {
    let request_id = next_request_id();
    let mut session = if v2 {
        AsyncSession::new_v2c(address, community.as_bytes(), request_id).await
    } else {
        AsyncSession::new_v1(address, community.as_bytes(), request_id).await
    }
    .map_err(|_| NetworkError::Snmp)?;
    let oid =
        Oid::from(&[1, 3, 6, 1, 4, 1, 2435, 3, 3, 9, 1, 6, 1, 0]).expect("Brother status OID");
    let mut answer = session.get(&oid).await.map_err(|_| NetworkError::Snmp)?;
    if answer.error_status != 0 {
        return Err(NetworkError::Snmp);
    }
    let Some((name, Value::OctetString(value))) = answer.varbinds.next() else {
        return Err(NetworkError::Snmp);
    };
    if name != oid {
        return Err(NetworkError::Snmp);
    }
    let frame: &[u8; STATUS_LEN] = value.try_into().map_err(|_| NetworkError::Snmp)?;
    Ok(Status::parse(frame)?)
}

fn next_request_id() -> i32 {
    use std::sync::atomic::{AtomicI32, Ordering};
    static NEXT: AtomicI32 = AtomicI32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed) & i32::MAX
}
