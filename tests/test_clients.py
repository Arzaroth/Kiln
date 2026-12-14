import http.client
import io
import json
from pathlib import Path
from unittest.mock import patch

import test_core
from kiln import clients


class ClientTests(test_core.Sandbox):
    @patch.object(clients, "transport")
    def test_scoped_proxy(self, transport):
        proc = transport.return_value.__enter__.return_value
        proc.poll.return_value = None
        with clients.bridge({}, "real-tag") as (url, token):
            def post(body, key=token, path="/v1/chat/completions"):
                connection = http.client.HTTPConnection(url.split("/")[2], timeout=3)
                connection.request("POST", path, body, {"Authorization": "Bearer " + key})
                response = connection.getresponse()
                data = response.read()
                connection.close()
                return response.status, data

            for body, code in [("", 413), ("{", 400), ('{"model":"other"}', 400)]:
                self.assertEqual(post(body)[0], code)
            self.assertEqual(post("{}", key="wrong")[0], 401)
            self.assertEqual(post("{}", path="/v1/other")[0], 404)
            transport.assert_not_called()
            proc.stdout = io.BytesIO(b"503\nsensitive error")
            self.assertEqual(post('{"model":"selected"}')[0], 502)
            proc.stdout = io.BytesIO(b"200\ndata: example\n\n")
            self.assertEqual(post('{"model":"selected","stream":true}'), (200, b"data: example\n\n"))
            self.assertEqual(json.loads(proc.stdin.write.call_args.args[0])["model"], "real-tag")
            proc.kill.assert_called()

    @patch.object(clients, "target", return_value=({}, {"model": "q"}))
    @patch.object(clients.subprocess, "call")
    def test_overlays(self, call, target):
        clients.launch("opencode", "strata/q")
        settings = json.loads(call.call_args.kwargs["env"]["OPENCODE_CONFIG_CONTENT"])
        self.assertEqual(settings["model"], "kiln/selected")
        self.assertIn("--standalone", call.call_args.args[0])

        def check_pi(args):
            self.assertIn("registerProvider", Path(args[2]).read_text())
            self.assertEqual(args[-1], "selected")

        call.side_effect = check_pi
        clients.launch("pi", "strata/q")
        self.assertFalse(Path(call.call_args.args[0][2]).exists())
        call.side_effect = None
        clients.launch("pi", "omarchy/box/model")
        call.assert_called_with(["omarchy-agent", "--local-model", "box/model"])
        with patch.object(clients, "output", return_value="/overlay\nlocal\nmodel\n"):
            clients.launch("opencode", "omarchy/model")
        self.assertEqual(call.call_args.kwargs["env"]["OPENCODE_CONFIG"], "/overlay")
