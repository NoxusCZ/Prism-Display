# ◈ Prism Display

**A Rust-powered display-extension utility exclusively for Windows and macOS.**  
Turn your MacBook into a true, low-latency extended monitor for your Windows PC—drag windows seamlessly across the boundary as if both displays were plugged into the same GPU.

![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS-blue?style=flat-square)
![Language](https://img.shields.io/badge/built%20with-Rust-orange?style=flat-square)
[![License: PolyForm Noncommercial 1.0.0](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-lightgrey?style=flat-square)](https://polyformproject.org/licenses/noncommercial/1.0.0)
![Status](https://img.shields.io/badge/status-in%20development-yellow?style=flat-square)



[Setup and build instructions](SETUP.md) · [Platform requirements](SETUP.md#platform-requirements) · [Verification](SETUP.md#verification)

## Overview

**Prism Display** is built specifically for dual-OS setups running **Windows** and **macOS**. Instead of trapping your secondary machine inside a sluggish VNC/RDP window or basic screen mirroring, Prism Display gives you **true extended desktop continuity**—powered end-to-end by Rust for predictable frame pacing, memory safety, and minimal overhead.

> **Two systems only.** By focusing strictly on Windows and macOS, Prism Display targets native OS display, GPU, and input pipelines directly without lowest-common-denominator compromises.

---

## Features

* **True Extended Desktop** — Position your MacBook to the left, right, above, or below your primary Windows display and drag windows freely across the edge.
* **Unified Cursor & Input Routing** — Move your mouse seamlessly between machines with automatic keyboard focus, scrolling, and pointer handoff.
* **Hardware-Accelerated Pipeline** — Low-latency capture and decoding leveraging native GPU APIs (DXGI / Windows Graphics Capture + NVENC/AMF/QuickSync on Windows; Metal + VideoToolbox on macOS).
* **Custom Rust Transport (`tokio` + QUIC / UDP)** — Separates real-time video frames from high-priority input telemetry to prevent head-of-line blocking and stutter.
* **Flexible Local Connectivity** — Designed for local LAN Wi-Fi, Ethernet, or direct USB-C / Thunderbolt link-local connections.
* **Memory-Safe & Fault-Isolated** — Typed Rust modules isolate networking, decoding, and OS event injection so transient disconnects recover cleanly.

---

## Architecture at a Glance

```text
┌───────────────────────────┐            QUIC / UDP            ┌───────────────────────────┐
│      Windows (Host)       │  ◄──── Input & Telemetry ─────   │      macOS (Client)       │
│                           │                                  │                           │
│  Virtual Display / DXGI   │  ───── Hardware Video ──────►    │   VideoToolbox Decode     │
│  GPU Encode (NVENC/AMF)   │      (LAN / Thunderbolt)         │   Metal Surface Render    │
└───────────────────────────┘                                  └───────────────────────────┘
```
