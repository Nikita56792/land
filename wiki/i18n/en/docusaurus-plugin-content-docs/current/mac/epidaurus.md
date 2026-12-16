---
id: epidaurus
title: "Epidaurus: Rust Media Core Architecture, VVC/H.266, HDR/EDR, and Dolby Atmos"
sidebar_label: "Epidaurus (Media Player)"
sidebar_position: 1
description: "Technical documentation for the Epidaurus v0.2.0 media player on Apple Silicon: Rust crates + LGPL FFmpeg 9.0.2, C ABI, Fraunhofer VVdeC NEON, VideoToolbox, Dolby Vision Profile 5 Metal, ProMotion VRR, TrueHD Atmos OAMD, and libtorrent AVIO."
---

# Epidaurus: Media Core Architecture

## Project Profile and Layer Separation

| Parameter | Value |
|---|---|
| Version | `0.2.0` (Dec 17, 2026 update) |
| Target Platform | macOS 15.0+ (`arm64-apple-macosx15.0`), Apple Silicon |
| License | `GPL-3.0-or-later` (bundled FFmpeg `9.0.2` and all `96` packaged dylibs are LGPL-3.0-or-later / permissive, `0` GPL dylibs) |
| Source Code | `github.com/Nikita56792/epidaurus` |
| Media Core | Rust (edition 2021, `librealplayer.a`, `opt-level = 3`, `lto = "thin"`) + LGPL-3.0-or-later FFmpeg `9.0.2` |
| Host Application | Swift 5 (`SwiftUI` / `AppKit`), AVFoundation, CoreMedia, Metal (physical ANSI keycodes identical across RU & EN keyboard layouts) |
| Module Boundary | C ABI (`ffi/realplayer.h`, opaque handle `rp_player`) |
| Own Codebase | `~18,176` LOC (Rust `~10,489`, Swift `6,130`, C++/ObjC++/Metal `1,557`) |
| Portable Package | `Epidaurus-0.2.0.dmg` — **`26.9 MB`** (`28,236,673 B`, SHA-256 `1056c304...`), `73 MB` unpacked `.app`, `96` LGPL/permissive dylibs, `0` leaked `/opt/homebrew` paths, `codesign --verify --deep --strict` |
| Automated Tests | **`103 / 103`** `cargo test --release` |

Epidaurus strictly separates the **decoded-data producer** (the Rust core) from the **consumer that owns the playback clock and output** (the Swift host). In-process, the core compiles into the static library `librealplayer.a` (crate `realgame-core`) and links into Swift via a bridging header over `ffi/realplayer.h`.

Core C ABI invariants:

- `rp_open(url, options, err, err_len)` performs container probing and network I/O; it is blocking and must be called off the main thread. To abort a stalled open call, pass a cancellation token (`rp_cancel_token`, `rp_cancel`, `rp_cancel_release`) via the options string `cancel=<token>`.
- The host application has sole ownership of the playback clock. The core only keeps the decoded video-frame and audio-chunk queues populated; `rp_read_video` and `rp_read_audio` are guaranteed non-blocking.
- `rp_read_audio` is invoked directly from the CoreAudio real-time render thread (`AVAudioSourceNode`), copying planar float32 buffers under a short uncontended mutex.
- Core events (`RP_EVENT_ERROR`, `RP_EVENT_SEEK_DONE`, `RP_EVENT_AUDIO_FORMAT`, `RP_EVENT_TRACKS`, `RP_EVENT_VIDEO_DECODER`) are delivered asynchronously from worker threads via `rp_event_cb`.

Core excerpt of the `ffi/realplayer.h` contract (`+1` `CVPixelBufferRef` ownership and non-blocking frame/audio exchange):

```c
typedef struct rp_video_frame {
    CVPixelBufferRef pixel_buffer; /* +1, released via rp_video_frame_release */
    double pts;
    double duration;
    int32_t width, height;
    int32_t sar_num, sar_den;
    int32_t hdr;                   /* RP_HDR_SDR .. RP_HDR_DOLBY_VISION */
    uint64_t serial;
} rp_video_frame;

/* 1 = frame acquired, 0 = queue empty, -1 = end of stream */
int32_t rp_read_video(rp_player *p, uint64_t serial, rp_video_frame *out);
void    rp_video_frame_release(rp_video_frame *f);

/* Realtime-safe planar PCM read; *pts is the timestamp of the first sample */
int32_t rp_read_audio(rp_player *p, uint64_t serial, float *const *planes,
                      int32_t channels, int32_t frames, double *pts, int32_t *eos);

typedef struct rp_source {
    float x, y, z;                 /* room cube: x -1..+1, y -1..+1, z 0..1 */
    float size;
    int32_t is_lfe, is_bed, active;
} rp_source;
int32_t rp_get_sources(rp_player *p, rp_source *out, int32_t max);

uint64_t rp_seek(rp_player *p, double seconds, int32_t exact);
void     rp_set_upmix(rp_player *p, const char *mode, float width,
                      const char *model_path, double position);
```

