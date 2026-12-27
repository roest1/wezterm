#!/usr/bin/env bash
TZ=UTC git -c "core.abbrev=8" show -s "--format=%cd-%h" "--date=format-local:%Y%m%d-%H%M%S"
