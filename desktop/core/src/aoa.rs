//! The USB accessory transport (Android Open Accessory): connections without
//! adb (docs/src/protocol/sessions.md, "Transport"). Linux only.
//!
//! The CLI finds a phone by its USB interfaces, switches it into accessory
//! mode with three vendor control requests, then talks over the accessory's
//! two bulk endpoints. Windows cannot send those requests while its own MTP
//! driver holds the phone, so there the CLI uses adb instead.
//!
//! Each session starts with a sync record: [`MAGIC`] and a fresh nonce,
//! which the phone sends back once a session on it takes the connection.
//! Everything read before that answer is stale (an earlier session's
//! leftovers) and is discarded. Nothing read here is trusted.

use std::collections::HashSet;
use std::io::{self, BufRead, Read, Write};
use std::time::{Duration, Instant};

use nusb::io::{EndpointRead, EndpointWrite};
use nusb::transfer::{Bulk, ControlIn, ControlOut, ControlType, Direction, In, Out, Recipient};
use nusb::{DeviceId, DeviceInfo, Endpoint, Interface, MaybeFuture};

/// How the CLI names itself to the phone. The app matches these
/// (android/app/src/main/res/xml/accessory_filter.xml).
pub const MANUFACTURER: &str = "QuitLock";
pub const MODEL: &str = "QuitLock CLI";
const DESCRIPTION: &str = "QuitLock command-line tool";
const VERSION: &str = "1";

/// 16 bytes. Starts with 0x00, which is no frame type.
pub const MAGIC: [u8; 16] = *b"\0QuitLock-sync\0\x01";
pub const RECORD_LEN: usize = 32;

const GOOGLE: u16 = 0x18d1;
/// Accessory, and accessory with adb.
const ACCESSORY_PRODUCTS: [u16; 2] = [0x2d00, 0x2d01];

const AOA_GET_PROTOCOL: u8 = 51;
const AOA_SEND_STRING: u8 = 52;
const AOA_START: u8 = 53;

/// The phone's accessory driver reads in pieces of this size; a multiple of every bulk packet size.
const TRANSFER: usize = 16384;
/// How long a delivered sync may go unanswered before it is sent again: the
/// phone answers at once if a session is waiting, so after this it was thrown away.
const ANSWER_WAIT: Duration = Duration::from_millis(1500);
/// Once the phone has answered, how long the write of the sync may take to
/// report done: it has already arrived, so this is only for the report.
const SYNC_DRAIN: Duration = Duration::from_secs(2);
/// Stale bytes accepted before the answer: more than any one frame the phone could still be sending.
const MAX_STALE: usize = 4 << 20;
/// Per read or write once connected, as for the adb transport.
const IO_TIMEOUT: Duration = crate::link::IO_TIMEOUT;
const CONTROL_TIMEOUT: Duration = Duration::from_secs(1);
/// After a switch, how long the phone may take to come back as an accessory.
const SWITCH_SETTLE: Duration = Duration::from_secs(6);

/// What the USB side is doing while it waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// No phone seen.
    Nothing,
    /// A phone was switched to accessory mode and has not come back yet.
    Switching,
    /// The accessory is open; no session on the phone has answered yet.
    Waiting,
    /// This user may not open the phone's USB device (udev rules).
    NoAccess { vendor: u16 },
}

pub enum Step {
    Idle(State),
    Ready(Box<UsbStream>),
}

/// Finds a phone, switches it, opens the accessory and syncs. Call [`Usb::step`] repeatedly.
#[derive(Default)]
pub struct Usb {
    /// Devices already switched, or found not to speak AOA.
    tried: HashSet<DeviceId>,
    opening: Option<Opening>,
    switched_at: Option<Instant>,
    /// The last thing that went wrong, for the message if the wait times out.
    pub last_problem: Option<String>,
    /// See [`Usb::leaving_adb_phones`].
    leave_adb_phones: bool,
}

impl Usb {
    pub fn new() -> Usb {
        Usb::default()
    }

    /// Never switch a phone that has USB debugging on: adb reaches it, and
    /// switching it changes its USB setup under the adb server, which can
    /// then lose the phone until it is restarted. For when adb runs here.
    pub fn leaving_adb_phones(mut self) -> Usb {
        self.leave_adb_phones = true;
        self
    }

