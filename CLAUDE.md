# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A DDTank / Gunny 4.1 private server ported from Windows/SQL Server to Linux/.NET 8/MariaDB. The Flash client runs in the browser via Ruffle. Art/sound files are not in the repo; Tank.Web fetches them from `DDTANK_RESOURCE_UPSTREAM` (VNG CDN) and caches them. See `README.md` (setup, ports, env vars) and `CHANGES.md` (every intentional deviation from the original server — update it when you change gameplay or admin behaviour).

## Commands

Everything is a bash script (`deploy/`); on Windows use Git Bash/WSL/Docker.

- Docker (full stack): `cd deploy/docker && ./init-env.sh http://127.0.0.1:16200 && docker compose up -d --build`; logs: `docker compose logs -f game`. Ports 162xx; site at 16200, admin at 16201.
- Without Docker (original ports 8080/8081/9500…): create `deploy/.env`, then `cd deploy && (cd mariadb && docker compose --env-file ../.env up -d) && ./restore-databases.sh && ./configure-local.sh`, then `dotnet build DDTank.Server.Linux.sln && deploy/run-local.sh`. Logs in `deploy/logs/*.log`. `restore-databases.sh --force` wipes all accounts/characters.
- Build one project: `dotnet build <Project>/<Project>.csproj`. There is no .NET test suite (the `*Test.aspx/ashx` files in `Tank.Request` are legacy manual pages).
- Rust client/launcher (separate workspaces, built by GitHub Actions on Windows): `cd client-rs && cargo test --workspace`; `cargo run --release -p ddtank-client`. `launcher-rs` embeds Ruffle 0.8.0 to play the original SWFs natively.
- Client patching: `FFDEC=/path/to/ffdec.jar deploy/patch-client.sh` rebuilds `Source Flash/FlashSV1/2.png` (a SWF) from patched classes in `Source Flash/src` (register screen: `src-register` → `1.png`). New patched classes must be added to `CLASSES` / `REGISTER_CLASSES` in that script.
- `python3 deploy/prefetch-resources.py` pre-downloads art into the resource cache.

## Architecture

Service startup order (see `deploy/run-local.sh`, `deploy/docker/start.sh`): **Center → Fighting → Road → Tank.Web → GameAdmin.Web**. In Docker `start.sh` generates each service's `appSettings.local.config` from env vars, which `App.config` merges — change ports/connection strings there, not in per-service App.config.

- `Game.Base` — networking/packet primitives shared by all servers.
- `SqlDataProvider` + `Bussiness` — data layer. Talks to MariaDB through MySqlConnector, presenting SQL-Server-like value types. `*Bussiness.cs` classes wrap stored procedures; `Bussiness/Managers` hold cached static data.
- `Game.Logic` — battle engine (living/NPC/AI, effects, actions, Lua via `LuaMgr`). `Game.Server` — player session logic and packet handlers. `Fighting.Server` hosts battles (hence bot matchmaking, `AutoBotWaitSeconds`). `Center.Server` coordinates logins/servers over WCF (net.tcp 16205 / http 16206).
- `*.Service` projects (`Center`, `Fighting`, `Road`) are thin hosts; `Road.Service` is the game server players connect to (`Actions/` are packet actions).
- `Tank.Web` — ASP.NET Core host emulating the old IIS site: login/game pages, the client HTTP API (`Tank.Request/*.ashx|.aspx|.xml` are served as the legacy `/Request/` endpoints, incl. static XML configs), resource proxy/cache, and a **WebSocket proxy `/socket/<port>`** to the game server (Ruffle can't open raw TCP). `Tank.Flash` holds the site/flash assets.
- `GameAdmin.Web` — admin site (SendMail, Cấu hình options, Thông báo); `WebFormsLite.cs` is a minimal WebForms-style shim. Options changed there apply to the running server immediately.

### Database
~550 stored procedures translated from T-SQL to MariaDB. `Database/mariadb/<Db>.{schema,data,routines}.sql` for `Project_Player34`, `Project_Game34`, `Db_Membership` **are now the source of truth** — edit them directly (hand-written procs in `Database/mariadb/manual/`, patches in `fixes.sql`). Docker loads them only on first DB creation; existing databases need the change applied manually. MariaDB quirks have bitten before (e.g. empty-string/`Type=0` handling in `SP_Mail_Delete`).

## Notes
- Windows checkouts may show modified `Tank.Request/*.xml` from line-ending/generated changes; don't commit them unintentionally.
- Behavior for bots, fights and admin options is deliberately non-vanilla; check `CHANGES.md` before "fixing" something that looks off.
