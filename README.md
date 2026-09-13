# Meeting Name Callout Notifier

A production-grade Rust desktop application that listens to your meetings, alerts you when your name is called, and can respond on your behalf using a cloned voice — all with a zero-latency, GPU-accelerated dark-mode GUI.

---

## Features

### 🔔 Name Alert Mode
- Continuously records your microphone in short windows
- Transcribes speech with **OpenAI Whisper** (state-of-the-art accuracy)
- Detects your name using word-boundary analysis (handles nicknames and punctuation)
- Sends an **SMS via Twilio** the instant your name is mentioned

### 🤖 AI Co-pilot Mode
- Listens to the entire meeting and builds a rolling conversation context
- Detects when you're addressed by name and auto-generates a suggested reply using an **LLM** (Groq by default — free tier available)
- Displays the suggestion in an editable panel: **read it yourself** or **let AI speak it**
- Speaks via **ElevenLabs** (voice cloning) or **OpenAI TTS**, routed through a **virtual microphone** so Zoom/Teams/Meet participants hear your cloned voice
- Human-in-the-loop: you approve, edit, regenerate, or dismiss every response
- Fully configurable: swap any LLM or TTS provider by entering API keys in the GUI — no recompile needed

---

## Tech Stack

- **Rust** (edition 2021)
- **eframe / egui** — GPU-accelerated native GUI
- **tokio** — async runtime; **crossbeam-channel** for UI ↔ controller messaging
- **cpal** — cross-platform microphone recording and virtual-mic playback
- **reqwest** — HTTP client for all provider APIs (JSON + multipart)
- **dotenvy** — `.env` configuration loading
- **async-trait** — trait-based dependency injection for swappable services
- **thiserror** / **log** + **env_logger** — error handling and logging
- External services: **OpenAI Whisper** (transcription), **Twilio** (SMS), **Groq / OpenAI** (LLM), **ElevenLabs / OpenAI TTS** (speech)

---

## Getting Started

### Prerequisites

| Tool | Purpose |
|------|---------|
| Rust 1.76+ | `rustup install stable` |
| OpenAI API key | Whisper transcription (required for both modes) |
| Twilio account | SMS alerts — Name Alert mode only |
| Groq API key | LLM responses — Co-pilot mode (free at console.groq.com) |
| ElevenLabs API key + Voice ID | Voice cloning — Co-pilot TTS |
| BlackHole / VB-Cable | Virtual microphone driver |

#### Virtual Microphone Setup

**macOS — BlackHole (free)**
```bash
brew install blackhole-2ch
# or download from https://existential.audio/blackhole/
```
1. System Settings → Sound → Input → select **BlackHole 2ch**
2. In Zoom: Settings → Audio → Microphone → **BlackHole 2ch**
3. Set `VIRTUAL_MIC_DEVICE=BlackHole 2ch` in `.env` (or pick from the GUI dropdown)

**Windows — VB-Cable (free)**
Download from https://vb-audio.com/Cable/ and install. Select **CABLE Input** as your microphone in Zoom/Teams.

**Linux — PulseAudio null sink**
```bash
pactl load-module module-null-sink sink_name=virtual_mic
pactl load-module module-virtual-source source_name=virtual_mic_src master=virtual_mic.monitor
```

### Installation

```bash
git clone <repo-url>
cd meeting-name-callout-notifier

# Copy and fill in your credentials
cp .env.example .env
$EDITOR .env

# Build (release)
cargo build --release

# Run
./target/release/meeting-name-callout-notifier
```

> Credentials are optional in `.env` — every field can be entered via the GUI at runtime without restarting the app.

---

## Architecture

```
src/
├── main.rs                 Entry point — runtime, channels, GUI launch
├── app/
│   ├── controller.rs       Async orchestration loop (Name Alert + Co-pilot)
│   └── state.rs            AppState, AppCommand, AppStatus, runtime configs
├── audio/
│   ├── recorder.rs         cpal microphone recording (stoppable via AtomicBool)
│   └── types.rs            AudioBuffer, AudioConfig
├── audio_output/
│   └── player.rs           VirtualMicPlayer — cpal output to named device
├── config/
│   └── settings.rs         dotenvy + env-var loading with typed defaults
├── context/
│   ├── manager.rs          Rolling conversation window (max turns, eviction)
│   └── types.rs            Role, ConversationTurn, ChatMessage (wire format)
├── detection/
│   └── name_detector.rs    Word-boundary name matching with unit tests
├── error/
│   └── mod.rs              thiserror error hierarchy for all subsystems
├── llm/
│   ├── openai_compat.rs    Single client for Groq + OpenAI + Custom endpoints
│   ├── provider.rs         LlmProvider enum with builder
│   └── service.rs          async-trait LlmService interface
├── notification/
│   ├── service.rs          NotificationService trait
│   └── twilio.rs           Twilio SMS via HTTP Basic Auth
├── transcription/
│   ├── service.rs          TranscriptionService trait
│   └── whisper.rs          OpenAI Whisper multipart upload
├── tts/
│   ├── elevenlabs.rs       ElevenLabs voice cloning (raw PCM output)
│   ├── openai_tts.rs       OpenAI TTS (raw PCM output)
│   ├── provider.rs         TtsProvider enum with builder
│   └── service.rs          async-trait TtsService + PcmAudio
└── ui/
    ├── app_window.rs       egui tabbed UI
    └── theme.rs            Custom GitHub-dark palette
```

