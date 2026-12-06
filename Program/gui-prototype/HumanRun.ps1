#Requires -Version 7

# Builds GuiPrototype and runs it on the primary display, in the foreground.
# Other arguments go to the program, like --display and an identifier.

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

cargo run --release --manifest-path (Join-Path $PSScriptRoot 'Cargo.toml') -- @args
exit $LASTEXITCODE