```mermaid
flowchart LR
    subgraph Rust["Rust Media Core (librealplayer.a)"]
        TOR["realgame-torrent\nlibtorrent-rasterbar 2.1.2"] -->|"MediaSource / AVIOContext"| DMX["realgame-demux\nFFmpeg avformat"]
        DMX -->|"PacketQueue + serial"| VDEC["realgame-videodec\nVideoToolbox / VVdeC / Metal DoVi"]
        DMX -->|"PacketQueue + serial"| ADEC["realgame-audiodec\nFFmpeg / truehd+oamd / DSP / HTDemucs"]
        DMX -->|"SubStore"| SUB["realgame-demux::subtitle\nSRT / ASS / PGS / VobSub"]
        VDEC -->|"FrameQueue (CVPixelBuffer)"| CORE["realgame-core\nC ABI (ffi/realplayer.h)"]
        ADEC -->|"AudioQueue (PCM + SourcePos)"| CORE
        SUB --> CORE
    end

    subgraph Swift["SwiftUI / AppKit Host"]
        CORE -->|"rp_read_video"| VF["VideoFeeder\nCMSampleBuffer"]
        VF --> VDL["AVSampleBufferDisplayLayer\nEDR / ProMotion VRR"]
        CORE -->|"rp_read_audio + rp_get_sources"| AF["AudioFeed\nAVAudioSourceNode"]
        AF --> AENG["AVAudioEngine\nAVAudioEnvironmentNode HRTF + AutoEQ"]
        AENG -->|"AudioTimeStamp.mHostTime"| CLK["PlaybackClock\nCMTimebase"]
        CLK -->|"controlTimebase"| VDL
        CORE -->|"rp_get_subtitle"| OVL["SwiftUI Subtitle Overlay"]
    end
```

---

## Rust Crate Structure and A/V Synchronization

The `Cargo.toml` workspace consists of seven internal crates:

| Crate | Purpose and Key Dependencies |
|---|---|
| `realgame-types` | Shared types: `VideoFrame`, `AudioChunk`, `HdrKind`, `Speaker`, `LAYOUT_7_1_4`, `SourcePos`, `ObjectSnapshot`, `MediaError` |
| `realgame-ffmpeg` | FFI bindings and clean LGPL-3.0-or-later FFmpeg `9.0.2` build (`crates/ffmpeg/third_party/build-ffmpeg.sh`: `libavformat`, `libavcodec`, `libavutil`, `libswscale`, `libswresample`) |
| `realgame-demux` | Wrapper over `AVFormatContext`, stream classification, subtitle decoder, and custom `AVIOContext` (`src/io.rs`) |
| `realgame-videodec` | Zero-copy VideoToolbox (`cvutil.rs`), Fraunhofer VVdeC (`vvdec.rs`), Metal reshaping for Dolby Vision Profile 5 (`dovi.rs`, `metal/dovi_metal.mm`) |
| `realgame-audiodec` | FFmpeg decoding (`ffdec.rs`), vendored `truehd` + `oamd 0.1.0` (`truehd_obj.rs`, `render.rs`), 3D DSP (`upmix_dsp.rs`), ONNX Runtime HTDemucs (`upmix_ai.rs`, `ort/rp_ort.cpp`) |
| `realgame-torrent` | C++ bridge `lt/rp_lt.cpp` to statically linked `libtorrent-rasterbar 2.1.2`, piece prioritization, and `fastresume` |
| `realgame-core` | Thread orchestrator (`engine.rs`), serial-tagged queues (`queues.rs`), subtitle store (`subs.rs`), C ABI exports |

### Seek-Serial Queues

