---
name: agent-desktop
description: "Operate Remco's real Linux desktop and his own Brave browser through the agent-desktop MCP server (desktop_* tools): list windows, read app interfaces, click, type, fill in forms, use logged-in or interactive websites, read the clipboard. Use before the first desktop_* call in a session and whenever a task needs a GUI app or the user's browser."
---

# agent-desktop

1. Read the section "Desktop and browser automation" in `/home/remcostoeten/.config/dotfiles/configs/agents/AGENTS.md` and follow it. It covers tool choice, the limits on this machine, the claim that keeps agents apart, and what needs permission.
2. Call `desktop_skills_get` with `name: "desktop"`, then with `name: "platform"`. These are the official guides and they match the installed version.
