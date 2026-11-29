use mtui::frames::crc16;
use mtui::modbus::{DeviceConfig, Interface, InterfaceTcpParams, ModbusDevice, WordOrder};
use mtui::register::RegisterType;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn wait_for(counter: &AtomicUsize, target: usize) {
    for _ in 0..200 {
        if counter.load(Ordering::Relaxed) >= target {
            return;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    panic!(
        "connection count never reached {target} (got {})",
        counter.load(Ordering::Relaxed)
    );
}

#[tokio::test]
async fn a_cancelled_unit_override_does_not_leak_into_later_requests() {
    let config = DeviceConfig {
        request_gap_ms: 1000,
        ..DeviceConfig::default()
    };
    let device = ModbusDevice::new(&config).await.unwrap();

    let cancelled = tokio::time::timeout(
        Duration::from_millis(50),
        device.read_typed(Some(7), RegisterType::Holding, 11, 1),
    )
    .await;
    assert!(
        cancelled.is_err(),
        "the override request is dropped mid-gap"
    );

    let unit = device
        .read_typed(None, RegisterType::Holding, 11, 1)
        .await
        .unwrap();
    assert_eq!(unit, vec![u16::from(config.unit_id)]);
}

#[tokio::test]
#[allow(clippy::collection_is_never_read)]
async fn command_timeout_poisons_and_next_command_reconnects() {
    // A server that accepts TCP connections but never replies, so every
    // Modbus command times out. Counting accepted connections lets us
    // observe reconnects.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let connections = Arc::new(AtomicUsize::new(0));
    let counter = connections.clone();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((stream, _)) = listener.accept().await {
            counter.fetch_add(1, Ordering::Relaxed);
            held.push(stream); // keep the socket open but stay silent
        }
    });

    let config = DeviceConfig {
        interface: Interface::Tcp(InterfaceTcpParams {
            ip: "127.0.0.1".to_string(),
            port: addr.port(),
        }),
        unit_id: 1,
        connect_timeout_ms: 500,
        request_timeout_ms: 100,
        request_gap_ms: 0,
        word_order: WordOrder::default(),
    };

    let device = ModbusDevice::new(&config)
        .await
        .expect("connect to loopback");
    wait_for(&connections, 1).await;
    assert!(!device.is_poisoned());

    // Silent server: the command times out and poisons the context. No
    // reconnect happens yet, so the connection count stays at one.
    assert!(
        device
            .read_typed(None, RegisterType::Holding, 0, 1)
            .await
            .is_err(),
        "expected a timeout"
    );
    assert!(
        device.is_poisoned(),
        "a timed-out command must poison the context"
    );
    assert_eq!(
        connections.load(Ordering::Relaxed),
        1,
        "no reconnect expected yet"
    );

    // Poisoned: the next command must reconnect (a second TCP connection)
    // before touching the wire, discarding the desynchronized transport.
    assert!(
        device
            .read_typed(None, RegisterType::Holding, 0, 1)
            .await
            .is_err()
    );
    wait_for(&connections, 2).await;
    assert_eq!(
        connections.load(Ordering::Relaxed),
        2,
        "poisoned context must reconnect before the next command"
    );
}

#[allow(clippy::collection_is_never_read)] // sockets are kept open, not read
async fn silent_server() -> (DeviceConfig, Arc<AtomicUsize>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let connections = Arc::new(AtomicUsize::new(0));
    let counter = connections.clone();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((stream, _)) = listener.accept().await {
            counter.fetch_add(1, Ordering::Relaxed);
            held.push(stream);
        }
    });
    let config = DeviceConfig {
        interface: Interface::Tcp(InterfaceTcpParams {
            ip: "127.0.0.1".to_string(),
            port: addr.port(),
        }),
        unit_id: 1,
        connect_timeout_ms: 500,
        request_timeout_ms: 100,
        request_gap_ms: 0,
        word_order: WordOrder::default(),
    };
    (config, connections)
}

async fn rtu_gateway() -> u16 {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut frame = [0u8; 8];
                while stream.read_exact(&mut frame).await.is_ok() {
                    if crc16(&frame[..6]) != u16::from_le_bytes([frame[6], frame[7]]) {
                        return;
                    }
                    let address = u16::from_be_bytes([frame[2], frame[3]]);
                    let count = u16::from_be_bytes([frame[4], frame[5]]);
                    let mut response = vec![frame[0], frame[1], (count * 2) as u8];
                    for i in 0..count {
                        response.extend((address + i).to_be_bytes());
                    }
                    response.extend(crc16(&response).to_le_bytes());
                    if stream.write_all(&response).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    port
}

#[tokio::test]
async fn rtu_over_tcp_sends_rtu_frames_down_the_socket() {
    let port = rtu_gateway().await;
    let config = DeviceConfig {
        interface: Interface::RtuOverTcp(InterfaceTcpParams {
            ip: "127.0.0.1".to_string(),
            port,
        }),
        unit_id: 7,
        connect_timeout_ms: 500,
        request_timeout_ms: 500,
        ..DeviceConfig::default()
    };
    let device = ModbusDevice::new(&config)
        .await
        .expect("connect to the gateway");

    let values = device
        .read_typed(None, RegisterType::Holding, 100, 3)
        .await
        .expect("read through RTU framing");
    assert_eq!(values, vec![100, 101, 102]);

    let other = device
        .read_typed(Some(9), RegisterType::Holding, 5, 1)
        .await
        .expect("the unit override travels in the RTU address byte");
    assert_eq!(other, vec![5]);
}

#[tokio::test]
async fn closed_device_fails_fast_without_reconnecting() {
    let (config, connections) = silent_server().await;
    let device = ModbusDevice::new(&config).await.expect("connect");
    wait_for(&connections, 1).await;

    // A stale clone on a poisoned device would normally reconnect on its next command.
    let stale = device.clone();
    device.poison();
    device.close().await;
    assert!(stale.is_closed(), "closing is shared by every clone");

    let error = stale
        .read_typed(None, RegisterType::Holding, 0, 1)
        .await
        .expect_err("a closed device must refuse commands");
    assert!(
        error.to_string().contains("device closed"),
        "unexpected error: {error}"
    );
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        connections.load(Ordering::Relaxed),
        1,
        "a closed device must never reopen the transport"
    );
}

#[tokio::test]
async fn close_waits_for_the_command_in_flight() {
    let device = ModbusDevice::new(&DeviceConfig::default()).await.unwrap();
    let busy = device.clone();
    // answers after a few milliseconds, so this read holds the transport when `close` is called.
    let in_flight =
        tokio::spawn(async move { busy.read_typed(None, RegisterType::Holding, 0, 1).await });
    tokio::task::yield_now().await;

    device.close().await;

    let result = in_flight.await.unwrap();
    assert!(
        result.is_ok(),
        "close must let the running command finish: {result:?}"
    );
    assert!(
        device
            .read_typed(None, RegisterType::Holding, 0, 1)
            .await
            .is_err(),
        "commands after close must fail"
    );
}

#[tokio::test]
async fn replace_closes_the_previous_device_first() {
    let config = DeviceConfig::default();
    let previous = ModbusDevice::new(&config).await.unwrap();
    let stale = previous.clone();

    let fresh = ModbusDevice::replace(Some(previous), &config)
        .await
        .expect("replacement connects");

    assert!(stale.is_closed());
    assert!(!fresh.is_closed());
    assert!(
        stale
            .read_typed(None, RegisterType::Holding, 0, 1)
            .await
            .is_err()
    );
    assert!(
        fresh
            .read_typed(None, RegisterType::Holding, 0, 1)
            .await
            .is_ok()
    );
}
