use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, Stdio};
use todo_ipc::{IpcEndpoint, SyncClient as Client};
use todo_protocol::{DaemonInfo, Query, QueryResult, RequestEnvelope, ResponsePayload};

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceBackend {
    SystemdUser,
    OpenRc,
    Runit,
    S6,
    GenericUnix,
    Launchd,
    WindowsUser,
}

impl ServiceBackend {
    pub fn label(self) -> &'static str {
        match self {
            Self::SystemdUser => "systemd --user",
            Self::OpenRc => "OpenRC (user template + XDG autostart)",
            Self::Runit => "runit (user template + XDG autostart)",
            Self::S6 => "s6 (user template + XDG autostart)",
            Self::GenericUnix => "generic Unix (XDG autostart + auto-start)",
            Self::Launchd => "macOS launchd (LaunchAgents)",
            Self::WindowsUser => "Windows user startup (HKCU Run)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ServicePaths {
    pub daemon_installed: bool,
    pub daemon_location: String,
    pub tray_installed: bool,
    pub tray_location: String,
}

#[derive(Debug, Clone)]
pub struct PlatformCapabilities {
    pub os: &'static str,
    pub backend: ServiceBackend,
    pub session_kind: String,
    pub dbus_session: Option<bool>,
    pub todod_bin: PathBuf,
    pub tray_bin: PathBuf,
    pub service: ServicePaths,
}

/// Detect the active host OS and init/service manager at runtime (zero distro hardcoding).
pub fn detect_backend() -> ServiceBackend {
    #[cfg(target_os = "macos")]
    {
        ServiceBackend::Launchd
    }

    #[cfg(target_os = "windows")]
    {
        ServiceBackend::WindowsUser
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        if has_systemd_user() {
            return ServiceBackend::SystemdUser;
        }
        if Path::new("/run/openrc").exists()
            || command_exists("openrc-run")
            || command_exists("rc-service")
        {
            return ServiceBackend::OpenRc;
        }
        if Path::new("/etc/runit").exists() || command_exists("sv") {
            return ServiceBackend::Runit;
        }
        if command_exists("s6-svc") || command_exists("s6-rc") {
            return ServiceBackend::S6;
        }
        ServiceBackend::GenericUnix
    }
}

pub fn inspect_capabilities() -> PlatformCapabilities {
    let backend = detect_backend();
    let todod_bin = resolve_binary("todod");
    let tray_bin = resolve_binary("todo-tray");
    let service = inspect_service_paths(backend);

    let session_kind = detect_session_kind();
    let dbus_session = detect_dbus_session();

    PlatformCapabilities {
        os: env::consts::OS,
        backend,
        session_kind,
        dbus_session,
        todod_bin,
        tray_bin,
        service,
    }
}

pub fn query_running_daemon(sock: &IpcEndpoint) -> Option<DaemonInfo> {
    let mut c = Client::connect(sock).ok()?;
    let resp = c.send(RequestEnvelope::query(0, Query::DaemonInfo)).ok()?;
    if !resp.ok {
        return None;
    }
    match resp.result {
        Some(ResponsePayload::Query(QueryResult::DaemonInfo(info))) => Some(info),
        _ => None,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DaemonServiceOptions {
    pub http: Option<String>,
    pub static_dir: Option<PathBuf>,
}

impl DaemonServiceOptions {
    pub fn daemon_args(&self) -> Vec<String> {
        let mut args = Vec::new();
        if let Some(ref addr) = self.http {
            args.push("--http".to_string());
            args.push(addr.clone());
        }
        if let Some(ref dir) = self.static_dir {
            args.push("--static-dir".to_string());
            args.push(dir.display().to_string());
        }
        args
    }
}

pub fn install(
    with_tray: bool,
    dry_run: bool,
    opts: &DaemonServiceOptions,
) -> Result<(), String> {
    let backend = detect_backend();
    let todod_bin = resolve_binary("todod");
    let tray_bin = resolve_binary("todo-tray");

    println!("Detected platform: {} ({})", env::consts::OS, backend.label());

    match backend {
        ServiceBackend::SystemdUser => {
            install_systemd_user(&todod_bin, &tray_bin, with_tray, dry_run, opts)
        }
        ServiceBackend::OpenRc | ServiceBackend::Runit | ServiceBackend::S6 => {
            install_non_systemd_linux(backend, &todod_bin, &tray_bin, with_tray, dry_run, opts)
        }
        ServiceBackend::GenericUnix => {
            install_generic_unix(&todod_bin, &tray_bin, with_tray, dry_run, opts)
        }
        ServiceBackend::Launchd => install_launchd(&todod_bin, &tray_bin, with_tray, dry_run, opts),
        ServiceBackend::WindowsUser => {
            install_windows(&todod_bin, &tray_bin, with_tray, dry_run, opts)
        }
    }
}

pub fn uninstall(with_tray: bool) -> Result<(), String> {
    let backend = detect_backend();
    println!("Detected platform: {} ({})", env::consts::OS, backend.label());

    match backend {
        ServiceBackend::SystemdUser => uninstall_systemd_user(with_tray),
        ServiceBackend::OpenRc
        | ServiceBackend::Runit
        | ServiceBackend::S6
        | ServiceBackend::GenericUnix => uninstall_non_systemd_linux(backend, with_tray),
        ServiceBackend::Launchd => uninstall_launchd(with_tray),
        ServiceBackend::WindowsUser => uninstall_windows(with_tray),
    }
}

pub fn start(
    sock: &IpcEndpoint,
    with_tray: bool,
    opts: &DaemonServiceOptions,
) -> Result<(), String> {
    let backend = detect_backend();
    let paths = inspect_service_paths(backend);

    match backend {
        ServiceBackend::SystemdUser if paths.daemon_installed && opts.http.is_none() => {
            run_cmd("systemctl", &["--user", "start", "todod.socket", "todod.service"])?;
            println!("started todod via systemd --user");
            if with_tray && paths.tray_installed {
                run_cmd("systemctl", &["--user", "start", "todo-tray.service"])?;
                println!("started todo-tray via systemd --user");
            }
            Ok(())
        }
        ServiceBackend::Launchd if paths.daemon_installed && opts.http.is_none() => {
            let domain = launchd_gui_domain();
            let _ = run_cmd(
                "launchctl",
                &["kickstart", "-k", &format!("{domain}/com.todo-v2.todod")],
            );
            println!("started todod via launchd");
            if with_tray && paths.tray_installed {
                let _ = run_cmd(
                    "launchctl",
                    &["kickstart", "-k", &format!("{domain}/com.todo-v2.tray")],
                );
                println!("started todo-tray via launchd");
            }
            Ok(())
        }
        _ => {
            if opts.http.is_some() || opts.static_dir.is_some() {
                if query_running_daemon(sock).is_none() {
                    let mut args = vec!["--socket".to_string(), sock.as_str().to_string()];
                    args.extend(opts.daemon_args());
                    spawn_detached_with_args(&resolve_binary("todod"), &args)?;
                    for _ in 0..40 {
                        std::thread::sleep(std::time::Duration::from_millis(25));
                        if query_running_daemon(sock).is_some() {
                            break;
                        }
                    }
                }
            } else {
                let _ = Client::connect_or_spawn(sock, true)?;
            }
            println!("todod is running on {sock}");
            if with_tray {
                spawn_detached(&resolve_binary("todo-tray"))?;
                println!("started todo-tray");
            }
            Ok(())
        }
    }
}

pub fn stop(sock: &IpcEndpoint, with_tray: bool) -> Result<(), String> {
    let backend = detect_backend();
    let paths = inspect_service_paths(backend);

    match backend {
        ServiceBackend::SystemdUser if paths.daemon_installed => {
            if with_tray && paths.tray_installed {
                let _ = run_cmd("systemctl", &["--user", "stop", "todo-tray.service"]);
                println!("stopped todo-tray via systemd --user");
            }
            let _ = run_cmd("systemctl", &["--user", "stop", "todod.service", "todod.socket"]);
            println!("stopped todod via systemd --user");
            Ok(())
        }
        ServiceBackend::Launchd if paths.daemon_installed => {
            let domain = launchd_gui_domain();
            if with_tray && paths.tray_installed {
                let _ = run_cmd("launchctl", &["bootout", &format!("{domain}/com.todo-v2.tray")]);
                println!("stopped todo-tray via launchd");
            }
            let _ = run_cmd("launchctl", &["bootout", &format!("{domain}/com.todo-v2.todod")]);
            println!("stopped todod via launchd");
            Ok(())
        }
        _ => {
            let Some(info) = query_running_daemon(sock) else {
                println!("todod is not running on {sock}");
                return Ok(());
            };
            terminate_pid(info.pid)?;
            println!("stopped todod (pid {})", info.pid);
            Ok(())
        }
    }
}

pub fn status(sock: &IpcEndpoint) -> Result<(), String> {
    let caps = inspect_capabilities();
    let running = query_running_daemon(sock);

    println!("platform: {} ({})", caps.os, caps.backend.label());
    match running {
        Some(info) => {
            println!(
                "runtime:  running (pid {}, uptime {}s, protocol v{})",
                info.pid, info.uptime_secs, info.protocol_version
            );
            if let Some(http_url) = info.http_url {
                println!("http:     {http_url}");
            }
        }
        None => println!("runtime:  stopped"),
    }
    println!(
        "daemon:   {} ({})",
        if caps.service.daemon_installed {
            "installed"
        } else {
            "not installed"
        },
        caps.service.daemon_location
    );
    println!(
        "tray:     {} ({})",
        if caps.service.tray_installed {
            "installed"
        } else {
            "not installed"
        },
        caps.service.tray_location
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Backend implementations
// ---------------------------------------------------------------------------

fn install_systemd_user(
    todod_bin: &Path,
    tray_bin: &Path,
    with_tray: bool,
    dry_run: bool,
    opts: &DaemonServiceOptions,
) -> Result<(), String> {
    let unit_dir = systemd_user_dir()?;
    let socket_path = unit_dir.join("todod.socket");
    let daemon_path = unit_dir.join("todod.service");
    let tray_path = unit_dir.join("todo-tray.service");

    let socket_unit = render_systemd_socket();
    let daemon_unit = render_systemd_daemon_service(todod_bin, opts);
    let tray_unit = render_systemd_tray_service(tray_bin);

    if dry_run {
        print_dry_run(&socket_path, &socket_unit);
        print_dry_run(&daemon_path, &daemon_unit);
        if with_tray {
            print_dry_run(&tray_path, &tray_unit);
        }
        return Ok(());
    }

    write_file(&socket_path, &socket_unit)?;
    write_file(&daemon_path, &daemon_unit)?;
    if with_tray {
        write_file(&tray_path, &tray_unit)?;
    }

    run_cmd("systemctl", &["--user", "daemon-reload"])?;
    run_cmd("systemctl", &["--user", "enable", "--now", "todod.socket", "todod.service"])?;
    let _ = run_cmd("systemctl", &["--user", "restart", "todod.service"]);
    println!("installed & enabled {}", socket_path.display());
    println!("installed & enabled {}", daemon_path.display());

    if with_tray {
        run_cmd("systemctl", &["--user", "enable", "--now", "todo-tray.service"])?;
        let _ = run_cmd("systemctl", &["--user", "restart", "todo-tray.service"]);
        println!("installed & enabled {}", tray_path.display());
    }

    Ok(())
}

fn uninstall_systemd_user(with_tray: bool) -> Result<(), String> {
    let unit_dir = systemd_user_dir()?;
    let socket_path = unit_dir.join("todod.socket");
    let daemon_path = unit_dir.join("todod.service");
    let tray_path = unit_dir.join("todo-tray.service");

    if with_tray || tray_path.exists() {
        let _ = run_cmd("systemctl", &["--user", "disable", "--now", "todo-tray.service"]);
        remove_if_exists(&tray_path)?;
    }
    let _ = run_cmd(
        "systemctl",
        &["--user", "disable", "--now", "todod.service", "todod.socket"],
    );
    remove_if_exists(&daemon_path)?;
    remove_if_exists(&socket_path)?;
    let _ = run_cmd("systemctl", &["--user", "daemon-reload"]);
    println!("removed systemd --user units from {}", unit_dir.display());
    Ok(())
}

fn install_non_systemd_linux(
    backend: ServiceBackend,
    todod_bin: &Path,
    tray_bin: &Path,
    with_tray: bool,
    dry_run: bool,
    opts: &DaemonServiceOptions,
) -> Result<(), String> {
    let (template_path, content, hint) = match backend {
        ServiceBackend::OpenRc => (
            user_service_templates_dir()?.join("openrc-todod"),
            render_openrc_service(todod_bin, opts),
            "Enable in your OpenRC user supervision setup or copy to /etc/init.d/todod.",
        ),
        ServiceBackend::Runit => (
            user_service_templates_dir()?.join("runit/todod/run"),
            render_runit_run(todod_bin, opts),
            "Symlink the directory into your user runsvdir (e.g. ~/.service/todod).",
        ),
        ServiceBackend::S6 => (
            user_service_templates_dir()?.join("s6/todod/run"),
            render_s6_run(todod_bin, opts),
            "Add the directory to your s6-svscan user scan directory.",
        ),
        _ => unreachable!(),
    };

    let tray_desktop = xdg_autostart_dir()?.join("todo-tray.desktop");
    let tray_content = render_xdg_tray_desktop(tray_bin);

    if dry_run {
        print_dry_run(&template_path, &content);
        if with_tray {
            print_dry_run(&tray_desktop, &tray_content);
        }
        println!("hint: {hint}");
        return Ok(());
    }

    write_file(&template_path, &content)?;
    make_executable(&template_path);
    println!("wrote {} service template: {}", backend.label(), template_path.display());
    println!("hint: {hint}");

    if with_tray {
        write_file(&tray_desktop, &tray_content)?;
        println!("installed XDG autostart entry: {}", tray_desktop.display());
    }

    Ok(())
}

fn install_generic_unix(
    todod_bin: &Path,
    tray_bin: &Path,
    with_tray: bool,
    dry_run: bool,
    opts: &DaemonServiceOptions,
) -> Result<(), String> {
    let script_path = user_service_templates_dir()?.join("todod.sh");
    let args_suffix = format_quoted_args(&opts.daemon_args());
    let content = format!(
        "#!/bin/sh\nexec \"{}\"{} \"$@\"\n",
        todod_bin.display(),
        args_suffix
    );
    let tray_desktop = xdg_autostart_dir()?.join("todo-tray.desktop");
    let tray_content = render_xdg_tray_desktop(tray_bin);

    if dry_run {
        print_dry_run(&script_path, &content);
        if with_tray {
            print_dry_run(&tray_desktop, &tray_content);
        }
        return Ok(());
    }

    write_file(&script_path, &content)?;
    make_executable(&script_path);
    println!("wrote headless launcher script: {}", script_path.display());
    println!("note: `todo` also auto-starts `todod` detached on first command.");

    if with_tray {
        write_file(&tray_desktop, &tray_content)?;
        println!("installed XDG autostart entry: {}", tray_desktop.display());
    }

    Ok(())
}

fn uninstall_non_systemd_linux(backend: ServiceBackend, with_tray: bool) -> Result<(), String> {
    let dir = user_service_templates_dir()?;
    let daemon_file = match backend {
        ServiceBackend::OpenRc => dir.join("openrc-todod"),
        ServiceBackend::Runit => dir.join("runit/todod/run"),
        ServiceBackend::S6 => dir.join("s6/todod/run"),
        _ => dir.join("todod.sh"),
    };
    remove_if_exists(&daemon_file)?;
    if with_tray {
        let tray_desktop = xdg_autostart_dir()?.join("todo-tray.desktop");
        remove_if_exists(&tray_desktop)?;
    }
    println!("removed user service templates");
    Ok(())
}

fn install_launchd(
    todod_bin: &Path,
    tray_bin: &Path,
    with_tray: bool,
    dry_run: bool,
    opts: &DaemonServiceOptions,
) -> Result<(), String> {
    let agents_dir = macos_launch_agents_dir()?;
    let daemon_plist = agents_dir.join("com.todo-v2.todod.plist");
    let tray_plist = agents_dir.join("com.todo-v2.tray.plist");

    let daemon_xml = render_launchd_daemon_plist(todod_bin, opts);
    let tray_xml = render_launchd_tray_plist(tray_bin);

    if dry_run {
        print_dry_run(&daemon_plist, &daemon_xml);
        if with_tray {
            print_dry_run(&tray_plist, &tray_xml);
        }
        return Ok(());
    }

    write_file(&daemon_plist, &daemon_xml)?;
    let domain = launchd_gui_domain();
    let _ = run_cmd("launchctl", &["bootout", &domain, &daemon_plist.to_string_lossy()]);
    run_cmd("launchctl", &["bootstrap", &domain, &daemon_plist.to_string_lossy()])?;
    println!("installed & loaded {}", daemon_plist.display());

    if with_tray {
        write_file(&tray_plist, &tray_xml)?;
        let _ = run_cmd("launchctl", &["bootout", &domain, &tray_plist.to_string_lossy()]);
        run_cmd("launchctl", &["bootstrap", &domain, &tray_plist.to_string_lossy()])?;
        println!("installed & loaded {}", tray_plist.display());
    }

    Ok(())
}

fn uninstall_launchd(with_tray: bool) -> Result<(), String> {
    let agents_dir = macos_launch_agents_dir()?;
    let daemon_plist = agents_dir.join("com.todo-v2.todod.plist");
    let tray_plist = agents_dir.join("com.todo-v2.tray.plist");
    let domain = launchd_gui_domain();

    if with_tray || tray_plist.exists() {
        let _ = run_cmd("launchctl", &["bootout", &domain, &tray_plist.to_string_lossy()]);
        remove_if_exists(&tray_plist)?;
    }
    let _ = run_cmd("launchctl", &["bootout", &domain, &daemon_plist.to_string_lossy()]);
    remove_if_exists(&daemon_plist)?;
    println!("removed LaunchAgents from {}", agents_dir.display());
    Ok(())
}

fn install_windows(
    todod_bin: &Path,
    tray_bin: &Path,
    with_tray: bool,
    dry_run: bool,
    opts: &DaemonServiceOptions,
) -> Result<(), String> {
    let reg_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let daemon_val = render_windows_run_value(todod_bin, opts);
    let tray_val = format!("\"{}\"", tray_bin.display());

    if dry_run {
        println!("--- {reg_key}\\todo-v2-daemon ---\n{daemon_val}\n");
        if with_tray {
            println!("--- {reg_key}\\todo-v2-tray ---\n{tray_val}\n");
        }
        return Ok(());
    }

    run_cmd(
        "reg",
        &["add", reg_key, "/v", "todo-v2-daemon", "/t", "REG_SZ", "/d", &daemon_val, "/f"],
    )?;
    println!("registered current-user autostart for todod ({reg_key})");

    if with_tray {
        run_cmd(
            "reg",
            &["add", reg_key, "/v", "todo-v2-tray", "/t", "REG_SZ", "/d", &tray_val, "/f"],
        )?;
        println!("registered current-user autostart for todo-tray ({reg_key})");
    }

    Ok(())
}

fn uninstall_windows(with_tray: bool) -> Result<(), String> {
    let reg_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let _ = run_cmd("reg", &["delete", reg_key, "/v", "todo-v2-daemon", "/f"]);
    if with_tray {
        let _ = run_cmd("reg", &["delete", reg_key, "/v", "todo-v2-tray", "/f"]);
    }
    println!("removed current-user startup entries from {reg_key}");
    Ok(())
}

// ---------------------------------------------------------------------------
// Service file renderers (pure, deterministic, cross-platform testable)
// ---------------------------------------------------------------------------

fn format_quoted_args(args: &[String]) -> String {
    if args.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for arg in args {
        out.push(' ');
        out.push('"');
        out.push_str(&arg.replace('\\', "\\\\").replace('"', "\\\""));
        out.push('"');
    }
    out
}

pub fn render_windows_run_value(todod_bin: &Path, opts: &DaemonServiceOptions) -> String {
    format!(
        "\"{}\"{}",
        todod_bin.display(),
        format_quoted_args(&opts.daemon_args())
    )
}

pub fn render_systemd_socket() -> String {
    "[Unit]\n\
Description=todo-v2 daemon IPC socket\n\
\n\
[Socket]\n\
ListenStream=%t/todo-v2/todod.sock\n\
SocketMode=0600\n\
DirectoryMode=0700\n\
\n\
[Install]\n\
WantedBy=sockets.target\n"
        .to_string()
}

pub fn render_systemd_daemon_service(todod_bin: &Path, opts: &DaemonServiceOptions) -> String {
    let args = format_quoted_args(&opts.daemon_args());
    format!(
        "[Unit]\n\
Description=todo-v2 headless background daemon\n\
Requires=todod.socket\n\
After=todod.socket\n\
\n\
[Service]\n\
Type=simple\n\
ExecStart=\"{}\"{args}\n\
Restart=on-failure\n\
RestartSec=2\n\
\n\
[Install]\n\
WantedBy=default.target\n",
        todod_bin.display()
    )
}

pub fn render_systemd_tray_service(tray_bin: &Path) -> String {
    format!(
        "[Unit]\n\
Description=todo-v2 system tray indicator\n\
PartOf=graphical-session.target\n\
After=graphical-session.target todod.service\n\
Requires=todod.service\n\
\n\
[Service]\n\
Type=simple\n\
ExecStart=\"{}\"\n\
Restart=on-failure\n\
RestartSec=3\n\
\n\
[Install]\n\
WantedBy=graphical-session.target\n",
        tray_bin.display()
    )
}

pub fn render_xdg_tray_desktop(tray_bin: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
Type=Application\n\
Name=todo-v2 Tray\n\
Comment=System tray indicator for todo-v2\n\
Exec=\"{}\"\n\
Terminal=false\n\
X-GNOME-Autostart-enabled=true\n",
        tray_bin.display()
    )
}

pub fn render_openrc_service(todod_bin: &Path, opts: &DaemonServiceOptions) -> String {
    let args = opts.daemon_args();
    let args_line = if args.is_empty() {
        String::new()
    } else {
        format!(
            "command_args=\"{}\"\n",
            args.join(" ").replace('\\', "\\\\").replace('"', "\\\"")
        )
    };
    format!(
        "#!/sbin/openrc-run\n\
name=\"todod\"\n\
description=\"todo-v2 headless background daemon\"\n\
command=\"{}\"\n\
{args_line}command_background=true\n\
pidfile=\"${{XDG_RUNTIME_DIR:-/tmp}}/todo-v2-todod.pid\"\n",
        todod_bin.display()
    )
}

pub fn render_runit_run(todod_bin: &Path, opts: &DaemonServiceOptions) -> String {
    let args = format_quoted_args(&opts.daemon_args());
    format!(
        "#!/bin/sh\n\
exec \"{}\"{args} 2>&1\n",
        todod_bin.display()
    )
}

pub fn render_s6_run(todod_bin: &Path, opts: &DaemonServiceOptions) -> String {
    let args = format_quoted_args(&opts.daemon_args());
    format!(
        "#!/bin/sh\n\
exec \"{}\"{args} 2>&1\n",
        todod_bin.display()
    )
}

pub fn render_launchd_daemon_plist(todod_bin: &Path, opts: &DaemonServiceOptions) -> String {
    let mut arg_entries = format!(
        "        <string>{}</string>\n",
        xml_escape(&todod_bin.display().to_string())
    );
    for arg in opts.daemon_args() {
        arg_entries.push_str(&format!("        <string>{}</string>\n", xml_escape(&arg)));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
    <key>Label</key>\n\
    <string>com.todo-v2.todod</string>\n\
    <key>ProgramArguments</key>\n\
    <array>\n\
{arg_entries}    </array>\n\
    <key>RunAtLoad</key>\n\
    <true/>\n\
    <key>KeepAlive</key>\n\
    <true/>\n\
</dict>\n\
</plist>\n"
    )
}

pub fn render_launchd_tray_plist(tray_bin: &Path) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
    <key>Label</key>\n\
    <string>com.todo-v2.tray</string>\n\
    <key>ProgramArguments</key>\n\
    <array>\n\
        <string>{}</string>\n\
    </array>\n\
    <key>LimitLoadToSessionType</key>\n\
    <string>Aqua</string>\n\
    <key>RunAtLoad</key>\n\
    <true/>\n\
    <key>KeepAlive</key>\n\
    <true/>\n\
</dict>\n\
</plist>\n",
        xml_escape(&tray_bin.display().to_string())
    )
}

// ---------------------------------------------------------------------------
// Path & environment helpers
// ---------------------------------------------------------------------------

fn inspect_service_paths(backend: ServiceBackend) -> ServicePaths {
    match backend {
        ServiceBackend::SystemdUser => {
            let dir = systemd_user_dir().unwrap_or_else(|_| PathBuf::from("~/.config/systemd/user"));
            let d = dir.join("todod.service");
            let t = dir.join("todo-tray.service");
            ServicePaths {
                daemon_installed: d.exists(),
                daemon_location: d.display().to_string(),
                tray_installed: t.exists(),
                tray_location: t.display().to_string(),
            }
        }
        ServiceBackend::OpenRc
        | ServiceBackend::Runit
        | ServiceBackend::S6
        | ServiceBackend::GenericUnix => {
            let dir = user_service_templates_dir()
                .unwrap_or_else(|_| PathBuf::from("~/.config/todo-v2/services"));
            let d = match backend {
                ServiceBackend::OpenRc => dir.join("openrc-todod"),
                ServiceBackend::Runit => dir.join("runit/todod/run"),
                ServiceBackend::S6 => dir.join("s6/todod/run"),
                _ => dir.join("todod.sh"),
            };
            let t = xdg_autostart_dir()
                .unwrap_or_else(|_| PathBuf::from("~/.config/autostart"))
                .join("todo-tray.desktop");
            ServicePaths {
                daemon_installed: d.exists(),
                daemon_location: d.display().to_string(),
                tray_installed: t.exists(),
                tray_location: t.display().to_string(),
            }
        }
        ServiceBackend::Launchd => {
            let dir = macos_launch_agents_dir()
                .unwrap_or_else(|_| PathBuf::from("~/Library/LaunchAgents"));
            let d = dir.join("com.todo-v2.todod.plist");
            let t = dir.join("com.todo-v2.tray.plist");
            ServicePaths {
                daemon_installed: d.exists(),
                daemon_location: d.display().to_string(),
                tray_installed: t.exists(),
                tray_location: t.display().to_string(),
            }
        }
        ServiceBackend::WindowsUser => {
            let reg_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
            let d_ok = windows_reg_value_exists(reg_key, "todo-v2-daemon");
            let t_ok = windows_reg_value_exists(reg_key, "todo-v2-tray");
            ServicePaths {
                daemon_installed: d_ok,
                daemon_location: format!("{reg_key}\\todo-v2-daemon"),
                tray_installed: t_ok,
                tray_location: format!("{reg_key}\\todo-v2-tray"),
            }
        }
    }
}

fn config_home() -> Result<PathBuf, String> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return Ok(PathBuf::from(xdg));
    }
    let home = env::var("HOME").map_err(|_| "HOME environment variable is not set".to_string())?;
    Ok(PathBuf::from(home).join(".config"))
}

