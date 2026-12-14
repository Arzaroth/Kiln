import http.client
import os
import sys
import threading


def request(target, path, body, stream, length=None):
    ports = {"ollama": 11434, "strata": 8080}
    host = target if target in ports else "127.0.0.1"
    port = ports[target] if target in ports else int(target)
    key = os.getenv("STRATA_API_KEY" if host == "strata" else "KILN_UPSTREAM_KEY")
    headers = {"Content-Type": "application/json"}
    if host != "ollama" and key:
        headers["Authorization"] = "Bearer " + key
    if length is not None:
        headers.update({"Content-Length": length, "Content-Type": "application/octet-stream"})
    connection = http.client.HTTPConnection(host, port, timeout=600 if body else 5)
    try:
        method = "DELETE" if path == "/api/delete" else "POST" if body else "GET"
        connection.request(method, path, body, headers)
        response = connection.getresponse()
        stream.write(f"{response.status}\n".encode())
        while chunk := response.read1(65536):
            stream.write(chunk)
            stream.flush()
    finally:
        connection.close()


def watch_parent():
    if not os.read(0, 1):
        os._exit(1)


def main(target, path, mode=""):
    stream = sys.stdin.buffer
    if mode == "live":
        body = stream.readline()
        threading.Thread(target=watch_parent, daemon=True).start()
    else:
        body = stream if mode else stream.read()
    request(target, path, body, sys.stdout.buffer, mode if mode.isdecimal() else None)


if __name__ == "__main__":
    main(*sys.argv[1:])
