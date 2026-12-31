param(
    [string[]] $URLS,
    [string] $PLAIN_TEXT,
    [string] $URLENCODED_TEXT,
    [string] $HTMLENCODED_TEXT
)

if ([string]::IsNullOrWhiteSpace($PLAIN_TEXT)) {
    exit 0
}

$port = 60828
$cfgPath = Join-Path $env:APPDATA "pot-gpui\config.json"
if (Test-Path -LiteralPath $cfgPath) {
    try {
        $cfg = Get-Content -LiteralPath $cfgPath -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($null -ne $cfg.server_port) {
            $parsedPort = [int]$cfg.server_port
            if ($parsedPort -ge 1 -and $parsedPort -le 65535) {
                $port = $parsedPort
            }
        }
    } catch {
        # Ignore malformed config and fall back to default port 60828
    }
}

$encode_text = [System.Text.Encoding]::UTF8.GetBytes($PLAIN_TEXT)

Invoke-WebRequest `
    -Uri "http://127.0.0.1:$port/translate" `
    -Method POST `
    -Body $encode_text `
    -ContentType "text/plain; charset=utf-8" `
    -TimeoutSec 5 `
    -UseBasicParsing | Out-Null