fn systemd_user_dir() -> Result<PathBuf, String> {
    Ok(config_home()?.join("systemd").join("user"))
}

fn xdg_autostart_dir() -> Result<PathBuf, String> {
    Ok(config_home()?.join("autostart"))
}

fn user_service_templates_dir() -> Result<PathBuf, String> {
    Ok(config_home()?.join("todo-v2").join("services"))
}

fn macos_launch_agents_dir() -> Result<PathBuf, String> {
    let home = env::var("HOME").map_err(|_| "HOME environment variable is not set".to_string())?;
    Ok(PathBuf::from(home).join("Library").join("LaunchAgents"))
}

fn launchd_gui_domain() -> String {
    let uid = ProcessCommand::new("id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "501".into());
    format!("gui/{uid}")
}

fn resolve_binary(base_name: &str) -> PathBuf {
    let file_name = if cfg!(windows) {
        format!("{base_name}.exe")
    } else {
        base_name.to_string()
    };

    if let Ok(exe) = env::current_exe()
        && let Some(sibling) = exe.parent().map(|d| d.join(&file_name))
        && sibling.exists()
    {
        return sibling;
    }

    if let Some(path_os) = env::var_os("PATH") {
        for dir in env::split_paths(&path_os) {
            let candidate = dir.join(&file_name);
            if candidate.exists() {
                return candidate;
            }
        }
    }

    PathBuf::from(file_name)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn has_systemd_user() -> bool {
    if !Path::new("/run/systemd/system").exists() || !command_exists("systemctl") {
        return false;
    }
    ProcessCommand::new("systemctl")
        .args(["--user", "show-environment"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn command_exists(name: &str) -> bool {
    let Some(path_os) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_os).any(|dir| dir.join(name).exists())
}

fn detect_session_kind() -> String {
    #[cfg(target_os = "macos")]
    {
        "macOS Aqua".to_string()
    }
    #[cfg(target_os = "windows")]
    {
        "Windows desktop".to_string()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let wayland = env::var("WAYLAND_DISPLAY")
            .ok()
            .filter(|v| !v.is_empty())
            .is_some();
        let x11 = env::var("DISPLAY")
            .ok()
            .filter(|v| !v.is_empty())
            .is_some();
        let de = env::var("XDG_CURRENT_DESKTOP").ok().filter(|v| !v.is_empty());
        match (wayland, x11, de) {
            (true, _, Some(d)) => format!("Wayland ({d})"),
            (true, _, None) => "Wayland".into(),
            (false, true, Some(d)) => format!("X11 ({d})"),
            (false, true, None) => "X11".into(),
            (false, false, _) => "headless / terminal".into(),
        }
    }
}

fn detect_dbus_session() -> Option<bool> {
    #[cfg(target_os = "linux")]
    {
        let present = env::var("DBUS_SESSION_BUS_ADDRESS")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .is_some()
            || env::var("XDG_RUNTIME_DIR")
                .ok()
                .map(|r| PathBuf::from(r).join("bus").exists())
                .unwrap_or(false);
        Some(present)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

fn windows_reg_value_exists(reg_key: &str, value_name: &str) -> bool {
    #[cfg(windows)]
    {
        ProcessCommand::new("reg")
            .args(["query", reg_key, "/v", value_name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        let _ = (reg_key, value_name);
        false
    }
}

fn write_file(path: &Path, content: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create '{}': {e}", parent.display()))?;
    }
    fs::write(path, content).map_err(|e| format!("failed to write '{}': {e}", path.display()))
}

fn remove_if_exists(path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_file(path).map_err(|e| format!("failed to remove '{}': {e}", path.display()))?;
    }
    Ok(())
}

fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

fn run_cmd(program: &str, args: &[&str]) -> Result<(), String> {
    let status = ProcessCommand::new(program)
        .args(args)
        .status()
        .map_err(|e| format!("failed to execute '{program}': {e}"))?;
    if !status.success() {
        return Err(format!("'{program} {}' exited with {status}", args.join(" ")));
    }
    Ok(())
}

fn spawn_detached(binary: &Path) -> Result<(), String> {
    spawn_detached_with_args(binary, &[])
}

fn spawn_detached_with_args(binary: &Path, args: &[String]) -> Result<(), String> {
    let mut cmd = ProcessCommand::new(binary);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }

    cmd.spawn()
        .map_err(|e| format!("failed to start '{}': {e}", binary.display()))?;
    Ok(())
}

fn terminate_pid(pid: u32) -> Result<(), String> {
    #[cfg(unix)]
    {
        // Call POSIX kill(2) directly so custom PATH wrappers or non-standard `kill` binaries
        // never break `todo daemon stop`. SIGTERM is 15 across Linux, macOS, and BSDs.
        const SIGTERM: i32 = 15;
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        let ret = unsafe { kill(pid as i32, SIGTERM) };
        if ret == 0 {
            Ok(())
        } else {
            Err(format!(
                "failed to send SIGTERM to pid {pid}: {}",
                std::io::Error::last_os_error()
            ))
        }
    }
    #[cfg(windows)]
    {
        run_cmd("taskkill", &["/PID", &pid.to_string(), "/F"])
    }
}

fn print_dry_run(path: &Path, content: &str) {
    println!("--- {} ---\n{content}", path.display());
}

fn xml_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systemd_units_separate_headless_daemon_from_graphical_tray() {
        let sock = render_systemd_socket();
        assert!(sock.contains("ListenStream=%t/todo-v2/todod.sock"));
        assert!(sock.contains("SocketMode=0600"));

        let daemon = render_systemd_daemon_service(
            Path::new("/usr/local/bin/todod"),
            &DaemonServiceOptions::default(),
        );
        assert!(daemon.contains("WantedBy=default.target"));
        assert!(daemon.contains("Requires=todod.socket"));
        assert!(!daemon.contains("graphical-session.target"));

        let tray = render_systemd_tray_service(Path::new("/usr/local/bin/todo-tray"));
        assert!(tray.contains("PartOf=graphical-session.target"));
        assert!(tray.contains("After=graphical-session.target todod.service"));
        assert!(tray.contains("Requires=todod.service"));
    }

    #[test]
    fn non_systemd_and_macos_templates_are_well_formed() {
        let none = DaemonServiceOptions::default();
        let openrc = render_openrc_service(Path::new("/usr/bin/todod"), &none);
        assert!(openrc.starts_with("#!/sbin/openrc-run"));
        assert!(openrc.contains("command=\"/usr/bin/todod\""));

        let runit = render_runit_run(Path::new("/usr/bin/todod"), &none);
        assert!(runit.contains("exec \"/usr/bin/todod\""));

        let xdg = render_xdg_tray_desktop(Path::new("/usr/bin/todo-tray"));
        assert!(xdg.contains("[Desktop Entry]"));
        assert!(xdg.contains("Exec=\"/usr/bin/todo-tray\""));

        let mac_daemon = render_launchd_daemon_plist(Path::new("/usr/local/bin/todod"), &none);
        assert!(mac_daemon.contains("com.todo-v2.todod"));
        assert!(!mac_daemon.contains("Aqua"));

        let mac_tray = render_launchd_tray_plist(Path::new("/usr/local/bin/todo-tray"));
        assert!(mac_tray.contains("com.todo-v2.tray"));
        assert!(mac_tray.contains("<string>Aqua</string>"));
    }

    #[test]
    fn service_templates_embed_http_and_static_dir_options() {
        let opts = DaemonServiceOptions {
            http: Some("127.0.0.1:4193".into()),
            static_dir: Some(PathBuf::from("/opt/todo-v2/web")),
        };

        let systemd = render_systemd_daemon_service(Path::new("/usr/local/bin/todod"), &opts);
        assert!(systemd.contains(
            "ExecStart=\"/usr/local/bin/todod\" \"--http\" \"127.0.0.1:4193\" \"--static-dir\" \"/opt/todo-v2/web\""
        ));

        let openrc = render_openrc_service(Path::new("/usr/bin/todod"), &opts);
        assert!(openrc.contains("command_args=\"--http 127.0.0.1:4193 --static-dir /opt/todo-v2/web\""));

        let mac = render_launchd_daemon_plist(Path::new("/usr/local/bin/todod"), &opts);
        assert!(mac.contains("<string>--http</string>"));
        assert!(mac.contains("<string>127.0.0.1:4193</string>"));
        assert!(mac.contains("<string>--static-dir</string>"));
        assert!(mac.contains("<string>/opt/todo-v2/web</string>"));

        let win = render_windows_run_value(Path::new(r"C:\todo\todod.exe"), &opts);
        assert!(win.contains("\"--http\" \"127.0.0.1:4193\""));
    }
}
