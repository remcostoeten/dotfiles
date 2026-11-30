#!/usr/bin/env fish

# DOCSTRING: Open current directory in file manager
function .
    xdg-open .
end

# DOCSTRING: Go back one directory
alias ..='cd ..'

# DOCSTRING: Go back two directories
alias ...='cd ../..'

# DOCSTRING: Go back three directories
alias ....='cd ../../..'

# DOCSTRING: Replace ls with eza
alias ls='eza --icons=auto'

# DOCSTRING: Better find replacement
if type -q fd
    alias find='fd'
else
    alias find='find'
end

function __l_size_cache --argument-names dir
    set -l cache_home ~/.cache
    set -q XDG_CACHE_HOME; and set cache_home $XDG_CACHE_HOME
    set -l key (printf %s (realpath -- $dir) | md5sum | string split -f1 " ")
    echo $cache_home/l-sizes/$key
end

function __l_refresh_sizes --argument-names dir
    set -l cache (__l_size_cache $dir)
    if test -f $cache; and test (path mtime --relative $cache) -lt 3600
        return
    end
    setsid -f $HOME/.config/dotfiles/bin/l-sizes $dir </dev/null >/dev/null 2>&1
end

function __l_with_cached_sizes
    set -l dir $argv[1]
    set -l base $argv[2..-1]
    set -l cache (__l_size_cache $dir)
    set -l rows (eza $base $dir)
    set -l names (eza -1 --icons=never --color=never --no-quotes --group-directories-first -s modified -r $dir)

    if not test -f $cache; or test (count $rows) -ne (math (count $names) + 1)
        printf "%s\n" $rows
        return
    end

    set -l known
    set -l sizes
    for line in (cat $cache)
        set -l parts (string split \t -- $line)
        set -l index (contains -i -- $parts[1] $known)
        if test -n "$index"
            set sizes[$index] $parts[2]
        else
            set -a known $parts[1]
            set -a sizes $parts[2]
        end
    end

    echo $rows[1]
    for i in (seq (count $names))
        set -l row $rows[(math $i + 1)]
        set -l index (contains -i -- $names[$i] $known)
        if test -n "$index"
            set -l size $sizes[$index]
            set -l trim (math (string length -- $size) - 1)
            # Captures the padding and color codes before the placeholder dash in the size column.
            set -l prefix (string match -rg '^((?:\s|\x1b\[[0-9;]*m)*)-' -- $row)
            if test -n "$prefix"
                set -l rest (string sub -s (math (string length -- $prefix) + 2) -- $row)
                set -l padding $prefix
                test $trim -gt 0; and set padding (string replace -r "^ {1,$trim}" "" -- $prefix)
                set row "$padding$size$rest"
            end
        end
        echo $row
    end
end

