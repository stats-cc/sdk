"""Every Python sample in the README, run in order against a local server answering each route as the document does."""

from __future__ import annotations

import ast
import asyncio
import base64
import hashlib
import hmac
import inspect
import json
import re
import threading
import time
from collections.abc import Iterator
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any

import pytest

from .document import example, example_body, operations
from .helpers import captured, webhook_body

README = Path(__file__).resolve().parents[1] / "README.md"
SAMPLE = re.compile(r"```python\n(.*?)```", re.DOTALL)
NEW_SECRET = "whsec_" + base64.b64encode(b"a new test secret, 24 bytes").decode()
OLD_SECRET = "whsec_" + base64.b64encode(b"an old test secret, 24 b").decode()


class StandInAPI(BaseHTTPRequestHandler):
    """Answers each documented route with its documented response, every list ending on the page it returns."""

    def do_GET(self) -> None:
        self._answer()

    def do_POST(self) -> None:
        self._answer()

    def do_PUT(self) -> None:
        self._answer()

    def do_DELETE(self) -> None:
        self._answer()

    def log_message(self, format: str, *args: Any) -> None:  # noqa: A002
        """Keep the server quiet."""

    def _answer(self) -> None:
        self.rfile.read(int(self.headers.get("content-length", 0)))
        operation_id = _route(self.command, self.path.split("?", 1)[0])
        if operation_id is None:
            self.send_error(404)
            return

        body = _last_page(example_body(operation_id))
        self.send_response(204 if body is None else 200)

        for name, value in captured("unknown-profile-with-quota").headers.items():
            if name != "content-length":
                self.send_header(name, value)

        content = b"" if body is None else json.dumps(body).encode()
        self.send_header("content-length", str(len(content)))
        self.end_headers()
        self.wfile.write(content)


@pytest.fixture
def stand_in() -> Iterator[str]:
    server = ThreadingHTTPServer(("127.0.0.1", 0), StandInAPI)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    yield f"http://127.0.0.1:{server.server_port}"
    server.shutdown()
    server.server_close()


def test_every_readme_sample_runs(stand_in: str, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("STATSCC_BASE_URL", stand_in)
    monkeypatch.setenv("STATSCC_API_KEY", "scc_test")
    namespace = _reader_values()

    for number, sample in enumerate(SAMPLE.findall(README.read_text(encoding="utf-8")), start=1):
        code = compile(sample, f"README.md sample {number}", "exec", flags=ast.PyCF_ALLOW_TOP_LEVEL_AWAIT)
        try:
            result = eval(code, namespace)  # noqa: S307
            if inspect.iscoroutine(result):
                asyncio.run(result)
        except Exception as err:  # noqa: BLE001
            pytest.fail(f"README sample {number} raised {err!r}:\n\n{sample}")


def _reader_values() -> dict[str, object]:
    """The names the README leaves the reader to fill in, such as a profile's id or a received webhook request."""
    timestamp = str(int(time.time()))
    body = webhook_body("match-ended")
    message_id = json.loads(body)["id"]
    signed = f"{message_id}.{timestamp}.{body}".encode()
    key = base64.b64decode(NEW_SECRET.removeprefix("whsec_"))
    signature = base64.b64encode(hmac.new(key, signed, hashlib.sha256).digest()).decode()
    return {
        "profile_id": example({"$ref": "#/components/schemas/FullProfileEntity"})["id"],
        "match_id": example({"$ref": "#/components/schemas/MatchDetailsEntity"})["id"],
        "endpoint_id": example({"$ref": "#/components/schemas/WebhookEntity"})["id"],
        "body": body,
        "headers": {"webhook-id": message_id, "webhook-timestamp": timestamp, "webhook-signature": f"v1,{signature}"},
        "new_secret": NEW_SECRET,
        "old_secret": OLD_SECRET,
    }


def _route(method: str, path: str) -> str | None:
    """The operation a request reaches, trying templates with more literal segments first."""
    segments = path.split("/")
    candidates = sorted(operations(), key=lambda op: -sum(not part.startswith("{") for part in op[1].split("/")))

    for verb, template, spec in candidates:
        parts = template.split("/")
        if verb != method or len(parts) != len(segments):
            continue
        if all(part.startswith("{") or part == segment for part, segment in zip(parts, segments, strict=True)):
            return str(spec["operationId"])

    return None


def _last_page(body: Any) -> Any:
    """The body as the last page of its list, so a sample that walks every page stops after this one."""
    if isinstance(body, dict):
        page: dict[str, Any] = {**body}
        if "pagination" in page:
            page["pagination"] = {**page["pagination"], "total_pages": page["pagination"]["page"]}
        if "next_cursor" in page:
            page["next_cursor"] = None
        return page

    return body