    /// One step, spending at most about `budget` waiting for the phone.
    pub fn step(&mut self, budget: Duration) -> Result<Step, String> {
        if let Some(opening) = &mut self.opening {
            match opening.poll(budget) {
                Ok(true) => {
                    tracing::debug!("the accessory answered");
                    let opening = self.opening.take().expect("checked above");
                    return opening.into_stream().map(|s| Step::Ready(Box::new(s)));
                }
                Ok(false) => return Ok(Step::Idle(State::Waiting)),
                Err(e) => {
                    // Unplugged, or USB came back reconfigured: start over.
                    tracing::debug!(problem = %e, "accessory lost; starting over");
                    self.last_problem = Some(e);
                    self.opening = None;
                }
            }
        }

        let devices: Vec<DeviceInfo> = nusb::list_devices()
            .wait()
            .map_err(|e| format!("could not list USB devices: {e}"))?
            .collect();

        let accessories: Vec<&DeviceInfo> = devices.iter().filter(|d| is_accessory(d)).collect();
        if accessories.len() > 1 {
            return Err(
                "more than one phone is connected over USB; leave only one plugged in".into(),
            );
        }
        if let Some(info) = accessories.first() {
            return Ok(Step::Idle(match Opening::new(info) {
                Ok(opening) => {
                    self.opening = Some(opening);
                    State::Waiting
                }
                Err(OpenError::NoAccess) => State::NoAccess { vendor: GOOGLE },
                Err(OpenError::Other(e)) => {
                    // Often a phone still settling into accessory mode.
                    self.last_problem = Some(e);
                    State::Switching
                }
            }));
        }

        let switchable =
            |d: &&DeviceInfo| looks_like_android(d) && !(self.leave_adb_phones && has_adb(d));
        for info in devices.iter().filter(switchable) {
            if !self.tried.insert(info.id()) {
                continue;
            }
            let vendor = format!("{:04x}", info.vendor_id());
            match switch(info) {
                Ok(()) => {
                    tracing::debug!(%vendor, "asked a phone to switch to accessory mode");
                    self.switched_at = Some(Instant::now());
                    return Ok(Step::Idle(State::Switching));
                }
                Err(OpenError::NoAccess) => {
                    // Try again next time: the user may fix the permissions meanwhile.
                    self.tried.remove(&info.id());
                    return Ok(Step::Idle(State::NoAccess {
                        vendor: info.vendor_id(),
                    }));
                }
                Err(OpenError::Other(e)) => {
                    tracing::debug!(%vendor, problem = %e, "could not switch a phone");
                    self.last_problem = Some(e);
                }
            }
        }

        let settling = self
            .switched_at
            .is_some_and(|at| at.elapsed() < SWITCH_SETTLE);
        Ok(Step::Idle(if settling {
            State::Switching
        } else {
            State::Nothing
        }))
    }
}

fn is_accessory(info: &DeviceInfo) -> bool {
    info.vendor_id() == GOOGLE && ACCESSORY_PRODUCTS.contains(&info.product_id())
}

/// What the USB side of this computer can do with the phones plugged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Access {
    /// No Android phone is plugged in.
    NoPhone,
    /// Every phone found can be opened.
    Fine,
    /// A phone was found that this user may not open; these are the vendor IDs.
    Denied(Vec<u16>),
}

/// Whether this user can open the Android phones plugged in, for `quitlock setup`.
pub fn access() -> Result<Access, String> {
    let devices: Vec<DeviceInfo> = nusb::list_devices()
        .wait()
        .map_err(|e| format!("could not list USB devices: {e}"))?
        .filter(|d| looks_like_android(d) || is_accessory(d))
        .collect();
    if devices.is_empty() {
        return Ok(Access::NoPhone);
    }
    let mut denied: Vec<u16> = Vec::new();
    for info in &devices {
        if let Err(e) = info.open().wait()
            && matches!(open_error(e), OpenError::NoAccess)
            && !denied.contains(&info.vendor_id())
        {
            denied.push(info.vendor_id());
        }
    }
    tracing::debug!(phones = devices.len(), denied = ?denied, "USB access checked");
    Ok(if denied.is_empty() {
        Access::Fine
    } else {
        Access::Denied(denied)
    })
}

/// USB debugging's own interface: the phone has adb on.
fn has_adb(info: &DeviceInfo) -> bool {
    info.interfaces()
        .any(|i| (i.class(), i.subclass(), i.protocol()) == (0xff, 0x42, 0x01))
}