# DOCSTRING: Custom list command showing size and name with ricer styling
function l
    if contains -- -h $argv; or contains -- --help $argv
        set -l rows \
            "#Usage" \
            "l [OPTIONS] [PATH...]|Sizes, age and git status, newest first" \
            "#Layout" \
            "-T, --tree|Show as a tree" \
            "-R, --recurse|Recurse into directories" \
            "-L, --level DEPTH|Limit recursion depth (with -T or -R)" \
            "--follow-symlinks|Follow symlinked directories" \
            "-w, --width COLS|Set screen width" \
            "#Filtering" \
            "-a, --all|Show hidden files, twice for . and .." \
            "-d, --treat-dirs-as-files|List folders themselves, not their contents" \
            "-D, --only-dirs|Only folders" \
            "-f, --only-files|Only files" \
            "--no-symlinks|Hide symlinks" \
            "-I, --ignore-glob GLOBS|Hide matching names, separate globs with a pipe" \
            "--git-ignore|Hide files in .gitignore" \
            "#Sorting" \
            "-s, --sort FIELD|name ext size modified created type none" \
            "-r, --reverse|Reverse the sort" \
            "--group-directories-last|Folders after files" \
            "#Columns" \
            "--header|Header row (-h shows this help)" \
            "-g, --group|File group" \
            "-i, --inode|Inode number" \
            "-H, --links|Hard link count" \
            "-o, --octal-permissions|Permissions as 0644" \
            "-@, --extended|Extended attributes" \
            "-Z, --context|SELinux context" \
            "-M, --mounts|Mount details" \
            "--loc|Lines of code and language" \
            "--git|Git status per file" \
            "--git-repos|Branch and state per repo folder" \
            "#Sizes" \
            "-b, --binary|Binary prefixes (KiB, MiB)" \
            "-B, --bytes|Raw bytes" \
            "-S, --blocksize|Allocated blocks" \
            "#Time" \
            "-m / -u / -U|Modified / accessed / created time" \
            "--changed|Changed time" \
            "--time-style STYLE|default iso long-iso full-iso relative +FORMAT" \
            "#Hide columns" \
            "--no-permissions|Permissions" \
            "--no-filesize|Size" \
            "--no-user|Owner" \
            "--no-time|Date" \
            "--no-git|Git columns" \
            "#Display" \
            "-F, --classify|Type indicator after names" \
            "--absolute|Absolute paths" \
            "--color-scale all|Color sizes and ages by scale" \
            "--hyperlink|Clickable file names" \
            "--icons=WHEN|always auto never" \
            "-h, --help|Show this help" \
            "#Examples" \
            "l -a apps|Hidden files in apps" \
            "l --git -s modified -r|Recently changed first, with git status" \
            "l -T -L 2 --git-ignore|Two-level tree without ignored files" \
            "l -D -s size|Folders, biggest first" \
            "l --header --time-style=iso|Header row and ISO dates"

        set -l width 80
        set -l blocks
        set -l block
        for row in $rows
            if string match -q -- "#*" $row
                set -q block[1]; and set -a blocks (string join \n -- $block "" | string collect)
                set block (set_color -o yellow)(string pad -r -w $width -- (string sub -s 2 -- $row))(set_color normal)
                continue
            end
            set -l parts (string split -m 1 "|" -- $row)
            set -a block "  "(set_color magenta)(string pad -r -w 28 -- $parts[1])(set_color normal)" "(string pad -r -w (math $width - 31) -- $parts[2])
        end
        set -a blocks (string join \n -- $block "" | string collect)

        set -l lines (string split \n -- (string join \n -- $blocks))
        if test "$COLUMNS" -ge (math "2 * $width + 2")
            set -l half (math "ceil("(count $lines)" / 2)")
            set -l split 0
            for b in $blocks
                test $split -ge $half; and break
                set split (math $split + (count (string split \n -- $b)))
            end
            set -l left $lines[1..$split]
            set -l right $lines[(math $split + 1)..-1]
            set -l blank (string repeat -n $width " ")
            set lines
            for i in (seq (math max (count $left), (count $right)))
                set -l l $blank
                set -l r ""
                set -q left[$i]; and set l $left[$i]
                set -q right[$i]; and set r $right[$i]
                test -z "$l"; and set l $blank
                set -a lines "$l  $r"
            end
        end

        if isatty stdout
            printf "%s\n" $lines | less -RFX
        else
            printf "%s\n" $lines
        end
        return 0
    end

    set -l extra
    set -l path_count 0
    for arg in $argv
        test -e "$arg"; and set path_count (math $path_count + 1)
    end
    # Matches short flag clusters containing T or R, plus their long forms.
    if test $path_count -gt 1; and not string match -qr -- '^(-[^-]*[TR]|--tree$|--recurse$)' $argv
        set -a extra -d
    end

    set -l base -l --icons=always --color=always --group-directories-first --header --git --no-user --no-permissions --time-style=relative -s modified -r $extra

    set -l single_dir
    if test (count $argv) -eq 0
        set single_dir .
    else if test (count $argv) -eq 1; and test -d "$argv[1]"
        set single_dir $argv[1]
    end

    if test -n "$single_dir"; and test -f (__l_size_cache $single_dir)
        __l_refresh_sizes $single_dir
        __l_with_cached_sizes $single_dir $base
        return
    end

    # Recursive sizes can take minutes in huge folders, so fall back to the instant listing.
    set -l output (timeout --foreground 0.3 eza $base --total-size $argv)
    set -l code $status
    if test $code -ne 124
        test (count $output) -gt 0; and printf "%s\n" $output
        return $code
    end

    if test -n "$single_dir"
        __l_refresh_sizes $single_dir
        __l_with_cached_sizes $single_dir $base
        return
    end

    eza $base $argv
end
