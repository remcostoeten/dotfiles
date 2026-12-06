use chrono::{DateTime, Local, Utc};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{self, BufRead, Write};
use todo_protocol::*;
use uuid::Uuid;

/// Expands CLI task/alarm ID arguments supporting comma lists and inclusive numeric ranges:
/// e.g. `["1,3-5", "#8"]` -> `[ShortId(1), ShortId(3), ShortId(4), ShortId(5), ShortId(8)]`.
pub fn expand_ids(inputs: &[String]) -> Result<Vec<EntityRef>, String> {
    let mut out = Vec::new();
    for raw in inputs {
        for part in raw.split(',') {
            let token = part.trim();
            if token.is_empty() {
                continue;
            }
            let stripped = token.trim_start_matches('#');
            if let Some((a_str, b_str)) = stripped.split_once('-')
                && let (Ok(a), Ok(b)) = (
                    a_str.trim().trim_start_matches('#').parse::<i64>(),
                    b_str.trim().trim_start_matches('#').parse::<i64>(),
                )
            {
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                if hi - lo > 500 {
                    return Err(format!("ID range '{token}' exceeds safety cap of 500 items"));
                }
                for n in lo..=hi {
                    out.push(EntityRef::ShortId(n));
                }
                continue;
            }
            out.push(EntityRef::parse(token)?);
        }
    }
    if out.is_empty() {
        return Err("at least one task ID is required".into());
    }
    Ok(out)
}

/// Splits comma-separated batch task input unless `no_split` is set.
pub fn split_batch_items(raw: &str, no_split: bool) -> Vec<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if no_split {
        return vec![trimmed.to_string()];
    }
    trimmed
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

/// Formats a UTC timestamp into local `YYYY-MM-DD HH:MM`.
pub fn fmt_local_short(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string()
}

/// Formats a UTC timestamp into local `YYYY-MM-DD HH:MM:SS`.
pub fn fmt_local_full(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}

/// Formats remaining time from `now` until `target` as `2h15m`, `14m`, `45s`, or `0s`.
pub fn fmt_remaining(target: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let secs = (target - now).num_seconds();
    if secs <= 0 {
        return "0s".into();
    }
    let hours = secs / 3600;
    let mins = (secs % 3600) / 60;
    let rem_s = secs % 60;
    if hours > 0 {
        format!("{hours}h{mins:02}m")
    } else if mins > 0 {
        format!("{mins}m{rem_s:02}s")
    } else {
        format!("{rem_s}s")
    }
}

/// Renders a universal compositor- & bar-agnostic status template string.
///
/// Supported placeholders:
/// `{pending}`, `{overdue}`, `{board}`, `{focus}`, `{focus_rem}`,
/// `{next}`, `{next_rem}`, `{ringing}`, `{state}`, `{seq}`.
pub fn render_status_template(template: &str, s: &StatusSummary, now: DateTime<Utc>) -> String {
    let state = if !s.ringing_alarms.is_empty() {
        "ringing"
    } else if s.overdue_count > 0 {
        "overdue"
    } else if s.active_focus.is_some() {
        "focus"
    } else if s.next_alarm.is_some() || s.pending_count > 0 {
        "active"
    } else {
        "idle"
    };

    let board = s.active_board.as_deref().unwrap_or("");
    let focus = s
        .active_focus
        .as_ref()
        .map(|f| f.name.as_str())
        .unwrap_or("");
    let focus_rem = s
        .active_focus
        .as_ref()
        .map(|f| fmt_remaining(f.ends_at, now))
        .unwrap_or_default();
    let next = s
        .next_alarm
        .as_ref()
        .map(|a| a.label.as_str())
        .unwrap_or("");
    let next_rem = s
        .next_alarm
        .as_ref()
        .and_then(|a| a.fires_at)
        .map(|t| fmt_remaining(t, now))
        .unwrap_or_default();

    template
        .replace("{pending}", &s.pending_count.to_string())
        .replace("{overdue}", &s.overdue_count.to_string())
        .replace("{board}", board)
        .replace("{focus}", focus)
        .replace("{focus_rem}", &focus_rem)
        .replace("{next}", next)
        .replace("{next_rem}", &next_rem)
        .replace("{ringing}", &s.ringing_alarms.len().to_string())
        .replace("{state}", state)
        .replace("{seq}", &s.seq.to_string())
}

