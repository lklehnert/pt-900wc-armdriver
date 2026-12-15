use std::{
    collections::BTreeMap,
    io,
    net::{IpAddr, SocketAddr},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, Ordering},
    },
    time::Duration,
};

use thiserror::Error;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    sync::mpsc,
    time::{Instant, timeout, timeout_at},
};

use crate::protocol::{
    Cut, MAX_COPIES, PORT, ProtocolError, QUERY, RasterPage, STATUS_LEN, Status, StatusKind,
};
use crate::snmp_status;

#[derive(Clone, Copy)]
pub struct Timeouts {
    pub connect: Duration,
    pub status: Duration,
    pub write: Duration,
    pub print: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(3),
            status: Duration::from_secs(4),
            write: Duration::from_secs(30),
            print: Duration::from_secs(90),
        }
    }
}

#[derive(Debug, Error)]
pub enum NetworkError {
    #[error("{0}: Zeitlimit überschritten")]
    Timeout(&'static str),
    #[error("{step}: {source}")]
    Io {
        step: &'static str,
        #[source]
        source: io::Error,
    },
    #[error("Der Drucker hat auf die SNMP-Statusabfrage nicht gültig geantwortet.")]
    Snmp,
    #[error(
        "Druckerstatus fehlt. Prüfen Sie RAW-Port 9100, SNMP (UDP 161) und die Community im Profil."
    )]
    StatusUnavailable,
    #[error("{0} Kopie(n) übertragen. Prüfen Sie Anzahl und Schnitt am Drucker.")]
    SentUnconfirmed(u8),
    #[error(transparent)]
    Protocol(#[from] ProtocolError),
    #[error("Druck nach {confirmed} bestätigten Kopien unterbrochen. {message}")]
    Partial { confirmed: u8, message: String },
    #[error("Druckstatus nach der Übertragung unklar. Prüfen Sie die Ausgabe am Gerät. {0}")]
    Uncertain(Box<NetworkError>),
}

async fn connect(address: SocketAddr, limits: Timeouts) -> Result<TcpStream, NetworkError> {
    let stream = timeout(limits.connect, TcpStream::connect(address))
        .await
        .map_err(|_| NetworkError::Timeout("Verbindung zum Drucker"))?
        .map_err(|source| NetworkError::Io {
            step: "Verbindung zum Drucker",
            source,
        })?;
    Ok(stream)
}

async fn read_status(stream: &mut TcpStream) -> Result<Status, NetworkError> {
    let mut buffer = [0; STATUS_LEN];
    stream
        .read_exact(&mut buffer)
        .await
        .map_err(|source| NetworkError::Io {
            step: "Statusantwort lesen",
            source,
        })?;
    Ok(Status::parse(&buffer)?)
}

async fn request_status(stream: &mut TcpStream, limits: Timeouts) -> Result<Status, NetworkError> {
    timeout(limits.status, async {
        stream
            .write_all(&QUERY)
            .await
            .map_err(|source| NetworkError::Io {
                step: "Statusabfrage senden",
                source,
            })?;
        loop {
            let status = read_status(stream).await?;
            match status.kind {
                StatusKind::Reply => return Ok(status),
                StatusKind::Error | StatusKind::PowerOff => status.check_errors()?,
                _ => {}
            }
        }
    })
    .await
    .map_err(|_| NetworkError::Timeout("Statusabfrage (RAW-Port 9100)"))?
}

pub async fn status(address: SocketAddr, limits: Timeouts) -> Result<Status, NetworkError> {
    request_status(&mut connect(address, limits).await?, limits).await
}

async fn confirm_page(
    stream: &mut TcpStream,
    last: bool,
    limits: Timeouts,
) -> Result<(), NetworkError> {
    timeout(limits.print, async {
        let mut complete = false;
        loop {
            let status = read_status(stream).await?;
            status.check_errors()?;
            if status.kind == StatusKind::Complete {
                complete = true;
            }
            if complete
                && (last
                    || (status.ready()
                        && matches!(status.kind, StatusKind::Complete | StatusKind::Phase)))
            {
                return Ok(());
            }
        }
    })
    .await
    .map_err(|_| NetworkError::Timeout("Druckbestätigung"))?
}

