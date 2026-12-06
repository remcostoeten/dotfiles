use chrono::{Local, Utc};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Notify;

/// Spawns OS-agnostic wake & clock-jump monitors that immediately rearm the scheduler
/// after host suspend/resume, NTP clock steps, or DST/timezone offset changes.
pub fn spawn_wake_monitor(rearm: Arc<Notify>) {
    #[cfg(target_os = "linux")]
    {
        let linux_rearm = Arc::clone(&rearm);
        tokio::spawn(async move {
            linux::listen_prepare_for_sleep(linux_rearm).await;
        });
    }

    // Universal fallback across all OSes and non-logind Linux distros (Alpine, Void, containers):
    // compares monotonic elapsed time against UTC wall-clock elapsed time and tracks local
    // timezone offset changes (DST transitions / travel).
    tokio::spawn(async move {
        let interval = Duration::from_secs(15);
        let mut last_mono = Instant::now();
        let mut last_wall = Utc::now();
        let mut last_offset = Local::now().offset().local_minus_utc();

        loop {
            tokio::time::sleep(interval).await;

            let now_mono = Instant::now();
            let now_wall = Utc::now();
            let now_offset = Local::now().offset().local_minus_utc();

            let mono_ms = now_mono.duration_since(last_mono).as_millis() as i64;
            let wall_ms = (now_wall - last_wall).num_milliseconds();
            let drift_ms = (wall_ms - mono_ms).abs();
            let offset_changed = now_offset != last_offset;

            last_mono = now_mono;
            last_wall = now_wall;
            last_offset = now_offset;

            if drift_ms > 5_000 || offset_changed {
                eprintln!(
                    "[todod] wake/clock change detected (drift={}ms, tz_changed={offset_changed}) — rearming scheduler",
                    drift_ms
                );
                rearm.notify_one();
            }
        }
    });
}

#[cfg(target_os = "linux")]
mod linux {
    use futures_util::StreamExt;
    use std::sync::Arc;
    use tokio::sync::Notify;

    #[zbus::proxy(
        interface = "org.freedesktop.login1.Manager",
        default_service = "org.freedesktop.login1",
        default_path = "/org/freedesktop/login1"
    )]
    trait Login1Manager {
        #[zbus(signal)]
        fn prepare_for_sleep(&self, start: bool) -> zbus::Result<()>;
    }

    /// Subscribes to `org.freedesktop.login1.Manager.PrepareForSleep` on the system bus
    /// (works with both `systemd-logind` and `elogind`). Silently exits if unavailable.
    pub async fn listen_prepare_for_sleep(rearm: Arc<Notify>) {
        let Ok(conn) = zbus::Connection::system().await else {
            return;
        };
        let Ok(proxy) = Login1ManagerProxy::new(&conn).await else {
            return;
        };
        let Ok(mut stream) = proxy.receive_prepare_for_sleep().await else {
            return;
        };

        while let Some(sig) = stream.next().await {
            if let Ok(args) = sig.args() {
                // `start == false` means the machine just resumed from sleep/hibernate.
                if !args.start {
                    eprintln!("[todod] host resumed from suspend — rearming scheduler");
                    rearm.notify_one();
                }
            }
        }
    }
}