/// Whether a phone plugged in has USB debugging on, whether or not the adb
/// server lists it yet: just after it is plugged in, it does not.
pub fn phone_has_adb() -> bool {
    nusb::list_devices()
        .wait()
        .is_ok_and(|mut devices| devices.any(|d| has_adb(&d)))
}

/// A phone in file transfer (MTP), photo transfer (PTP) or USB debugging
/// mode. Matched by interface, never by vendor, and narrowly: other devices
/// with vendor-specific interfaces (keyboards, LED controllers) must never
/// get the switch requests.
fn looks_like_android(info: &DeviceInfo) -> bool {
    info.interfaces().any(|i| {
        let mtp = (i.class(), i.subclass(), i.protocol()) == (0xff, 0xff, 0x00)
            && i.interface_string() == Some("MTP");
        let ptp = (i.class(), i.subclass(), i.protocol()) == (0x06, 0x01, 0x01);
        let adb = (i.class(), i.subclass(), i.protocol()) == (0xff, 0x42, 0x01);
        mtp || ptp || adb
    })
}

enum OpenError {
    NoAccess,
    Other(String),
}

fn open_error(e: nusb::Error) -> OpenError {
    if e.kind() == nusb::ErrorKind::PermissionDenied {
        OpenError::NoAccess
    } else {
        OpenError::Other(e.to_string())
    }
}

/// Ask the phone to come back as an accessory (AOA protocol, version 1 or later).
fn switch(info: &DeviceInfo) -> Result<(), OpenError> {
    let device = info.open().wait().map_err(open_error)?;
    let version = device
        .control_in(
            ControlIn {
                control_type: ControlType::Vendor,
                recipient: Recipient::Device,
                request: AOA_GET_PROTOCOL,
                value: 0,
                index: 0,
                length: 2,
            },
            CONTROL_TIMEOUT,
        )
        .wait()
        .map_err(|e| OpenError::Other(format!("not an accessory-capable phone: {e}")))?;
    if version.len() < 2 || u16::from_le_bytes([version[0], version[1]]) == 0 {
        return Err(OpenError::Other(
            "the phone does not support USB accessories".into(),
        ));
    }
    // Index 4 (a web address) is left empty, so a phone without the app offers no link.
    let strings = [MANUFACTURER, MODEL, DESCRIPTION, VERSION, "", ""];
    for (index, text) in strings.iter().enumerate() {
        let mut data = text.as_bytes().to_vec();
        data.push(0);
        device
            .control_out(
                ControlOut {
                    control_type: ControlType::Vendor,
                    recipient: Recipient::Device,
                    request: AOA_SEND_STRING,
                    value: 0,
                    index: index as u16,
                    data: &data,
                },
                CONTROL_TIMEOUT,
            )
            .wait()
            .map_err(|e| {
                OpenError::Other(format!("switching the phone to accessory mode failed: {e}"))
            })?;
    }
    device
        .control_out(
            ControlOut {
                control_type: ControlType::Vendor,
                recipient: Recipient::Device,
                request: AOA_START,
                value: 0,
                index: 0,
                data: &[],
            },
            CONTROL_TIMEOUT,
        )
        .wait()
        .map_err(|e| {
            OpenError::Other(format!("switching the phone to accessory mode failed: {e}"))
        })?;
    Ok(())
}

/// An open accessory, waiting for a session on the phone to answer the sync.
struct Opening {
    interface: Interface,
    out: Endpoint<Bulk, Out>,
    reader: EndpointRead<Bulk>,
    scanner: EchoScanner,
    /// The sync is on its way (submitted, not yet taken by the phone).
    sending: bool,
    /// When the phone took the last sync.
    delivered_at: Option<Instant>,
    discarded: usize,
}