Three queue types sit between the demux thread, decoder threads, and the host (`crates/core/src/queues.rs`): `PacketQueue` (capped at `MAX_QUEUE_BYTES = 256 MiB` total), `FrameQueue`, and `AudioQueue`. Decoded audio lookahead defaults to `AUDIO_AHEAD = 1.0 s`, and automatically expands to `AUDIO_AHEAD_AI = 8.0 s` when block-based HTDemucs neural upmixing is active to absorb segmented inference latency.

Every packet and decoded frame carries a monotonically increasing `serial: u64`. On `rp_seek(p, seconds, exact)`:

1. The global atomic `Shared.serial` increments and all queues are flushed synchronously — the host immediately stops seeing frames from the previous generation even if worker threads are still finishing an in-flight decode call.
2. The demux thread pushes `PktItem::Flush(Flush { floor, reconfigure })` into the packet queues. When `exact = 1`, decoders decode forward from the preceding keyframe up to `floor`, dropping intermediate video frames and trimming the first audio chunk to sample accuracy.
3. Switching audio tracks (`rp_select_track`), Atmos mode (`rp_set_atmos_mode`), DRC settings (`rp_set_drc`), or 3D upmix mode (`rp_set_upmix`) executes as an in-place refresh seek to the current position without tearing down the output graph.

### Clock Synchronization and Preroll

The master clock is `PlaybackClock` (`app/Sources/Player/VideoOutput.swift`), a `CMTimebase` wrapper anchored to the monotonic system clock `CMClockGetHostTimeClock()` and assigned to `displayLayer.controlTimebase`.

- In every CoreAudio render cycle, `AudioFeed` (`app/Sources/Audio/AudioOutput.swift`) records the first sample's media timestamp `pts` and output host timestamp `AudioTimeStamp.mHostTime` into `AudioTiming` (guarded by `OSAllocatedUnfairLock`).
- The controller anchors `CMTimebase` via `anchor(media:hostTicks:rate:)`, accounting for actual audio output latency (`AudioOutput.latency`), including Bluetooth codec delay and optional `extraLatency` compensation.
- After opening a file or seeking, the atomic gate `AudioFeed.gate` stays closed: audio outputs silence until `VideoFeeder` enqueues the first decoded frame into `AVSampleBufferDisplayLayer` (`onFirstFrame`), ensuring audio and video start simultaneously.

---

## Video Subsystem: VideoToolbox, VVdeC, VRR, and HDR/EDR

### Hardware Decoding and Automatic Fallback

In `crates/videodec/src/lib.rs`, hardware support is checked via `hw_decode_supported(fourcc)` (VideoToolbox) before opening an FFmpeg decoder context:

- Zero-copy hardware decoding (`CVPixelBufferRef` via `AV_HWDEVICE_TYPE_VIDEOTOOLBOX`) covers H.264 (`avc1`), HEVC 8/10-bit (`hvc1`), AV1 (`av01`), VP9 (`vp09`), ProRes (`apcn`), MPEG-2 (`mp2v`), MPEG-4 (`mp4v`), and H.263 (`h263`).
- AV1 requires explicit decoder selection: FFmpeg prioritizes `libdav1d` ahead of its built-in `av1` decoder, whereas hardware VideoToolbox only attaches to the native `av1` decoder. Accordingly, `av1` is requested when `hw_possible == true`, and `libdav1d` is selected for the software path.
- The `get_format` callback selects `AV_PIX_FMT_VIDEOTOOLBOX` when `hwdec` is enabled. If VideoToolbox rejects a stream or hits persistent decode errors mid-stream (for example, due to an unsupported profile or bit depth), the core automatically falls back to multi-threaded FFmpeg software decoding via a refresh seek and notifies the host with `RP_EVENT_VIDEO_DECODER`.

### VVC / H.266 on Fraunhofer VVdeC (ARM64 NEON)

Apple Silicon does not include a dedicated hardware VVC/H.266 decoder block. For 4:2:0 `AV_CODEC_ID_VVC` streams (`YUV420P`, `YUV420P10LE`), Epidaurus bypasses FFmpeg's software decoder in favor of Fraunhofer VVdeC (`crates/videodec/src/vvdec.rs`), utilizing ARM64 NEON SIMD, frame-level parallelism, and CTU wavefront parallel processing:

