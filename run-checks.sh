#!/bin/bash

# Exit immediately if a command exits with a non-zero status.
set -e

# This script runs all `tracel-cli` checks locally.
#
# Run `run-checks` using this command:
#
# ./run-checks.sh environment
#
# The `release-signer` tests need the `minisign` binary on the PATH.

# Run binary passing the first input parameter, who is mandatory.
# If the input parameter is missing or wrong, it will be the `run-checks`
# binary which will be responsible of arising an error.
cargo xtask run-checks $1
