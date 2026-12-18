#!/usr/bin/env python3
"""Offline tests of harness_mcp.py: no MIDI Evil, no assistant, a stand-in socket where needed.

    python3 -B tools/test_harness_mcp.py
"""

import io
import json
import os
import pathlib
import socket
import sys
import tempfile
import threading
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import harness_mcp  # noqa: E402

FIXTURE = (
    pathlib.Path(__file__).resolve().parent.parent
    / "crates/midi-evil/src/app/harness/control_fixture.jsonl"
)


def replies_to(*messages):
    output = io.StringIO()
    harness_mcp.serve([json.dumps(message) + "\n" for message in messages], output)
    return [json.loads(line) for line in output.getvalue().splitlines()]


class StandInApplication:
    """Answers one connection at a time with a fixed line, and keeps what it was sent."""

    def __init__(self, directory, answer_line):
        self.received = []
        self.answer_line = answer_line
        self.quiet = threading.Event()
        self.listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.listener.bind(os.path.join(directory, harness_mcp.SOCKET_NAME))
        self.listener.listen(1)
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self):
        while True:
            try:
                connection, _ = self.listener.accept()
            except OSError:
                return
            with connection:
                self.received.append(connection.makefile("rb").readline().decode("utf-8"))
                if self.answer_line is None:
                    # Holds the connection open and says nothing, as a stalled application would.
                    self.quiet.wait(5)
                elif self.answer_line:
                    connection.sendall(self.answer_line.encode("utf-8") + b"\n")

    def close(self):
        self.quiet.set()
        self.listener.close()