- **Bitstream normalization:** MP4 and MKV containers store a `vvcC` configuration record and length-prefixed NAL units; `VvcDecoder` converts them to Annex B automatically via an `AVBSFContext` bitstream filter, while raw `.266` elementary streams and MPEG-TS are fed directly.
- **Timestamps:** Ticks pass through VVdeC biased by `CTS_BIAS = 1 << 40`. When a container stores PTS in decode order (common after remuxing raw `.266`), a backwards-jump detector automatically enables reordering via a binary min-heap (`pts_heap`). For raw streams without PTS, frame rate is derived from HRD parameters.
- **CoreVideo plane copy and memory:** Plane transfers from VVdeC buffers into `CVPixelBuffer` (4:2:0 8/10-bit) are parallelized across 4 threads — at 8K resolution a single frame is roughly 150 MB. VVdeC pipeline depth is chosen automatically up to 4K and capped at 4 frames from 6K upward to reduce peak memory without losing throughput.
- **Fallback:** If `libvvdec` is not linked, the stream uses 4:2:2/4:4:4 chroma, or `RP_VVC_DECODER=ffmpeg` is set, decoding falls back to FFmpeg's built-in `vvc` decoder.

End-to-end pipeline benchmarks (demux + decode + `CVPixelBuffer` conversion via `vbench` and in-app telemetry) on Apple M4 Max (16 cores):

| Test Stream (10-bit, HDR10) | Primary Path | Software / Reference Path | Notes |
|---|---:|---:|---|
| 4K 10-bit HEVC HDR10 | `473.8 fps` (VideoToolbox) | — | Zero-copy `CVPixelBuffer` |
| 4K 10-bit AV1 | `418.1 fps` (VideoToolbox) | `216.7 fps` (`libdav1d` SW) | Explicit `av1` vs `libdav1d` selection |
| 4K VVC, 8 Mbps | `302 fps` (VVdeC NEON, first frame `68 ms`) | `62 fps` (FFmpeg `vvc`, first frame `334 ms`) | `4.87×` speedup |
| 4K60 VVC, 104 Mbps | `167 fps` (VVdeC NEON) | `58 fps` (FFmpeg `vvc`) | `2.88×` speedup |
| 8K VVC, 6 Mbps | `101 fps` (VVdeC NEON, `4.9 GB` RAM) | `16 fps` (FFmpeg `vvc`) | `6.31×` speedup |

Measured runtime timing on Apple M4 Max: `0.0 ms` A/V drift, `4 ms` CoreAudio latency, `1–4 ms` core seek (`55 ms` in-app seek), and `~7.3×` real-time HTDemucs 6-stem inference. During live playback in the application, 4K60 VVC loads roughly 4 of 16 cores and 8K24 loads 5 to 9 cores with zero dropped frames.

### Frame Presentation, ProMotion VRR, and HDR/Dolby Vision to EDR

`VideoFeeder` runs on a dedicated `rp.video.feed` queue (`qos: .userInteractive`) with a 4 ms timer and a lookahead window of `lookahead = 0.25 s` for frames at least 3000 pixels wide (0.4 s for lower resolutions). When falling behind the clock, a frame is dropped only if `rp_peek_video` confirms a newer decoded frame is already ready.

On variable-refresh-rate displays (ProMotion and external Adaptive-Sync monitors), `RefreshMatcher` computes the display's `[minHz, maxHz]` interval from `minimumRefreshInterval` / `maximumRefreshInterval`, selects the highest integer multiple `target = fps * k` within range (e.g., `24 fps → 120 Hz`, `23.976 fps → 119.88 Hz`, `25 fps → 100 Hz`), and locks it via `CADisplayLink` using `CAFrameRateRange(minimum: target, maximum: target, preferred: target)`. Every video frame is held for an exact, uniform number of refresh cycles.

HDR handling and output to macOS Extended Dynamic Range (EDR):

