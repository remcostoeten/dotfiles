function quicksleep --description 'Suspend the PC and wake it via RTC after N seconds (default 10)'
    set -l seconds 10
    test -n "$argv[1]"; and set seconds $argv[1]
    sudo rtcwake -m mem -s $seconds
end