impl Opening {
    fn new(info: &DeviceInfo) -> Result<Opening, OpenError> {
        let device = info.open().wait().map_err(open_error)?;
        let config = device
            .active_configuration()
            .map_err(|e| OpenError::Other(e.to_string()))?;
        // The accessory interface is number 0, with one bulk endpoint each way.
        let alt = config
            .interface_alt_settings()
            .find(|i| i.interface_number() == 0 && i.alternate_setting() == 0)
            .ok_or_else(|| OpenError::Other("the accessory has no interface 0".into()))?;
        let mut address_in = None;
        let mut address_out = None;
        for endpoint in alt.endpoints() {
            if endpoint.transfer_type() != nusb::descriptors::TransferType::Bulk {
                continue;
            }
            match endpoint.direction() {
                Direction::In => address_in = Some(endpoint.address()),
                Direction::Out => address_out = Some(endpoint.address()),
            }
        }
        let (Some(address_in), Some(address_out)) = (address_in, address_out) else {
            return Err(OpenError::Other(
                "the accessory has no bulk endpoints".into(),
            ));
        };
        let interface = device
            .detach_and_claim_interface(0)
            .wait()
            .map_err(open_error)?;
        let reader = interface
            .endpoint::<Bulk, In>(address_in)
            .map_err(open_error)?
            .reader(TRANSFER)
            .with_num_transfers(2);
        let out = interface
            .endpoint::<Bulk, Out>(address_out)
            .map_err(open_error)?;

        let mut nonce = [0u8; RECORD_LEN - MAGIC.len()];
        getrandom::fill(&mut nonce).map_err(|e| OpenError::Other(e.to_string()))?;
        let mut record = [0u8; RECORD_LEN];
        record[..MAGIC.len()].copy_from_slice(&MAGIC);
        record[MAGIC.len()..].copy_from_slice(&nonce);

        let mut opening = Opening {
            interface,
            out,
            reader,
            scanner: EchoScanner::new(record),
            sending: false,
            delivered_at: None,
            discarded: 0,
        };
        opening.send_sync();
        Ok(opening)
    }

    fn send_sync(&mut self) {
        let mut buffer = self.out.allocate(RECORD_LEN);
        buffer.extend_from_slice(self.scanner.record());
        self.out.submit(buffer);
        self.sending = true;
        self.delivered_at = None;
    }

    /// Wait up to `budget` for the answer. True once it has been read.
    fn poll(&mut self, budget: Duration) -> Result<bool, String> {
        let deadline = Instant::now() + budget;
        loop {
            if self.sending
                && let Some(done) = self.out.wait_next_complete(Duration::ZERO)
            {
                done.status.map_err(|e| format!("USB write failed: {e}"))?;
                self.sending = false;
                self.delivered_at = Some(Instant::now());
            }

            // Read before deciding to resend: an answer may already be waiting,
            // and a second sync behind it would reach the session.
            let now = Instant::now();
            self.reader.set_read_timeout(
                (deadline.saturating_duration_since(now))
                    .clamp(Duration::from_millis(1), Duration::from_millis(100)),
            );
            match self.reader.fill_buf() {
                Ok([]) => return Err("the phone closed the accessory".into()),
                Ok(data) => {
                    let (used, found) = self.scanner.feed(data);
                    self.reader.consume(used);
                    if found {
                        return Ok(true);
                    }
                    self.discarded += used;
                    if self.discarded > MAX_STALE {
                        return Err("the phone sent too much before answering".into());
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::TimedOut => {}
                Err(e) => return Err(format!("USB read failed: {e}")),
            }

            if !self.sending
                && self
                    .delivered_at
                    .is_some_and(|at| at.elapsed() > ANSWER_WAIT)
            {
                // Taken while no session was waiting, so thrown away: send it again.
                self.send_sync();
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
        }
    }

    fn into_stream(mut self) -> Result<UsbStream, String> {
        // The answer carries this sync's fresh nonce, so the phone has read
        // it: the write is done even when its completion was not collected
        // yet (the answer often comes in the same moment). A resent copy may
        // still be on its way; the phone drops a duplicate at the start of a
        // session. Either way, collect the write before writing anything else.
        if self.sending {
            let done = self
                .out
                .wait_next_complete(SYNC_DRAIN)
                .ok_or("the phone answered, but the USB write of the sync never finished")?;
            done.status.map_err(|e| format!("USB write failed: {e}"))?;
            self.sending = false;
        }
        let mut reader = self.reader;
        reader.set_read_timeout(IO_TIMEOUT);
        let writer = self
            .out
            .writer(TRANSFER)
            .with_num_transfers(2)
            .with_write_timeout(IO_TIMEOUT);
        Ok(UsbStream {
            reader,
            writer,
            pending: Vec::new(),
            _interface: self.interface,
        })
    }
}

/// Finds the phone's answer (the exact sync record) in what it sends, with
/// the usual prefix table so a partial match inside stale bytes is not missed.
pub struct EchoScanner {
    record: [u8; RECORD_LEN],
    table: [usize; RECORD_LEN],
    matched: usize,
}

impl EchoScanner {
    pub fn new(record: [u8; RECORD_LEN]) -> EchoScanner {
        let mut table = [0usize; RECORD_LEN];
        let mut k = 0;
        for i in 1..RECORD_LEN {
            while k > 0 && record[i] != record[k] {
                k = table[k - 1];
            }
            if record[i] == record[k] {
                k += 1;
            }
            table[i] = k;
        }
        EchoScanner {
            record,
            table,
            matched: 0,
        }
    }

    pub fn record(&self) -> &[u8; RECORD_LEN] {
        &self.record
    }

    /// Feed bytes. Returns how many were used, and whether the record ended
    /// within them; then the bytes after it are the session's.
    pub fn feed(&mut self, data: &[u8]) -> (usize, bool) {
        for (i, &byte) in data.iter().enumerate() {
            while self.matched > 0 && byte != self.record[self.matched] {
                self.matched = self.table[self.matched - 1];
            }
            if byte == self.record[self.matched] {
                self.matched += 1;
            }
            if self.matched == RECORD_LEN {
                return (i + 1, true);
            }
        }
        (data.len(), false)
    }
}

/// A session's byte stream over the accessory.
pub struct UsbStream {
    reader: EndpointRead<Bulk>,
    writer: EndpointWrite<Bulk>,
    /// Written since the last flush. Held so that every flush can end in a short packet.
    pending: Vec<u8>,
    _interface: Interface,
}

impl Read for UsbStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reader.read(buf)
    }
}

impl Write for UsbStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.pending.extend_from_slice(buf);
        Ok(buf.len())
    }

    /// Send what was written. A write whose length is a multiple of the
    /// packet size would end without a short packet, and the phone's read
    /// would wait for more; a zero-length packet instead reads as the end of
    /// the stream there. So such a write goes out with its last byte apart.
    fn flush(&mut self) -> io::Result<()> {
        let data = std::mem::take(&mut self.pending);
        for piece in split_for_usb(&data) {
            self.writer.write_all(piece)?;
            self.writer.flush()?;
        }
        Ok(())
    }
}