- **HDR10, HDR10+, HLG, and Dolby Vision Profiles 7 / 8.x:** Each `CVPixelBuffer` is tagged with full color attachments (primaries, transfer function, YCbCr matrix, chroma location) along with `MasteringDisplayColorVolume` and `ContentLightLevelInfo` (MaxCLL/MaxFALL) extracted from the container, VUI, or SEI. Profiles 7 and 8.x decode via their backward-compatible HDR10/HLG base layer; tone mapping and adaptation to display headroom are handled by the macOS compositor.
- **Dolby Vision Profile 5 (`IPTPQc2`) Metal GPU Compute Pipeline:** Lacks a BT.2020-compatible base layer. `crates/videodec/src/dovi.rs` parses per-frame `AVDOVIMetadata` RPU reshaping parameters (polynomial and MMR curves `RpDoviCurve`, 1056 bytes per component, packed into a 3312-byte `RpDoviParams` struct alongside offsets and `ycc_to_rgb_matrix` / `rgb_to_lms_matrix`), multiplies the crosstalk-removal matrix by the pure Hunt–Pointer–Estevez matrix (`HPE_LMS_TO_BT2020`, derived from BT.2020 D65 primaries), and dispatches a Metal compute shader (`rp_dovi_mtl_process` in `crates/videodec/metal/dovi_metal.mm`). The GPU pipeline converts 10-bit `IPTPQc2 → LMS → BT.2020 PQ` in real time into a native 10-bit `x420` `CVPixelBuffer`, while synthesizing Mastering Display and Content Light Level (CLL) metadata from 12-bit RPU luminance values (L6 via `pq12_to_nits`).

---

## Audio Subsystem: TrueHD Atmos, 3D Upmixing, and AutoEQ

### Dolby TrueHD Atmos (OAMD) Decoding

For Dolby TrueHD streams carrying Atmos metadata, `crates/audiodec/src/truehd_obj.rs` uses the vendored Rust crate `truehd` and the `oamd 0.1.0` parser. Rather than downmixing to 7.1, the decoder explicitly requests the fourth (object) presentation `OBJECT_PRESENTATION = [false, false, false, true]` (up to 16 independent audio elements: bed channels plus dynamic objects).

For each Access Unit (40 TrueHD samples), `ObjectAudioMetadataPayload` (OAMD) structures are extracted. In `ObjectRenderer` (`crates/audiodec/src/render.rs`), object coordinates in the normalized room cube (`x` from −1 left to +1 right, `y` from −1 back to +1 front, `z` from 0 ear level to 1 ceiling) and gains are linearly ramped with sample accuracy. Two rendering modes are implemented:

1. **Headphones (`RenderMode::Objects`, 480-sample chunks / ~10 ms):** Each active element remains an isolated mono stream routed into its own `AVAudioSourceNode` inside `AVAudioEnvironmentNode` (Apple HRTF HQ) with live 3D coordinates from `rp_get_sources`, bypassing any intermediate virtual-speaker grid. The chain applies measured Apple HRTF HQ diffuse-field compensation (`hrtfCompensation`: +1.2 dB peak at 1.25 kHz Q 1.4, +2.0 dB peak at 10 kHz Q 2.5, +1.0 dB high-shelf at 13 kHz) and an adjustable early-reflection room model.
2. **Multichannel speakers (`RenderMode::Speakers714`, 1024-sample chunks):** `pan(x, y, z)` performs power-preserving trigonometric panning (`cos`/`sin`) across horizontal speaker rows (L/C/R, LS/RS, LB/RB) and the height plane (LTF/RTF, LTR/RTR) into the 12-channel `LAYOUT_7_1_4` layout with discrete 7.1.4 passthrough on multichannel outputs.

:::note Proprietary Object Format Limitations
No open object decoders exist for E-AC-3 JOC (streaming Atmos) or DTS:X. Epidaurus plays their channel-based core (5.1/7.1) through the same HRTF renderer or direct multichannel output path.
:::

### Spatial Upmixing: Stereo → 3D (DSP and HTDemucs)

Any stereo stream can be upmixed into 3D objects (or 7.1.4) without restarting output when adjusting scene width: the immersion width parameter is stored in `LiveWidth(Arc<AtomicU32>)` and read atomically during processing.

| Mode | Processing Pipeline | Output | Latency & Resources |
|---|---|---|---|
| **3D DSP** (`upmix_dsp.rs`) | STFT Direct/Diffuse separation via inter-channel coherence (ICC) + smoothed azimuth tracking + `Lr4Split` crossover (Linkwitz–Riley 24 dB/oct, LFE below 100 Hz) + 6 orthogonal Interleaved Velvet Noise decorrelators (above 220 Hz) | 12 3D objects or 7.1.4 | ~40 ms, under 1% CPU, pure Rust with no external weights |
| **AI Cinema / AI Music** (`upmix_ai.rs`, `rp_ort.cpp`) | `libswresample` (44.1 kHz) → ONNX Runtime HTDemucs 6-stem (`htdemucs_6s_fp16weights.onnx`, ~130 MB, MIT: vocals, drums, bass, guitar, piano, other) → phase-coherent LR4 drum split & mono LFE extraction + residual `Mix − Σ Stems` for strict energy conservation + Velvet Noise | 14 3D objects (~92 Hz coordinate updates, 480-sample chunks) | `~7.3×` faster than real time on Apple Silicon NEON/AMX |

