#!/bin/bash
# QA/S-1: the body of the spike LaunchDaemon. It adds one line per start and ends.
# Fields: boot session UUID, account it runs as, owner of the console, time.
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
echo "$(sysctl -n kern.bootsessionuuid) $(id -un) $(stat -f %Su /dev/console) $(date +%s)" \
  >> "/Library/Application Support/KexatSpike/qa-s-1-log/starts.log"
