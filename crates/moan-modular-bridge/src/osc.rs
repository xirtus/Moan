// SPDX-License-Identifier: GPL-3.0-only
//! Pure-Rust Bidirectional UDP OSC 1.0/1.1 Server & Client over Bounded Lock-Free SPSC `rtrb` Rings.

use core::sync::atomic::{AtomicU64, Ordering};
use std::io::ErrorKind;
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;

use moan_modular::{
    ModularCommand, ModularCommandRing, NodeId, PatchGraph, ScopeTelemetrySnapshot, MAX_POLY,
};

pub const OSC_RING_CAPACITY: usize = 256;
pub const MAX_OSC_BUNDLE_DEPTH: usize = 8;
pub const MAX_OSC_PACKET_BYTES: usize = 16_384;

#[derive(Clone, Debug, PartialEq)]
pub enum OscArg {
    Float(f32),
    Int(i32),
    String(String),
    Bool(bool),
    Blob(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct OscMessage {
    pub address: String,
    pub args: Vec<OscArg>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OscPacket {
    Message(OscMessage),
    Bundle {
        timetag: u64,
        elements: Vec<OscPacket>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OscError {
    EmptyPacket,
    PacketTooLarge,
    UnalignedLength,
    UnterminatedString,
    NonZeroStringPadding,
    InvalidUtf8,
    InvalidAddress,
    InvalidTypeTag,
    UnsupportedTypeTag(char),
    TruncatedPayload,
    TrailingBytes,
    NonFiniteFloat,
    NegativeBlobLength,
    NonZeroBlobPadding,
    InvalidBundleHeader,
    InvalidBundleElementSize,
    BundleDepthExceeded,
    IoError,
}

/// Fixed-size zero-alloc event sent from OSC network thread to audio thread over `rtrb` (`CAP = 256`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OscToAudioEvent {
    SetParam {
        node: NodeId,
        param: u16,
        value: f32,
    },
    SetCv {
        channel: u8,
        voltage: f32,
    },
    SetGate {
        channel: u8,
        voltage: f32,
    },
    LoadPatchIndex(i32),
    LoadPatchName {
        bytes: [u8; 64],
        len: u8,
    },
}

pub type AudioToOscEvent = ScopeTelemetrySnapshot;

#[derive(Debug, Default)]
pub struct OscStats {
    pub dropped_events: AtomicU64,
    pub dropped_telemetry: AtomicU64,
    pub received_packets: AtomicU64,
    pub rejected_packets: AtomicU64,
    pub sent_packets: AtomicU64,
}

impl OscStats {
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OscBridgeConfig {
    pub local_addr: SocketAddr,
    pub peer_addr: Option<SocketAddr>,
}

fn read_osc_string<'a>(bytes: &'a [u8], pos: &mut usize) -> Result<&'a str, OscError> {
    if *pos >= bytes.len() {
        return Err(OscError::TruncatedPayload);
    }
    let rest = &bytes[*pos..];
    let nul_idx = rest
        .iter()
        .position(|&b| b == 0)
        .ok_or(OscError::UnterminatedString)?;
    let with_nul = nul_idx + 1;
    let aligned = (with_nul + 3) & !3;
    if aligned > rest.len() {
        return Err(OscError::TruncatedPayload);
    }
    for &pad in &rest[with_nul..aligned] {
        if pad != 0 {
            return Err(OscError::NonZeroStringPadding);
        }
    }
    let s = std::str::from_utf8(&rest[..nul_idx]).map_err(|_| OscError::InvalidUtf8)?;
    *pos += aligned;
    Ok(s)
}

fn write_osc_string(buf: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    buf.extend_from_slice(bytes);
    buf.push(0);
    let rem = buf.len() % 4;
    if rem != 0 {
        let pad = 4 - rem;
        buf.extend(std::iter::repeat_n(0u8, pad));
    }
}

/// Strictly decode an OSC 1.0/1.1 packet (message or `#bundle`), enforcing 4-byte alignment,
/// zero-padding, bundle recursion depth `<= 8`, valid UTF-8, and finite floats (rejects `NaN`/`Inf`).
pub fn decode_packet(bytes: &[u8]) -> Result<OscPacket, OscError> {
    if bytes.is_empty() {
        return Err(OscError::EmptyPacket);
    }
    if bytes.len() > MAX_OSC_PACKET_BYTES {
        return Err(OscError::PacketTooLarge);
    }
    if !bytes.len().is_multiple_of(4) {
        return Err(OscError::UnalignedLength);
    }
    decode_packet_depth(bytes, 0)
}

fn decode_packet_depth(bytes: &[u8], depth: usize) -> Result<OscPacket, OscError> {
    if bytes.is_empty() {
        return Err(OscError::EmptyPacket);
    }
    if !bytes.len().is_multiple_of(4) {
        return Err(OscError::UnalignedLength);
    }

    if bytes.starts_with(b"#bundle\0") {
        let next_depth = depth + 1;
        if next_depth > MAX_OSC_BUNDLE_DEPTH {
            return Err(OscError::BundleDepthExceeded);
        }
        if bytes.len() < 16 {
            return Err(OscError::InvalidBundleHeader);
        }
        let mut tt = [0u8; 8];
        tt.copy_from_slice(&bytes[8..16]);
        let timetag = u64::from_be_bytes(tt);

        let mut pos = 16usize;
        let mut elements = Vec::new();
        while pos < bytes.len() {
            if pos + 4 > bytes.len() {
                return Err(OscError::TruncatedPayload);
            }
            let mut sz_bytes = [0u8; 4];
            sz_bytes.copy_from_slice(&bytes[pos..pos + 4]);
            let elem_len_i32 = i32::from_be_bytes(sz_bytes);
            if elem_len_i32 <= 0 {
                return Err(OscError::InvalidBundleElementSize);
            }
            let elem_len = elem_len_i32 as usize;
            if !elem_len.is_multiple_of(4) {
                return Err(OscError::UnalignedLength);
            }
            pos += 4;
            let end = pos.checked_add(elem_len).ok_or(OscError::TruncatedPayload)?;
            if end > bytes.len() {
                return Err(OscError::TruncatedPayload);
            }
            elements.push(decode_packet_depth(&bytes[pos..end], next_depth)?);
            pos = end;
        }
        return Ok(OscPacket::Bundle { timetag, elements });
    }

    let mut pos = 0usize;
    let address = read_osc_string(bytes, &mut pos)?;
    if !address.starts_with('/') {
        return Err(OscError::InvalidAddress);
    }

    let typetags = read_osc_string(bytes, &mut pos)?;
    let mut tag_chars = typetags.chars();
    match tag_chars.next() {
        Some(',') => {}
        _ => return Err(OscError::InvalidTypeTag),
    }

    let mut args = Vec::new();
    for tag in tag_chars {
        match tag {
            'f' => {
                let end = pos.checked_add(4).ok_or(OscError::TruncatedPayload)?;
                if end > bytes.len() {
                    return Err(OscError::TruncatedPayload);
                }
                let mut raw = [0u8; 4];
                raw.copy_from_slice(&bytes[pos..end]);
                pos = end;
                let v = f32::from_be_bytes(raw);
                if !v.is_finite() {
                    return Err(OscError::NonFiniteFloat);
                }
                args.push(OscArg::Float(v));
            }
            'i' => {
                let end = pos.checked_add(4).ok_or(OscError::TruncatedPayload)?;
                if end > bytes.len() {
                    return Err(OscError::TruncatedPayload);
                }
                let mut raw = [0u8; 4];
                raw.copy_from_slice(&bytes[pos..end]);
                pos = end;
                args.push(OscArg::Int(i32::from_be_bytes(raw)));
            }
            's' => {
                let s = read_osc_string(bytes, &mut pos)?;
                args.push(OscArg::String(s.to_owned()));
            }
            'T' => args.push(OscArg::Bool(true)),
            'F' => args.push(OscArg::Bool(false)),
            'b' => {
                let len_end = pos.checked_add(4).ok_or(OscError::TruncatedPayload)?;
                if len_end > bytes.len() {
                    return Err(OscError::TruncatedPayload);
                }
                let mut raw = [0u8; 4];
                raw.copy_from_slice(&bytes[pos..len_end]);
                pos = len_end;
                let blob_len_i32 = i32::from_be_bytes(raw);
                if blob_len_i32 < 0 {
                    return Err(OscError::NegativeBlobLength);
                }
                let blob_len = blob_len_i32 as usize;
                let padded = (blob_len.checked_add(3).ok_or(OscError::PacketTooLarge)?) & !3;
                let data_end = pos.checked_add(blob_len).ok_or(OscError::TruncatedPayload)?;
                let padded_end = pos.checked_add(padded).ok_or(OscError::TruncatedPayload)?;
                if padded_end > bytes.len() {
                    return Err(OscError::TruncatedPayload);
                }
                for &pad in &bytes[data_end..padded_end] {
                    if pad != 0 {
                        return Err(OscError::NonZeroBlobPadding);
                    }
                }
                args.push(OscArg::Blob(bytes[pos..data_end].to_vec()));
                pos = padded_end;
            }
            other => return Err(OscError::UnsupportedTypeTag(other)),
        }
    }

    if pos != bytes.len() {
        return Err(OscError::TrailingBytes);
    }

    Ok(OscPacket::Message(OscMessage {
        address: address.to_owned(),
        args,
    }))
}

/// Encode an `OscPacket` into 4-byte aligned OSC 1.0/1.1 wire bytes.
pub fn encode_packet(packet: &OscPacket) -> Result<Vec<u8>, OscError> {
    let mut out = Vec::with_capacity(256);
    encode_packet_into(packet, &mut out, 0)?;
    if out.len() > MAX_OSC_PACKET_BYTES {
        return Err(OscError::PacketTooLarge);
    }
    Ok(out)
}

fn encode_packet_into(packet: &OscPacket, out: &mut Vec<u8>, depth: usize) -> Result<(), OscError> {
    match packet {
        OscPacket::Message(msg) => {
            if !msg.address.starts_with('/') {
                return Err(OscError::InvalidAddress);
            }
            write_osc_string(out, &msg.address);

            let mut tags = String::with_capacity(msg.args.len() + 1);
            tags.push(',');
            for arg in &msg.args {
                match arg {
                    OscArg::Float(v) => {
                        if !v.is_finite() {
                            return Err(OscError::NonFiniteFloat);
                        }
                        tags.push('f');
                    }
                    OscArg::Int(_) => tags.push('i'),
                    OscArg::String(_) => tags.push('s'),
                    OscArg::Bool(true) => tags.push('T'),
                    OscArg::Bool(false) => tags.push('F'),
                    OscArg::Blob(_) => tags.push('b'),
                }
            }
            write_osc_string(out, &tags);

            for arg in &msg.args {
                match arg {
                    OscArg::Float(v) => out.extend_from_slice(&v.to_be_bytes()),
                    OscArg::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
                    OscArg::String(s) => write_osc_string(out, s),
                    OscArg::Bool(_) => {}
                    OscArg::Blob(b) => {
                        let len_i32 = i32::try_from(b.len()).map_err(|_| OscError::PacketTooLarge)?;
                        out.extend_from_slice(&len_i32.to_be_bytes());
                        out.extend_from_slice(b);
                        let rem = b.len() % 4;
                        if rem != 0 {
                            out.extend(std::iter::repeat_n(0u8, 4 - rem));
                        }
                    }
                }
            }
            Ok(())
        }
        OscPacket::Bundle { timetag, elements } => {
            let next_depth = depth + 1;
            if next_depth > MAX_OSC_BUNDLE_DEPTH {
                return Err(OscError::BundleDepthExceeded);
            }
            out.extend_from_slice(b"#bundle\0");
            out.extend_from_slice(&timetag.to_be_bytes());
            for elem in elements {
                let len_pos = out.len();
                out.extend_from_slice(&0i32.to_be_bytes());
                let start = out.len();
                encode_packet_into(elem, out, next_depth)?;
                let elem_len = out.len() - start;
                let elem_i32 = i32::try_from(elem_len).map_err(|_| OscError::PacketTooLarge)?;
                out[len_pos..len_pos + 4].copy_from_slice(&elem_i32.to_be_bytes());
            }
            Ok(())
        }
    }
}

/// Map an incoming OSC message to a fixed-size `OscToAudioEvent`.
pub fn parse_osc_command(msg: &OscMessage) -> Option<OscToAudioEvent> {
    let trimmed = msg.address.trim_start_matches('/');
    let mut parts = trimmed.split('/');

    if parts.next()? != "moan" {
        return None;
    }
    if parts.next()? != "rack" {
        return None;
    }

    match parts.next()? {
        "node" => {
            // /moan/rack/node/{id}/param/{idx}
            let node_id: NodeId = parts.next()?.parse().ok()?;
            if parts.next()? != "param" {
                return None;
            }
            let param_idx: u16 = parts.next()?.parse().ok()?;
            if parts.next().is_some() {
                return None;
            }
            let val = match msg.args.first()? {
                OscArg::Float(v) if v.is_finite() => *v,
                OscArg::Int(v) => *v as f32,
                _ => return None,
            };
            Some(OscToAudioEvent::SetParam {
                node: node_id,
                param: param_idx,
                value: val,
            })
        }
        "cv" => {
            // /moan/rack/cv/{ch}
            let ch: u8 = parts.next()?.parse().ok()?;
            if parts.next().is_some() || (ch as usize) >= MAX_POLY {
                return None;
            }
            let v = match msg.args.first()? {
                OscArg::Float(f) if f.is_finite() => f.clamp(-10.0, 10.0),
                OscArg::Int(i) => (*i as f32).clamp(-10.0, 10.0),
                _ => return None,
            };
            Some(OscToAudioEvent::SetCv {
                channel: ch,
                voltage: v,
            })
        }
        "gate" => {
            // /moan/rack/gate/{ch}
            let ch: u8 = parts.next()?.parse().ok()?;
            if parts.next().is_some() || (ch as usize) >= MAX_POLY {
                return None;
            }
            let voltage = match msg.args.first()? {
                OscArg::Float(f) if f.is_finite() => {
                    if *f >= 2.5 {
                        10.0
                    } else {
                        0.0
                    }
                }
                OscArg::Int(i) => {
                    if *i > 0 {
                        10.0
                    } else {
                        0.0
                    }
                }
                OscArg::Bool(b) => {
                    if *b {
                        10.0
                    } else {
                        0.0
                    }
                }
                _ => return None,
            };
            Some(OscToAudioEvent::SetGate {
                channel: ch,
                voltage,
            })
        }
        "patch" => {
            // /moan/rack/patch/load
            if parts.next()? != "load" || parts.next().is_some() {
                return None;
            }
            match msg.args.first()? {
                OscArg::Int(idx) => Some(OscToAudioEvent::LoadPatchIndex(*idx)),
                OscArg::String(s) => {
                    let mut bytes = [0u8; 64];
                    let raw = s.as_bytes();
                    let copy_len = raw.len().min(64);
                    bytes[..copy_len].copy_from_slice(&raw[..copy_len]);
                    Some(OscToAudioEvent::LoadPatchName {
                        bytes,
                        len: copy_len as u8,
                    })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// Encode a `ScopeTelemetrySnapshot` into an OSC 1.0/1.1 `#bundle` targeting `/moan/rack/telemetry/scope`.
pub fn encode_scope_bundle(snap: &ScopeTelemetrySnapshot) -> OscPacket {
    #[inline]
    fn clean(v: f32) -> f32 {
        if v.is_finite() {
            v
        } else {
            0.0
        }
    }

    let mut args = Vec::with_capacity(12);
    args.push(OscArg::Float(clean(snap.peak_l)));
    args.push(OscArg::Float(clean(snap.peak_r)));
    for &led in &snap.vactrol_led {
        args.push(OscArg::Float(clean(led)));
    }
    let mut wave_blob = Vec::with_capacity(snap.waveform.len() * 4);
    for &s in &snap.waveform {
        wave_blob.extend_from_slice(&clean(s).to_be_bytes());
    }
    args.push(OscArg::Blob(wave_blob));
    args.push(OscArg::Int(snap.write_cursor as i32));

    OscPacket::Bundle {
        timetag: 1,
        elements: vec![OscPacket::Message(OscMessage {
            address: "/moan/rack/telemetry/scope".to_owned(),
            args,
        })],
    }
}

/// Audio-thread endpoint of the OSC bridge (zero allocations, zero blocking, zero locks).
pub struct OscAudioEndpoint {
    rx_from_osc: rtrb::Consumer<OscToAudioEvent>,
    tx_to_osc: rtrb::Producer<AudioToOscEvent>,
    stats: Arc<OscStats>,
    pub cv: [f32; MAX_POLY],
    pub gate: [f32; MAX_POLY],
    pub pending_patch_index: Option<i32>,
    pub pending_patch_name: Option<([u8; 64], u8)>,
}

impl OscAudioEndpoint {
    /// Drain inbound OSC events directly into a `PatchGraph` and CV/Gate state. Zero allocations.
    #[inline]
    pub fn drain_to_graph(&mut self, graph: &mut PatchGraph) -> usize {
        let mut count = 0usize;
        while let Ok(ev) = self.rx_from_osc.pop() {
            match ev {
                OscToAudioEvent::SetParam { node, param, value } => {
                    graph.apply_command(ModularCommand::SetParam { node, param, value });
                }
                OscToAudioEvent::SetCv { channel, voltage } => {
                    if (channel as usize) < MAX_POLY {
                        self.cv[channel as usize] = voltage;
                    }
                }
                OscToAudioEvent::SetGate { channel, voltage } => {
                    if (channel as usize) < MAX_POLY {
                        self.gate[channel as usize] = voltage;
                    }
                }
                OscToAudioEvent::LoadPatchIndex(idx) => {
                    self.pending_patch_index = Some(idx);
                }
                OscToAudioEvent::LoadPatchName { bytes, len } => {
                    self.pending_patch_name = Some((bytes, len));
                }
            }
            count += 1;
        }
        count
    }

    /// Drain inbound OSC events into a `ModularCommandRing` and CV/Gate state. Zero allocations.
    #[inline]
    pub fn drain_to_ring<const CAP: usize>(&mut self, ring: &ModularCommandRing<CAP>) -> usize {
        let mut count = 0usize;
        while let Ok(ev) = self.rx_from_osc.pop() {
            match ev {
                OscToAudioEvent::SetParam { node, param, value } => {
                    let _ = ring.push(ModularCommand::SetParam { node, param, value });
                }
                OscToAudioEvent::SetCv { channel, voltage } => {
                    if (channel as usize) < MAX_POLY {
                        self.cv[channel as usize] = voltage;
                    }
                }
                OscToAudioEvent::SetGate { channel, voltage } => {
                    if (channel as usize) < MAX_POLY {
                        self.gate[channel as usize] = voltage;
                    }
                }
                OscToAudioEvent::LoadPatchIndex(idx) => {
                    self.pending_patch_index = Some(idx);
                }
                OscToAudioEvent::LoadPatchName { bytes, len } => {
                    self.pending_patch_name = Some((bytes, len));
                }
            }
            count += 1;
        }
        count
    }

    /// Publish a `ScopeTelemetrySnapshot` to the OSC network thread without blocking or allocating.
    /// Drops newest and increments `dropped_telemetry` if the ring (`CAP = 256`) is full.
    #[inline]
    pub fn push_telemetry(&mut self, snap: ScopeTelemetrySnapshot) -> bool {
        match self.tx_to_osc.push(snap) {
            Ok(()) => true,
            Err(_) => {
                self.stats.dropped_telemetry.fetch_add(1, Ordering::Relaxed);
                false
            }
        }
    }

    pub fn dropped_events(&self) -> u64 {
        self.stats.dropped_events.load(Ordering::Relaxed)
    }

    pub fn dropped_telemetry(&self) -> u64 {
        self.stats.dropped_telemetry.load(Ordering::Relaxed)
    }
}

/// Control/network-thread non-blocking UDP OSC 1.0/1.1 Server & Client.
pub struct OscBridge {
    socket: UdpSocket,
    peer_addr: Option<SocketAddr>,
    tx_to_audio: rtrb::Producer<OscToAudioEvent>,
    rx_from_audio: rtrb::Consumer<AudioToOscEvent>,
    stats: Arc<OscStats>,
    recv_buf: [u8; MAX_OSC_PACKET_BYTES],
}

impl OscBridge {
    /// Bind a non-blocking UDP socket and create bounded `CAP = 256` SPSC `rtrb` queues.
    pub fn bind(
        local_addr: SocketAddr,
        peer_addr: Option<SocketAddr>,
    ) -> std::io::Result<(Self, OscAudioEndpoint)> {
        let socket = UdpSocket::bind(local_addr)?;
        socket.set_nonblocking(true)?;

        let (tx_to_audio, rx_from_osc) = rtrb::RingBuffer::new(OSC_RING_CAPACITY);
        let (tx_to_osc, rx_from_audio) = rtrb::RingBuffer::new(OSC_RING_CAPACITY);
        let stats = Arc::new(OscStats::new());

        let bridge = Self {
            socket,
            peer_addr,
            tx_to_audio,
            rx_from_audio,
            stats: Arc::clone(&stats),
            recv_buf: [0u8; MAX_OSC_PACKET_BYTES],
        };

        let endpoint = OscAudioEndpoint {
            rx_from_osc,
            tx_to_osc,
            stats,
            cv: [0.0; MAX_POLY],
            gate: [0.0; MAX_POLY],
            pending_patch_index: None,
            pending_patch_name: None,
        };

        Ok((bridge, endpoint))
    }

    pub fn bind_loopback(peer_addr: Option<SocketAddr>) -> std::io::Result<(Self, OscAudioEndpoint)> {
        let addr: SocketAddr = "127.0.0.1:0"
            .parse()
            .map_err(|e| std::io::Error::new(ErrorKind::InvalidInput, e))?;
        Self::bind(addr, peer_addr)
    }

    pub fn local_addr(&self) -> std::io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn peer_addr(&self) -> Option<SocketAddr> {
        self.peer_addr
    }

    pub fn set_peer_addr(&mut self, addr: Option<SocketAddr>) {
        self.peer_addr = addr;
    }

    pub fn stats(&self) -> &OscStats {
        &self.stats
    }

    pub fn dropped_events(&self) -> u64 {
        self.stats.dropped_events.load(Ordering::Relaxed)
    }

    pub fn dropped_telemetry(&self) -> u64 {
        self.stats.dropped_telemetry.load(Ordering::Relaxed)
    }

    fn dispatch_packet(&mut self, packet: &OscPacket) -> usize {
        let mut pushed = 0usize;
        match packet {
            OscPacket::Message(msg) => {
                if let Some(ev) = parse_osc_command(msg) {
                    if self.tx_to_audio.push(ev).is_ok() {
                        pushed += 1;
                    } else {
                        self.stats.dropped_events.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
            OscPacket::Bundle { elements, .. } => {
                for elem in elements {
                    pushed += self.dispatch_packet(elem);
                }
            }
        }
        pushed
    }

    /// Decode an arbitrary OSC packet slice and push recognized events to the bounded SPSC queue.
    pub fn push_inbound_packet(&mut self, bytes: &[u8]) -> Result<usize, OscError> {
        let packet = decode_packet(bytes)?;
        self.stats.received_packets.fetch_add(1, Ordering::Relaxed);
        Ok(self.dispatch_packet(&packet))
    }

    /// Non-blocking UDP receive loop: drains all queued datagrams until `WouldBlock`.
    pub fn poll_inbound(&mut self) -> usize {
        let mut total_events = 0usize;
        loop {
            match self.socket.recv_from(&mut self.recv_buf) {
                Ok((len, _src)) => {
                    let slice = &self.recv_buf[..len];
                    match decode_packet(slice) {
                        Ok(packet) => {
                            self.stats.received_packets.fetch_add(1, Ordering::Relaxed);
                            total_events += self.dispatch_packet(&packet);
                        }
                        Err(_) => {
                            self.stats.rejected_packets.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        total_events
    }

    /// Encode and send an `OscPacket` to `target` via the non-blocking UDP socket.
    pub fn send_packet(&self, target: SocketAddr, packet: &OscPacket) -> Result<usize, OscError> {
        let bytes = encode_packet(packet)?;
        match self.socket.send_to(&bytes, target) {
            Ok(sent) => {
                self.stats.sent_packets.fetch_add(1, Ordering::Relaxed);
                Ok(sent)
            }
            Err(_) => Err(OscError::IoError),
        }
    }

    /// Drain outbound telemetry snapshots from the audio thread and broadcast OSC bundles to `peer_addr`.
    pub fn flush_outbound_telemetry(&mut self) -> std::io::Result<usize> {
        let mut sent = 0usize;
        while let Ok(snap) = self.rx_from_audio.pop() {
            if let Some(target) = self.peer_addr {
                let bundle = encode_scope_bundle(&snap);
                if let Ok(bytes) = encode_packet(&bundle) {
                    match self.socket.send_to(&bytes, target) {
                        Ok(_) => {
                            self.stats.sent_packets.fetch_add(1, Ordering::Relaxed);
                            sent += 1;
                        }
                        Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                        Err(e) => return Err(e),
                    }
                }
            }
        }
        Ok(sent)
    }
}
