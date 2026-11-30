#!/usr/bin/env fish

# DOCSTRING: Reboot system
alias reboot 'sudo reboot now'

# DOCSTRING: Power off system
alias poweroff 'sudo poweroff'

# DOCSTRING: Boot into BIOS/UEFI
alias bios 'sudo systemctl reboot --firmware-setup'

# DOCSTRING: Run the fantasy launcher with sudo and append all output to a log
function fantasy
    set -l log_dir "$HOME/.local/state/fantasy"
    set -l log_file "$log_dir/fantasy.log"

    mkdir -p "$log_dir"

    sudo "$HOME/Downloads/fantasy.earthbound.out" $argv 2>&1 | tee -a "$log_file"
    set -l statuses $pipestatus
    return $statuses[1]
end

# DOCSTRING: Fix GNOME mouse/input issues by restarting GNOME Shell without logging out
alias restartgnome 'command restartgnome'

# DOCSTRING: Reset KDE desktop zoom to actual size
function resetzoom --description "Reset KDE desktop zoom to actual size"
    set -l qdbus_bin (command -s qdbus6; or command -s qdbus)

    if test -z "$qdbus_bin"
        echo "resetzoom: qdbus6 or qdbus is required" >&2
        return 1
    end

    $qdbus_bin[1] org.kde.kglobalaccel /component/kwin \
        org.kde.kglobalaccel.Component.invokeShortcut view_actual_size >/dev/null
end
