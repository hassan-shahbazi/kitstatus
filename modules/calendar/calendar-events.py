#!/usr/bin/env python3
"""Reads an iCal address from stdin and prints "start-epoch<TAB>link" for each timed event that starts after now
(argv[1], an epoch, by default the clock) and before local midnight. An address with user:password@, percent-encoded,
logs in with them. Exit code 2: the server refused the login."""
import sys
import urllib.error
import urllib.request
from base64 import b64encode
from datetime import datetime, time, timedelta
from urllib.parse import unquote, urlsplit

import icalendar
import recurring_ical_events


def download(address):
    url = urlsplit(address)
    request = urllib.request.Request(url._replace(netloc=url.netloc.rpartition("@")[2]).geturl())
    if url.username:
        login = b64encode(f"{unquote(url.username)}:{unquote(url.password or '')}".encode()).decode()
        # A redirect to another server must not get the password.
        request.add_unredirected_header("Authorization", f"Basic {login}")
    try:
        with urllib.request.urlopen(request, timeout=8) as reply:
            return reply.read()
    except urllib.error.HTTPError as error:
        if error.code == 401:
            sys.exit(2)
        raise


def link(event):
    # Invites come from strangers: one https token or nothing.
    for key in ("X-GOOGLE-CONFERENCE", "URL"):
        value = str(event.get(key, "")).strip()
        if value:
            return value if value.startswith("https://") and len(value.split()) == 1 and value.isprintable() else ""
    return ""


def main():
    now = datetime.fromtimestamp(float(sys.argv[1]) if len(sys.argv) > 1 else datetime.now().timestamp()).astimezone()
    midnight = datetime.combine(now.date() + timedelta(days=1), time.min).astimezone()
    calendar = icalendar.Calendar.from_ical(download(sys.stdin.read().strip()))
    events = []
    for event in recurring_ical_events.of(calendar).between(now, midnight):
        start = event["DTSTART"].dt
        # A date without a time is an all-day event.
        if not isinstance(start, datetime) or str(event.get("STATUS", "")).upper() == "CANCELLED":
            continue
        if start.tzinfo is None:
            start = start.astimezone()
        if start > now:
            events.append((start.timestamp(), link(event)))
    for start, url in sorted(events):
        print(f"{start:.0f}\t{url}")


main()
