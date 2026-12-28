#!/usr/bin/env python3
"""Runs calendar-events on an iCal file, in UTC, at a fixed now: 2026-03-02 (Monday) 10:00."""
import os
import subprocess
import sys
import tempfile
import threading
import unittest
from base64 import b64encode
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

HELPER = Path(__file__).with_name("calendar-events.py")
NOW = datetime(2026, 3, 2, 10, 0, tzinfo=timezone.utc)


def at(hour, minute=0):
    return int(NOW.replace(hour=hour, minute=minute).timestamp())


def event(uid, start, summary="x", extra=""):
    return f"BEGIN:VEVENT\nUID:{uid}\nDTSTAMP:20260101T000000Z\nSUMMARY:{summary}\nDTSTART{start}\n{extra}END:VEVENT\n"


def run(*events):
    ics = "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//test//EN\n" + "".join(events) + "END:VCALENDAR\n"
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "cal.ics"
        path.write_text(ics)
        out = subprocess.run(
            [sys.executable, str(HELPER), str(int(NOW.timestamp()))],
            input=path.as_uri(), capture_output=True, text=True, check=True, env={**os.environ, "TZ": "UTC"},
        ).stdout
    return [tuple(line.split("\t")) for line in out.splitlines()]


class CalendarEvents(unittest.TestCase):
    def test_weekly_repeat_today_only(self):
        # Started two Mondays ago; today's instance is the one that shows.
        weekly = event("w", ";VALUE=DATE-TIME:20260216T140000Z", extra="RRULE:FREQ=WEEKLY\n")
        self.assertEqual(run(weekly), [(str(at(14)), "")])

    def test_exdate_removes_the_instance(self):
        weekly = event("w", ":20260216T140000Z", extra="RRULE:FREQ=WEEKLY\nEXDATE:20260302T140000Z\n")
        self.assertEqual(run(weekly), [])

    def test_moved_instance(self):
        weekly = event("w", ":20260216T140000Z", extra="RRULE:FREQ=WEEKLY\n")
        moved = event("w", ":20260302T160000Z", extra="RECURRENCE-ID:20260302T140000Z\n")
        self.assertEqual(run(weekly, moved), [(str(at(16)), "")])

    def test_instance_moved_away_from_today(self):
        weekly = event("w", ":20260216T140000Z", extra="RRULE:FREQ=WEEKLY\n")
        moved = event("w", ":20260303T140000Z", extra="RECURRENCE-ID:20260302T140000Z\n")
        self.assertEqual(run(weekly, moved), [])

    def test_skips_all_day_cancelled_past_and_tomorrow(self):
        events = [
            event("a", ";VALUE=DATE:20260302"),
            event("c", ":20260302T150000Z", extra="STATUS:CANCELLED\n"),
            event("p", ":20260302T090000Z"),
            event("t", ":20260303T000000Z"),
            event("ok", ":20260302T235900Z"),
        ]
        self.assertEqual(run(*events), [(str(at(23, 59)), "")])

    def test_floating_time_is_local_and_zone_is_converted(self):
        floating = event("f", ":20260302T110000")
        zoned = event("z", ";TZID=Europe/Helsinki:20260302T130000")  # 11:00 UTC
        self.assertEqual(run(floating, zoned), [(str(at(11)), ""), (str(at(11)), "")])

    def test_links(self):
        def link(**props):
            extra = "".join(f"{k.replace('_', '-')}:{v}\n" for k, v in props.items())
            return run(event("l", ":20260302T120000Z", extra=extra))[0][1]

        self.assertEqual(link(URL="https://example.com/a"), "https://example.com/a")
        self.assertEqual(link(X_GOOGLE_CONFERENCE="https://meet.google.com/x", URL="https://example.com/a"), "https://meet.google.com/x")
        self.assertEqual(link(URL="http://example.com/a"), "")
        self.assertEqual(link(URL="javascript:alert(1)"), "")
        self.assertEqual(link(URL="https://example.com/a https://evil"), "")
        self.assertEqual(link(X_GOOGLE_CONFERENCE="tel:+1", URL="https://example.com/a"), "")
        self.assertEqual(link(), "")

    def test_sorted_by_start(self):
        out = run(event("b", ":20260302T150000Z"), event("a", ":20260302T110000Z"))
        self.assertEqual([s for s, _ in out], [str(at(11)), str(at(15))])


class Login(unittest.TestCase):
    """The server asks for me@x and "p w:1", and /moved redirects to /open, which needs no login."""

    def setUp(self):
        self.seen = seen = []

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                login = self.headers.get("Authorization")
                seen.append((self.path, login))
                if self.path == "/moved":
                    self.send_response(302)
                    self.send_header("Location", "/open")
                else:
                    good = self.path == "/open" or login == "Basic " + b64encode(b"me@x:p w:1").decode()
                    self.send_response(200 if good else 401)
                self.end_headers()
                if self.path != "/moved":
                    self.wfile.write(b"BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:x\r\nEND:VCALENDAR\r\n")

            def log_message(self, *_):
                pass

        self.server = HTTPServer(("127.0.0.1", 0), Handler)
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def code(self, login, path):
        address = f"http://{login}127.0.0.1:{self.server.server_port}{path}"
        return subprocess.run([sys.executable, str(HELPER)], input=address, text=True, capture_output=True).returncode

    def test_login(self):
        self.assertEqual(self.code("me%40x:p%20w%3A1@", "/cal"), 0)
        self.assertEqual(self.code("me%40x:wrong@", "/cal"), 2)
        self.assertEqual(self.code("", "/cal"), 2)

    def test_redirect_does_not_get_the_password(self):
        self.assertEqual(self.code("me%40x:p%20w%3A1@", "/moved"), 0)
        self.assertEqual([path for path, _ in self.seen], ["/moved", "/open"])
        self.assertIsNotNone(self.seen[0][1])
        self.assertIsNone(self.seen[1][1])


unittest.main()