Implementation note in `upmix_ai.rs`: HTDemucs inference defaults to the CPU Execution Provider (NEON/AMX) rather than the CoreML EP. Profiling showed that CoreML EP splits the model's STFT operations and Transformer blocks into dozens of subgraphs with continuous tensor copies, running roughly 35× slower than the CPU EP. CoreML remains available only as a debug override via `RP_ORT_COREML=1`. If ONNX Runtime is not compiled in or the weights file is missing from `~/Library/Application Support/Epidaurus/Models/`, the decoder automatically falls back to `DspUpmixDecoder`.

### Parametric Headphone Correction (AutoEQ Harman)

`app/Sources/Audio/Profiles.swift` embeds 10-band frequency-response correction profiles for the Sony WH-1000XM6 derived from Super Review measurements (Harman over-ear target):

- `xm6-bt` (Bluetooth) — selected automatically when the device name and transport match (`OutputDevice.transport == .bluetooth`).
- `xm6-aux` (3.5 mm wired connection, powered on) — selected once for an analog output and remembered per device.

Because `AVAudioUnitEQ` specifies bandwidth in octaves following the RBJ digital-filter definition, AutoEQ `Q` values are converted using the frequency-warping correction `warp = sin(w0) / w0`:

```text
bandwidth_octaves = (2 * asinh(1 / (2 * Q)) / ln(2)) * (sin(w0) / w0)
```

Without the `sin(w0) / w0` factor, wide bands near Nyquist would deviate by up to 2 dB; with it, error against the reference AutoEQ target stays within 0.3 dB up to 16 kHz. Instead of a flat negative preamp (`preamp`: −4.6 dB for BT and −6.7 dB for wired), `loudnessMakeup` matches perceived loudness across 200 Hz – 5 kHz to the bypassed state (with an output limiter catching peaks above 0 dBFS), paired with a default `+4 dB` bass shelf at 105 Hz (midway between Super Review and Kuulokenurkka measurements).

| Profile (`Profiles.swift`) | Identifier | Device Selection | Signal Chain |
|---|---|---|---|
| Sony WH-1000XM6 · Bluetooth | `xm6-bt` | Automatic by device name and BT transport | 10-band AutoEQ + `defaultBass: +4 dB` + HRTF HQ + `hrtfCompensation` |
| Sony WH-1000XM6 · Cable (AUX) | `xm6-aux` | Remembered for the 3.5 mm output | 10-band AutoEQ (analog cable, power on) + `defaultBass: +4 dB` + HRTF HQ |
| Headphones (generic) | `headphones` | Built-in 3.5 mm, Bluetooth/USB stereo | HRTF HQ + `hrtfCompensation`, no model EQ |
| Mac Speakers | `builtin` | Built-in MacBook speakers | Apple built-in speaker spatial renderer |
| Speakers / Receiver | `speakers` | Multichannel outputs, HDMI / DisplayPort | Direct channels without HRTF; discrete 7.1.4 passthrough (TrueHD Atmos renders to 7.1.4) |

---

## Streaming BitTorrent over a Custom AVIOContext

Rather than running a local HTTP server, Epidaurus feeds BitTorrent payload data directly into the FFmpeg demuxer:

1. `realgame-torrent` (`crates/torrent/src/lib.rs` + `lt/rp_lt.cpp`) wraps statically linked `libtorrent-rasterbar 2.1.2` (MSE/PE, TCP + uTP, DHT, PEX, LSD, UPnP/NAT-PMP, WebTorrent/WebRTC, BEP 19 web seeds). Piece maps and peer state persist in `~/Library/Caches/Epidaurus/resume` (`fastresume`).
2. Individual torrent files are opened via an internal URI of the form `torrent://<id>/<file_index>/<name>`.
3. `crates/demux/src/io.rs` creates a custom `AVIOContext` with `BUF_SIZE = 1 MiB`, backed by the `MediaSource` trait through `read_cb` and `seek_cb`.

