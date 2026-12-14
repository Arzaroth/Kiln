import http.client
import os
import sys


def request(target, path, body, stream):
    ports = {"ollama": 11434, "strata": 8080}
    host = target if target in ports else "127.0.0.1"
    port = ports[target] if target in ports else int(target)
    key = os.getenv("STRATA_API_KEY" if host == "strata" else "KILN_UPSTREAM_KEY")
    headers = {"Content-Type": "application/json"}
    if host != "ollama" and key:
        headers["Authorization"] = "Bearer " + key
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


if __name__ == "__main__":
    request(sys.argv[1], sys.argv[2], sys.stdin.buffer.read(), sys.stdout.buffer)
