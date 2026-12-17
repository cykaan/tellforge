
## Windows check under wine (2026-12-17)

Ran the package's Windows programs in the cloud under wine (no Windows machine is available):

- `rr.exe` built pryklad-uk (UA), example-en (EN) and ornek-tr (TR) and printed its messages in the language asked for. A build takes about 2.5 s.
- `rr.exe serve site` served the start page. `/api/tarifler` listed the recipes, and `/api/derle?ad=example-en&lang=en` built the game. A built game page reached `RR_GAME` in Chromium with no errors.
- The start launcher ran.
- Found a bug in the build launcher. Its nested `for` (`%%~dpI` inside another `for`) did not expand, so the game landed in a folder literally named `%~dpI`. The launcher now gets the folder name in a small `:folder` subroutine.
- The build launcher, and the Linux/Mac one too, now also accept a bare game name (`gece`) in place of a dragged `recipe.toml`.

Mac was not run: there is no Mac here, and GitHub Actions runners cannot start on this account (billing).
