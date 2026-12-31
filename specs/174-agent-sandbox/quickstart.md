# Quickstart: checking the sandbox by hand (macOS, before a release)

Needs Docker Engine 28 or later and one model credential.

```sh
cd sandbox
export ANTHROPIC_API_KEY=...        # a key made for this, with a spending limit
docker compose up -d
docker compose exec agent start
```

1. Paste the guided example prompt. No approval prompt appears, and the total matches the one in the docs.
2. Run `docker compose exec agent password`, open `http://127.0.0.1:52773/csp/sys/UtilHome.csp`, and find the table.
3. Ask the agent to fetch a web page. It fails; `docker compose exec proxy refused` lists any proxied attempt.
4. `docker compose down`, `up -d`: the class is still there. `down -v`, `up -d`: it is gone.
5. Repeat 1 with `SANDBOX_AGENT=opencode`.
