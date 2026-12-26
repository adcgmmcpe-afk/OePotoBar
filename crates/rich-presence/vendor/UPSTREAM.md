# Vendored Discord client

`discord-presence/` is [discord-presence](https://github.com/jewlexx/discord-presence) 3.2.0 from
crates.io (MIT), without its examples and tests. The one change is `open_pipe` in
`src/connection/os/windows.rs`: it retries a busy pipe for up to a second. Upstream looks the pipe
path up before opening it, which uses the only free instance, so each attempt failed with
`ERROR_PIPE_BUSY` and the activity card never appeared. Drop this copy once a release fixes that.