/// One piece, or two when the length is a multiple of 64 (which divides every bulk packet size).
pub fn split_for_usb(data: &[u8]) -> Vec<&[u8]> {
    match data.len() {
        0 => Vec::new(),
        n if n % 64 == 0 => vec![&data[..n - 1], &data[n - 1..]],
        _ => vec![data],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(seed: u8) -> [u8; RECORD_LEN] {
        let mut r = [0u8; RECORD_LEN];
        r[..16].copy_from_slice(&MAGIC);
        for (i, b) in r[16..].iter_mut().enumerate() {
            *b = seed.wrapping_add(i as u8);
        }
        r
    }

    #[test]
    fn magic_matches_the_app() {
        // AccessoryLink.Sync.MAGIC in android/core.
        assert_eq!(&MAGIC, b"\x00QuitLock-sync\x00\x01");
        assert_eq!(MAGIC[0], 0, "no frame type is 0");
    }

    #[test]
    fn finds_the_answer_after_stale_bytes_at_every_split() {
        let mine = record(7);
        let mut stream = b"\x07\x00\x00\x00\x02{}".to_vec();
        // An older answer (another nonce), and a near miss, before ours.
        stream.extend_from_slice(&record(1));
        stream.extend_from_slice(&mine[..31]);
        stream.extend_from_slice(&mine);
        stream.extend_from_slice(b"\x01after");
        let end = stream.len() - 6;
        for cut in 0..stream.len() {
            let mut scanner = EchoScanner::new(mine);
            let (used, found) = scanner.feed(&stream[..cut]);
            let total = if found {
                used
            } else {
                assert_eq!(used, cut);
                let (more, found) = scanner.feed(&stream[cut..]);
                assert!(found, "cut at {cut}");
                cut + more
            };
            assert_eq!(total, end, "cut at {cut}");
        }
    }

    #[test]
    fn a_different_nonce_is_not_the_answer() {
        let mut scanner = EchoScanner::new(record(7));
        assert_eq!(scanner.feed(&record(8)), (RECORD_LEN, false));
    }

    #[test]
    fn whole_packet_writes_are_split() {
        assert!(split_for_usb(&[]).is_empty());
        assert_eq!(split_for_usb(&[1; 100]).len(), 1);
        let pieces = split_for_usb(&[1; 1024]);
        assert_eq!(
            pieces.iter().map(|p| p.len()).collect::<Vec<_>>(),
            [1023, 1]
        );
        assert_eq!(split_for_usb(&[1; 64]).len(), 2);
    }
}