Piece-scheduling strategy for streaming playback and rapid seeking:

- The selected file downloads sequentially. Immediately ahead of the current read offset, a sliding window of `WINDOW_BYTES = 32 MiB` is maintained with tight `set_piece_deadline` (`rplt_deadline`) timers so `libtorrent` requests pieces from the fastest peers and re-requests stalled blocks.
- On open, critical priority is also assigned to the final `TAIL_BYTES = 4 MiB`, where containers store seek indices (`moov` in MP4, `idx1` in AVI, `Cues` in MKV).
- On `rp_seek()`, the core sets the atomic `Shared.skip` flag. Any blocking wait on a missing piece inside `read_cb` checks `stop || skip` and exits immediately with `AVERROR_EXIT`, clearing stale deadlines (`rplt_clear_deadlines`) and refocusing (`rplt_focus`) onto the new byte offset.
- While a torrent session is active, the host asserts a macOS `ProcessInfo` activity to prevent **App Nap** from throttling background libtorrent piece transfers and peer I/O.

---

## Limitations, Diagnostics, and Building

### Known Limitations

- **Raw VVC (`.266`):** Elementary streams without a container index do not support seeking in FFmpeg (seeking works normally inside MKV and MP4). Scalable and multiview VVC profiles have not been tested.
- **ASS/SSA subtitles:** Styling is reduced to italics, bold, and basic numpad alignment; full `libass` positioning, embedded fonts, and animations are not rendered.
- **Torrents:** Magnet links require peers supporting metadata exchange (web seeds do not serve metadata — use a `.torrent` file in that case); external audio tracks inside a torrent (`.mka`/`.ac3`) are not auto-attached yet; without port forwarding behind NAT/VPN, transfers rely solely on outbound connections.

### Building, Clean LGPL FFmpeg, and Diagnostic Tools

For portable distribution, Epidaurus builds a clean **LGPL-3.0-or-later FFmpeg `9.0.2`** via `crates/ffmpeg/third_party/build-ffmpeg.sh` configured with `--disable-gpl --disable-nonfree --enable-version3 --enable-shared`, enabling ARM64 NEON, VideoToolbox, AudioToolbox, `dav1d` (BSD-2), `opus` (BSD-3), and OpenSSL TLS 1.3 (Apache-2.0). The packaged `Epidaurus-0.2.0.dmg` is **`26.9 MB`** (`28,236,673 B`), unpacking to a `73 MB` `.app` bundle containing `96` LGPL/permissive dylibs (`0` GPL dylibs, `0` leaked `/opt/homebrew` paths) passing `codesign --verify --deep --strict`.

For local development, dependencies can be installed via Homebrew (`vvdec` and `onnxruntime` are optional — omitting them disables only VVdeC and neural upmixing while 3D DSP remains active). Full Xcode (not just Command Line Tools) is required to compile SwiftUI macros. Keyboard shortcuts bind to physical ANSI keycodes so playback controls behave identically on both Russian and English layouts.

```bash
# Clean LGPL-3.0-or-later FFmpeg 9.0.2 build (NEON, VT, AT, dav1d, opus, OpenSSL TLS 1.3)
crates/ffmpeg/third_party/build-ffmpeg.sh

brew install vvdec onnxruntime cmake ninja boost openssl@4

# Standard build and run (app/build/Epidaurus.app)
app/build.sh --run

# Relocatable bundle: repackages LGPL FFmpeg 9.0.2, OpenSSL, VVdeC, and ORT dylibs into Contents/Frameworks
app/build.sh --bundle
```

Headless benchmarks, harnesses, and runtime debug flags for profiling and automated regression tests (`103 / 103` unit/integration tests passing in `cargo test --release`):

```bash
cargo test --release
cargo run --release -p realgame-core --example vbench -- <file>
cargo run --release -p realgame-core --example harness -- <file_or_magnet> 3 100,2000
cargo run --release -p realgame-audiodec --example atmos_render -- <file> 1500 60 out.wav
RP_DEBUG=1 RP_MUTE=1 RP_TEST="5:seek=1500;10:quit" app/build/Epidaurus.app/Contents/MacOS/Epidaurus <file>
```

`RP_DEBUG=1` prints clock state, output latency, A/V drift, and queue fill levels every second; `RP_TORRENT_DEBUG=1` traces piece waits, stream seeks, and port forwarding.