pub async fn print(
    address: SocketAddr,
    page: &RasterPage,
    copies: u8,
    cut: Cut,
    limits: Timeouts,
    mut on_progress: impl FnMut(u8),
) -> Result<(), NetworkError> {
    if !(1..=MAX_COPIES).contains(&copies) {
        return Err(ProtocolError::Copies.into());
    }
    let mut stream = None;
    for index in 0..copies {
        // A separate fully fed job per full-cut copy reaches the mechanical cutter.
        let first = index == 0 || cut == Cut::Full;
        let last = index + 1 == copies || cut == Cut::Full;
        let result = async {
            if first {
                stream = Some(connect(address, limits).await?);
            }
            let socket = stream.as_mut().expect("connected before sending a page");
            let status = request_status(socket, limits).await?;
            status.preflight(page.tape(), cut)?;
            let payload = page.encode(first, last, cut, status.media_type);
            timeout(limits.write, socket.write_all(&payload))
                .await
                .map_err(|_| {
                    NetworkError::Uncertain(Box::new(NetworkError::Timeout("Druckdaten senden")))
                })?
                .map_err(|source| {
                    NetworkError::Uncertain(Box::new(NetworkError::Io {
                        step: "Druckdaten senden",
                        source,
                    }))
                })?;
            confirm_page(socket, last, limits).await.map_err(|error| {
                if matches!(error, NetworkError::Protocol(ProtocolError::Device(_))) {
                    error
                } else {
                    NetworkError::Uncertain(Box::new(error))
                }
            })
        }
        .await;
        if let Err(error) = result {
            return if index == 0 {
                Err(error)
            } else {
                Err(NetworkError::Partial {
                    confirmed: index,
                    message: error.to_string(),
                })
            };
        }
        on_progress(index + 1);
    }
    Ok(())
}

pub struct Device {
    pub raw: SocketAddr,
    pub snmp: SocketAddr,
    pub community: String,
}

impl Device {
    pub fn new(address: IpAddr, community: String) -> Self {
        Self {
            raw: SocketAddr::new(address, PORT),
            snmp: SocketAddr::new(address, 161),
            community,
        }
    }
}

pub const DEFAULT_COMMUNITY: &str = "public";

async fn probe(device: &Device, limits: Timeouts) -> Result<(Status, StatusPath), NetworkError> {
    let short = limits.status.min(Duration::from_millis(650));
    let snmp = device.community.trim();
    if !snmp.is_empty() {
        match snmp_status::query(device.snmp, snmp, short).await {
            Ok((status, v2)) => return Ok((status, StatusPath::Snmp(v2))),
            Err(NetworkError::Protocol(error)) => return Err(error.into()),
            Err(_) => {}
        }
    }
    match status(device.raw, limits).await {
        Ok(status) => Ok((status, StatusPath::Raw)),
        Err(NetworkError::Timeout("Statusabfrage (RAW-Port 9100)")) => {
            Err(NetworkError::StatusUnavailable)
        }
        Err(error) => Err(error),
    }
}

#[derive(Clone, Copy)]
enum StatusPath {
    Raw,
    Snmp(bool),
}

pub async fn device_status(device: &Device, limits: Timeouts) -> Result<Status, NetworkError> {
    let (status, path) = probe(device, limits).await?;
    if matches!(path, StatusPath::Snmp(_)) {
        connect(device.raw, limits).await?;
    }
    Ok(status)
}

