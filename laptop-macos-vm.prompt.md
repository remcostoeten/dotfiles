# Prompt: install the simbox macOS VM on this laptop

Paste everything below the line into a fresh agent session on the new laptop, after `setup/setup.sh` and `laptop-agent.sh` have run.

---

Install and fully set up the simbox macOS VM on this Linux machine, so I can test my own Intel macOS builds (the `x64` DMGs of Dora and Skriuw). Do the whole thing, including the macOS installation inside the VM, without asking me to click through it.

This was done once on my desktop. Repeat the same setup:

1. **Check first.** Run `lscpu`, `free -h`, `df -h /`, `ls -l /dev/kvm` and `id -nG`. The machine needs KVM (user in the `kvm` group), 90 GB free disk and 8 GB of RAM that the VM can use. If disk space is short, list what could be freed with sizes and ask me before deleting anything. If memory is short, tell me which apps use the most and ask me to close them. Never close an app yourself.
2. **Install simbox without root**, pinned to the commit tested before:
   ```bash
   uv tool install "git+https://github.com/anshpay/simbox@82f279f22af8cc475847bb66d4a5a7d399aa905f"
   simbox engine install --backend reims --prerelease
   simbox engine check-libs
   simbox doctor
   ```
   Install `uv` first if it is missing. If the nightly reims engine misbehaves, switch to the build simbox says it was tested with. Fix every failing `simbox doctor` check before going on, and ask before anything that needs sudo.
3. **Create the VM.** Pick the profile from the CPU: `macos26-x64` on Intel or AMD x86_64.
   ```bash
   simbox vm create macos26 --profile macos26-x64 --resolution macbook-pro-14
   ```
   Make sure nothing listens on ports 2222, 2223, 8081, 19000 or 19001 first.
4. **Install macOS by driving the VM yourself.** Start it with `simbox vm start macos26`. See the screen with `simbox vm screendump macos26 --out <png>` and send input through the VM's QMP socket at `~/.local/share/reims-ctl/vms/macos26/qmp.sock` (`input-send-event` for clicks and keys, `send-key` for shortcuts). Do not use `agent-desktop` or my real mouse and keyboard for this, so I can keep working. Check every step with a fresh screendump before the next.
   - Pick English, open Disk Utility, choose **View > Show All Devices** and erase the largest disk (about 107 GB, "QEMU NVMe Ctrl Media", not the 134 MB bootloader) as APFS, named `macOS`.
   - Quit Disk Utility, choose **Reinstall macOS**, target the `macOS` volume and wait. The VM restarts several times. Poll with screendumps at intervals of a few minutes, not seconds.
   - Go through Setup Assistant: skip the Apple ID, create a local account. Ask me for the username and password with a secret prompt, never in chat.
   - Turn on Remote Login in the guest if the setup assistant allows it, so later steps can use SSH on the forwarded port.
5. **Finish.** Run `simbox vm eject macos26` to remove the installer, then `simbox vm stop macos26`. Start it once more and confirm it boots straight to the login screen.

Rules:
- Apple does not license macOS on non-Apple hardware. This VM is only for my own local testing, never for App Store builds or work projects.
- Do not delete files, empty the trash or close apps without asking.
- When it is done, tell me in a few lines: the VM name, how to start and stop it, the shortcut to release keyboard capture (Ctrl+Alt+Super), and anything that did not work.
