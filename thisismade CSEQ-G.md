# thisismade CSEQ-G – Version 1.2.0

**Kanalzug (Channel Strip) im Stil der G-Series-Konsole** als **VST3**- und **CLAP**-Plugin, geschrieben in **Rust** mit
[nih-plug](https://github.com/robbert-vdh/nih-plug) und egui. Aussehen im thisismade-Design (wie VCA-1 und Orange VCA-1).

- Repository: https://github.com/zc7ryr6ms4-eng/thisismade-CSEQ-G
- Lizenz: **GPLv3** (die VST3-Anbindung von nih-plug steht unter GPLv3, deshalb gilt sie für das ganze Plugin)
- Der Name **thisismade CSEQ-G** gilt für dieses Plugin durchgehend
- Vorschaubild: `data/thisismade-CSEQ-G.png` (echtes Bildschirmfoto der Testfassung, Preset „VOCAL · Pop Lead Upfront")

## Neu in 1.2.0

- **05 EQ GRAPH** unten: Frequenzgang von Filtern und EQ als Kurve (20 Hz – 20 kHz, ±18 dB) mit Punkten für
  HPF, LF, LMF, HMF, HF und LPF. Reine Anzeige, kein Analyzer. Gezeigt wird der tatsächliche Verlauf bei der
  laufenden Abtastrate und dem gewählten Oversampling
- Fenster dafür höher: 1120 × 860 (vorher 1120 × 680)
- Farbige Knöpfe wie am Vorbild: HF pink, HMF grün, LMF blau, LF dunkelgrau, Gate/Expander grün, Width blau,
  Drive rot; Filter, Input, Kompressor und Output bleiben weiß
- Klang unverändert

## Neu in 1.1.0

- Neuer Name **thisismade CSEQ-G** (vorher thisismade CSEQ-4G) – in Oberfläche, Plugin-Namen, Dateien, Paketen und Repository
- Neue Plugin-Kennungen (VST3 `thisismadeCSEQ-G`, CLAP `de.thisismade.cseq-g`, Paket `thisismade-cseq-g`):
  DAW-Projekte mit der Version 1.0.0 finden das Plugin nicht automatisch wieder; dort einmal neu einsetzen.
  Das neue Debian-Paket ersetzt das alte `thisismade-cseq-4g` automatisch
- Klang und Bedienung unverändert

## Lieferumfang

| System | Datei | Installation |
|---|---|---|
| Ubuntu / Pop!_OS (GNOME und COSMIC) | `thisismade-cseq-g_1.2.0_amd64.deb` | `sudo apt install ./thisismade-cseq-g_1.2.0_amd64.deb` → `/usr/lib/vst3`, `/usr/lib/clap` |
| Linux ohne Paket | `thisismade-CSEQ-G-1.2.0-linux-vst3-clap.zip` | nach `~/.vst3/` bzw. `~/.clap/` entpacken |
| macOS (nur Apple Silicon, M1 und neuer) | `thisismade-CSEQ-G-1.2.0-macOS.pkg` | doppelt anklicken → `/Library/Audio/Plug-Ins/VST3` und `/CLAP` |
| macOS ohne Installer | `thisismade-CSEQ-G-1.2.0-macOS-vst3-clap.zip` | nach `~/Library/Audio/Plug-Ins/VST3` bzw. `/CLAP` kopieren |
| Beide Systeme | `thisismade-CSEQ-G-1.2.0-VST3-Linux-macOS.zip` | Ordner `Linux/` und `macOS/`, je VST3 und CLAP |

Eine VST3 ist ein Ordner mit einem Programmteil für genau ein System und einen Prozessor; deshalb gibt es je eine Fassung
für Linux (x86-64) und macOS (Apple Silicon). Intel-Macs werden nicht unterstützt.

GNOME und COSMIC brauchen keine getrennten Fassungen: Das Plugin läuft im Fenster der DAW (X11/XWayland), nicht als
eigenes Desktop-Programm.

## Bedienung

| Feld | Elemente |
|---|---|
| **01 INPUT / FILTERS** | INPUT ±20 dB · HPF 16–350 Hz, 18 dB/Okt. (Linksanschlag = aus) · LPF 22–3 kHz, 12 dB/Okt. (Rechtsanschlag = aus) · Ø Phase · FLT › S/C (Filter nur im Sidechain) |
| **02 EQUALISER** | HF 1,5–16 kHz ±15 dB, Kuhschwanz oder BELL · HMF 0,6–7 kHz, Q 0,5–2,5, ×3 · LMF 0,2–2,5 kHz, Q 0,5–2,5, ÷3 · LF 30–450 Hz, Kuhschwanz oder BELL · EQ IN · EQ › S/C |
| **03 DYNAMICS** | Kompressor: RATIO 1:1–∞:1, THRESH +10…−20 dB, RELEASE 0,1–4 s, MIX, FAST ATK, PEAK · Gate/Expander: RANGE 0–40 dB, THRESH −30…+10 dB, RELEASE 0,1–4 s, HOLD 0–4 s, FAST ATK, EXP (1:2) · LED-Anzeigen COMP (orange) und GATE (grün) · DYN IN · DYN PRE EQ · EXT S/C |
| **04 OUTPUT** | Pegelanzeigen IN/OUT (Balken = RMS, Linie = Spitze, Clip-LED – Klick löscht) · OUTPUT ±20 dB · WIDTH 0–200 % · DRIVE · AUTO GAIN · BYPASS |
| **05 EQ GRAPH** | Kurve aus Filtern und EQ im Audioweg, Punkte in der Farbe ihres Bandes (nur Anzeige) |
| **Untere Leiste** | undo / redo · A / B · Presets (‹ › und Liste) · Oversampling 1x / 2x / 4x |

Ziehen nach oben/unten ändert einen Regler, Shift = fein, Mausrad, Doppelklick = Grundstellung.

## Presets (123)

INIT · VOCAL (18) · DRUMS (24) · BASS (12) · GUITAR (14) · KEYS (12) · BUS (12) · MASTER (8) · INSTR (10) · FX (10) · UTIL (2).
Erzeugt aus `tools/gen_presets.py`. Eigene Einstellungen, keine Kopien fremder Presets.

## Klang – was nachgebildet ist

Eigene digitale Umsetzung nach öffentlich dokumentierten Eigenschaften des G-Series-Kanalzugs, **keine Schaltungsemulation
und kein Abgleich mit Hardware oder dem SSL-Plugin**:

- Hochpass 3. Ordnung Butterworth (18 dB/Okt.), Tiefpass 2. Ordnung (12 dB/Okt.)
- Glocken-Bänder mit „proportionaler" Güte: bei 6 dB gilt der eingestellte Q-Wert, bei mehr Verstärkung schmaler, bei weniger breiter
- Kuhschwanz mit Güte 0,9 (kleine Gegenwelle), BELL-Güte 0,8
- Dynamik: Feed-forward, gemeinsamer RMS-Detektor (5 ms) für Kompressor und Gate, Stereo-Kopplung über den lauteren Kanal,
  weiches Knie 6 dB, Attack programmabhängig 3–30 ms bzw. 0,1 ms (FAST), Gate mit 3 dB Hysterese, Expander 1:2
- Pegelbezug 0 dBu = −18 dBFS
- DRIVE: weiche, leicht unsymmetrische Sättigung (gerade Obertöne), kleine Pegel bleiben unverändert
- Oversampling 2x / 4x mit linearphasigen Halbband-Filtern; nebenbei verschwindet die Höhenverbiegung („Cramping") der EQ-Bänder bei 44,1/48 kHz
- Eigene Festlegungen: Kuhschwanz- und BELL-Güten, Q-Kurve, Detektorzeit, Knie, Hysterese, AUTO GAIN (gleicht die Absenkung bei −10 dBFS zur Hälfte aus)

## Technik

| Ordner / Datei | Inhalt |
|---|---|
| `dsp/` | Klangteil ohne Abhängigkeiten (Filter, EQ, Dynamik, Oversampling) und `dsp/tests/signal.rs` |
| `plugin/src/lib.rs` | Plugin, Parameter-Abgleich, Anzeigen |
| `plugin/src/params.rs` | Parameter |
| `plugin/src/editor.rs` | Oberfläche (1120 × 860), EQ-Grafik, Presets, Undo/Redo, A/B |
| `plugin/src/presets.rs` | Werkspresets (erzeugt) |
| `packaging/build-deb.sh`, `packaging/build-macos.sh` | Debian-Paket, macOS-Installer |
| `plugin/src/main.rs` | Standalone-Testfassung (für Fenstertest und Bildschirmfoto) |
| `tools/gen_presets.py` | erzeugt die Presets |
| `.github/workflows/build.yml` | Bauen, Prüfen, Pakete, Testbilder, Zweig `builds`, Release |

Selbst bauen (Linux):

```bash
sudo apt install libasound2-dev libgl-dev libjack-dev libx11-xcb-dev libxcb1-dev libxcb-dri2-0-dev \
  libxcb-icccm4-dev libxcursor-dev libxkbcommon-dev libxcb-shape0-dev libxcb-xfixes0-dev
cargo test -p cseq_dsp --release
cargo xtask bundle thisismade_cseq_g --release   # → target/bundled/
```

## Tests

GitHub Actions bei jedem Push:
- Linux (Ubuntu 24.04): **36 Signalprüfungen** bestanden, **pluginval Stufe 5** (ohne Fenstertest) fehlerfrei,
  Debian-Paket gebaut, installiert (keine fehlende Bibliothek) und rückstandsfrei entfernt
- Fenster: Testfassung (Standalone) unter Xorg geöffnet, Bildschirmfotos, Preset weitergeschaltet und Presetliste geöffnet –
  funktioniert. Dafür wurde nur in der Testfassung die sRGB-Anforderung abgeschaltet, weil Software-OpenGL sie nicht kennt
- macOS (macos-15, Apple Silicon): gebaut, ad-hoc signiert, `.pkg` und `.zip` erzeugt; Architektur arm64 geprüft

36 Signalprüfungen (`dsp/tests/signal.rs`), u. a.: neutral und Bypass bitgenau, NaN/Inf, HPF −3 dB bei fc und 18 dB/Okt.,
LPF 12 dB/Okt., Bandverstärkung in der Mitte (±0,01 dB) bei 44,1–192 kHz, ×3 / ÷3, Kuhschwanz, proportionale Güte,
Kompressor-Kennlinie und Messung am Sinus, Release-Zeiten, FAST ATK, Mix, Stereo-Kopplung, externer Sidechain,
Gate-Range, Hysterese, Hold, Expander 1:2, Routing, Width, Phase, Drive, Mono, Oversampling-Latenz und Frequenzgang.

## Bekannte Grenzen

- Klang nicht mit Hardware oder dem SSL-4K-G-Plugin verglichen (keine Messdaten vorhanden); mit Messaufnahmen lässt sich nachstimmen
- In keiner DAW von Hand getestet; macOS-Fassung nur gebaut, nicht gestartet
- Das Fenster braucht OpenGL 3.2 mit sRGB (normale Grafiktreiber von Intel, AMD, NVIDIA und Apple haben das);
  auf Rechnern ohne Grafiktreiber (nur Software-OpenGL) öffnet sich das Fenster nicht
- macOS-Installer nur ad-hoc signiert, nicht notarisiert: beim ersten Öffnen Rechtsklick → Öffnen bzw. in den Systemeinstellungen freigeben
- Keine Windows-Fassung (nicht bestellt)
- „SSL" und „4000 G" sind Marken der Solid State Logic; das Plugin ist davon unabhängig und nennt sie nicht in der Oberfläche
