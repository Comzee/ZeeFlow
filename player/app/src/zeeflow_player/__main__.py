# SPDX-License-Identifier: MIT
"""`zeeflow-player` and `python -m zeeflow_player`.

zeeflow-player                 run the player
zeeflow-player tidal login     log in to TIDAL with your own account
zeeflow-player tidal check     test the saved TIDAL login
"""

import sys


def main() -> None:
    args = sys.argv[1:]
    if args[:1] == ["tidal"]:
        from zeeflow_player import auth_tidal

        raise SystemExit(auth_tidal.main(args[1:]))
    if args:
        print(__doc__)
        raise SystemExit(0 if args[0] in ("-h", "--help") else 2)

    import uvicorn

    from zeeflow_player import config
    from zeeflow_player.app import create_app

    # uvicorn stops on Ctrl+C and SIGTERM: open requests get 10 s, then the lifespan ends.
    uvicorn.run(
        create_app(),
        host=config.UI_BIND,
        port=config.PORT,
        log_config=None,  # our own format, web.setup_logging
        access_log=False,  # web.Plumbing writes one line per request
        timeout_graceful_shutdown=10,
    )


if __name__ == "__main__":
    main()
