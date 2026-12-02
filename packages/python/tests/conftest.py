"""Fixtures every test module shares."""

from __future__ import annotations

import asyncio
import time

import pytest


class Sleeps:
    """The waits the client asked for, recorded in place of sleeping through them."""

    def __init__(self) -> None:
        self.calls: list[float] = []

    def sleep(self, seconds: float) -> None:
        self.calls.append(seconds)

    async def async_sleep(self, seconds: float) -> None:
        self.calls.append(seconds)


@pytest.fixture
def sleeps(monkeypatch: pytest.MonkeyPatch) -> Sleeps:
    """Skip every wait between attempts, the way fake timers do, and record how long each would have been."""
    recorded = Sleeps()
    monkeypatch.setattr(time, "sleep", recorded.sleep)
    monkeypatch.setattr(asyncio, "sleep", recorded.async_sleep)
    return recorded