class ProtocolTests(unittest.TestCase):
    def test_initialize_echoes_a_known_version_and_offers_the_newest_otherwise(self):
        known, unknown = replies_to(
            {"jsonrpc": "2.0", "id": 1, "method": "initialize",
             "params": {"protocolVersion": "2024-11-05"}},
            {"jsonrpc": "2.0", "id": 2, "method": "initialize",
             "params": {"protocolVersion": "1999-01-01"}},
        )
        self.assertEqual(known["result"]["protocolVersion"], "2024-11-05")
        self.assertEqual(
            unknown["result"]["protocolVersion"], harness_mcp.SUPPORTED_PROTOCOL_VERSIONS[0]
        )
        self.assertEqual(known["result"]["capabilities"], {"tools": {}})

    def test_notifications_are_never_answered_and_unknown_requests_are_refused(self):
        replies = replies_to(
            {"jsonrpc": "2.0", "method": "notifications/initialized"},
            {"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 9}},
            {"jsonrpc": "2.0", "method": "tools/call", "params": {"name": "stop"}},
            {"jsonrpc": "2.0", "id": 3, "method": "resources/list"},
            {"jsonrpc": "2.0", "id": 4, "method": "ping"},
        )
        self.assertEqual([reply["id"] for reply in replies], [3, 4])
        self.assertEqual(replies[0]["error"]["code"], -32601)
        self.assertEqual(replies[1]["result"], {})

    def test_parameters_of_the_wrong_shape_are_refused_and_the_server_goes_on(self):
        replies = replies_to(
            {"jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": [1]},
            {"jsonrpc": "2.0", "id": 9, "method": "initialize", "params": "x"},
            {"jsonrpc": "2.0", "id": 10, "method": "ping"},
        )
        self.assertEqual([reply.get("error", {}).get("code") for reply in replies],
                         [-32602, -32602, None])

    def test_a_message_the_server_mishandles_is_an_internal_error_not_the_end(self):
        with mock.patch.object(harness_mcp, "call_tool", side_effect=RuntimeError("bug")):
            failed, alive = replies_to(
                {"jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": {"name": "song"}},
                {"jsonrpc": "2.0", "id": 12, "method": "ping"},
            )
        self.assertEqual(failed["error"]["code"], -32603)
        self.assertEqual(failed["id"], 11)
        self.assertEqual(alive["result"], {})

    def test_a_line_that_is_not_json_is_a_parse_error_and_the_server_goes_on(self):
        output = io.StringIO()
        harness_mcp.serve(
            ["not json\n", "\n", json.dumps({"jsonrpc": "2.0", "id": 5, "method": "ping"}) + "\n"],
            output,
        )
        first, second = [json.loads(line) for line in output.getvalue().splitlines()]
        self.assertEqual(first["error"]["code"], -32700)
        self.assertEqual(second["id"], 5)

    def test_tools_are_listed_with_no_application_running(self):
        with mock.patch.dict(os.environ, {"XDG_RUNTIME_DIR": "/nonexistent"}):
            (listed,) = replies_to({"jsonrpc": "2.0", "id": 6, "method": "tools/list"})
        names = [tool["name"] for tool in listed["result"]["tools"]]
        self.assertEqual(names, ["song", "notes", "play", "stop", "edit_notes", "add_track"])
        for tool in listed["result"]["tools"]:
            self.assertFalse(tool["inputSchema"]["additionalProperties"])


class ToolCallTests(unittest.TestCase):
    def call(self, name, arguments=None):
        parameters = {"name": name}
        if arguments is not None:
            parameters["arguments"] = arguments
        (reply,) = replies_to(
            {"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": parameters}
        )
        return reply["result"]

    def test_no_application_is_a_readable_tool_error_not_a_protocol_error(self):
        for environment in ({"XDG_RUNTIME_DIR": tempfile.gettempdir()}, {"XDG_RUNTIME_DIR": ""}):
            with mock.patch.dict(os.environ, environment):
                result = self.call("song")
            self.assertTrue(result["isError"])
            self.assertIn("not reachable", result["content"][0]["text"])

    def test_a_call_that_is_not_one_of_the_tools_never_reaches_the_application(self):
        refused_calls = [
            ("save", None),
            (["song"], None),
            ("song", ["not", "an", "object"]),
            # Falsy, and still not "no arguments".
            ("play", []),
            ("stop", ""),
            ("play", False),
            # The read-only tool must not be a way to send another command.
            ("song", {"command": "play"}),
            ("notes", {"track": 0, "command": "stop"}),
        ]
        with tempfile.TemporaryDirectory() as directory:
            application = StandInApplication(directory, '{"ok":true}')
            with mock.patch.dict(os.environ, {"XDG_RUNTIME_DIR": directory}):
                for name, arguments in refused_calls:
                    parameters = {"name": name, "arguments": arguments}
                    (reply,) = replies_to(
                        {"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": parameters}
                    )
                    self.assertTrue(reply["result"]["isError"], parameters)
            application.close()
        self.assertEqual(application.received, [])
        self.assertEqual(
            json.loads(harness_mcp.request_line("song", {"command": "play"}))["command"], "song"
        )

    def test_each_call_is_one_request_line_and_each_connects_anew(self):
        with tempfile.TemporaryDirectory() as directory:
            application = StandInApplication(directory, '{"ok":true,"revision":"a-1"}')
            with mock.patch.dict(os.environ, {"XDG_RUNTIME_DIR": directory}):
                first = self.call("notes", {"track": 0, "offset": 500})
                second = self.call("play")
            application.close()
        self.assertFalse(first["isError"])
        self.assertEqual(first["content"][0]["text"], '{"ok":true,"revision":"a-1"}')
        self.assertFalse(second["isError"])
        self.assertEqual(
            [json.loads(line) for line in application.received],
            [{"command": "notes", "track": 0, "offset": 500}, {"command": "play"}],
        )

    def test_a_refusal_or_a_broken_answer_is_marked_as_an_error(self):
        for answer_line in ('{"ok":false,"error":"busy","message":"x"}', "[1]"):
            with tempfile.TemporaryDirectory() as directory:
                application = StandInApplication(directory, answer_line)
                with mock.patch.dict(os.environ, {"XDG_RUNTIME_DIR": directory}):
                    result = self.call("stop")
                application.close()
            self.assertTrue(result["isError"], answer_line)
            self.assertEqual(result["content"][0]["text"], answer_line)

    def test_an_application_that_goes_quiet_is_not_reported_as_not_running(self):
        with tempfile.TemporaryDirectory() as directory:
            application = StandInApplication(directory, "")
            with mock.patch.dict(os.environ, {"XDG_RUNTIME_DIR": directory}), mock.patch.object(
                harness_mcp, "SOCKET_TIMEOUT_SECONDS", 0.2
            ):
                closed = self.call("play")
                application.answer_line = None
                silent = self.call("play")
            application.close()
        for result in (closed, silent):
            text = result["content"][0]["text"]
            self.assertTrue(result["isError"])
            self.assertIn("did not answer", text)
            self.assertNotIn("not reachable", text)


def misfit(value, schema, where="arguments"):
    """Why `value` does not fit `schema`, for the few schema words the tools use; else None."""
    kinds = {"object": dict, "array": list, "string": str, "integer": int}
    if type(value) is not kinds[schema["type"]]:
        return f"{where} is not {schema['type']}"
    if "enum" in schema and value not in schema["enum"]:
        return f"{where} is not one of {schema['enum']}"
    if "minimum" in schema and value < schema["minimum"]:
        return f"{where} is below {schema['minimum']}"
    if "maximum" in schema and value > schema["maximum"]:
        return f"{where} is above {schema['maximum']}"
    if schema["type"] == "array":
        problems = (misfit(item, schema["items"], f"{where}[]") for item in value)
        return next((problem for problem in problems if problem), None)
    if schema["type"] == "object":
        for name in schema.get("required", []):
            if name not in value:
                return f"{where} lacks {name}"
        for name, item in value.items():
            if name not in schema["properties"]:
                return f"{where} has an unknown {name}"
            problem = misfit(item, schema["properties"][name], f"{where}.{name}")
            if problem:
                return problem
    return None


class FixtureTests(unittest.TestCase):
    """The same file the application's tests read, so the two sides cannot drift apart."""

    def test_every_fixture_call_fits_its_tool_and_every_answer_is_read_as_the_fixture_says(self):
        tools = {tool["name"]: tool for tool in harness_mcp.TOOLS}
        called = set()
        for line in FIXTURE.read_text().splitlines():
            entry = json.loads(line)
            if "answer" in entry:
                answer_line = json.dumps(entry["answer"])
                self.assertEqual(harness_mcp.answer_is_error(answer_line), entry["is_error"], line)
                continue
            problem = misfit(entry["arguments"], tools[entry["tool"]]["inputSchema"])
            self.assertIsNone(problem, line)
            self.assertEqual(
                json.loads(harness_mcp.request_line(entry["tool"], entry["arguments"])),
                {"command": entry["tool"], **entry["arguments"]},
            )
            called.add(entry["tool"])
        self.assertEqual(called, set(tools), "the fixture calls every tool")

    def test_the_fixture_check_itself_refuses_what_a_schema_does_not_allow(self):
        schema = {tool["name"]: tool["inputSchema"] for tool in harness_mcp.TOOLS}["edit_notes"]
        note = {"pitch": 60, "velocity": 100, "start_tick": 0, "duration_ticks": 1}
        self.assertIsNone(misfit({"revision": "a-1", "track": 0, "add": [note]}, schema))
        for arguments in (
            {"track": 0, "add": [note]},
            {"revision": 1, "track": 0},
            {"revision": "a-1", "add": [{**note, "velocity": 0}]},
            {"revision": "a-1", "add": [{"pitch": 60}]},
            {"revision": "a-1", "change": [{"pitch": 60}]},
            {"revision": "a-1", "remove": ["0"]},
            {"revision": "a-1", "command": "play"},
        ):
            self.assertIsNotNone(misfit(arguments, schema), arguments)


if __name__ == "__main__":
    unittest.main()