pub async fn print_device(
    device: &Device,
    page: &RasterPage,
    copies: u8,
    cut: Cut,
    manual_media: bool,
    limits: Timeouts,
    mut on_progress: impl FnMut(u8),
) -> Result<(), NetworkError> {
    if !(1..=MAX_COPIES).contains(&copies) {
        return Err(ProtocolError::Copies.into());
    }
    let (status, path) = match probe(device, limits).await {
        Err(
            NetworkError::StatusUnavailable
            | NetworkError::Io {
                step: "Statusantwort lesen",
                ..
            },
        ) if manual_media => {
            if cut == Cut::Full {
                for index in 0..copies {
                    let result = async {
                        let socket = connect(device.raw, limits).await?;
                        write_pages(socket, page, 1, cut, 1, limits).await
                    }
                    .await;
                    if let Err(error) = result {
                        return Err(NetworkError::Uncertain(Box::new(NetworkError::Io {
                            step: "Vollschnitt-Auftrag",
                            source: io::Error::other(format!(
                                "{index} Kopie(n) übertragen. {error}"
                            )),
                        })));
                    }
                }
            } else {
                let socket = connect(device.raw, limits).await?;
                write_pages(socket, page, copies, cut, 1, limits).await?;
            }
            return Err(NetworkError::SentUnconfirmed(copies));
        }
        result => result?,
    };
    status.preflight(page.tape(), cut)?;
    let StatusPath::Snmp(v2) = path else {
        return print(device.raw, page, copies, cut, limits, on_progress).await;
    };
    if cut != Cut::Full {
        let observed = send_snmp_job(device, page, status, copies, cut, v2, limits).await?;
        if observed && copies == 1 {
            on_progress(1);
            return Ok(());
        }
        return Err(NetworkError::SentUnconfirmed(copies));
    }
    let mut confirmed = 0;
    for index in 0..copies {
        let current = if index == 0 {
            Ok(status)
        } else {
            read_snmp(device, v2, limits).await
        };
        let outcome = async {
            let current = current?;
            current.preflight(page.tape(), cut)?;
            send_snmp_job(device, page, current, 1, cut, v2, limits).await
        }
        .await;
        match outcome {
            Ok(true) => {
                confirmed += 1;
                on_progress(confirmed);
            }
            Ok(false) => return Err(NetworkError::SentUnconfirmed(index + 1)),
            Err(error) if index == 0 => return Err(error),
            Err(error) => {
                return Err(NetworkError::Partial {
                    confirmed,
                    message: error.to_string(),
                });
            }
        }
    }
    Ok(())
}

async fn read_snmp(device: &Device, v2: bool, limits: Timeouts) -> Result<Status, NetworkError> {
    timeout(
        limits.status.min(Duration::from_millis(650)),
        snmp_status::query_version(device.snmp, &device.community, v2),
    )
    .await
    .map_err(|_| NetworkError::Timeout("SNMP-Statusabfrage (UDP 161)"))?
}

async fn send_snmp_job(
    device: &Device,
    page: &RasterPage,
    status: Status,
    copies: u8,
    cut: Cut,
    v2: bool,
    limits: Timeouts,
) -> Result<bool, NetworkError> {
    let socket = connect(device.raw, limits).await?;
    let sent = AtomicBool::new(false);
    let send = async {
        write_pages(socket, page, copies, cut, status.media_type, limits).await?;
        sent.store(true, Ordering::Release);
        Ok(())
    };
    let watch = async {
        let mut seen_printing = false;
        let mut sent_at = None;
        loop {
            let done = sent.load(Ordering::Acquire);
            if done && sent_at.is_none() {
                sent_at = Some(Instant::now());
            }
            if let Some(sent_at) = sent_at {
                let wait = if seen_printing {
                    limits.print
                } else {
                    limits.print.min(Duration::from_secs(8))
                };
                if sent_at.elapsed() >= wait {
                    return Ok::<bool, NetworkError>(false);
                }
            }
            if let Ok(status) = read_snmp(device, v2, limits).await {
                status.check_errors()?;
                if status.phase == 1
                    || (status.kind == StatusKind::Phase && status.phase_number == 1)
                {
                    seen_printing = true;
                }
                if done && seen_printing && status.ready() {
                    return Ok(true);
                }
            }
            tokio::time::sleep(Duration::from_millis(130)).await;
        }
    };
    let (_, observed) = tokio::try_join!(send, watch)?;
    Ok(observed)
}

async fn write_pages(
    mut socket: TcpStream,
    page: &RasterPage,
    copies: u8,
    cut: Cut,
    media: u8,
    limits: Timeouts,
) -> Result<(), NetworkError> {
    let transfer = async {
        for index in 0..copies {
            let payload =
                page.encode_with_status(index == 0, index + 1 == copies, cut, media, false);
            socket.write_all(&payload).await?;
        }
        socket.shutdown().await
    };
    timeout(limits.write.saturating_mul(u32::from(copies)), transfer)
        .await
        .map_err(|_| NetworkError::Uncertain(Box::new(NetworkError::Timeout("Druckdaten senden"))))?
        .map_err(|source| {
            NetworkError::Uncertain(Box::new(NetworkError::Io {
                step: "Druckdaten senden",
                source,
            }))
        })
}

#[derive(Clone, Debug)]
pub struct FoundPrinter {
    pub address: IpAddr,
    pub status: Status,
}

