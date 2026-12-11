# Strata-Sphere

Strata-Sphere is a private Android controller and Rust desktop companion for [Strata 0.2.29](https://github.com/Niko1221/Strata/tree/v0.2.29). It runs beside the existing application. Inference, models, credentials and agent execution stay on the computer. The engine and harness are unchanged.

**Private alpha · desktop 0.1.1 and Android 0.1.0**. The integration targets the internal [host routes](https://github.com/Niko1221/Strata/blob/v0.2.29/app/host/server/index.mjs). The Rust tests use a simulated Strata host. The Windows executables have been tested through JNI on Windows ARM64. Linux x64 and Strata 0.2.29 have been tested together over LAN and Tailscale. The Android UI and real model loads still need verification.

## Windows x64 setup

Open `Strata-Sphere-Setup-x64.exe` on the intended computer. The per-user installer keeps an existing Strata installation or installs the bundled upstream Strata 0.2.29. It adds **Strata-Sphere** to the Windows Start menu. Keep the console open for remote control. Type `pair` to see the private links for the available interfaces. The launcher has no remote login or Remote Desktop dependency.

## Connect the phone

1. Start Strata on the computer that runs the models. Install `Strata-Sphere.apk` on an Android 8 or newer ARM64 or x86-64 device. It has its own app identity, `io.stratasphere.mobile`.
2. Download the companion for that computer. Open the Windows executable directly. On Linux, mark the file executable with `chmod +x Strata-Sphere-linux-x64` and run `./Strata-Sphere-linux-x64`. Use the arm64 file on ARM hardware.
3. Select the computer's Tailscale IPv4 address for access away from home, or its private LAN address for a phone on the same network. Enter the Strata host port. The packaged desktop normally listens on 47831. With no port specified, the companion checks 47831 and then 8791 for a development host. Use the port of the local Strata desktop host, which may differ from the inference server port.
4. Type `pair` in the console when prompted. Transfer the full private connection code to the phone using a trusted channel. In **Hosts**, enter a computer name, paste the code and tap **Verify & save**. Keep the companion running. Repeat for each additional host. Give each route a distinct name if saving both LAN and Tailscale.
5. Check **Live**, then open **Models**. Choose an installed quant and **Load / switch** or **Load alongside**. Wait for the matching instance and select **Use in chat**. In **Chats**, start a conversation or follow a live turn. Chat settings include workspace, mode, effort and token budget. Strata decides which options the model supports.

If the computer verifies but Strata is offline, check its local port and refresh. If the connection never verifies, check the selected network, host address and firewall for the private TCP port 38472. Do not forward the port to the internet. Closing the companion stops remote access. Stop a running task explicitly in Strata or from the phone.

## What the alpha supports

| Area | Included |
| --- | --- |
| Hosts | Multiple saved links, explicit route selection, no public directory or network scan |
| Models | Installed quants, running instances, host default, load jobs, cancel, unload, saved API models and supported scalar model settings |
| Chats | Start, follow, steer, queue, stop, answer questions, approve or deny host requests, change mode, choose a workspace, read recent messages |
| Live | Throughput graph, prompt and output speed, first token time, link round trip, GPU, RAM, context, queue and token totals |
| Tools | Manage built-in groups, add HTTP or HTTPS MCP servers reachable by the computer, enable or disable existing servers |
| Tasks | List saved schedules, start a run and stop it |

The phone polls the selected live view while visible. The companion holds the upstream chat stream while the phone is away. The desktop chat store is read-only to Sphere in this build. Newly streamed text is held in memory for up to 32 recent sessions. It is not written back to Strata's saved transcripts. Closing the companion drops that cache. The UI shows recent context, not a complete transcript export. After a lost reply, check the chat or model list before repeating an action.

The first build does not include every desktop panel. Model downloads, custom launcher arguments, OS pickers, full chat synchronization and automatic network failover are outside this alpha. Some Strata controls only apply after reloading a model. An unavailable metric appears as a dash.

## Private pairing

The code is a reusable access secret. Anyone with that code and network access can act through this companion with the capabilities of the local Strata host, including its existing agent modes. Use trusted devices. Do not share the code in videos, issues or logs.

The companion binds only to the selected private IPv4 addresses. Separate multiple addresses with commas to share one session cache across LAN and Tailscale. The Strata HTTP connection stays on 127.0.0.1. The link uses a new challenge for each connection and authenticated AES-256-GCM frames. Android encrypts saved links using Android Keystore. The desktop's per-user key lives in `%LOCALAPPDATA%\.strata-sphere\peer.key` on Windows or `~/.strata-sphere/peer.key` on Linux. Removing a link on the phone only forgets that copy. To revoke all links, shut down all companion processes for the user, move the key out of that location, restart and pair again. The protocol has not had an independent security review.

## Command line

Replace the example address with a private address assigned to this computer. Run the pair command in a separate private terminal.

```powershell
.\Strata-Sphere-windows-x64.exe probe
.\Strata-Sphere-windows-x64.exe serve 192.168.1.20:38472,100.75.10.20:38472 47831
.\Strata-Sphere-windows-x64.exe pair 192.168.1.20:38472
```

## Build and verify

The desktop and mobile core use Rust and the standard library. The JSON and encryption code were adapted from RLLM. Android uses platform widgets and Keystore with a Java activity and JNI boundary. There is no WebView, bundled inference engine or third-party runtime package.

- Run `cargo test --offline` and `cargo build --release --offline` with the current stable Rust toolchain.
- On a Windows ARM64 build host with Visual Studio, PowerShell 7.4+, Rust Windows MSVC and Linux musl targets for both architectures, run `./scripts/build-desktop.ps1`.
- To package Windows x64, run `./scripts/build-windows-setup.ps1 -StrataInstaller <path>` with the official [Strata 0.2.29 Windows x64 installer](https://github.com/Niko1221/Strata/releases/tag/v0.2.29). The build checks its pinned SHA-256 and verifies all three embedded files after extraction.
- For Android, install the two Android Rust targets, JDK 17, Android API 35, Build Tools and NDK r28c. Run `./scripts/build-android.ps1` with the paths for your machine. It signs using a separate local key in `%LOCALAPPDATA%\Strata-Sphere-Signing`. Preserve the original key and its password for upgrades. The local password file uses Windows current-user DPAPI.
- Run `./scripts/test-jni.ps1` on Windows ARM64 with an x64 JDK to exercise both desktop builds over loopback through the native interface. It uses temporary test identities and intentionally leaves the upstream Strata port unavailable.
- The build scripts output artifacts in `dist`. Verify the files against `SHA256SUMS.txt` before installing.