/// Renders a flat list of tasks into hierarchical indented tree lines.
pub fn format_tree_lines(tasks: &[TaskView], now: DateTime<Utc>) -> Vec<String> {
    let ids: HashSet<Uuid> = tasks.iter().map(|t| t.id).collect();
    let mut by_parent: HashMap<Option<Uuid>, Vec<&TaskView>> = HashMap::new();
    for t in tasks {
        // Treat tasks whose parent isn't in the current filtered slice as roots.
        let key = t.parent_id.filter(|pid| ids.contains(pid));
        by_parent.entry(key).or_default().push(t);
    }

    let mut lines = Vec::new();
    if let Some(roots) = by_parent.get(&None) {
        let len = roots.len();
        for (idx, root) in roots.iter().enumerate() {
            render_tree_node(root, &by_parent, "", idx + 1 == len, true, now, &mut lines);
        }
    }
    lines
}

fn render_tree_node(
    task: &TaskView,
    by_parent: &HashMap<Option<Uuid>, Vec<&TaskView>>,
    prefix: &str,
    is_last: bool,
    is_root: bool,
    now: DateTime<Utc>,
    out: &mut Vec<String>,
) {
    let branch = if is_root {
        ""
    } else if is_last {
        "└─ "
    } else {
        "├─ "
    };

    let mark = match task.status {
        TaskStatus::Completed => "[x]",
        TaskStatus::Pending => "[ ]",
        TaskStatus::Removed => "[-]",
    };

    let mut badges = Vec::new();
    if task.is_epic || task.children_total > 0 {
        badges.push(format!("[{}/{}]", task.children_done, task.children_total));
    }
    if task.hidden {
        badges.push("(hidden)".into());
    }
    match task.priority {
        Priority::High => badges.push("!high".into()),
        Priority::Medium => badges.push("!med".into()),
        Priority::Low => badges.push("!low".into()),
        Priority::None => {}
    }
    if task.lane == Lane::Later {
        badges.push("(later)".into());
    }
    if let Some(ref rec) = task.recurrence {
        badges.push(format!("↻{rec}"));
    }
    if let Some(due) = task.due_at {
        if task.status == TaskStatus::Pending && due < now {
            badges.push(format!("OVERDUE {}", fmt_local_short(due)));
        } else {
            badges.push(format!("due {}", fmt_local_short(due)));
        }
    }
    if task.boards.len() > 1 {
        badges.push(format!("@{}", task.boards.join(",")));
    }

    let suffix = if badges.is_empty() {
        String::new()
    } else {
        format!("  {}", badges.join(" "))
    };
    let epic_tag = if task.is_epic { "EPIC " } else { "" };

    out.push(format!(
        "{prefix}{branch}{mark} #{:<3} {epic_tag}{}{suffix}",
        task.short_id, task.text
    ));

    if let Some(children) = by_parent.get(&Some(task.id)) {
        let next_prefix = if is_root {
            String::from("  ")
        } else if is_last {
            format!("{prefix}   ")
        } else {
            format!("{prefix}│  ")
        };
        let len = children.len();
        for (idx, child) in children.iter().enumerate() {
            render_tree_node(
                child,
                by_parent,
                &next_prefix,
                idx + 1 == len,
                false,
                now,
                out,
            );
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelLayout {
    Stack,
    Side,
}

/// Prints a compact board/lane panel suitable for shell startup or split panes.
pub fn print_panel(
    summary: &StatusSummary,
    tasks: &[TaskView],
    layout: PanelLayout,
    board_filter: Option<&[String]>,
    limit: usize,
    now: DateTime<Utc>,
) {
    // Compact status header
    let mut header_parts = vec![format!("{} pending", summary.pending_count)];
    if summary.overdue_count > 0 {
        header_parts.push(format!("{} OVERDUE", summary.overdue_count));
    }
    if let Some(ref f) = summary.active_focus {
        header_parts.push(format!(
            "focus: {} ({})",
            f.name,
            fmt_remaining(f.ends_at, now)
        ));
    }
    if !summary.ringing_alarms.is_empty() {
        header_parts.push(format!("RINGING: {}", summary.ringing_alarms.len()));
    } else if let Some(ref a) = summary.next_alarm
        && let Some(t) = a.fires_at
    {
        header_parts.push(format!("next: {} ({})", a.label, fmt_remaining(t, now)));
    }
    println!("todo-v2 │ {}", header_parts.join(" · "));

    // Group tasks by board name (tasks on multiple boards appear under each matching board).
    let mut grouped: BTreeMap<String, Vec<&TaskView>> = BTreeMap::new();
    for t in tasks {
        if t.boards.is_empty() {
            let name = t
                .board
                .clone()
                .unwrap_or_else(|| "Inbox".to_string());
            grouped.entry(name).or_default().push(t);
        } else {
            for b in &t.boards {
                grouped.entry(b.clone()).or_default().push(t);
            }
        }
    }

    let wanted: Option<Vec<String>> = board_filter
        .map(|list| list.iter().map(|s| s.to_ascii_lowercase()).collect());

    let mut sections: Vec<(String, Vec<String>)> = Vec::new();
    for (bname, btasks) in grouped {
        if let Some(ref w) = wanted
            && !w.iter().any(|f| f == &bname.to_ascii_lowercase())
        {
            continue;
        }
        let mut lines = Vec::new();
        let active_star = if summary
            .active_board
            .as_deref()
            .is_some_and(|ab| ab.eq_ignore_ascii_case(&bname))
        {
            "*"
        } else {
            ""
        };
        lines.push(format!("[{bname}{active_star}] ({})", btasks.len()));
        for t in btasks.iter().take(limit) {
            let lane_ch = if t.lane == Lane::Later { "·" } else { "•" };
            let prio = match t.priority {
                Priority::High => "!",
                Priority::Medium => "~",
                _ => "",
            };
            let progress = if t.is_epic || t.children_total > 0 {
                format!(" [{}/{}]", t.children_done, t.children_total)
            } else {
                String::new()
            };
            let due = t
                .due_at
                .map(|d| {
                    if d < now {
                        " [OVERDUE]".to_string()
                    } else {
                        format!(" [{}]", fmt_remaining(d, now))
                    }
                })
                .unwrap_or_default();
            lines.push(format!(
                " {lane_ch} #{:<3} {prio}{}{progress}{due}",
                t.short_id, t.text
            ));
        }
        if btasks.len() > limit {
            lines.push(format!("   … +{} more", btasks.len() - limit));
        }
        sections.push((bname, lines));
    }

    if sections.is_empty() {
        println!(" (no pending tasks)");
        return;
    }

    match layout {
        PanelLayout::Stack => {
            for (_, lines) in sections {
                println!();
                for line in lines {
                    println!("{line}");
                }
            }
        }
        PanelLayout::Side => {
            let col_w = 42usize;
            for pair in sections.chunks(2) {
                println!();
                let left = &pair[0].1;
                let right = pair.get(1).map(|p| &p.1);
                let max_rows = left.len().max(right.map_or(0, Vec::len));
                for r in 0..max_rows {
                    let l = left.get(r).map(String::as_str).unwrap_or("");
                    let l_trim = truncate_chars(l, col_w);
                    if let Some(r_col) = right {
                        let r_str = r_col.get(r).map(String::as_str).unwrap_or("");
                        println!("{l_trim:<col_w$} │ {}", truncate_chars(r_str, col_w));
                    } else {
                        println!("{l_trim}");
                    }
                }
            }
        }
    }
}

fn truncate_chars(s: &str, max: usize) -> String {
    let count = s.chars().count();
    if count <= max {
        s.to_string()
    } else if max > 1 {
        let mut out: String = s.chars().take(max - 1).collect();
        out.push('…');
        out
    } else {
        s.chars().take(max).collect()
    }
}

/// Zero-dependency inline archive fuzzy filter & restore picker.
/// Returns the selected task `EntityRef`s to restore.
pub fn pick_archive_restore(tasks: &[TaskView]) -> Result<Vec<EntityRef>, String> {
    if tasks.is_empty() {
        println!("Archive is empty.");
        return Ok(Vec::new());
    }

    let stdin = io::stdin();
    let mut stdout = io::stdout();
    let mut filter = String::new();

    loop {
        let filtered: Vec<&TaskView> = tasks
            .iter()
            .filter(|t| {
                filter.is_empty()
                    || t.text
                        .to_ascii_lowercase()
                        .contains(&filter.to_ascii_lowercase())
            })
            .collect();

        println!("\nArchive ({} matching):", filtered.len());
        for (idx, t) in filtered.iter().enumerate() {
            let mark = match t.status {
                TaskStatus::Completed => "[x]",
                TaskStatus::Removed => "[-]",
                TaskStatus::Pending => "[ ]",
            };
            println!("  {:>2}. {mark} #{:<3} {}", idx + 1, t.short_id, t.text);
        }
        print!("Restore rows (e.g. 1,3-5), '/query' to filter, or Enter/q to cancel: ");
        stdout.flush().map_err(|e| e.to_string())?;

        let mut line = String::new();
        let read = stdin
            .lock()
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        if read == 0 {
            return Ok(Vec::new());
        }
        let input = line.trim();
        if input.is_empty() || input.eq_ignore_ascii_case("q") {
            return Ok(Vec::new());
        }
        if let Some(q) = input.strip_prefix('/') {
            filter = q.trim().to_string();
            continue;
        }

        // Parse 1-based row numbers/ranges into the corresponding task UUIDs.
        let mut selected = Vec::new();
        let mut parse_ok = true;
        for part in input.split(',') {
            let tok = part.trim();
            if tok.is_empty() {
                continue;
            }
            if let Some((a_s, b_s)) = tok.split_once('-') {
                if let (Ok(a), Ok(b)) = (a_s.trim().parse::<usize>(), b_s.trim().parse::<usize>()) {
                    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                    for n in lo..=hi {
                        if let Some(t) = filtered.get(n.saturating_sub(1))
                            && n > 0
                        {
                            selected.push(EntityRef::Uuid(t.id));
                        }
                    }
                    continue;
                }
                parse_ok = false;
                break;
            }
            if let Ok(n) = tok.parse::<usize>()
                && n > 0
                && let Some(t) = filtered.get(n - 1)
            {
                selected.push(EntityRef::Uuid(t.id));
            } else {
                parse_ok = false;
                break;
            }
        }

        if parse_ok && !selected.is_empty() {
            return Ok(selected);
        }
        // Treat non-numeric input as a quick filter string!
        filter = input.to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_ranges_lists_and_uuids() {
        let u = Uuid::from_u128(0x0190_0000_0000_7000_8000_0000_0000_0001);
        let ids = expand_ids(&["1,3-5".into(), "#8".into(), u.to_string()]).unwrap();
        assert_eq!(
            ids,
            vec![
                EntityRef::ShortId(1),
                EntityRef::ShortId(3),
                EntityRef::ShortId(4),
                EntityRef::ShortId(5),
                EntityRef::ShortId(8),
                EntityRef::Uuid(u),
            ]
        );
    }

    #[test]
    fn splits_comma_batch_unless_disabled() {
        assert_eq!(
            split_batch_items("buy milk, walk dog, , ship v2", false),
            vec!["buy milk", "walk dog", "ship v2"]
        );
        assert_eq!(
            split_batch_items("a, b", true),
            vec!["a, b"]
        );
    }

    #[test]
    fn renders_universal_status_format_template() {
        let now = DateTime::parse_from_rfc3339("2026-12-06T10:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let summary = StatusSummary {
            seq: 42,
            active_board: Some("work".into()),
            boards: vec!["work".into()],
            active_focus: Some(FocusView {
                id: Uuid::from_u128(10),
                name: "Deep".into(),
                started_at: now,
                ends_at: now + chrono::Duration::minutes(25),
            }),
            next_alarm: None,
            ringing_alarms: vec![],
            paused_alarms: vec![],
            overdue_count: 0,
            pending_count: 3,
            now_tasks: vec![],
        };
        let rendered =
            render_status_template("[{state}] {board}: {pending} | {focus} ({focus_rem})", &summary, now);
        assert_eq!(rendered, "[focus] work: 3 | Deep (25m00s)");
    }

    #[test]
    fn formats_hierarchical_tree_with_epic_progress() {
        let now = Utc::now();
        let parent_id = Uuid::from_u128(1);
        let child_id = Uuid::from_u128(2);
        let tasks = vec![
            TaskView {
                id: parent_id,
                short_id: 1,
                parent_id: None,
                text: "Ship v2".into(),
                is_epic: true,
                priority: Priority::High,
                status: TaskStatus::Pending,
                due_at: None,
                board: Some("work".into()),
                boards: vec!["work".into()],
                lane: Lane::Now,
                position: 1,
                hidden: false,
                children_done: 1,
                children_total: 2,
                recurrence: None,
                created_at: now,
                completed_at: None,
            },
            TaskView {
                id: child_id,
                short_id: 2,
                parent_id: Some(parent_id),
                text: "Write CLI".into(),
                is_epic: false,
                priority: Priority::None,
                status: TaskStatus::Pending,
                due_at: None,
                board: Some("work".into()),
                boards: vec!["work".into()],
                lane: Lane::Now,
                position: 2,
                hidden: false,
                children_done: 0,
                children_total: 0,
                recurrence: None,
                created_at: now,
                completed_at: None,
            },
        ];
        let lines = format_tree_lines(&tasks, now);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("EPIC Ship v2"));
        assert!(lines[0].contains("[1/2]"));
        assert!(lines[1].contains("└─ [ ] #2"));
    }
}