pub async fn discover(limits: Timeouts) -> anyhow::Result<Vec<FoundPrinter>> {
    use mdns_sd::{ServiceDaemon, ServiceEvent};
    let daemon = ServiceDaemon::new()?;
    let services = [
        "_pdl-datastream._tcp.local.",
        "_printer._tcp.local.",
        "_ipp._tcp.local.",
    ];
    let (send, mut receive) = mpsc::channel(128);
    let mut listeners = Vec::new();
    for service in services {
        let receiver = daemon.browse(service)?;
        let send = send.clone();
        listeners.push(tokio::spawn(async move {
            while let Ok(event) = receiver.recv_async().await {
                if let ServiceEvent::ServiceResolved(service) = event {
                    let identified = service
                        .get_fullname()
                        .to_ascii_lowercase()
                        .contains("p900w")
                        || ["ty", "usb_MDL", "product"]
                            .iter()
                            .filter_map(|key| service.get_property_val_str(key))
                            .any(|value| value.to_ascii_lowercase().contains("p900w"));
                    if identified {
                        for ip in service.get_addresses_v4() {
                            if send.send(IpAddr::V4(ip)).await.is_err() {
                                return;
                            }
                        }
                    }
                }
            }
        }));
    }
    drop(send);
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut candidates = BTreeMap::new();
    while let Ok(Some(ip)) = timeout_at(deadline, receive.recv()).await {
        if candidates.len() >= 32 {
            break;
        }
        candidates.entry(ip).or_insert_with(|| {
            tokio::spawn(async move {
                device_status(&Device::new(ip, DEFAULT_COMMUNITY.into()), limits).await
            })
        });
    }
    for listener in listeners {
        listener.abort();
    }
    let _ = daemon.shutdown();
    let mut printers = Vec::new();
    for (address, probe) in candidates {
        if let Ok(Ok(status)) = probe.await {
            printers.push(FoundPrinter { address, status });
        }
    }
    Ok(printers)
}

#[derive(Clone)]
pub struct JobTicket(Arc<AtomicU8>);

impl JobTicket {
    pub fn new() -> Self {
        Self(Arc::new(AtomicU8::new(0)))
    }
    pub fn cancel(&self) -> bool {
        self.0
            .compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
    fn start(&self) -> bool {
        self.0
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }
}

impl Default for JobTicket {
    fn default() -> Self {
        Self::new()
    }
}

pub enum Command {
    Check(Device),
    Discover,
    Print {
        id: u64,
        device: Device,
        page: RasterPage,
        copies: u8,
        cut: Cut,
        manual_media: bool,
        ticket: JobTicket,
    },
}

pub enum Event {
    Status {
        address: IpAddr,
        result: Result<Status, NetworkError>,
    },
    Discovery(anyhow::Result<Vec<FoundPrinter>>),
    Started(u64),
    Progress(u64, u8),
    Finished(u64, Result<(), NetworkError>),
    Cancelled(u64),
}

pub fn worker(
    runtime: &tokio::runtime::Runtime,
) -> (mpsc::Sender<Command>, mpsc::UnboundedReceiver<Event>) {
    let (send, mut receive) = mpsc::channel(24);
    let (events, output) = mpsc::unbounded_channel();
    runtime.spawn(async move {
        let limits = Timeouts::default();
        while let Some(command) = receive.recv().await {
            match command {
                Command::Check(device) => {
                    let address = device.raw.ip();
                    let result = device_status(&device, limits).await;
                    let _ = events.send(Event::Status { address, result });
                }
                Command::Discover => {
                    let _ = events.send(Event::Discovery(discover(limits).await));
                }
                Command::Print {
                    id,
                    device,
                    page,
                    copies,
                    cut,
                    manual_media,
                    ticket,
                } => {
                    if !ticket.start() {
                        let _ = events.send(Event::Cancelled(id));
                        continue;
                    }
                    let _ = events.send(Event::Started(id));
                    let result = print_device(
                        &device,
                        &page,
                        copies,
                        cut,
                        manual_media,
                        limits,
                        |confirmed| {
                            let _ = events.send(Event::Progress(id, confirmed));
                        },
                    )
                    .await;
                    let _ = events.send(Event::Finished(id, result));
                }
            }
        }
    });
    (send, output)
}