**Key design patterns:**
- **Trait-based dependency injection** — every external service is behind an `async-trait` interface; swap implementations without changing callers
- **Command/Status channels** — `crossbeam_channel` unbounded channels decouple the egui UI from the Tokio async controller
- **Stop flag** — `Arc<AtomicBool>` shared between UI and `AudioRecorder` for mid-recording cancellation within 500 ms
- **No unsafe code** — `VirtualMicPlayer` derives `Clone` for safe `spawn_blocking` ownership transfer

---

## Configuration

All settings are read from environment variables (loaded from `.env`) and can also be entered or overridden through the GUI.

### Whisper (both modes)
| Variable | Default | Description |
|----------|---------|-------------|
| `OPENAI_API_KEY` | *(required)* | OpenAI API key for Whisper transcription |
| `WHISPER_MODEL` | `whisper-1` | Whisper model ID |
| `WHISPER_LANGUAGE` | `en` | BCP-47 language code |

### Name Alert mode
| Variable | Default | Description |
|----------|---------|-------------|
| `TWILIO_ACCOUNT_SID` | — | Twilio account SID |
| `TWILIO_AUTH_TOKEN` | — | Twilio auth token |
| `TWILIO_FROM_NUMBER` | — | Twilio sender number (E.164 format) |

### AI Co-pilot — LLM
| Variable | Default | Description |
|----------|---------|-------------|
| `LLM_PROVIDER` | `groq` | `groq` \| `openai` \| `custom` |
| `GROQ_API_KEY` | — | Groq API key (free at console.groq.com) |
| `GROQ_MODEL` | `llama-3.3-70b-versatile` | Groq model ID |
| `OPENAI_LLM_MODEL` | `gpt-4o-mini` | OpenAI model ID |
| `LLM_CUSTOM_BASE_URL` | — | Base URL for any OpenAI-compatible API |
| `LLM_CUSTOM_MODEL` | `default` | Model for custom endpoint |

### AI Co-pilot — TTS
| Variable | Default | Description |
|----------|---------|-------------|
| `TTS_PROVIDER` | `elevenlabs` | `elevenlabs` \| `openai` |
| `ELEVENLABS_API_KEY` | — | ElevenLabs API key |
| `ELEVENLABS_VOICE_ID` | — | Your cloned voice ID from ElevenLabs |
| `ELEVENLABS_MODEL_ID` | `eleven_multilingual_v2` | ElevenLabs model |
| `OPENAI_TTS_MODEL` | `tts-1` | OpenAI TTS model |
| `OPENAI_TTS_VOICE` | `nova` | OpenAI TTS voice name |

### Output and behaviour
| Variable | Default | Description |
|----------|---------|-------------|
| `VIRTUAL_MIC_DEVICE` | *(system default)* | Exact name of the virtual audio device |
| `CONTEXT_MAX_TURNS` | `20` | Max conversation turns kept in memory |
| `COPILOT_AUTO_RESPOND` | `true` | Auto-generate reply when your name is detected |
| `COPILOT_SYSTEM_PROMPT` | *(auto)* | Custom LLM system prompt (leave blank for default) |

### Audio
| Variable | Default | Description |
|----------|---------|-------------|
| `AUDIO_RECORD_SECONDS` | `5` | Recording window length in seconds |
| `AUDIO_SAMPLE_RATE` | `16000` | Sample rate in Hz (Whisper expects 16 kHz) |
| `AUDIO_CHANNELS` | `1` | Number of channels (1 = mono) |

### Misc
| Variable | Default | Description |
|----------|---------|-------------|
| `LOG_LEVEL` | `info` | `trace` \| `debug` \| `info` \| `warn` \| `error` |

---

## Usage

### Name Alert Mode
1. Launch the app — the **🔔 Name Alert** tab is shown by default
2. Enter the name to watch for (your name, a colleague's name, etc.)
3. Fill in your OpenAI API key and Twilio credentials (or pre-populate via `.env`)
4. Click **▶ Start Monitoring**
5. You'll receive an SMS whenever the watch name is spoken in the meeting

### AI Co-pilot Mode
1. Switch to the **🤖 AI Co-pilot** tab
2. Enter your name/persona and watch name (usually the same)
3. Configure LLM provider (Groq is free and fast) and TTS provider
4. Select your virtual mic device from the dropdown
5. Click **▶ Start Co-pilot**

The app listens continuously. When your name is detected:
- A suggested response appears in the **Response Panel**
- **Read it yourself** — the text is editable; copy it or read it aloud
- Click **🔊 Speak via virtual mic** — AI speaks it in your voice through Zoom/Teams
- Click **↻ Regenerate** to get a different response
- Click **✕ Dismiss** to skip it

You can also:
- Click **🧠 Generate Response Now** at any time to force a response
- Click **🗑 Clear Context** to reset the conversation memory

---

## Building for Distribution

```bash
cargo build --release
# Binary at: target/release/meeting-name-callout-notifier
```

The release profile enables LTO, single codegen unit, and binary stripping for a compact, optimised binary.
